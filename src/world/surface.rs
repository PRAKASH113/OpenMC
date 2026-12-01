//! What the ground is made of: which block each height of a column is,
//! from the terrain's surface height.
//!
//! `generation` decides how high the ground is; this decides what it's
//! made of. Every column is, from the top down:
//!
//! - **water**, from the ground up to sea level, wherever the ground is
//!   below it;
//! - a **top** block: sand on beaches and seabeds (up to
//!   [`config::BEACH_HEIGHT`]), snow on everything above the snowline
//!   ([`config::SNOW_LINE`]), bare stone on steep slopes
//!   ([`config::CLIFF_SLOPE`]) and above the rock line
//!   ([`config::ROCK_LINE`]), and grass everywhere else;
//! - [`config::SOIL_DEPTH`] blocks of what lies **under** that top: dirt
//!   under grass, sand under sand, stone under snow and stone;
//! - **stone** all the way down.
//!
//! The snowline and rock line shift a few blocks from column to column
//! ([`jitter`]), so they read as ragged natural edges rather than perfectly
//! level contour lines.

use super::block::Block;
use super::chunk::{Chunk, VOLUME};
use crate::config::world as config;

/// Sea level, in blocks: the boundary between chunk `y = -1` and `y = 0`.
/// Fixed by the world's layout — chunk layers are counted from it.
pub(super) const SEA_LEVEL: i32 = 0;

/// One column of ground: how high it is and what its top layers are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Column {
    /// The first height above the ground: blocks below it are ground.
    pub(super) height: i32,
    /// The block on top.
    pub(super) top: Block,
    /// The [`config::SOIL_DEPTH`] blocks under the top.
    pub(super) under: Block,
}

/// The column of ground `height` high, climbing `slope` blocks per block,
/// with its snowline and rock line moved by `jitter`. Snow covers even
/// steep peaks: a snowy summit reads better than one speckled with rock.
pub(super) fn column(height: i32, slope: i32, jitter: i32) -> Column {
    let (top, under) = if height <= config::BEACH_HEIGHT {
        (Block::Sand, Block::Sand)
    } else if height + jitter >= config::SNOW_LINE {
        (Block::Snow, Block::Stone)
    } else if slope >= config::CLIFF_SLOPE || height + jitter >= config::ROCK_LINE {
        (Block::Stone, Block::Stone)
    } else {
        (Block::Grass, Block::Dirt)
    };
    Column { height, top, under }
}

/// The block at height `y` in `column`.
fn block_at(column: &Column, y: i32) -> Block {
    let depth = column.height - 1 - y;
    if depth < 0 {
        if y < SEA_LEVEL {
            Block::Water
        } else {
            Block::Air
        }
    } else if depth == 0 {
        column.top
    } else if depth <= config::SOIL_DEPTH {
        column.under
    } else {
        Block::Stone
    }
}

/// A small, fixed shift for world column `(x, z)`, from
/// `-JITTER..=JITTER`: the same every time, different from its
/// neighbours'.
pub(super) fn jitter(x: i32, z: i32) -> i32 {
    // A cheap integer hash: no noise needed for something this small.
    let mut hash = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca77);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2c1b_3c6d);
    hash ^= hash >> 12;
    let span = (2 * config::LINE_JITTER + 1) as u32;
    (hash % span) as i32 - config::LINE_JITTER
}

/// The column's chunks, bottom to top, for its `columns` (row by row, `x`
/// fastest).
///
/// Most chunks are one block all through and stored that way: all stone
/// below the lowest soil, all air above the highest ground and sea level,
/// all water between the highest seabed and sea level. Only the rest are
/// built block by block.
pub(super) fn chunks_from_columns(columns: &[Column]) -> Vec<Chunk> {
    let size = config::CHUNK_SIZE as i32;
    let lowest = columns.iter().map(|c| c.height).min().unwrap_or(0);
    let highest = columns.iter().map(|c| c.height).max().unwrap_or(0);
    let solid_below = lowest - 1 - config::SOIL_DEPTH;
    let below = config::CHUNKS_BELOW_SEA_LEVEL as i32;
    let above = config::CHUNKS_ABOVE_SEA_LEVEL as i32;
    (-below..above)
        .map(|layer| {
            let bottom = layer * size;
            let top = bottom + size;
            if top <= solid_below {
                Chunk::filled(Block::Stone)
            } else if bottom >= highest.max(SEA_LEVEL) {
                Chunk::empty()
            } else if bottom >= highest && top <= SEA_LEVEL {
                Chunk::filled(Block::Water)
            } else {
                surface_chunk(columns, bottom)
            }
        })
        .collect()
}

/// A chunk starting at height `bottom` that the ground or the sea surface
/// passes through. Built straight into its array in index order (`x`, then
/// `z`, then `y`).
fn surface_chunk(columns: &[Column], bottom: i32) -> Chunk {
    let size = config::CHUNK_SIZE as i32;
    let mut blocks = Vec::with_capacity(VOLUME);
    for y in bottom..bottom + size {
        blocks.extend(columns.iter().map(|column| block_at(column, y)));
    }
    Chunk::from_blocks(blocks)
}

#[cfg(test)]
mod tests {
    use bevy::prelude::UVec3;

    use super::*;

    fn flat(column: Column) -> Vec<Column> {
        let size = config::CHUNK_SIZE as usize;
        vec![column; size * size]
    }

    #[test]
    fn grass_on_dirt_on_stone() {
        let land = column(10, 0, 0);
        assert_eq!(block_at(&land, 10), Block::Air);
        assert_eq!(block_at(&land, 9), Block::Grass);
        assert_eq!(block_at(&land, 9 - config::SOIL_DEPTH), Block::Dirt);
        assert_eq!(block_at(&land, 8 - config::SOIL_DEPTH), Block::Stone);
    }

    #[test]
    fn water_fills_up_to_sea_level_over_a_sandy_seabed() {
        let seabed = column(-10, 0, 0);
        assert_eq!(seabed.top, Block::Sand);
        assert_eq!(block_at(&seabed, -11), Block::Sand);
        assert_eq!(block_at(&seabed, -10), Block::Water);
        assert_eq!(block_at(&seabed, SEA_LEVEL - 1), Block::Water);
        assert_eq!(block_at(&seabed, SEA_LEVEL), Block::Air);
    }

    #[test]
    fn beaches_are_sand_cliffs_are_stone_and_peaks_are_snow() {
        assert_eq!(column(config::BEACH_HEIGHT, 0, 0).top, Block::Sand);
        assert_eq!(column(20, config::CLIFF_SLOPE, 0).top, Block::Stone);
        assert_eq!(column(config::ROCK_LINE, 0, 0).top, Block::Stone);
        assert_eq!(column(config::SNOW_LINE, 0, 0).top, Block::Snow);
        // Snow covers steep summits too.
        assert_eq!(
            column(config::SNOW_LINE, config::CLIFF_SLOPE, 0).top,
            Block::Snow
        );
    }

    #[test]
    fn jitter_stays_in_range_and_varies() {
        let values: Vec<i32> = (0..200).map(|x| jitter(x, 7)).collect();
        assert!(values.iter().all(|v| v.abs() <= config::LINE_JITTER));
        assert!(values.iter().any(|&v| v != values[0]));
        assert_eq!(jitter(12, -5), jitter(12, -5));
    }

    #[test]
    fn deep_sky_and_open_sea_chunks_are_stored_uniform() {
        let sea_layer = config::CHUNKS_BELOW_SEA_LEVEL as usize;
        // Ground at −40: chunk −1 (−32..0) is all water, −2 holds the seabed.
        let ocean = chunks_from_columns(&flat(column(-40, 0, 0)));
        assert_eq!(ocean[sea_layer - 1].uniform(), Some(Block::Water));
        assert_eq!(ocean[sea_layer - 2].uniform(), None);
        assert_eq!(ocean[0].uniform(), Some(Block::Stone));
        assert_eq!(ocean[sea_layer].uniform(), Some(Block::Air));
    }

    #[test]
    fn a_surface_chunk_is_layered_exactly_by_each_columns_height() {
        let size = config::CHUNK_SIZE as usize;
        let mut columns = flat(column(5, 0, 0));
        columns[1] = column(20, 0, 0); // (x = 1, z = 0)
        let chunk = surface_chunk(&columns, 0);
        assert_eq!(chunk.block(UVec3::new(0, 4, 0)), Block::Grass);
        assert_eq!(chunk.block(UVec3::new(0, 5, 0)), Block::Air);
        assert_eq!(chunk.block(UVec3::new(1, 19, 0)), Block::Grass);
        assert_eq!(chunk.block(UVec3::new(1, 20, 0)), Block::Air);
        assert_eq!(columns.len(), size * size);
    }
}
