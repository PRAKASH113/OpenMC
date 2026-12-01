//! The playground: a flat test world for trying out climbing.
//!
//! Solid ground below height `0`, air above, and a few fixed structures in
//! front of where the player spawns (around `x = 8`, `z = 16`, looking
//! toward the origin):
//!
//! - **a slab lane** (`z` 2 to 4): half-block steps climbing toward `+x`,
//!   from `x = −10` up to a platform four blocks high;
//! - **a stairs lane** (`z` −4 to −2): stair blocks climbing toward `+x`,
//!   from `x = −10` up to a platform four blocks high;
//! - **a slab pyramid** (centred on `x = 8`, `z = −2`): square rings each
//!   half a block higher than the one outside it;
//! - **a stair mound** (centred on `x = 0`, `z = −12`): a platform one block
//!   high with a stair up each of its four sides, to climb from any
//!   direction;
//! - **a ledge** (`z = 8`, `x` −4 to 4): a full block high, too tall to step
//!   onto, for comparing with a jump.
//!
//! Every structure is described per column, by [`column`], so the layout
//! reads as one function and generating a chunk is a fill from it. Pure,
//! like terrain generation, so it runs on a background thread.

use bevy::prelude::UVec3;

use super::block::{Block, Facing};
use super::chunk::{Chunk, ChunkPos};
use crate::config::world as config;

/// What stands in one column of the playground, from the ground up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Column {
    /// How many full blocks, from height `0` up.
    full: u32,
    /// The block on top of those: air for nothing, or a slab or stair.
    cap: Block,
}

impl Column {
    const EMPTY: Self = Self::full(0);

    const fn full(full: u32) -> Self {
        Self {
            full,
            cap: Block::Air,
        }
    }

    /// A column `halves` half-blocks tall: full blocks, topped with a slab
    /// when the count is odd.
    const fn halves(halves: u32) -> Self {
        Self {
            full: halves / 2,
            cap: if halves % 2 == 1 {
                Block::Slab
            } else {
                Block::Air
            },
        }
    }
}

/// Height of every platform at the top of a lane, in blocks.
const PLATFORM_HEIGHT: u32 = 4;

/// What stands in the column at world `(x, z)`.
fn column(x: i32, z: i32) -> Column {
    let in_range = |value: i32, low: i32, high: i32| (low..=high).contains(&value);

    // The slab lane: eight half-block steps from x = −10, then a platform.
    if in_range(z, 2, 4) {
        if in_range(x, -10, -3) {
            return Column::halves((x + 10 + 1) as u32);
        }
        if in_range(x, -2, 0) {
            return Column::full(PLATFORM_HEIGHT);
        }
    }

    // The stairs lane: four stair blocks from x = −10, then a platform.
    if in_range(z, -4, -2) {
        if in_range(x, -10, -7) {
            return Column {
                full: (x + 10) as u32,
                cap: Block::Stairs(Facing::East),
            };
        }
        if in_range(x, -6, -4) {
            return Column::full(PLATFORM_HEIGHT);
        }
    }

    // The slab pyramid: rings half a block apart, highest in the middle.
    let ring = (x - 8).abs().max((z + 2).abs());
    if ring <= 4 {
        return Column::halves((5 - ring) as u32);
    }

    // The stair mound: a one-block platform, a stair climbing onto it from
    // each side.
    let stair = |facing| Column {
        full: 0,
        cap: Block::Stairs(facing),
    };
    let across = in_range(x, -1, 1);
    let along = in_range(z, -13, -11);
    match (across, along, x, z) {
        (true, true, _, _) => return Column::full(1),
        (true, false, _, -14) => return stair(Facing::South),
        (true, false, _, -10) => return stair(Facing::North),
        (false, true, -2, _) => return stair(Facing::East),
        (false, true, 2, _) => return stair(Facing::West),
        _ => {}
    }

    // The ledge.
    if z == 8 && in_range(x, -4, 4) {
        return Column::full(1);
    }

    Column::EMPTY
}

/// Every chunk of the playground column at chunk `(column_x, column_z)`,
/// bottom to top — one per layer of the world.
pub(super) fn generate_column(column_x: i32, column_z: i32) -> Vec<Chunk> {
    let below = config::CHUNKS_BELOW_SEA_LEVEL as i32;
    let above = config::CHUNKS_ABOVE_SEA_LEVEL as i32;
    (-below..above)
        .map(|y| {
            generate(ChunkPos {
                x: column_x,
                y,
                z: column_z,
            })
        })
        .collect()
}

/// The height of the top of whatever stands at world `(x, z)`, counting a
/// slab or stair cap as a full block: somewhere to put the player down.
pub(super) fn surface_height(x: i32, z: i32) -> f32 {
    let column = column(x, z);
    let cap = if column.cap == Block::Air { 0 } else { 1 };
    (column.full + cap) as f32
}

/// Builds the playground chunk at `pos`.
fn generate(pos: ChunkPos) -> Chunk {
    let size = config::CHUNK_SIZE;
    let mut chunk = Chunk::empty();
    let bottom = pos.y * size as i32;

    // Below the ground: the layer just under the surface is grass on top of
    // dirt, like the generated world's; deeper is stone. The structures
    // above are stone, so they stand out from the lawn.
    if bottom + size as i32 == 0 {
        chunk.fill_below_height(size - 1, Block::Dirt);
        for x in 0..size {
            for z in 0..size {
                chunk.set_block(UVec3::new(x, size - 1, z), Block::Grass);
            }
        }
        return chunk;
    }
    if bottom + size as i32 <= 0 {
        return Chunk::filled(Block::Stone);
    }
    // The ground's surface is at 0, so only the chunk starting there has
    // structures; anything higher is air.
    if bottom != 0 {
        return chunk;
    }

    let origin = pos.origin();
    for x in 0..size {
        for z in 0..size {
            let world_x = origin.x as i32 + x as i32;
            let world_z = origin.z as i32 + z as i32;
            let column = column(world_x, world_z);
            for y in 0..column.full.min(size) {
                chunk.set_block(UVec3::new(x, y, z), Block::Stone);
            }
            if column.cap != Block::Air && column.full < size {
                chunk.set_block(UVec3::new(x, column.full, z), column.cap);
            }
        }
    }
    chunk
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block at world `(x, y, z)`, taken from a freshly generated chunk.
    fn block_at(x: i32, y: i32, z: i32) -> Block {
        let size = config::CHUNK_SIZE as i32;
        let pos = ChunkPos {
            x: x.div_euclid(size),
            y: y.div_euclid(size),
            z: z.div_euclid(size),
        };
        let local = UVec3::new(
            x.rem_euclid(size) as u32,
            y.rem_euclid(size) as u32,
            z.rem_euclid(size) as u32,
        );
        generate(pos).block(local)
    }

    #[test]
    fn the_ground_is_grass_on_dirt_on_stone_and_open_above() {
        assert_eq!(block_at(20, -1, 20), Block::Grass);
        assert_eq!(block_at(20, -20, 20), Block::Dirt);
        assert_eq!(block_at(20, -40, 20), Block::Stone);
        assert_eq!(block_at(20, 0, 20), Block::Air);
        assert_eq!(block_at(20, 40, 20), Block::Air);
    }

    #[test]
    fn the_slab_lane_climbs_half_a_block_per_step() {
        // First step: one slab on the ground.
        assert_eq!(block_at(-10, 0, 3), Block::Slab);
        // Second: one full block.
        assert_eq!(block_at(-9, 0, 3), Block::Stone);
        assert_eq!(block_at(-9, 1, 3), Block::Air);
        // Third: a full block with a slab on top.
        assert_eq!(block_at(-8, 1, 3), Block::Slab);
        // The platform at the end.
        assert_eq!(block_at(-1, 3, 3), Block::Stone);
        assert_eq!(block_at(-1, 4, 3), Block::Air);
    }

    #[test]
    fn the_stairs_lane_climbs_one_block_per_stair() {
        assert_eq!(block_at(-10, 0, -3), Block::Stairs(Facing::East));
        assert_eq!(block_at(-9, 0, -3), Block::Stone);
        assert_eq!(block_at(-9, 1, -3), Block::Stairs(Facing::East));
        assert_eq!(block_at(-7, 3, -3), Block::Stairs(Facing::East));
        assert_eq!(block_at(-5, 3, -3), Block::Stone);
    }

    /// A column's height in half-blocks, slab caps counted.
    fn halves(column: Column) -> u32 {
        column.full * 2 + u32::from(column.cap == Block::Slab)
    }

    #[test]
    fn each_slab_lane_step_rises_exactly_half_a_block() {
        for x in -10..-3 {
            assert_eq!(halves(column(x + 1, 3)), halves(column(x, 3)) + 1, "x {x}");
        }
        // The last step meets the platform level.
        assert_eq!(halves(column(-3, 3)), PLATFORM_HEIGHT * 2);
    }

    #[test]
    fn each_pyramid_ring_rises_exactly_half_a_block() {
        for x in 4..8 {
            assert_eq!(
                halves(column(x + 1, -2)),
                halves(column(x, -2)) + 1,
                "x {x}"
            );
        }
    }

    #[test]
    fn the_pyramid_peaks_at_two_and_a_half_blocks() {
        assert_eq!(column(8, -2), Column::halves(5));
        assert_eq!(column(12, -2), Column::halves(1));
    }

    #[test]
    fn every_side_of_the_stair_mound_climbs_toward_its_middle() {
        assert_eq!(block_at(0, 0, -14), Block::Stairs(Facing::South));
        assert_eq!(block_at(0, 0, -10), Block::Stairs(Facing::North));
        assert_eq!(block_at(-2, 0, -12), Block::Stairs(Facing::East));
        assert_eq!(block_at(2, 0, -12), Block::Stairs(Facing::West));
        assert_eq!(block_at(0, 0, -12), Block::Stone);
        assert_eq!(block_at(0, 1, -12), Block::Air);
    }

    #[test]
    fn the_ledge_is_one_full_block() {
        assert_eq!(block_at(0, 0, 8), Block::Stone);
        assert_eq!(block_at(0, 1, 8), Block::Air);
    }
}
