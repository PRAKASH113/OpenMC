//! Turning the world's chunk data into what the player sees.
//!
//! [`crate::world`] owns *what blocks exist*; this owns *how they reach the
//! screen* — meshing a chunk's blocks into a [`Mesh`], giving it a material,
//! and spawning or despawning the entities that render it as chunks load and
//! unload: one for the terrain, and one for the see-through water surface
//! (`water`), each with its own shared material. The light the terrain is lit by is the sun's, in [`crate::sky`].
//! Depends on `world/`, never the reverse — the same direction
//! `input/` depends on `camera/`.

#[cfg(debug_assertions)]
mod debug;
mod material;
mod mesh;
mod palette;
mod partial_blocks;
mod water;

use std::collections::{HashMap, HashSet};

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[cfg(debug_assertions)]
pub(crate) use debug::{ChunkTriangleCounting, ChunkTriangles};
use material::{ChunkMaterial, WaterMaterial, build_chunk_materials};
use mesh::chunk_mesh;
pub(crate) use water::WaterSurface;
use water::water_mesh;

use crate::states::GameState;
use crate::world::{Chunk, ChunkLoaded, ChunkPos, ChunkUnloaded, LoadedChunks};

/// Maps a loaded chunk's position to the entities currently drawing it:
/// its terrain, and its water surface. A chunk with nothing of one kind to
/// draw has no entity for it and no entry in that map.
///
/// Lets [`despawn_chunk_meshes`] find the right entities for a
/// `ChunkUnloaded` in one lookup rather than scanning every spawned mesh.
#[derive(Resource, Default)]
struct ChunkEntities {
    terrain: HashMap<ChunkPos, Entity>,
    water: HashMap<ChunkPos, Entity>,
}

/// Which of a chunk's meshes.
#[derive(Clone, Copy)]
enum Layer {
    Terrain,
    Water,
}

/// Owns turning loaded chunks into what's on screen.
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ChunkEntities>()
            .add_systems(Startup, build_chunk_materials)
            .add_systems(
                Update,
                (spawn_chunk_meshes, despawn_chunk_meshes).run_if(in_state(GameState::InGame)),
            )
            .add_systems(OnExit(GameState::InGame), despawn_all_chunk_meshes);

        #[cfg(debug_assertions)]
        debug::register(app);
    }
}

/// Builds the meshes for every chunk that just loaded, and re-meshes
/// whichever already-loaded neighbours that batch actually touches.
///
/// The re-mesh matters because of how `mesh::chunk_mesh` hides faces at a
/// chunk seam: it only knows about a neighbour that's loaded *at the moment
/// it runs*, and counts one that isn't as solid. A neighbour meshed before
/// this chunk existed is stale the instant it appears — a face it hid may
/// now be open to air, or one it drew may now be covered — and nothing else
/// would ever tell it to update. Hence a neighbour that had nothing to draw
/// before may get its first entity here.
fn spawn_chunk_meshes(
    mut loaded: MessageReader<ChunkLoaded>,
    world: Res<LoadedChunks>,
    mut drawing: ChunkDrawing,
) {
    // Every chunk that loaded this batch, whether or not it got an entity.
    let mut spawned = HashSet::new();

    for ChunkLoaded { pos } in loaded.read() {
        let Some(chunk) = world.chunk(*pos) else {
            // The chunk was unloaded again before this system got to it —
            // possible if a player crosses back out of render distance
            // within the same frame it loaded. Nothing to mesh.
            continue;
        };
        // Recorded even when there turns out to be nothing to draw: a solid
        // chunk with no visible faces of its own still hides its neighbours'.
        spawned.insert(*pos);
        drawing.draw(*pos, chunk, &world);
    }

    // Re-mesh every already-loaded neighbour this batch touches, each
    // exactly once — not once per newly-loaded chunk that touches it, and
    // never one that's itself in `spawned` (it already got a fully
    // neighbour-aware mesh above, since every chunk generated this batch was
    // already in `LoadedChunks` by the time the loop ran). Vertical loading
    // can land dozens of chunks in one batch, and without deduplicating, a
    // shared pre-existing neighbour could get rebuilt — and its mesh handle
    // replaced, dropping the previous one — once per newly-loaded chunk that
    // touches it, all within the same frame. That same-frame add-then-drop
    // churn is what was observed tripping Bevy's own mesh slab allocator
    // (`Use-after-free` errors logged during large loading bursts).
    let dirty_neighbors: HashSet<ChunkPos> = spawned
        .iter()
        .flat_map(|pos| pos.face_neighbors())
        .filter(|neighbor_pos| !spawned.contains(neighbor_pos))
        .collect();

    for neighbor_pos in dirty_neighbors {
        // Not loaded: nothing to refresh. It will pick this batch up itself
        // when it loads, the same way this batch just did.
        if let Some(neighbor_chunk) = world.chunk(neighbor_pos) {
            drawing.draw(neighbor_pos, neighbor_chunk, &world);
        }
    }
}

/// Everything needed to put a chunk's meshes on screen, or take them off.
#[derive(SystemParam)]
struct ChunkDrawing<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    terrain_material: Res<'w, ChunkMaterial>,
    water_material: Res<'w, WaterMaterial>,
    entities: ResMut<'w, ChunkEntities>,
    mesh_handles: Query<'w, 's, &'static mut Mesh3d>,
}

impl ChunkDrawing<'_, '_> {
    /// Builds both of the chunk at `pos`'s meshes and brings its entities
    /// in line with them.
    fn draw(&mut self, pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks) {
        self.place(Layer::Terrain, pos, chunk_mesh(pos, chunk, world));
        self.place(Layer::Water, pos, water_mesh(pos, chunk, world));
    }

    /// Makes the `layer` entity for `pos` draw `mesh`: updating the one
    /// there, spawning one, or despawning it if there's nothing to draw.
    fn place(&mut self, layer: Layer, pos: ChunkPos, mesh: Option<Mesh>) {
        let map = match layer {
            Layer::Terrain => &mut self.entities.terrain,
            Layer::Water => &mut self.entities.water,
        };
        match (map.get(&pos).copied(), mesh) {
            (Some(entity), Some(mesh)) => {
                if let Ok(mut mesh3d) = self.mesh_handles.get_mut(entity) {
                    mesh3d.0 = self.meshes.add(mesh);
                }
            }
            (Some(entity), None) => {
                // Its last visible faces were the ones this batch covered.
                map.remove(&pos);
                self.commands.entity(entity).despawn();
            }
            (None, Some(mesh)) => {
                let mesh = Mesh3d(self.meshes.add(mesh));
                let place = Transform::from_translation(pos.origin());
                let entity = match layer {
                    Layer::Terrain => self
                        .commands
                        .spawn((
                            mesh,
                            MeshMaterial3d(self.terrain_material.0.clone()),
                            place,
                            pos,
                        ))
                        .id(),
                    // Water casts no shadow: the seabed under it stays lit.
                    Layer::Water => self
                        .commands
                        .spawn((
                            mesh,
                            MeshMaterial3d(self.water_material.0.clone()),
                            place,
                            WaterSurface,
                            NotShadowCaster,
                        ))
                        .id(),
                };
                map.insert(pos, entity);
            }
            (None, None) => {}
        }
    }
}

/// Draws chunks that aren't part of the loaded world: scenery, like the
/// menu's.
#[derive(SystemParam)]
pub(crate) struct Scenery<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    terrain_material: Res<'w, ChunkMaterial>,
}

impl Scenery<'_> {
    /// The terrain of `chunk` standing alone, open to air on every side, at
    /// `place`. `None` if it has nothing to draw.
    pub(crate) fn lone_chunk(&mut self, chunk: Chunk, place: Transform) -> Option<impl Bundle> {
        let pos = ChunkPos { x: 0, y: 0, z: 0 };
        let mut surroundings = LoadedChunks::default();
        for neighbor in pos.face_neighbors() {
            surroundings.insert(neighbor, Chunk::empty());
        }
        let mesh = chunk_mesh(pos, &chunk, &surroundings)?;
        Some((
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(self.terrain_material.0.clone()),
            place,
        ))
    }
}

/// Despawns the mesh entities for every chunk that just unloaded.
fn despawn_chunk_meshes(
    mut commands: Commands,
    mut unloaded: MessageReader<ChunkUnloaded>,
    mut entities: ResMut<ChunkEntities>,
) {
    for ChunkUnloaded { pos } in unloaded.read() {
        let ChunkEntities { terrain, water } = &mut *entities;
        for map in [terrain, water] {
            if let Some(entity) = map.remove(pos) {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// Clears every chunk mesh when the world is left, so re-entering starts
/// from nothing rather than showing whatever was last on screen.
///
/// Independent of [`ChunkUnloaded`] on purpose: `world/` drops its whole map
/// at once on the same transition rather than firing one message per chunk,
/// so this clears its own entities the same way instead of waiting for
/// messages that never come.
fn despawn_all_chunk_meshes(mut commands: Commands, mut entities: ResMut<ChunkEntities>) {
    let ChunkEntities { terrain, water } = &mut *entities;
    for (_, entity) in terrain.drain().chain(water.drain()) {
        commands.entity(entity).despawn();
    }
}
