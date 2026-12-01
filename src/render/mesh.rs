//! Building a renderable [`Mesh`] from a chunk's blocks.
//!
//! Uses [`binary_greedy_meshing`], a Rust port of the reference algorithm at
//! <https://github.com/cgerikj/binary-greedy-meshing>, rather than a
//! hand-rolled mesher: it doesn't just cull hidden faces, it *merges*
//! adjacent same-type faces into the largest quad it can, using bitwise
//! operations to do it fast. A flat 32×32 floor that a naive mesher (even a
//! face-culled one) would draw as 1,024 separate quads becomes exactly one.
//!
//! The crate needs its input *padded*: a chunk's own blocks in the middle,
//! surrounded by one block of its neighbours' data on every side, so it can
//! tell whether a boundary face is hidden by whatever's next door. That
//! padding is what gives us real cross-chunk face culling for free — see
//! [`write_neighbor_padding`] — something the previous hand-rolled mesher
//! never had (see `docs/AUDIT.md`, 1.6).

use std::collections::BTreeSet;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use binary_greedy_meshing as bgm;

use super::palette::{UNLOADED_TERRAIN_VOXEL, terrain_color, terrain_voxel};
use super::partial_blocks::{Quads, push_partial_blocks, quad_indices};
use crate::config::world as config;
use crate::world::{Block, Chunk, ChunkPos, LoadedChunks, solid_when_unloaded};

/// The chunk size `binary_greedy_meshing` is instantiated for. The crate is
/// generic over this (a `const` parameter on [`bgm::Mesher`]), so it works
/// with our own [`config::CHUNK_SIZE`] rather than requiring its demo's 62.
const CS: usize = config::CHUNK_SIZE as usize;

/// Builds a mesh for the chunk at `pos`, in the chunk's own local space —
/// each block is a unit cube from its integer coordinate to
/// `coordinate + 1`. The entity's `Transform` (its
/// [`crate::world::ChunkPos::origin`]) is what places that in the world;
/// this function knows nothing about where the chunk actually is.
///
/// `world` is consulted for `pos`'s six face-adjacent neighbours, to pad the
/// input with their boundary blocks (see [`write_neighbor_padding`]) — not
/// for `chunk` itself, which the caller already has.
///
/// Full cubes go through the greedy mesher; slabs, stairs and any other
/// partial block are drawn box by box (`partial_blocks`) into the same mesh.
///
/// `None` when the chunk has nothing to draw: it is all air, or every face
/// it has is hidden by its neighbours. The caller then spawns no entity for
/// it at all, rather than one holding an empty mesh.
pub(super) fn chunk_mesh(pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks) -> Option<Mesh> {
    if nothing_to_draw(pos, chunk, world) {
        return None;
    }
    let mesher = greedy_quads(pos, chunk, world, TERRAIN);
    let mut quads = Quads::default();

    for (face_index, face_quads) in mesher.quads.iter().enumerate() {
        let face = bgm::Face::from(face_index as u8);
        let normal = face.n().map(|component| component as f32);

        for &quad in face_quads {
            // Faces merge only within one block type, so a quad is one
            // colour all over.
            let color = terrain_color(quad.voxel_id());
            for vertex in face.vertices_packed(quad) {
                let [x, y, z] = vertex.xyz();
                quads.positions.push([x as f32, y as f32, z as f32]);
                quads.normals.push(normal);
                quads.uvs.push([vertex.u() as f32, vertex.v() as f32]);
                quads.colors.push(color);
            }
        }
    }
    let greedy = quads.count();
    push_partial_blocks(pos, chunk, world, &mut quads);
    if quads.count() == 0 {
        return None;
    }

    // The greedy mesher's own index pattern for its quads, then the same
    // two-triangle pattern for the partial blocks' after them.
    let mut indices = bgm::indices(greedy);
    indices.extend(quad_indices((greedy * 4) as u32, quads.count() - greedy));
    let Quads {
        positions,
        normals,
        uvs,
        colors,
    } = quads;

    // `MAIN_WORLD` (the CPU-side copy Bevy keeps by default) is dropped:
    // nothing reads a chunk mesh back after it's uploaded, since collision
    // and picking don't exist yet, so keeping it around would just be a
    // second copy of every vertex sitting in RAM for no reader.
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// How many triangles [`chunk_mesh`] would produce for this chunk, without
/// building the mesh: two per merged quad.
///
/// For `render::debug`, which needs the count for a chunk whose mesh was
/// already uploaded — that data can't be read back, so the only way to know
/// is to run the mesher again. Debug builds only.
#[cfg(debug_assertions)]
pub(super) fn chunk_triangle_count(pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks) -> u32 {
    if nothing_to_draw(pos, chunk, world) {
        return 0;
    }
    let greedy: usize = greedy_quads(pos, chunk, world, TERRAIN)
        .quads
        .iter()
        .map(Vec::len)
        .sum();
    let mut partial = Quads::default();
    push_partial_blocks(pos, chunk, world, &mut partial);
    ((greedy + partial.count()) * 2) as u32
}

/// Whether the chunk at `pos` has no terrain to draw, known without meshing
/// it: it's all air or all water, or it's all full cubes and buried on
/// every side —
/// each neighbour solid all the way through, or not loaded and counted as
/// solid ([`solid_when_unloaded`]).
///
/// Most of a tall world is one of the two, so this is what keeps loading
/// it cheap: the mesher only ever runs on chunks near the surface.
fn nothing_to_draw(pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks) -> bool {
    match chunk.uniform() {
        Some(block) if !block.is_full() => !block.has_shape(),
        Some(_) => pos
            .face_neighbors()
            .into_iter()
            .all(|neighbor| match world.chunk(neighbor) {
                Some(loaded) => loaded.uniform().is_some_and(Block::is_full),
                None => solid_when_unloaded(neighbor),
            }),
        _ => false,
    }
}

/// How blocks become the greedy mesher's voxel ids for one kind of mesh:
/// the terrain ([`TERRAIN`]) or the water surface (`water`).
#[derive(Clone, Copy)]
pub(super) struct VoxelMap {
    /// The id for each block; `0` is empty to the mesher.
    pub(super) id: fn(Block) -> u16,
    /// The id an unloaded neighbour counts as.
    pub(super) unloaded: u16,
}

/// The terrain mesh's ids: one per kind of full cube.
const TERRAIN: VoxelMap = VoxelMap {
    id: terrain_voxel,
    unloaded: UNLOADED_TERRAIN_VOXEL,
};

/// What's across one face of a chunk, for the padding.
enum Neighbor<'a> {
    /// A loaded chunk: its own blocks.
    Loaded(&'a Chunk),
    /// Not loaded, but counted as solid ([`solid_when_unloaded`]).
    Solid,
}

impl Neighbor<'_> {
    /// The mesher's voxel id for the block at `local` in this neighbour.
    fn voxel(&self, local: UVec3, map: VoxelMap) -> u16 {
        match self {
            Neighbor::Loaded(chunk) => (map.id)(chunk.block(local)),
            Neighbor::Solid => map.unloaded,
        }
    }
}

/// The neighbour at `pos`, or `None` if it's open sky above the world —
/// the padding there stays air.
fn neighbor_at(world: &LoadedChunks, pos: ChunkPos) -> Option<Neighbor<'_>> {
    match world.chunk(pos) {
        Some(chunk) => Some(Neighbor::Loaded(chunk)),
        None => solid_when_unloaded(pos).then_some(Neighbor::Solid),
    }
}

/// Runs the greedy mesher over the chunk at `pos` and returns it holding the
/// merged quads, one list per face direction.
pub(super) fn greedy_quads(
    pos: ChunkPos,
    chunk: &Chunk,
    world: &LoadedChunks,
    map: VoxelMap,
) -> bgm::Mesher<CS> {
    let voxels = padded_voxels(pos, chunk, world, map);

    // `fast_mesh` needs an opacity mask maintained alongside the voxel
    // buffer, but is ~4x faster than the alternative (`mesh`, which derives
    // it internally on every call) — worth the extra step for something
    // rebuilt every time a chunk's neighbourhood changes. The transparency
    // mask stays all-zero: each mesh treats what it draws as opaque and
    // everything else as empty — water is its own mesh (`water`), not a
    // transparent voxel in this one.
    let opaque_mask = bgm::compute_opaque_mask::<CS>(&voxels, &BTreeSet::new());
    let trans_mask = vec![0u64; bgm::Mesher::<CS>::CS_P2].into_boxed_slice();

    let mut mesher = bgm::Mesher::<CS>::new();
    mesher.fast_mesh(&voxels, &opaque_mask, &trans_mask);
    mesher
}

/// Builds the padded voxel buffer `binary_greedy_meshing` needs: `chunk`'s
/// own blocks filling the interior, surrounded by one block of padding on
/// every side.
fn padded_voxels(pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks, map: VoxelMap) -> Box<[u16]> {
    let size = config::CHUNK_SIZE;
    let mut voxels = vec![0u16; bgm::Mesher::<CS>::CS_P3].into_boxed_slice();

    for x in 0..size {
        for y in 0..size {
            for z in 0..size {
                let value = (map.id)(chunk.block(UVec3::new(x, y, z)));
                voxels[bgm::pad_linearize::<CS>(x as usize, y as usize, z as usize)] = value;
            }
        }
    }

    write_neighbor_padding(&mut voxels, pos, world, map);
    voxels
}

/// Copies each of the six neighbouring chunks' boundary layer into the one
/// block of padding surrounding `voxels`, wherever that neighbour happens to
/// be loaded — this is what lets the mesher hide a face against a chunk on
/// the other side of a seam instead of always drawing it, the way the
/// previous hand-rolled mesher had to (it never looked past its own
/// chunk's data at all).
///
/// A neighbour that isn't loaded counts as solid ([`solid_when_unloaded`]):
/// ground still generating, or past the render distance, so no wall is
/// drawn against it — the same rule collision uses. Only open sky above the
/// world's top leaves its side as air (the buffer starts zeroed). Only the six
/// face-adjacent neighbours are read, never a diagonal one: the mesher's
/// face culling only ever looks at a cell's direct (non-diagonal)
/// neighbour, so a diagonal chunk's data is never actually consulted no
/// matter what it contains.
fn write_neighbor_padding(voxels: &mut [u16], pos: ChunkPos, world: &LoadedChunks, map: VoxelMap) {
    let size = config::CHUNK_SIZE;
    let far = size - 1;
    let padded_far = (size + 1) as usize;

    // +X: our far padding, filled from the neighbour's near (x=0) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            x: pos.x + 1,
            ..pos
        },
    ) {
        for y in 0..size {
            for z in 0..size {
                let value = neighbor.voxel(UVec3::new(0, y, z), map);
                voxels[padded_index(padded_far, (y + 1) as usize, (z + 1) as usize)] = value;
            }
        }
    }
    // -X: our near padding, filled from the neighbour's far (x=size-1) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            x: pos.x - 1,
            ..pos
        },
    ) {
        for y in 0..size {
            for z in 0..size {
                let value = neighbor.voxel(UVec3::new(far, y, z), map);
                voxels[padded_index(0, (y + 1) as usize, (z + 1) as usize)] = value;
            }
        }
    }
    // +Y: our far padding, filled from the neighbour's near (y=0) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            y: pos.y + 1,
            ..pos
        },
    ) {
        for x in 0..size {
            for z in 0..size {
                let value = neighbor.voxel(UVec3::new(x, 0, z), map);
                voxels[padded_index((x + 1) as usize, padded_far, (z + 1) as usize)] = value;
            }
        }
    }
    // -Y: our near padding, filled from the neighbour's far (y=size-1) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            y: pos.y - 1,
            ..pos
        },
    ) {
        for x in 0..size {
            for z in 0..size {
                let value = neighbor.voxel(UVec3::new(x, far, z), map);
                voxels[padded_index((x + 1) as usize, 0, (z + 1) as usize)] = value;
            }
        }
    }
    // +Z: our far padding, filled from the neighbour's near (z=0) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            z: pos.z + 1,
            ..pos
        },
    ) {
        for x in 0..size {
            for y in 0..size {
                let value = neighbor.voxel(UVec3::new(x, y, 0), map);
                voxels[padded_index((x + 1) as usize, (y + 1) as usize, padded_far)] = value;
            }
        }
    }
    // -Z: our near padding, filled from the neighbour's far (z=size-1) face.
    if let Some(neighbor) = neighbor_at(
        world,
        ChunkPos {
            z: pos.z - 1,
            ..pos
        },
    ) {
        for x in 0..size {
            for y in 0..size {
                let value = neighbor.voxel(UVec3::new(x, y, far), map);
                voxels[padded_index((x + 1) as usize, (y + 1) as usize, 0)] = value;
            }
        }
    }
}

/// A padded index built from already-padded coordinates (`0..=CS+1`),
/// unlike [`bgm::pad_linearize`], which only accepts unpadded (`0..CS`)
/// ones and adds the padding offset itself — exactly the reason it can't be
/// used to address the padding shell itself, which is what this is for.
/// Otherwise the identical formula: `x + 1` here is `x` there.
fn padded_index(px: usize, py: usize, pz: usize) -> usize {
    let cs_p = bgm::Mesher::<CS>::CS_P;
    pz + px * cs_p + py * cs_p * cs_p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many vertices `chunk_mesh` produced — 4 per emitted quad, and
    /// none when it produced no mesh at all.
    fn vertex_count(mesh: &Option<Mesh>) -> usize {
        mesh.as_ref()
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            .map(|attribute| attribute.len())
            .unwrap_or(0)
    }

    fn solid_chunk() -> Chunk {
        let mut chunk = Chunk::empty();
        chunk.fill_below_height(config::CHUNK_SIZE, Block::Stone);
        chunk
    }

    #[test]
    fn an_empty_chunk_has_no_mesh() {
        let pos = ChunkPos { x: 0, y: 0, z: 0 };
        let world = LoadedChunks::default();
        assert!(chunk_mesh(pos, &Chunk::empty(), &world).is_none());
    }

    #[test]
    fn a_solid_chunk_buried_on_every_side_has_no_mesh() {
        let pos = ChunkPos { x: 0, y: 0, z: 0 };
        let mut world = LoadedChunks::default();
        for neighbor in pos.face_neighbors() {
            world.insert(neighbor, solid_chunk());
        }
        assert!(chunk_mesh(pos, &solid_chunk(), &world).is_none());
    }

    /// A world where every neighbour of `pos` is loaded and all air.
    fn open_on_every_side(pos: ChunkPos) -> LoadedChunks {
        let mut world = LoadedChunks::default();
        for neighbor in pos.face_neighbors() {
            world.insert(neighbor, Chunk::empty());
        }
        world
    }

    #[test]
    fn a_fully_solid_chunk_in_open_air_merges_each_face_into_one_quad() {
        // This is the point of greedy meshing: a naive face-culled mesher
        // would emit 1,024 quads per side (one per exposed block face) for
        // a flat 32x32 wall. Merged, it's one quad per side — 6 total.
        let pos = ChunkPos { x: 0, y: 0, z: 0 };
        let mesh = chunk_mesh(pos, &solid_chunk(), &open_on_every_side(pos));
        assert_eq!(vertex_count(&mesh), 6 * 4);
    }

    #[test]
    fn unloaded_ground_hides_a_face_but_the_sky_above_the_world_does_not() {
        // The top layer, nothing else loaded: the five sides against
        // unloaded ground are hidden, the top against open sky isn't.
        let top = config::CHUNKS_ABOVE_SEA_LEVEL as i32 - 1;
        let pos = ChunkPos { x: 0, y: top, z: 0 };
        let mesh = chunk_mesh(pos, &solid_chunk(), &LoadedChunks::default());
        assert_eq!(vertex_count(&mesh), 4);
    }

    #[test]
    fn a_face_shared_with_a_loaded_solid_neighbor_is_not_meshed() {
        // Two solid chunks side by side on the x axis, open air everywhere
        // else: the face between them is hidden, so one fewer full face than
        // the open-air case above.
        let pos = ChunkPos { x: 0, y: 0, z: 0 };
        let mut world = open_on_every_side(pos);
        world.insert(ChunkPos { x: 1, y: 0, z: 0 }, solid_chunk());

        let mesh = chunk_mesh(pos, &solid_chunk(), &world);
        assert_eq!(vertex_count(&mesh), 5 * 4);
    }
}
