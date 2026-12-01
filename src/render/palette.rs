//! Which colour each block is drawn in, and the voxel ids the greedy
//! mesher sees.
//!
//! The mesher merges only faces with the same voxel id, so giving each full
//! block its own id is what keeps grass and stone in separate quads — and
//! each quad's id is how its colour is found again afterwards. The colours
//! themselves are settings, in [`crate::config::blocks`].

use std::sync::LazyLock;

use bevy::prelude::*;

use crate::config::blocks as config;
use crate::world::Block;

/// The id the terrain mesher sees for `block`: one per kind of full cube,
/// `0` (empty to the mesher) for everything else — air, water, and the
/// partial blocks drawn separately.
pub(super) fn terrain_voxel(block: Block) -> u16 {
    match block {
        Block::Grass => 1,
        Block::Dirt => 2,
        Block::Stone => 3,
        Block::Sand => 4,
        Block::Snow => 5,
        Block::Air | Block::Water | Block::Slab | Block::Stairs(_) => 0,
    }
}

/// The id an unloaded neighbour counts as to the terrain mesher: any
/// non-zero id hides the faces against it, and stone is what's down there.
pub(super) const UNLOADED_TERRAIN_VOXEL: u16 = 3;

/// Each terrain voxel id's colour as vertex colour data (linear), indexed by
/// id. Converted from the sRGB settings once, not per vertex.
static TERRAIN_COLORS: LazyLock<[[f32; 4]; 6]> = LazyLock::new(|| {
    [
        config::STONE_COLOR,
        config::GRASS_COLOR,
        config::DIRT_COLOR,
        config::STONE_COLOR,
        config::SAND_COLOR,
        config::SNOW_COLOR,
    ]
    .map(|color| LinearRgba::from(color).to_f32_array())
});

/// The vertex colour for a quad of terrain voxel `id`.
pub(super) fn terrain_color(id: u64) -> [f32; 4] {
    TERRAIN_COLORS
        .get(id as usize)
        .copied()
        .unwrap_or(TERRAIN_COLORS[0])
}

/// The vertex colour for slabs and stairs.
pub(super) fn shaped_color() -> [f32; 4] {
    LinearRgba::from(config::SHAPED_STONE_COLOR).to_f32_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_full_block_has_its_own_id_and_colour() {
        let full = [
            Block::Grass,
            Block::Dirt,
            Block::Stone,
            Block::Sand,
            Block::Snow,
        ];
        let ids: Vec<u16> = full.iter().map(|&block| terrain_voxel(block)).collect();
        for (index, &id) in ids.iter().enumerate() {
            assert_ne!(id, 0);
            assert!(!ids[..index].contains(&id), "{id} used twice");
            assert!((id as usize) < TERRAIN_COLORS.len());
        }
        assert_eq!(
            terrain_color(1),
            LinearRgba::from(config::GRASS_COLOR).to_f32_array()
        );
    }

    #[test]
    fn nothing_but_full_cubes_is_terrain_to_the_mesher() {
        for block in [Block::Air, Block::Water, Block::Slab] {
            assert_eq!(terrain_voxel(block), 0);
        }
    }
}
