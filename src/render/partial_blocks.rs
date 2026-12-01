//! Drawing the blocks that aren't full cubes: slabs and stairs.
//!
//! The chunk mesher (`mesh`) merges full cubes into the largest quads it can,
//! but it only knows cubes. Every other block is drawn here instead, box by
//! box from [`Block::boxes`] — the same boxes the player collides with — and
//! appended to the same chunk mesh. Partial blocks are rare next to the
//! ground they sit on, so drawing each face separately costs little.
//!
//! A face is left out when nothing could ever see it:
//!
//! - it lies on the block's boundary against a full cube, or
//! - it's pressed flat against another box of the same block (a stair's top
//!   half sitting on its bottom half).

use bevy::prelude::*;

use super::palette::shaped_color;
use crate::config::world as config;
use crate::world::{Block, BlockBox, Chunk, ChunkPos, LoadedChunks};

/// Quad vertex data, appended to by [`push_partial_blocks`]: four vertices
/// per quad, wound counter-clockwise seen from outside.
#[derive(Default)]
pub(super) struct Quads {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) uvs: Vec<[f32; 2]>,
    /// Linear RGBA per vertex: the block's colour.
    pub(super) colors: Vec<[f32; 4]>,
}

impl Quads {
    pub(super) fn count(&self) -> usize {
        self.positions.len() / 4
    }
}

/// One face of a box: which axis it faces along, and which way.
#[derive(Clone, Copy, Debug)]
struct Face {
    axis: usize,
    positive: bool,
}

const FACES: [Face; 6] = [
    Face {
        axis: 0,
        positive: true,
    },
    Face {
        axis: 0,
        positive: false,
    },
    Face {
        axis: 1,
        positive: true,
    },
    Face {
        axis: 1,
        positive: false,
    },
    Face {
        axis: 2,
        positive: true,
    },
    Face {
        axis: 2,
        positive: false,
    },
];

/// Appends a quad for every visible face of every partial block in `chunk`
/// to `quads`, in the chunk's local space. `world` answers for neighbours
/// across the chunk's edges.
pub(super) fn push_partial_blocks(
    pos: ChunkPos,
    chunk: &Chunk,
    world: &LoadedChunks,
    quads: &mut Quads,
) {
    // Generated terrain has none: skip the scan of every block outright.
    if !chunk.has_partial_blocks() {
        return;
    }
    let size = config::CHUNK_SIZE;
    let origin = pos.origin().as_ivec3();
    for y in 0..size {
        for z in 0..size {
            for x in 0..size {
                let block = chunk.block(UVec3::new(x, y, z));
                if block == Block::Air || block.is_full() {
                    continue;
                }
                let local = IVec3::new(x as i32, y as i32, z as i32);
                let neighbor_is_full = |offset: IVec3| {
                    let at = local + offset;
                    let inside =
                        at.cmpge(IVec3::ZERO).all() && at.cmplt(IVec3::splat(size as i32)).all();
                    let neighbor = if inside {
                        Some(chunk.block(at.as_uvec3()))
                    } else {
                        world.block(origin + at)
                    };
                    neighbor.is_some_and(Block::is_full)
                };
                push_block(block, local.as_vec3(), neighbor_is_full, quads);
            }
        }
    }
}

/// Appends the visible faces of one partial `block` whose corner is at
/// `corner`. `neighbor_is_full` says whether the block one step away by an
/// offset is a full cube.
fn push_block(
    block: Block,
    corner: Vec3,
    neighbor_is_full: impl Fn(IVec3) -> bool,
    quads: &mut Quads,
) {
    let boxes = block.boxes();
    for (index, part) in boxes.iter().enumerate() {
        for face in FACES {
            if on_boundary(part, face) && neighbor_is_full(face_offset(face)) {
                continue;
            }
            let covered = boxes
                .iter()
                .enumerate()
                .any(|(other, cover)| other != index && covers(cover, part, face));
            if covered {
                continue;
            }
            push_face(part, face, corner, quads);
        }
    }
}

/// Whether `face` of `part` lies on its block's outer boundary.
fn on_boundary(part: &BlockBox, face: Face) -> bool {
    if face.positive {
        part.max[face.axis] == 1.0
    } else {
        part.min[face.axis] == 0.0
    }
}

/// The step to the neighbouring block `face` looks toward.
fn face_offset(face: Face) -> IVec3 {
    let mut offset = IVec3::ZERO;
    offset[face.axis] = if face.positive { 1 } else { -1 };
    offset
}

/// Whether `cover` sits flat against `face` of `part`, from the outside, and
/// spans all of it.
fn covers(cover: &BlockBox, part: &BlockBox, face: Face) -> bool {
    let axis = face.axis;
    let touching = if face.positive {
        cover.min[axis] == part.max[axis]
    } else {
        cover.max[axis] == part.min[axis]
    };
    touching
        && (0..3)
            .filter(|&other| other != axis)
            .all(|other| cover.min[other] <= part.min[other] && cover.max[other] >= part.max[other])
}

/// Appends `face` of `part`, offset to `corner`, as one quad.
fn push_face(part: &BlockBox, face: Face, corner: Vec3, quads: &mut Quads) {
    let a = Vec3::from(part.min) + corner;
    let b = Vec3::from(part.max) + corner;
    // Each list runs counter-clockwise seen from outside, which is what
    // Bevy draws as the front.
    let corners = match (face.axis, face.positive) {
        (0, true) => [
            [b.x, a.y, b.z],
            [b.x, a.y, a.z],
            [b.x, b.y, a.z],
            [b.x, b.y, b.z],
        ],
        (0, false) => [
            [a.x, a.y, a.z],
            [a.x, a.y, b.z],
            [a.x, b.y, b.z],
            [a.x, b.y, a.z],
        ],
        (1, true) => [
            [a.x, b.y, a.z],
            [a.x, b.y, b.z],
            [b.x, b.y, b.z],
            [b.x, b.y, a.z],
        ],
        (1, false) => [
            [a.x, a.y, a.z],
            [b.x, a.y, a.z],
            [b.x, a.y, b.z],
            [a.x, a.y, b.z],
        ],
        (2, true) => [
            [a.x, a.y, b.z],
            [b.x, a.y, b.z],
            [b.x, b.y, b.z],
            [a.x, b.y, b.z],
        ],
        _ => [
            [b.x, a.y, a.z],
            [a.x, a.y, a.z],
            [a.x, b.y, a.z],
            [b.x, b.y, a.z],
        ],
    };
    let mut normal = [0.0; 3];
    normal[face.axis] = if face.positive { 1.0 } else { -1.0 };
    quads.positions.extend(corners);
    quads.normals.extend([normal; 4]);
    quads
        .uvs
        .extend([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    quads.colors.extend([shaped_color(); 4]);
}

/// Index list for `count` quads stored four vertices each from `first`:
/// two triangles per quad, keeping the counter-clockwise winding.
pub(super) fn quad_indices(first: u32, count: usize) -> impl Iterator<Item = u32> {
    (0..count as u32).flat_map(move |quad| {
        let base = first + quad * 4;
        [base, base + 1, base + 2, base, base + 2, base + 3]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Facing;

    fn quads_of(block: Block, neighbor_is_full: impl Fn(IVec3) -> bool) -> Quads {
        let mut quads = Quads::default();
        push_block(block, Vec3::ZERO, neighbor_is_full, &mut quads);
        quads
    }

    #[test]
    fn every_face_winds_counter_clockwise_around_its_normal() {
        let quads = quads_of(Block::Slab, |_| false);
        for (quad, normal) in quads
            .positions
            .chunks(4)
            .zip(quads.normals.iter().step_by(4))
        {
            let [v0, v1, v2] = [quad[0], quad[1], quad[2]].map(Vec3::from);
            let winding = (v1 - v0).cross(v2 - v0).normalize();
            assert!(
                winding.distance(Vec3::from(*normal)) < 1e-5,
                "{winding} vs {normal:?}"
            );
        }
    }

    #[test]
    fn a_slab_on_its_own_has_six_faces_at_half_height() {
        let quads = quads_of(Block::Slab, |_| false);
        assert_eq!(quads.count(), 6);
        let top = quads.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert_eq!(top, 0.5);
    }

    #[test]
    fn a_face_against_a_full_cube_is_left_out() {
        // Resting on the ground: no bottom face.
        let quads = quads_of(Block::Slab, |offset| offset == IVec3::NEG_Y);
        assert_eq!(quads.count(), 5);
        assert!(quads.normals.iter().all(|normal| normal[1] != -1.0));
    }

    #[test]
    fn a_stairs_top_half_never_draws_the_face_it_sits_on() {
        // Two boxes of six faces, less the top half's bottom.
        let quads = quads_of(Block::Stairs(Facing::East), |_| false);
        assert_eq!(quads.count(), 11);
    }

    #[test]
    fn quad_indices_make_two_triangles_per_quad() {
        let indices: Vec<u32> = quad_indices(8, 2).collect();
        assert_eq!(indices, [8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15]);
    }
}
