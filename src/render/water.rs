//! The water surface: the see-through top of every body of water.
//!
//! Water is its own mesh, apart from the terrain, because it needs its own
//! material — blended, so the ground under the shallows shows through. Only
//! the *top* of the water is drawn: the faces of water blocks with air
//! above them. In generated terrain that's all of it, since water fills
//! every gap below sea level and so never meets air at its sides. Those
//! faces still go through the same greedy mesher as the terrain, with water
//! the one voxel it sees, so a whole sea is a handful of big quads per
//! chunk.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use binary_greedy_meshing as bgm;

use super::mesh::{VoxelMap, greedy_quads};
use crate::config::blocks as config;
use crate::world::{Block, Chunk, ChunkPos, LoadedChunks};

/// Marks the entity that draws a chunk's water surface. Not a [`ChunkPos`]
/// component: those mark terrain meshes, which the debug triangle count
/// treats as one kind. Which chunk it belongs to is in `ChunkEntities`.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct WaterSurface;

/// The water mesh's ids: water is the one thing there, and an unloaded
/// neighbour counts as water too, so no surface is drawn against ground
/// that hasn't loaded.
const WATER: VoxelMap = VoxelMap {
    id: water_voxel,
    unloaded: 1,
};

fn water_voxel(block: Block) -> u16 {
    u16::from(block == Block::Water)
}

/// The water surface of the chunk at `pos`, in the chunk's local space, or
/// `None` if it has none — no water at all (most chunks, known without
/// meshing), or none with air above it.
pub(super) fn water_mesh(pos: ChunkPos, chunk: &Chunk, world: &LoadedChunks) -> Option<Mesh> {
    if !chunk.has_water() {
        return None;
    }
    let mesher = greedy_quads(pos, chunk, world, WATER);
    let up = &mesher.quads[bgm::Face::Up as usize];
    if up.is_empty() {
        return None;
    }

    let mut positions = Vec::with_capacity(up.len() * 4);
    for &quad in up {
        for vertex in bgm::Face::Up.vertices_packed(quad) {
            let [x, y, z] = vertex.xyz();
            positions.push([x as f32, y as f32 - config::WATER_SURFACE_DROP, z as f32]);
        }
    }
    let count = positions.len();
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        .with_inserted_indices(Indices::U32(bgm::indices(up.len()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(y: i32) -> ChunkPos {
        ChunkPos { x: 0, y, z: 0 }
    }

    fn vertex_count(mesh: &Option<Mesh>) -> usize {
        mesh.as_ref()
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            .map_or(0, |attribute| attribute.len())
    }

    #[test]
    fn a_chunk_without_water_has_no_surface() {
        let world = LoadedChunks::default();
        assert!(water_mesh(pos(-1), &Chunk::filled(Block::Stone), &world).is_none());
    }

    #[test]
    fn a_sea_under_open_air_is_one_merged_quad_lowered_a_little() {
        let mut world = LoadedChunks::default();
        world.insert(pos(0), Chunk::empty());
        let mesh = water_mesh(pos(-1), &Chunk::filled(Block::Water), &world);
        assert_eq!(vertex_count(&mesh), 4);
        let top = mesh
            .as_ref()
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            .and_then(|attribute| attribute.as_float3())
            .map_or(0.0, |positions| positions[0][1]);
        let size = crate::config::world::CHUNK_SIZE as f32;
        assert!((top - (size - config::WATER_SURFACE_DROP)).abs() < 1e-5);
    }

    #[test]
    fn water_under_more_water_has_no_surface() {
        let mut world = LoadedChunks::default();
        world.insert(pos(-1), Chunk::filled(Block::Water));
        assert!(water_mesh(pos(-2), &Chunk::filled(Block::Water), &world).is_none());
    }
}
