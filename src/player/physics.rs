//! Gravity, jumping, and collision with the terrain.
//!
//! The player is an axis-aligned box ([`config::HITBOX_WIDTH`] wide,
//! [`config::HITBOX_HEIGHT`] tall, standing on its `Transform`'s position).
//! Each frame it moves by its velocity one axis at a time, and any axis that
//! would push it into a solid block stops flush against that block instead.
//! Per-axis is what lets the player slide along a wall rather than stick to
//! it: the blocked axis stops, the others carry on.
//!
//!
//! Blocks aren't all cubes: each has a shape, a list of boxes (a slab is the
//! bottom half, a stair two halves), and the player collides with those.
//! Walking into anything no taller than [`config::STEP_HEIGHT`] steps up
//! onto it instead of stopping, so slabs and stairs can be walked up; a full
//! block still needs a jump. Stepping moves the player up at once, so
//! [`StepSmoothing`] records how far, for the body and camera to ease up
//! over a few frames instead of snapping.
//!
//! The collision maths is plain functions over a "which boxes is this block"
//! callback, so it's unit-tested below without a world or an `App`.

use bevy::prelude::*;

use super::{Flying, MovementIntent, Player};
use crate::config::player as config;
use crate::world::{BlockBox, LoadedChunks};

/// How a block's shape is looked up: the boxes it's made of, in its own unit
/// cube, at an integer world coordinate.
trait Shapes: Fn(IVec3) -> &'static [BlockBox] {}
impl<F: Fn(IVec3) -> &'static [BlockBox]> Shapes for F {}

/// How far below its true position the player is drawn, in blocks, after
/// stepping up: `0` normally, negative just after a step, easing back.
///
/// Physics lifts the player onto a step in one frame; drawing the body and
/// placing the camera this much lower lets both rise smoothly instead.
/// Read by `animation` and `camera::follow`.
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct StepSmoothing(pub(crate) f32);

/// The player's physical state carried between frames.
#[derive(Component, Default)]
pub(crate) struct Motion {
    /// Vertical velocity on foot, blocks per second, positive up. Kept at
    /// zero while flying, so landing starts from rest.
    vertical_velocity: f32,
    /// Whether the player is standing on something solid.
    grounded: bool,
    /// Whether the *last* move was stopped by a solid block on `x` or `z`.
    /// Deliberately never `y` — landing blocks that axis every frame while
    /// walking on flat ground, and that must never read as a wall hit.
    horizontal_collision: bool,
}

impl Motion {
    /// Whether the player's last move was stopped by a wall. Read by
    /// `input::movement` to cancel a sticky sprint after hitting one — see
    /// [`crate::config::player::RESET_SPRINT_ON_COLLISION`].
    pub(crate) fn horizontal_collision(&self) -> bool {
        self.horizontal_collision
    }

    /// Whether the player is standing on something solid. Read by
    /// `player::animation`, which only strides on the ground.
    pub(crate) fn grounded(&self) -> bool {
        self.grounded
    }

    /// Vertical speed on foot, blocks per second, positive up. Read by
    /// `player::animation` for the jumping and falling pose and how hard a
    /// landing is. Zero while flying and on the frame of landing.
    pub(crate) fn vertical_velocity(&self) -> f32 {
        self.vertical_velocity
    }
}

/// Whether terrain collision is currently in effect for the player.
///
/// A testing aid — see `player::debug` (debug builds only) for how it's
/// toggled. Defined unconditionally, unlike the toggle itself, so
/// [`apply_physics`] reads the same in every build: always enabled in
/// release, since nothing there can ever set it otherwise. Same shape as
/// `world::ChunkLock`.
#[derive(Resource)]
pub(crate) struct CollisionEnabled(pub bool);

impl Default for CollisionEnabled {
    fn default() -> Self {
        Self(INITIALLY_ENABLED)
    }
}

/// The starting value of [`CollisionEnabled`]. In debug builds this reads
/// `config::debug::COLLISION_INITIALLY_DISABLED`, but only when
/// `TESTING_TOOLS_ENABLED` is also `true` — otherwise collision would start
/// off with no hotkey able to turn it back on, since the hotkey itself only
/// exists when testing tools are enabled. In release this is always `true`:
/// nothing there can read a debug-only constant, and no real build should
/// ever start unable to stand on the ground.
#[cfg(debug_assertions)]
const INITIALLY_ENABLED: bool = !(crate::config::debug::TESTING_TOOLS_ENABLED
    && crate::config::debug::COLLISION_INITIALLY_DISABLED);

#[cfg(not(debug_assertions))]
const INITIALLY_ENABLED: bool = true;

/// Moves the player by what [`MovementIntent`] asks for, under gravity unless
/// [`Flying`], stopping at terrain unless [`CollisionEnabled`] is off.
/// Everything about the player physics reads and moves.
type PhysicsBody = (
    &'static mut Transform,
    &'static mut Motion,
    &'static mut StepSmoothing,
    &'static MovementIntent,
    &'static Flying,
);

pub(super) fn apply_physics(
    time: Res<Time>,
    world: Res<LoadedChunks>,
    collision: Res<CollisionEnabled>,
    mut player: Query<PhysicsBody, With<Player>>,
) {
    let Ok((mut transform, mut motion, mut smoothing, intent, flying)) = player.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    let idle = intent.horizontal == Vec3::ZERO && intent.vertical == 0.0 && !intent.jump;

    // Standing still on the ground, or hovering in flight, is the common
    // case, and nothing can move the player then. Skipping it also leaves
    // `Transform` untouched, which is what keeps chunk loading and the
    // camera follow idle too — both run only when it changes.
    let delta = if flying.0 {
        motion.vertical_velocity = 0.0;
        motion.grounded = false;
        if idle {
            motion.horizontal_collision = false;
            return;
        }
        (intent.horizontal + Vec3::Y * intent.vertical) * dt
    } else {
        if idle && motion.grounded {
            motion.horizontal_collision = false;
            return;
        }
        if intent.jump && motion.grounded {
            motion.vertical_velocity = config::JUMP_SPEED;
        }
        motion.vertical_velocity =
            (motion.vertical_velocity - config::GRAVITY * dt).max(-config::TERMINAL_VELOCITY);
        intent.horizontal * dt + Vec3::Y * motion.vertical_velocity * dt
    };

    if !collision.0 {
        // Noclip: apply the raw delta with no block checks at all. Grounded
        // and collision state stop meaning anything without a floor to rest
        // on, so both go false rather than keep a stale value from before
        // collision was switched off.
        motion.grounded = false;
        motion.horizontal_collision = false;
        transform.translation += delta;
        return;
    }

    // Stepping up is for walking: on the ground, not in flight.
    let can_step = motion.grounded && !flying.0;
    let moved = move_and_collide(
        transform.translation,
        delta,
        |block| world.collision_boxes(block),
        can_step,
    );
    motion.horizontal_collision = moved.blocked.x || moved.blocked.z;
    if moved.stepped > 0.0 {
        smoothing.0 = lagged_after_step(smoothing.0, moved.stepped);
    }

    if moved.stuck {
        // Inside a chunk that hasn't generated yet: wait, from rest, and
        // don't claim to be grounded, so gravity picks up again the moment
        // the chunk arrives.
        motion.vertical_velocity = 0.0;
        motion.grounded = false;
    } else if moved.blocked.y {
        motion.grounded = delta.y < 0.0;
        motion.vertical_velocity = 0.0;
    } else {
        motion.grounded = false;
    }

    if moved.position != transform.translation {
        transform.translation = moved.position;
    }
}

/// The [`StepSmoothing`] after stepping up `stepped` blocks: that much
/// further below, but never more than one step behind. Sprinting up stairs
/// steps faster than the smoothing eases, and an unbounded lag would sink
/// the body into the stairs it's climbing.
fn lagged_after_step(lag: f32, stepped: f32) -> f32 {
    (lag - stepped).max(-config::STEP_HEIGHT)
}

/// Eases [`StepSmoothing`] back to zero after a step up. Skips the work
/// whenever there's nothing to ease, which is nearly always.
pub(super) fn settle_step_smoothing(
    time: Res<Time>,
    mut player: Query<&mut StepSmoothing, With<Player>>,
) {
    let Ok(mut smoothing) = player.single_mut() else {
        return;
    };
    if smoothing.0 == 0.0 {
        return;
    }
    let eased = smoothing.0 * (-config::STEP_SMOOTHING_RATE * time.delta_secs()).exp();
    smoothing.0 = if eased.abs() < 1e-3 { 0.0 } else { eased };
}

/// The furthest the box moves in one collision step. Under one block, so a
/// single step can never jump clean over a block-thick wall or floor; a
/// longer move (a fast fall, a slow frame) is split into several steps.
const MAX_STEP: f32 = 0.45;

/// How far short of a block the box stops, so rounding can never leave it
/// overlapping what it just stopped against.
const EPSILON: f32 = 1e-3;

/// Where an attempted move ended up.
#[derive(Debug)]
struct Moved {
    position: Vec3,
    /// Which axes were stopped by a solid block.
    blocked: BVec3,
    /// The box started inside something solid and didn't move at all.
    stuck: bool,
    /// How far, in total, the box stepped up onto something on the way.
    stepped: f32,
}

/// Moves the player's box from `position` by `delta`, one axis at a time,
/// stopping each axis flush against the first solid box in its way — or,
/// when `can_step`, stepping up onto it instead if it's low enough.
///
/// Vertical goes first in each step, so landing is settled before sliding:
/// a player walking along the ground never snags on the block they're
/// standing on. If the box already overlaps something solid before moving —
/// in practice, only a chunk that hasn't generated yet — nothing moves and
/// the result says `stuck`, rather than guessing which way is out.
fn move_and_collide(position: Vec3, delta: Vec3, shapes: impl Shapes, can_step: bool) -> Moved {
    if overlaps_solid(position, &shapes) {
        return Moved {
            position,
            blocked: BVec3::TRUE,
            stuck: true,
            stepped: 0.0,
        };
    }

    let steps = (delta.abs().max_element() / MAX_STEP).ceil().max(1.0) as u32;
    let step = delta / steps as f32;
    let mut position = position;
    let mut blocked = [false; 3];
    let mut stepped = 0.0;

    for _ in 0..steps {
        for axis in [1, 0, 2] {
            if blocked[axis] || step[axis] == 0.0 {
                continue;
            }
            let (next, hit) = move_axis(position, axis, step[axis], &shapes);
            let climbed = (hit && can_step && axis != 1)
                .then(|| step_up(position, axis, step[axis], &shapes))
                .flatten();
            match climbed {
                Some((next, rise)) => {
                    position = next;
                    stepped += rise;
                }
                None => {
                    position = next;
                    blocked[axis] = hit;
                }
            }
        }
    }

    Moved {
        position,
        blocked: BVec3::from(blocked),
        stuck: false,
        stepped,
    }
}

/// Tries walking onto whatever blocked a horizontal move: lift the box by
/// [`config::STEP_HEIGHT`], make the move, and settle back down onto what's
/// there. Returns where the box ends up and how far it rose, or `None` if
/// that doesn't work — there's no room above, the obstacle is taller than a
/// step, or the box would come back down where it started.
fn step_up(position: Vec3, axis: usize, amount: f32, shapes: &impl Shapes) -> Option<(Vec3, f32)> {
    // A hair over the step, so a box resting the usual hair above the
    // ground clears a step exactly that tall.
    let lift = config::STEP_HEIGHT + 2.0 * EPSILON;
    let lifted = position + Vec3::Y * lift;
    if overlaps_solid(lifted, shapes) {
        return None;
    }
    let (forward, _) = move_axis(lifted, axis, amount, shapes);
    if forward[axis] == lifted[axis] {
        return None;
    }

    // Back down onto whatever it's now over, in moves no longer than
    // `MAX_STEP` so nothing is skipped through.
    let mut landed = forward;
    let mut remaining = lift;
    while remaining > 0.0 {
        let drop = remaining.min(MAX_STEP);
        let (next, hit) = move_axis(landed, 1, -drop, shapes);
        landed = next;
        remaining -= drop;
        if hit {
            break;
        }
    }

    let rise = landed.y - position.y;
    (rise > EPSILON).then_some((landed, rise))
}

/// Moves along one axis by `amount` (at most [`MAX_STEP`]), or, if that
/// would overlap something solid, stops flush against the nearest box in the
/// way. Returns the new position and whether anything got in the way.
fn move_axis(position: Vec3, axis: usize, amount: f32, shapes: &impl Shapes) -> (Vec3, bool) {
    let mut moved = position;
    moved[axis] += amount;
    let mut hits = solid_boxes_overlapping(moved, shapes).peekable();
    if hits.peek().is_none() {
        return (moved, false);
    }

    // Stop just short of the nearest face met: the lowest near side of
    // anything hit going up an axis, the highest far side going down.
    let (below, above) = extents(axis);
    let flush = if amount > 0.0 {
        let nearest = hits.map(|(min, _)| min[axis]).fold(f32::INFINITY, f32::min);
        (nearest - above - EPSILON).max(position[axis])
    } else {
        let nearest = hits
            .map(|(_, max)| max[axis])
            .fold(f32::NEG_INFINITY, f32::max);
        (nearest + below + EPSILON).min(position[axis])
    };

    let mut stopped = position;
    stopped[axis] = flush;
    if overlaps_solid(stopped, shapes) {
        return (position, true);
    }
    (stopped, true)
}

/// How far the box reaches below and above `position` along `axis`: the feet
/// are the bottom of the box, and it's centred horizontally.
fn extents(axis: usize) -> (f32, f32) {
    if axis == 1 {
        (0.0, config::HITBOX_HEIGHT)
    } else {
        let half = config::HITBOX_WIDTH / 2.0;
        (half, half)
    }
}

/// The box's corners for a player standing at `position`.
fn bounds(position: Vec3) -> (Vec3, Vec3) {
    let half = config::HITBOX_WIDTH / 2.0;
    (
        position - Vec3::new(half, 0.0, half),
        position + Vec3::new(half, config::HITBOX_HEIGHT, half),
    )
}

/// Whether the box at `position` overlaps anything solid.
fn overlaps_solid(position: Vec3, shapes: &impl Shapes) -> bool {
    solid_boxes_overlapping(position, shapes).next().is_some()
}

/// Every solid box, in world space as `(min, max)`, that the player's box at
/// `position` overlaps.
///
/// Only a real overlap counts: a box that just *touches* a face (standing
/// exactly on the ground) doesn't. For the same reason, the blocks searched
/// leave out any that only start where the box ends.
fn solid_boxes_overlapping(
    position: Vec3,
    shapes: &impl Shapes,
) -> impl Iterator<Item = (Vec3, Vec3)> {
    let (min, max) = bounds(position);
    let low = min.floor().as_ivec3();
    let high = max.ceil().as_ivec3() - IVec3::ONE;
    (low.y..=high.y)
        .flat_map(move |y| (low.z..=high.z).map(move |z| (y, z)))
        .flat_map(move |(y, z)| (low.x..=high.x).map(move |x| IVec3::new(x, y, z)))
        .flat_map(move |block| {
            let corner = block.as_vec3();
            shapes(block)
                .iter()
                .map(move |part| (corner + Vec3::from(part.min), corner + Vec3::from(part.max)))
        })
        .filter(move |&(box_min, box_max)| min.cmplt(box_max).all() && max.cmpgt(box_min).all())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::world::Block;

    const HALF_WIDTH: f32 = config::HITBOX_WIDTH / 2.0;

    /// A shape lookup from a "which blocks are full cubes" rule.
    fn cubes(solid: impl Fn(IVec3) -> bool) -> impl Shapes {
        move |block| {
            if solid(block) {
                Block::full_cube()
            } else {
                &[]
            }
        }
    }

    /// Full cubes everywhere below `y = 0`, so the ground's surface is at `0`.
    fn ground(block: IVec3) -> &'static [BlockBox] {
        cubes(|block: IVec3| block.y < 0)(block)
    }

    /// The ground, with `block` placed on it at `at`.
    fn ground_with(at: IVec3, block: Block) -> impl Shapes {
        move |position| {
            if position == at {
                block.boxes()
            } else {
                ground(position)
            }
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn moving_through_open_air_goes_the_whole_way() {
        let start = Vec3::new(0.5, 5.0, 0.5);
        let delta = Vec3::new(1.0, -1.0, 0.5);
        let moved = move_and_collide(start, delta, ground, false);
        assert!(moved.position.abs_diff_eq(start + delta, 1e-5));
        assert_eq!(moved.blocked, BVec3::FALSE);
    }

    #[test]
    fn falling_lands_flush_on_the_ground() {
        let moved = move_and_collide(
            Vec3::new(0.5, 1.0, 0.5),
            Vec3::new(0.0, -3.0, 0.0),
            ground,
            false,
        );
        assert!(
            close(moved.position.y, EPSILON),
            "landed at {}",
            moved.position.y
        );
        assert!(moved.blocked.y);
    }

    #[test]
    fn a_long_fall_does_not_tunnel_through_a_one_block_floor() {
        let floor = cubes(|block: IVec3| block.y == 0);
        let moved = move_and_collide(
            Vec3::new(0.5, 10.0, 0.5),
            Vec3::new(0.0, -20.0, 0.0),
            floor,
            false,
        );
        assert!(
            close(moved.position.y, 1.0 + EPSILON),
            "landed at {}",
            moved.position.y
        );
    }

    #[test]
    fn walking_into_a_wall_stops_flush_against_it() {
        let wall = cubes(|block: IVec3| block.y < 0 || block.x >= 3);
        let moved = move_and_collide(
            Vec3::new(1.0, 0.0, 0.5),
            Vec3::new(5.0, 0.0, 0.0),
            wall,
            false,
        );
        assert!(close(moved.position.x, 3.0 - HALF_WIDTH - EPSILON));
        assert!(moved.blocked.x);
    }

    #[test]
    fn a_wall_only_stops_the_axis_that_hits_it() {
        let wall = cubes(|block: IVec3| block.y < 0 || block.x >= 3);
        let start = Vec3::new(1.0, 0.0, 0.5);
        let moved = move_and_collide(start, Vec3::new(5.0, 0.0, 2.0), wall, false);
        assert!(moved.blocked.x);
        assert!(!moved.blocked.z);
        assert!(
            close(moved.position.z, start.z + 2.0),
            "didn't slide along the wall"
        );
    }

    #[test]
    fn a_ceiling_stops_a_jump_with_the_head_just_under_it() {
        let tunnel = cubes(|block: IVec3| block.y < 0 || block.y >= 3);
        let moved = move_and_collide(
            Vec3::new(0.5, 0.0, 0.5),
            Vec3::new(0.0, 3.0, 0.0),
            tunnel,
            false,
        );
        assert!(close(
            moved.position.y,
            3.0 - config::HITBOX_HEIGHT - EPSILON
        ));
        assert!(moved.blocked.y);
    }

    #[test]
    fn starting_inside_solid_ground_moves_nothing() {
        let everything = cubes(|_: IVec3| true);
        let start = Vec3::new(0.5, 0.5, 0.5);
        let moved = move_and_collide(start, Vec3::new(1.0, -1.0, 1.0), everything, false);
        assert!(moved.stuck);
        assert_eq!(moved.position, start);
    }

    #[test]
    fn standing_exactly_on_a_block_is_not_overlapping_it() {
        assert!(!overlaps_solid(Vec3::new(0.5, 0.0, 0.5), &ground));
    }

    /// Standing on the ground the usual hair above it, at `x`.
    fn on_ground(x: f32) -> Vec3 {
        Vec3::new(x, EPSILON, 0.5)
    }

    #[test]
    fn standing_on_a_slab_rests_at_half_height() {
        let slab = ground_with(IVec3::new(0, 0, 0), Block::Slab);
        let moved = move_and_collide(
            Vec3::new(0.5, 2.0, 0.5),
            Vec3::new(0.0, -3.0, 0.0),
            slab,
            false,
        );
        assert!(
            close(moved.position.y, 0.5 + EPSILON),
            "{}",
            moved.position.y
        );
    }

    #[test]
    fn walking_into_a_slab_steps_up_onto_it() {
        let slab = ground_with(IVec3::new(2, 0, 0), Block::Slab);
        let moved = move_and_collide(on_ground(1.0), Vec3::new(1.0, 0.0, 0.0), slab, true);
        assert!(!moved.blocked.x);
        assert!(close(moved.position.x, 2.0));
        assert!(
            close(moved.position.y, 0.5 + EPSILON),
            "{}",
            moved.position.y
        );
        assert!(close(moved.stepped, 0.5), "{}", moved.stepped);
    }

    #[test]
    fn walking_into_a_slab_without_stepping_stops_against_it() {
        let slab = ground_with(IVec3::new(2, 0, 0), Block::Slab);
        let moved = move_and_collide(on_ground(1.0), Vec3::new(1.0, 0.0, 0.0), slab, false);
        assert!(moved.blocked.x);
        assert_eq!(moved.stepped, 0.0);
    }

    #[test]
    fn a_full_block_is_too_tall_to_step_onto() {
        let cube = ground_with(IVec3::new(2, 0, 0), Block::Solid);
        let moved = move_and_collide(on_ground(1.0), Vec3::new(1.0, 0.0, 0.0), cube, true);
        assert!(moved.blocked.x);
        assert!(close(moved.position.x, 2.0 - HALF_WIDTH - EPSILON));
        assert_eq!(moved.stepped, 0.0);
    }

    #[test]
    fn a_stair_is_climbed_in_two_half_steps() {
        let stair = ground_with(
            IVec3::new(2, 0, 0),
            Block::Stairs(crate::world::Facing::East),
        );
        // Onto the bottom half…
        let first = move_and_collide(on_ground(1.0), Vec3::new(1.0, 0.0, 0.0), &stair, true);
        assert!(
            close(first.position.y, 0.5 + EPSILON),
            "{}",
            first.position.y
        );
        // …then onto the top half.
        let second = move_and_collide(first.position, Vec3::new(0.8, 0.0, 0.0), &stair, true);
        assert!(
            close(second.position.y, 1.0 + EPSILON),
            "{}",
            second.position.y
        );
    }

    #[test]
    fn step_smoothing_never_lags_more_than_one_step() {
        assert_eq!(lagged_after_step(0.0, 0.5), -0.5);
        assert_eq!(lagged_after_step(-0.4, 0.5), -config::STEP_HEIGHT);
    }

    #[test]
    fn stepping_needs_head_room() {
        // A slab ahead with a ceiling right above it: no room to step up.
        let low = |position: IVec3| {
            if position == IVec3::new(2, 0, 0) {
                Block::Slab.boxes()
            } else if position.y == 2 {
                Block::full_cube()
            } else {
                ground(position)
            }
        };
        let moved = move_and_collide(on_ground(1.0), Vec3::new(1.0, 0.0, 0.0), low, true);
        assert!(moved.blocked.x);
        assert_eq!(moved.stepped, 0.0);
    }
}
