//! The block type: what a single voxel in the world can be, and its shape.
//!
//! Most blocks are full cubes or nothing. Slabs and stairs aren't: each
//! block's [`Block::boxes`] lists the boxes it's made of, in its own unit
//! cube, and that one list is what both collision (`player::physics`) and
//! drawing partial blocks (`render::mesh`) use, so what you see is what you
//! stand on.

/// A single voxel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Block {
    /// Empty space. The default, so an uninitialised chunk reads as air
    /// rather than solid ground.
    #[default]
    Air,
    /// A full cube. Placeholder ground, standing in for real terrain until
    /// generation grows past "is there ground here".
    Solid,
    /// The bottom half of a cube: a half-height step.
    Slab,
    /// A stair step: a bottom half all across, and a top half on the side
    /// it climbs toward.
    Stairs(Facing),
}

/// Which way a stair climbs: the side its top half is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Facing {
    /// Toward −z.
    North,
    /// Toward +z.
    South,
    /// Toward +x.
    East,
    /// Toward −x.
    West,
}

/// An axis-aligned box inside a block's unit cube: `0` to `1` on each axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BlockBox {
    pub(crate) min: [f32; 3],
    pub(crate) max: [f32; 3],
}

const FULL: [BlockBox; 1] = [BlockBox {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0, 1.0],
}];

const BOTTOM_HALF: BlockBox = BlockBox {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 0.5, 1.0],
};

const SLAB: [BlockBox; 1] = [BOTTOM_HALF];

const STAIRS_NORTH: [BlockBox; 2] = [
    BOTTOM_HALF,
    BlockBox {
        min: [0.0, 0.5, 0.0],
        max: [1.0, 1.0, 0.5],
    },
];

const STAIRS_SOUTH: [BlockBox; 2] = [
    BOTTOM_HALF,
    BlockBox {
        min: [0.0, 0.5, 0.5],
        max: [1.0, 1.0, 1.0],
    },
];

const STAIRS_EAST: [BlockBox; 2] = [
    BOTTOM_HALF,
    BlockBox {
        min: [0.5, 0.5, 0.0],
        max: [1.0, 1.0, 1.0],
    },
];

const STAIRS_WEST: [BlockBox; 2] = [
    BOTTOM_HALF,
    BlockBox {
        min: [0.0, 0.5, 0.0],
        max: [0.5, 1.0, 1.0],
    },
];

impl Block {
    /// The boxes this block is made of, in its own unit cube. Empty for air.
    pub(crate) fn boxes(self) -> &'static [BlockBox] {
        match self {
            Block::Air => &[],
            Block::Solid => &FULL,
            Block::Slab => &SLAB,
            Block::Stairs(Facing::North) => &STAIRS_NORTH,
            Block::Stairs(Facing::South) => &STAIRS_SOUTH,
            Block::Stairs(Facing::East) => &STAIRS_EAST,
            Block::Stairs(Facing::West) => &STAIRS_WEST,
        }
    }

    /// Whether this block fills its whole cube: it hides every face of its
    /// neighbours that touches it, and the fast full-cube mesher can draw it.
    pub(crate) fn is_full(self) -> bool {
        self == Block::Solid
    }

    /// The boxes of a full cube: what an unloaded block counts as for
    /// collision, so nothing falls into ground that hasn't generated yet.
    pub(crate) fn full_cube() -> &'static [BlockBox] {
        &FULL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_FACINGS: [Facing; 4] = [Facing::North, Facing::South, Facing::East, Facing::West];

    #[test]
    fn only_solid_is_a_full_cube() {
        assert!(Block::Solid.is_full());
        assert!(!Block::Air.is_full());
        assert!(!Block::Slab.is_full());
        assert!(!Block::Stairs(Facing::North).is_full());
    }

    #[test]
    fn air_has_no_shape_and_a_slab_is_half_height() {
        assert!(Block::Air.boxes().is_empty());
        assert_eq!(Block::Slab.boxes()[0].max[1], 0.5);
    }

    #[test]
    fn every_box_stays_inside_its_cube() {
        let mut blocks = vec![Block::Solid, Block::Slab];
        blocks.extend(ALL_FACINGS.map(Block::Stairs));
        for block in blocks {
            for b in block.boxes() {
                for axis in 0..3 {
                    assert!(0.0 <= b.min[axis] && b.min[axis] < b.max[axis] && b.max[axis] <= 1.0);
                }
            }
        }
    }

    #[test]
    fn a_stairs_top_half_sits_on_the_side_it_climbs_toward() {
        let top = |facing| Block::Stairs(facing).boxes()[1];
        assert_eq!(top(Facing::North).max[2], 0.5);
        assert_eq!(top(Facing::South).min[2], 0.5);
        assert_eq!(top(Facing::East).min[0], 0.5);
        assert_eq!(top(Facing::West).max[0], 0.5);
        for facing in ALL_FACINGS {
            assert_eq!(top(facing).min[1], 0.5);
            assert_eq!(top(facing).max[1], 1.0);
        }
    }
}
