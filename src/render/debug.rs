//! Testing-only visual debugging: chunk mesh wireframes, a chunk-bounds
//! grid, and a sea-level marker.
//!
//! Compiled out of release entirely, and inert even in a debug build unless
//! [`crate::config::debug::TESTING_TOOLS_ENABLED`] is `true` — see
//! `world::debug` for why both gates exist; this module follows the
//! identical shape.
//!
//! Wireframes need the GPU features requested in `app::plugin` (debug builds
//! only). If `F8` never shows anything, check the startup log for
//! `WireframePlugin not loaded` — that means the adapter doesn't support
//! them, not that anything here is broken.

use std::collections::HashSet;

use bevy::camera::visibility::RenderLayers;
use bevy::input::common_conditions::{input_just_pressed, input_pressed};
use bevy::pbr::wireframe::WireframeConfig;
use bevy::prelude::*;

use super::mesh::chunk_triangle_count;
use crate::camera::WorldCamera;
use crate::config::debug as debug_config;
use crate::config::debug::ChunkGridMode;
use crate::config::input;
use crate::config::world as world_config;
use crate::player::{Player, in_creative};
use crate::states::GameState;
use crate::world::{ChunkPos, LoadedChunks};

/// How much of the chunk the player is standing in gets outlined right now.
/// The player rather than the camera: in third person the camera sits several
/// blocks behind, often in the neighbouring chunk.
///
/// The possible values ([`ChunkGridMode`]) and the starting one
/// (`config::debug::CHUNK_GRID_INITIAL_MODE`) both live in `config`, the
/// same as [`crate::config::input::SprintMode`] — this resource just holds
/// which one is currently active and knows how to cycle between them.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
struct ChunkGrid(ChunkGridMode);

impl Default for ChunkGrid {
    fn default() -> Self {
        Self(debug_config::CHUNK_GRID_INITIAL_MODE)
    }
}

impl ChunkGrid {
    fn cycle(&mut self) {
        self.0 = match self.0 {
            ChunkGridMode::None => ChunkGridMode::Outline,
            ChunkGridMode::Outline => ChunkGridMode::OutlineAndAxes,
            ChunkGridMode::OutlineAndAxes => ChunkGridMode::None,
        };
    }
}

/// While `Some`, the chunk-bounds grid stays fixed on that position instead
/// of following the player — [`input::DEBUG_MODIFIER`] + `TOGGLE_CHUNK_GRID`
/// engages or releases it, mirroring how `world::ChunkLock` freezes chunk
/// loading.
///
/// Always starts `None` regardless of
/// `config::debug::CHUNK_GRID_INITIALLY_LOCKED`: locking needs an actual
/// chunk position, and none exists until the player has spawned — see
/// [`apply_initial_chunk_grid_lock`], which applies that setting once a
/// player actually exists to read a position from.
#[derive(Resource, Default)]
struct ChunkGridLock(Option<ChunkPos>);

/// Whether the sea-level marker is currently visible.
#[derive(Resource, Clone, Copy)]
struct SeaLevelLine(bool);

impl Default for SeaLevelLine {
    fn default() -> Self {
        Self(debug_config::SEA_LEVEL_LINE_INITIALLY_VISIBLE)
    }
}

/// Whether chunk triangles are being counted right now.
///
/// Off unless something is showing the count: `ui::debug_window` switches
/// it on while its panel is open and off when it closes. While off, nothing
/// here runs and no chunk carries a [`ChunkTriangles`].
#[derive(Resource, Default)]
pub(crate) struct ChunkTriangleCounting(pub(crate) bool);

/// How many triangles a chunk entity's current mesh has. Only present while
/// [`ChunkTriangleCounting`] is on; `ui::debug_window` sums these.
#[derive(Component, Clone, Copy)]
pub(crate) struct ChunkTriangles(pub(crate) u32);

/// How many already-uploaded chunks get counted per frame when counting is
/// switched on. Each one costs a run of the mesher, so they're spread out
/// rather than done in one frame.
const BACKFILL_PER_FRAME: usize = 16;

/// A chunk entity whose mesh was replaced since [`count_new_chunk_meshes`]
/// last ran.
type ChunkMeshChanged = (With<ChunkPos>, Changed<Mesh3d>);

/// A chunk entity with a mesh but no triangle count yet.
type ChunkUncounted = (With<Mesh3d>, Without<ChunkTriangles>);

/// Registers every visual debugging feature, if testing tools are enabled.
///
/// A plain `if` around registration, not a run condition on each system: with
/// testing tools off, none of this exists in the schedule at all.
pub(super) fn register(app: &mut App) {
    if !debug_config::TESTING_TOOLS_ENABLED {
        return;
    }

    app.init_resource::<ChunkGrid>()
        .init_resource::<ChunkGridLock>()
        .init_resource::<SeaLevelLine>()
        .init_resource::<ChunkTriangleCounting>()
        .add_systems(
            Startup,
            (
                apply_initial_wireframe_state,
                move_gizmos_to_their_own_layer,
            ),
        )
        .add_systems(
            Update,
            (
                // After the meshes are built, and in this order, so a chunk
                // counted cheaply by the first is not counted again the
                // expensive way by the second.
                (count_new_chunk_meshes, count_uploaded_chunk_meshes)
                    .chain()
                    .after(super::spawn_chunk_meshes)
                    .run_if(counting_triangles),
                forget_chunk_triangles.run_if(
                    resource_changed::<ChunkTriangleCounting>.and_then(not(counting_triangles)),
                ),
                let_world_camera_see_gizmos,
                // Every key here only works in Creative. What they've
                // already switched on stays on in Survival; switch back to
                // Creative to turn it off.
                (
                    toggle_wireframe.run_if(input_just_pressed(input::TOGGLE_WIREFRAME)),
                    // The lock combination takes the same key as the plain
                    // cycle, so each condition has to explicitly exclude the
                    // other's modifier state — otherwise one press of `F7`
                    // while holding the modifier would fire both.
                    cycle_chunk_grid_mode.run_if(
                        input_just_pressed(input::TOGGLE_CHUNK_GRID)
                            .and_then(not(input_pressed(input::DEBUG_MODIFIER))),
                    ),
                    toggle_chunk_grid_lock.run_if(
                        input_just_pressed(input::TOGGLE_CHUNK_GRID)
                            .and_then(input_pressed(input::DEBUG_MODIFIER)),
                    ),
                    toggle_sea_level_line.run_if(input_just_pressed(input::TOGGLE_SEA_LEVEL_LINE)),
                )
                    .run_if(in_creative),
                // Each skipped outright while its feature is switched off.
                (
                    draw_chunk_grid.run_if(chunk_grid_shown),
                    draw_sea_level_marker.run_if(sea_level_line_shown),
                )
                    .run_if(in_state(GameState::InGame)),
            ),
        );

    // Only scheduled at all when the setting asks for it.
    if debug_config::CHUNK_GRID_INITIALLY_LOCKED {
        app.add_systems(
            Update,
            apply_initial_chunk_grid_lock.run_if(in_state(GameState::InGame)),
        );
    }
}

/// Run condition: whether chunk triangles are being counted.
fn counting_triangles(counting: Res<ChunkTriangleCounting>) -> bool {
    counting.0
}

/// Run condition: whether the chunk grid is in a mode that draws anything.
fn chunk_grid_shown(grid: Res<ChunkGrid>) -> bool {
    grid.0 != ChunkGridMode::None
}

/// Run condition: whether the sea-level marker is switched on.
fn sea_level_line_shown(visible: Res<SeaLevelLine>) -> bool {
    visible.0
}

/// Counts the triangles of every chunk mesh built this frame, while its data
/// is still readable — the cheap path, a division per mesh.
///
/// A mesh whose data has already been uploaded can't be read (chunk meshes
/// are `RENDER_WORLD`-only). That is every chunk on the frame counting is
/// switched on, since they all look changed to a system that hasn't run
/// since. Those lose any count they had and are left for
/// [`count_uploaded_chunk_meshes`].
fn count_new_chunk_meshes(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    changed: Query<(Entity, &Mesh3d), ChunkMeshChanged>,
) {
    for (entity, mesh3d) in &changed {
        let indices = meshes
            .get(&mesh3d.0)
            .and_then(|mesh| mesh.try_indices().ok());
        let mut chunk = commands.entity(entity);
        match indices {
            Some(indices) => chunk.try_insert(ChunkTriangles((indices.len() / 3) as u32)),
            None => chunk.try_remove::<ChunkTriangles>(),
        };
    }
}

/// Counts chunks whose mesh was uploaded before counting was switched on, a
/// few per frame, by running the mesher again for the count alone.
fn count_uploaded_chunk_meshes(
    mut commands: Commands,
    world: Res<LoadedChunks>,
    uncounted: Query<(Entity, &ChunkPos), ChunkUncounted>,
) {
    for (entity, pos) in uncounted.iter().take(BACKFILL_PER_FRAME) {
        let Some(chunk) = world.chunk(*pos) else {
            // Unloaded this frame; its entity is about to go too.
            continue;
        };
        let triangles = chunk_triangle_count(*pos, chunk, &world);
        commands
            .entity(entity)
            .try_insert(ChunkTriangles(triangles));
    }
}

/// Drops every count the frame counting is switched off, so none goes stale
/// while nothing is keeping it up to date.
fn forget_chunk_triangles(mut commands: Commands, counted: Query<Entity, With<ChunkTriangles>>) {
    for entity in &counted {
        commands.entity(entity).try_remove::<ChunkTriangles>();
    }
}

/// The render layer gizmos draw on. Anything but `0`, which every camera and
/// mesh is on by default.
///
/// Gizmos render to *every* camera whose layers intersect theirs, and the UI
/// camera (`camera::camera_ui`) is a `Camera2d` — orthographic, parked at
/// the origin, never moving. Left on layer `0` with everything else, it drew
/// its own flat copy of every gizmo on top of the world: the chunk cube seen
/// face-on as a small square, the sea-level lines as a red segment, both
/// pinned to the middle of the screen however the world camera moved.
const GIZMO_LAYER: usize = 1;

fn move_gizmos_to_their_own_layer(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.render_layers = RenderLayers::layer(GIZMO_LAYER);
}

/// Adds [`GIZMO_LAYER`] to the world camera, on top of the default layer `0`
/// it renders chunk meshes from. The UI camera is left alone, on `0` only.
///
/// `Added` rather than an `OnEnter(InGame)` system: the camera is spawned in
/// `camera::camera_world`'s own `OnEnter` system, and systems in the same
/// schedule from different plugins have no guaranteed order.
fn let_world_camera_see_gizmos(mut commands: Commands, cameras: Query<Entity, Added<WorldCamera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderLayers::layer(0).with(GIZMO_LAYER));
    }
}

/// Sets the starting wireframe visibility from
/// [`debug_config::WIREFRAME_INITIALLY_VISIBLE`]. A `Startup` system, not a
/// `Default` impl, since `WireframeConfig` is Bevy's own resource — but it's
/// already inserted by the time this runs, since `WireframePlugin::build`
/// adds it directly rather than through a `Startup` system of its own.
fn apply_initial_wireframe_state(mut config: ResMut<WireframeConfig>) {
    config.global = debug_config::WIREFRAME_INITIALLY_VISIBLE;
}

fn toggle_wireframe(mut config: ResMut<WireframeConfig>) {
    config.global = !config.global;
    info!(
        "render: wireframe {}",
        if config.global { "on" } else { "off" }
    );
}

fn cycle_chunk_grid_mode(mut grid: ResMut<ChunkGrid>) {
    grid.cycle();
    info!("render: chunk grid -> {:?}", grid.0);
}

/// Engages or releases [`ChunkGridLock`] on whichever chunk the player is
/// currently in.
fn toggle_chunk_grid_lock(
    mut lock: ResMut<ChunkGridLock>,
    player: Query<&Transform, With<Player>>,
) {
    lock.0 = match lock.0 {
        Some(_) => None,
        None => player.single().ok().map(|transform| {
            let pos = ChunkPos::containing(transform.translation);
            info!("render: chunk grid locked to {pos:?}");
            pos
        }),
    };
    if lock.0.is_none() {
        info!("render: chunk grid lock released");
    }
}

/// Applies [`debug_config::CHUNK_GRID_INITIALLY_LOCKED`] the first frame a
/// player exists to read a position from — see [`ChunkGridLock`]'s doc
/// comment for why this can't just be a `Default` impl. Runs every frame
/// while `InGame` until it succeeds once, via the `Local<bool>` "have I
/// already done this" flag, then does nothing for the rest of the process's
/// lifetime.
fn apply_initial_chunk_grid_lock(
    mut lock: ResMut<ChunkGridLock>,
    mut applied: Local<bool>,
    player: Query<&Transform, With<Player>>,
) {
    if *applied {
        return;
    }
    let Ok(transform) = player.single() else {
        return;
    };
    let pos = ChunkPos::containing(transform.translation);
    info!("render: chunk grid initially locked to {pos:?}");
    lock.0 = Some(pos);
    *applied = true;
}

fn toggle_sea_level_line(mut visible: ResMut<SeaLevelLine>) {
    visible.0 = !visible.0;
    info!(
        "render: sea-level line {}",
        if visible.0 { "on" } else { "off" }
    );
}

/// The axis colors every gizmo in this module uses consistently: a line
/// parallel to X is always this red, parallel to Y always this green,
/// parallel to Z always this blue — regardless of which cube or face it's
/// drawn on, so the color alone identifies the axis at a glance.
const AXIS_X_COLOR: Color = Color::srgb(1.0, 0.2, 0.2);
const AXIS_Y_COLOR: Color = Color::srgb(0.2, 1.0, 0.2);
const AXIS_Z_COLOR: Color = Color::srgb(0.2, 0.6, 1.0);

/// Draws the current [`ChunkGrid`] mode around whichever chunk is relevant —
/// the locked one from [`ChunkGridLock`] if set, otherwise whichever chunk
/// the player is currently in.
fn draw_chunk_grid(
    mut gizmos: Gizmos,
    grid: Res<ChunkGrid>,
    lock: Res<ChunkGridLock>,
    player: Query<&Transform, With<Player>>,
) {
    let pos = match lock.0 {
        Some(locked) => locked,
        None => {
            let Ok(transform) = player.single() else {
                return;
            };
            ChunkPos::containing(transform.translation)
        }
    };

    let size = world_config::CHUNK_SIZE as f32;
    let center = pos.origin() + Vec3::splat(size / 2.0);

    gizmos.cube(
        Transform::from_translation(center).with_scale(Vec3::splat(size)),
        Color::srgb(1.0, 1.0, 0.0),
    );

    if grid.0 == ChunkGridMode::OutlineAndAxes {
        let half = size / 2.0;

        // Through the middle, to find the centre at a glance.
        gizmos.line(
            center - half * Vec3::X,
            center + half * Vec3::X,
            AXIS_X_COLOR,
        );
        gizmos.line(
            center - half * Vec3::Y,
            center + half * Vec3::Y,
            AXIS_Y_COLOR,
        );
        gizmos.line(
            center - half * Vec3::Z,
            center + half * Vec3::Z,
            AXIS_Z_COLOR,
        );

        // And a "+" on every face, so each axis carries on across the
        // cube's surface and the whole thing reads as eight sub-cubes. Each
        // face's cross uses the two axes lying *in* that face (a face
        // normal to X shows Y and Z), in their usual colors.
        let faces = [
            (Vec3::X, Vec3::Y, AXIS_Y_COLOR, Vec3::Z, AXIS_Z_COLOR),
            (Vec3::Y, Vec3::X, AXIS_X_COLOR, Vec3::Z, AXIS_Z_COLOR),
            (Vec3::Z, Vec3::X, AXIS_X_COLOR, Vec3::Y, AXIS_Y_COLOR),
        ];
        for (normal, a, color_a, b, color_b) in faces {
            for side in [-1.0, 1.0] {
                let face_center = center + side * half * normal;
                gizmos.line(face_center - half * a, face_center + half * a, color_a);
                gizmos.line(face_center - half * b, face_center + half * b, color_b);
            }
        }
    }
}

/// Draws the sea-level plane (absolute world height `0`, where
/// `world::generation`'s terrain noise is centred — below this line is
/// where `CHUNKS_BELOW_SEA_LEVEL` starts) as a grid: every currently-loaded
/// chunk *column* gets one line along each horizontal axis, each spanning
/// that column's own width and crossing at its centre — so as more columns
/// load, the individual crosses line up edge to edge into one continuous
/// grid over the whole loaded area, instead of a single pair of lines
/// following the camera around.
///
/// Deduplicated by `(x, z)`: every vertical layer of the same column would
/// otherwise draw the identical pair of lines on top of each other, once
/// per layer, for no visual difference.
fn draw_sea_level_marker(mut gizmos: Gizmos, world: Res<LoadedChunks>) {
    let size = world_config::CHUNK_SIZE as f32;
    let half = size / 2.0;

    let mut columns = HashSet::new();
    for pos in world.positions() {
        if !columns.insert((pos.x, pos.z)) {
            continue;
        }

        let column_origin = ChunkPos {
            x: pos.x,
            y: 0,
            z: pos.z,
        }
        .origin();
        let center = Vec3::new(column_origin.x + half, 0.0, column_origin.z + half);

        gizmos.line(
            center - half * Vec3::X,
            center + half * Vec3::X,
            AXIS_X_COLOR,
        );
        gizmos.line(
            center - half * Vec3::Z,
            center + half * Vec3::Z,
            AXIS_Z_COLOR,
        );
    }
}
