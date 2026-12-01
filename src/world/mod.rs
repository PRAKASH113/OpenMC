//! The voxel world: chunk coordinates, storage, and generation.
//!
//! Owns the *data* — what blocks exist, where, and how a chunk's blocks are
//! produced — and nothing about turning that data into something on screen.
//! `render/` depends on this module for that, never the reverse: it reads
//! [`LoadedChunks`] and the [`ChunkLoaded`]/[`ChunkUnloaded`] messages below,
//! and this module has no idea `render/` exists.
//!
//! Chunks load and unload as the player moves, within
//! [`config::RENDER_DISTANCE`] chunk *columns* of their current column — a
//! *circle* (by squared distance), not the bounding square, so the far
//! corners of that square aren't loaded just because they happen to fall
//! inside it. Every column within range loads its *entire* height —
//! [`config::CHUNKS_ABOVE_SEA_LEVEL`] chunks above sea level down to
//! [`config::CHUNKS_BELOW_SEA_LEVEL`] below it — regardless of which layer
//! the player is actually standing on. See [`column_in_range`] and
//! [`in_vertical_range`].
//!
//! Generation runs on a background thread, a whole column per task, not the
//! frame that requests it: [`load_chunks_around_player`] decides what's
//! needed when the player crosses into a new column and spawns a task for
//! each newly-wanted column, nearest first; [`apply_generated_columns`]
//! picks up finished ones — a few per frame, so the meshing that follows is
//! spread out — inserts their chunks into [`LoadedChunks`], and fires
//! [`ChunkLoaded`] for each. See [`PendingColumns`].
//!
//! `debug` (debug builds only) can freeze loading entirely for testing — see
//! [`ChunkLock`].

mod block;
mod chunk;
#[cfg(debug_assertions)]
mod debug;
mod generation;
mod playground;
mod surface;

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

#[cfg(test)]
pub(crate) use block::Facing;
pub(crate) use block::{Block, BlockBox};
pub(crate) use chunk::{Chunk, ChunkPos};

// Aliased: inside `crate::world`, a bare `world::` would read as this module
// rather than `crate::config::world`.
use crate::config::world as config;
use crate::player::Player;
use crate::states::GameState;

/// Fired the frame a chunk is generated and inserted into [`LoadedChunks`].
#[derive(Message)]
pub(crate) struct ChunkLoaded {
    pub pos: ChunkPos,
}

/// Fired the frame a chunk falls out of render distance and is dropped from
/// [`LoadedChunks`].
///
/// Not fired when the whole world is torn down on leaving
/// [`GameState::InGame`] — [`clear_loaded_chunks`] drops everything at once,
/// and `render/` clears its own entities independently on the same exit
/// rather than reacting to one message per chunk.
#[derive(Message)]
pub(crate) struct ChunkUnloaded {
    pub pos: ChunkPos,
}

/// Every chunk currently generated and held in memory.
#[derive(Resource, Default)]
pub(crate) struct LoadedChunks {
    chunks: HashMap<ChunkPos, Chunk>,
}

impl LoadedChunks {
    /// The chunk at `pos`, if it is currently loaded.
    pub(crate) fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// The collision boxes of the block at integer world coordinate `block`,
    /// in its own unit cube.
    ///
    /// Three cases, not two:
    /// - **Outside the world's vertical extent** (above
    ///   `CHUNKS_ABOVE_SEA_LEVEL` or below `CHUNKS_BELOW_SEA_LEVEL`): none.
    ///   Those chunks are never generated, and the space above the world's
    ///   top has to be flyable.
    /// - **Inside it but not loaded yet**: a full cube. Generation is async,
    ///   so a player can reach a chunk before its data exists. Treating it as
    ///   a wall means they wait for it instead of falling through ground that
    ///   hasn't arrived.
    /// - **Loaded**: whatever the block's shape actually is.
    pub(crate) fn collision_boxes(&self, block: IVec3) -> &'static [BlockBox] {
        let (chunk_pos, local) = ChunkPos::of_block(block);
        if !in_vertical_range(
            chunk_pos.y,
            config::CHUNKS_ABOVE_SEA_LEVEL,
            config::CHUNKS_BELOW_SEA_LEVEL,
        ) {
            return &[];
        }
        match self.chunks.get(&chunk_pos) {
            Some(chunk) => chunk.block(local).boxes(),
            None => Block::full_cube(),
        }
    }

    /// How far below `position` the nearest surface to stand on is, in blocks,
    /// looking no further than `depth` down the column `position` is in.
    /// `None` if there's nothing within that. Unloaded chunks count as solid,
    /// as for collision.
    pub(crate) fn ground_below(&self, position: Vec3, depth: f32) -> Option<f32> {
        let (x, z) = (position.x.floor() as i32, position.z.floor() as i32);
        let top = position.y.floor() as i32;
        let bottom = (position.y - depth).floor() as i32;
        (bottom..=top).rev().find_map(|y| {
            self.collision_boxes(IVec3::new(x, y, z))
                .iter()
                .map(|part| y as f32 + part.max[1])
                .filter(|&surface| surface <= position.y + 1e-3)
                .reduce(f32::max)
                .map(|surface| position.y - surface)
                .filter(|&below| below <= depth)
        })
    }

    /// The block at integer world coordinate `block`, if its chunk is loaded.
    pub(crate) fn block(&self, block: IVec3) -> Option<Block> {
        let (chunk_pos, local) = ChunkPos::of_block(block);
        self.chunks.get(&chunk_pos).map(|chunk| chunk.block(local))
    }

    /// Every currently-loaded chunk's position, in no particular order.
    ///
    /// `render::debug`'s sea-level grid uses this to draw a marker per loaded
    /// chunk *column* — it needs to know what's loaded without caring about
    /// any chunk's actual block data, which `chunk` alone can't answer
    /// without already knowing a position to ask about. The debug window
    /// counts loaded chunks with it.
    ///
    /// Debug builds only, since those two are its only users.
    #[cfg(debug_assertions)]
    pub(crate) fn positions(&self) -> impl Iterator<Item = &ChunkPos> {
        self.chunks.keys()
    }

    /// Records `chunk` as loaded at `pos`, replacing whatever was there.
    ///
    /// The write counterpart to [`Self::chunk`] — kept `pub(crate)`, not
    /// just used internally by [`load_chunks_around_player`], so `render/`'s
    /// mesher tests can build a small `LoadedChunks` by hand (a couple of
    /// chunks with known neighbours) without going through generation or the
    /// ECS at all.
    pub(crate) fn insert(&mut self, pos: ChunkPos, chunk: Chunk) {
        self.chunks.insert(pos, chunk);
    }
}

/// Whether chunk loading and unloading is frozen.
///
/// A testing aid, not a gameplay feature — see `world::debug` (debug builds
/// only) for how it's toggled. Defined unconditionally, unlike the toggle
/// itself, so [`load_chunks_around_player`]'s run condition below reads the
/// same in every build: always unlocked in release, since nothing there can
/// ever set it otherwise.
#[derive(Resource)]
struct ChunkLock(bool);

impl Default for ChunkLock {
    fn default() -> Self {
        Self(INITIALLY_LOCKED)
    }
}

/// The starting value of [`ChunkLock`].
///
/// In debug builds this reads `config::debug::CHUNK_LOCK_INITIALLY_ENGAGED`,
/// but only when `TESTING_TOOLS_ENABLED` is also `true` — otherwise the
/// world would start locked with no way to unlock it, since the `F9` hotkey
/// itself only exists when testing tools are enabled (`world::debug`). In
/// release this is always `false`: nothing there can read a debug-only
/// constant, and nothing should start a real build in a frozen state.
#[cfg(debug_assertions)]
const INITIALLY_LOCKED: bool = crate::config::debug::TESTING_TOOLS_ENABLED
    && crate::config::debug::CHUNK_LOCK_INITIALLY_ENGAGED;

#[cfg(not(debug_assertions))]
const INITIALLY_LOCKED: bool = false;

/// Chunk columns currently being generated on a background thread, keyed
/// by column (chunk `x`, `z`) so the same column is never queued twice.
/// Each task yields the column's chunks bottom to top.
///
/// Generation is a pure function with no ECS access (see `generation.rs`),
/// so running it inside [`AsyncComputeTaskPool`] needs nothing from it but
/// the column — no world access to hand across the thread boundary, no
/// synchronisation to get right.
#[derive(Resource, Default)]
struct PendingColumns(HashMap<IVec2, Task<Vec<Chunk>>>);

/// The chunk column the player was in when loading last ran: loading only
/// has work to do when that changes.
#[derive(Resource, Default)]
struct LoadCenter(Option<IVec2>);

/// Which world is generated: picked on the title screen — Play for the
/// real world, Test World for the playground.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum WorldKind {
    /// Rolling noise terrain: the real game world.
    #[default]
    Terrain,
    /// A flat test ground with slab steps, slab platforms, stairs and a
    /// full-block ledge near the spawn point, for trying out climbing and
    /// the animation that goes with it.
    Playground,
}

/// The [`WorldKind`] being played, set by the title screen before it enters
/// the game. Read once per chunk queued for generation.
#[derive(Resource, Clone, Copy, Default, Debug)]
pub(crate) struct ActiveWorld(pub(crate) WorldKind);

/// Owns chunk storage and generation.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadedChunks>()
            .init_resource::<ActiveWorld>()
            .init_resource::<PendingColumns>()
            .init_resource::<LoadCenter>()
            .init_resource::<ChunkLock>()
            .add_message::<ChunkLoaded>()
            .add_message::<ChunkUnloaded>()
            .add_systems(
                Update,
                (
                    load_chunks_around_player
                        .run_if(in_state(GameState::InGame).and_then(chunk_loading_unlocked)),
                    // Not gated on `chunk_loading_unlocked`: the lock stops
                    // *new* generation from being requested, but work already
                    // in flight should still land when it finishes rather
                    // than being stuck in limbo. Not gated on
                    // `Changed<Transform>` either (unlike the system above) —
                    // a background task can finish on a frame the player
                    // didn't move.
                    apply_generated_columns.run_if(in_state(GameState::InGame)),
                ),
            )
            .add_systems(OnExit(GameState::InGame), clear_loaded_chunks);

        #[cfg(debug_assertions)]
        debug::register(app);
    }
}

/// Whether a neighbouring chunk that isn't loaded should be treated as
/// solid: anywhere inside the world or below its bottom (still generating,
/// past the render distance, or under the world), but not above its top,
/// which is open sky. The same rule as collision
/// ([`LoadedChunks::collision_boxes`]); `render/` uses it so faces against
/// ground that isn't loaded aren't drawn.
pub(crate) fn solid_when_unloaded(pos: ChunkPos) -> bool {
    pos.y < config::CHUNKS_ABOVE_SEA_LEVEL as i32
}

/// The height of the ground at world block column `(x, z)` in a `kind` of
/// world, for placing the player on it.
pub(crate) fn surface_height(kind: WorldKind, x: i32, z: i32) -> f32 {
    match kind {
        WorldKind::Terrain => generation::Terrain::new()
            .height(f64::from(x), f64::from(z))
            .floor() as f32,
        WorldKind::Playground => playground::surface_height(x, z),
    }
}

/// Run condition: whether [`ChunkLock`] currently allows loading/unloading.
fn chunk_loading_unlocked(lock: Res<ChunkLock>) -> bool {
    !lock.0
}

/// Whether chunk-vertical-coordinate `y` falls within the world's fixed
/// vertical extent: chunk `0` (which starts exactly at sea level) up to
/// `above - 1`, and chunk `-1` down to `-(below as i32)`.
///
/// A fixed extent, not a radius around the player — unlike the horizontal
/// circle above, this never changes as the player moves up or down. That's
/// the whole point of `CHUNKS_ABOVE_SEA_LEVEL`/`_BELOW_SEA_LEVEL` describing
/// a world height rather than a render distance.
fn in_vertical_range(y: i32, above: u32, below: u32) -> bool {
    (-(below as i32)..(above as i32)).contains(&y)
}

/// Queues generation for every not-yet-loaded, not-already-queued column
/// within render distance of the player's column, nearest first, and drops
/// every loaded or in-flight one that has fallen outside it.
///
/// Only does anything on a frame the player crossed into another chunk
/// column ([`LoadCenter`]): until then nothing about what should be loaded
/// can have changed. `Changed<Transform>` skips even that check while the
/// player stands still, and through the whole of `Paused`.
///
/// Eviction runs before queuing, so at the render-distance boundary neither
/// map is ever briefly holding both an old and a new column. Dropping a
/// still-running [`Task`] cancels it.
///
/// The player, not the camera: in third person the camera sits several
/// blocks behind the player and can be in a different chunk. What should
/// load is what's around the body walking through the world.
fn load_chunks_around_player(
    mut world: ResMut<LoadedChunks>,
    mut pending: ResMut<PendingColumns>,
    mut last_center: ResMut<LoadCenter>,
    mut unloaded: MessageWriter<ChunkUnloaded>,
    active: Res<ActiveWorld>,
    player: Query<&Transform, (With<Player>, Changed<Transform>)>,
) {
    let Ok(transform) = player.single() else {
        return;
    };
    let here = ChunkPos::containing(transform.translation);
    let center = IVec2::new(here.x, here.z);
    if last_center.0 == Some(center) {
        return;
    }
    last_center.0 = Some(center);
    let radius = config::RENDER_DISTANCE as i32;

    world.chunks.retain(|pos, _| {
        let keep = column_in_range(IVec2::new(pos.x, pos.z), center, radius);
        if !keep {
            unloaded.write(ChunkUnloaded { pos: *pos });
        }
        keep
    });
    pending
        .0
        .retain(|&column, _| column_in_range(column, center, radius));

    // A column is loaded whole, so its bottom chunk stands for all of it.
    let bottom = -(config::CHUNKS_BELOW_SEA_LEVEL as i32);
    let mut wanted: Vec<IVec2> = (-radius..=radius)
        .flat_map(|dx| (-radius..=radius).map(move |dz| center + IVec2::new(dx, dz)))
        .filter(|&column| column_in_range(column, center, radius))
        .filter(|column| {
            !pending.0.contains_key(column)
                && !world.chunks.contains_key(&ChunkPos {
                    x: column.x,
                    y: bottom,
                    z: column.y,
                })
        })
        .collect();
    if wanted.is_empty() {
        return;
    }
    wanted.sort_by_key(|&column| (column - center).length_squared());
    debug!("world: queuing {} chunk columns", wanted.len());

    let kind = active.0;
    let pool = AsyncComputeTaskPool::get();
    for column in wanted {
        let task = pool.spawn(async move { generate_column(kind, column) });
        pending.0.insert(column, task);
    }
}

/// Whether chunk column `column` is within `radius` columns of `center`: a
/// circle by squared distance, not the bounding square, whose corners are
/// `radius * sqrt(2)` away and would load about 27% more for nothing.
fn column_in_range(column: IVec2, center: IVec2, radius: i32) -> bool {
    (column - center).length_squared() <= radius * radius
}

/// Builds every chunk of `column` for the `kind` of world being played,
/// bottom to top. Pure, so it runs on a background thread.
fn generate_column(kind: WorldKind, column: IVec2) -> Vec<Chunk> {
    match kind {
        WorldKind::Terrain => generation::generate_column(column.x, column.y),
        WorldKind::Playground => playground::generate_column(column.x, column.y),
    }
}

/// Picks up finished columns — at most
/// [`config::COLUMNS_LOADED_PER_FRAME`] — inserts their chunks into
/// [`LoadedChunks`], and fires [`ChunkLoaded`] for each.
///
/// A task is polled until it has finished and then never again (it's
/// removed), since polling a finished task a second time isn't something a
/// future's contract promises to handle.
fn apply_generated_columns(
    mut world: ResMut<LoadedChunks>,
    mut pending: ResMut<PendingColumns>,
    mut loaded: MessageWriter<ChunkLoaded>,
) {
    if pending.0.is_empty() {
        return;
    }
    let mut finished = Vec::with_capacity(config::COLUMNS_LOADED_PER_FRAME);
    for (&column, task) in pending.0.iter_mut() {
        if finished.len() == config::COLUMNS_LOADED_PER_FRAME {
            break;
        }
        if let Some(chunks) = block_on(poll_once(task)) {
            finished.push((column, chunks));
        }
    }

    let bottom = -(config::CHUNKS_BELOW_SEA_LEVEL as i32);
    for (column, chunks) in finished {
        pending.0.remove(&column);
        for (y, chunk) in (bottom..).zip(chunks) {
            let pos = ChunkPos {
                x: column.x,
                y,
                z: column.y,
            };
            world.insert(pos, chunk);
            loaded.write(ChunkLoaded { pos });
        }
    }
}

/// Drops every loaded chunk when the world is left, so re-entering
/// generates fresh rather than reusing whatever was left over. Also cancels
/// anything still generating — otherwise a task from a previous visit to
/// `InGame` could finish after this one starts and insert into the fresh
/// [`LoadedChunks`] as if it belonged there.
fn clear_loaded_chunks(
    mut world: ResMut<LoadedChunks>,
    mut pending: ResMut<PendingColumns>,
    mut last_center: ResMut<LoadCenter>,
) {
    *world = LoadedChunks::default();
    pending.0.clear();
    last_center.0 = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: i32, y: i32, z: i32) -> ChunkPos {
        ChunkPos { x, y, z }
    }

    #[test]
    fn the_center_column_is_always_in_range() {
        assert!(column_in_range(IVec2::ZERO, IVec2::ZERO, 0));
    }

    #[test]
    fn a_square_corner_is_excluded_by_the_circular_radius() {
        // At radius 1 the bounding square would include (1, 1), but it's
        // sqrt(2) columns away — outside a radius-1 circle.
        assert!(!column_in_range(IVec2::new(1, 1), IVec2::ZERO, 1));
    }

    #[test]
    fn a_straight_edge_at_exactly_the_radius_is_included() {
        assert!(column_in_range(IVec2::new(1, 0), IVec2::ZERO, 1));
    }

    #[test]
    fn one_column_past_the_radius_is_excluded() {
        assert!(!column_in_range(IVec2::new(2, 0), IVec2::ZERO, 1));
    }

    #[test]
    fn unloaded_ground_counts_as_solid_but_the_sky_above_the_world_does_not() {
        let top = config::CHUNKS_ABOVE_SEA_LEVEL as i32;
        let below = -(config::CHUNKS_BELOW_SEA_LEVEL as i32);
        assert!(solid_when_unloaded(pos(0, 0, 0)));
        assert!(solid_when_unloaded(pos(0, below - 1, 0)));
        assert!(!solid_when_unloaded(pos(0, top, 0)));
    }

    #[test]
    fn every_world_gives_each_column_one_chunk_per_layer() {
        let layers = (config::CHUNKS_ABOVE_SEA_LEVEL + config::CHUNKS_BELOW_SEA_LEVEL) as usize;
        for kind in [WorldKind::Terrain, WorldKind::Playground] {
            assert_eq!(generate_column(kind, IVec2::new(0, 0)).len(), layers);
        }
    }

    #[test]
    fn in_vertical_range_includes_sea_level_and_the_layer_below_it() {
        assert!(in_vertical_range(0, 1, 1));
        assert!(in_vertical_range(-1, 1, 1));
    }

    #[test]
    fn in_vertical_range_excludes_anything_past_the_configured_extent() {
        assert!(!in_vertical_range(1, 1, 1));
        assert!(!in_vertical_range(-2, 1, 1));
    }

    #[test]
    fn in_vertical_range_scales_with_above_and_below() {
        assert!(in_vertical_range(19, 20, 12));
        assert!(!in_vertical_range(20, 20, 12));
        assert!(in_vertical_range(-12, 20, 12));
        assert!(!in_vertical_range(-13, 20, 12));
    }

    #[test]
    fn an_unloaded_chunk_inside_the_world_counts_as_a_full_cube() {
        assert_eq!(
            LoadedChunks::default().collision_boxes(IVec3::ZERO),
            Block::full_cube()
        );
    }

    #[test]
    fn above_the_worlds_top_has_nothing_to_collide_with() {
        let top = (config::CHUNKS_ABOVE_SEA_LEVEL * config::CHUNK_SIZE) as i32;
        assert!(
            LoadedChunks::default()
                .collision_boxes(IVec3::new(0, top, 0))
                .is_empty()
        );
    }

    #[test]
    fn the_ground_below_is_measured_to_the_top_of_what_is_there() {
        let mut world = LoadedChunks::default();
        let mut chunk = Chunk::empty();
        chunk.set_block(UVec3::new(1, 2, 1), Block::Stone);
        chunk.set_block(UVec3::new(3, 2, 1), Block::Slab);
        world.insert(pos(0, 0, 0), chunk);

        let above = |x: f32| Vec3::new(x, 10.0, 1.5);
        assert!((world.ground_below(above(1.5), 20.0).unwrap() - 7.0).abs() < 1e-4);
        assert!((world.ground_below(above(3.5), 20.0).unwrap() - 7.5).abs() < 1e-4);
        assert_eq!(world.ground_below(above(1.5), 5.0), None);
    }

    #[test]
    fn a_loaded_chunk_answers_from_its_own_blocks() {
        let mut world = LoadedChunks::default();
        let mut chunk = Chunk::empty();
        chunk.set_block(UVec3::new(1, 2, 3), Block::Stone);
        chunk.set_block(UVec3::new(4, 2, 3), Block::Slab);
        world.insert(pos(0, 0, 0), chunk);

        assert_eq!(
            world.collision_boxes(IVec3::new(1, 2, 3)),
            Block::full_cube()
        );
        assert!(world.collision_boxes(IVec3::new(1, 3, 3)).is_empty());
        assert_eq!(
            world.collision_boxes(IVec3::new(4, 2, 3)),
            Block::Slab.boxes()
        );
        assert_eq!(world.block(IVec3::new(4, 2, 3)), Some(Block::Slab));
        assert_eq!(world.block(IVec3::new(4, 2, 300)), None);
    }
}
