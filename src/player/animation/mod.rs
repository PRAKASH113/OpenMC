//! Procedural animation of the player model.
//!
//! No animation file. The model is a skinned body on a twelve-bone skeleton
//! (see [`super::rig`]), and every frame its joints are set from how the
//! body is actually moving:
//!
//! - **the stride** — a walk that blends into a run with speed, timed by
//!   distance travelled, and turned toward the direction of travel, so
//!   walking backwards or sideways looks like it;
//! - **the air** — knees tucked and arms raised rising from a jump, arms
//!   spread falling, by how far the fall has been;
//! - **the landing** — a squat as deep as the fall was hard, with the feet
//!   kept planted under the hips;
//! - **the look** — the head, helped by a twist of the chest, turned toward
//!   where the camera looks, within its limits. Turning the body on the spot
//!   when that isn't enough is `facing`'s job; this shuffles the feet for it;
//! - **idling** — standing still, the body breathes, and every so often does
//!   something: stretches, taps a foot, looks at a hand (`idle`);
//! - **a running jump** — the stride carried into the air as a leap;
//! - **punching** — a click throws one cross, holding keeps jabbing,
//!   alternating hands, with the fists up in guard (`punch`);
//! - **flying** — leaning from the chest into the direction of travel, a
//!   bent knee now and then, a launch pose rising fast, banking, hovering
//!   (`flight`).
//!
//! `locomotion` tracks what the body is doing from frame to frame; `pose`
//! turns that into joint angles; `idle` is the standing-still layer. All are
//! plain functions, tested without an `App`. This module is only the system
//! that feeds them and writes the result.
//!
//! Standing on the ground the body always breathes, and flying it always
//! floats, so the joints are written every frame either way.

mod flight;
mod idle;
mod locomotion;
mod pose;
mod punch;
mod random;

use bevy::prelude::*;

pub(crate) use locomotion::Locomotion;
use locomotion::{Frame, step};
use pose::{body_pose, look_target};

use super::facing::BodyFacing;
use super::physics::{Crouch, Motion, StepSmoothing};
use super::rig::{Bone, Joint};
use super::{AttackIntent, Figure, Flying, LookAngles, MovementIntent, Player};
use crate::world::LoadedChunks;

/// How far down to look for the ground while flying, in blocks: past the
/// height at which a dive has fully eased in.
const GROUND_SEARCH_DEPTH: f32 = 12.0;

/// Everything about the player the animation reads.
type PlayerMotion = (
    Entity,
    &'static Transform,
    &'static Motion,
    &'static Flying,
    &'static BodyFacing,
    &'static LookAngles,
    &'static MovementIntent,
    &'static StepSmoothing,
    &'static Crouch,
    &'static AttackIntent,
    &'static mut Locomotion,
);

/// Moves the body's joints to match what it did this frame.
pub(super) fn animate_body(
    time: Res<Time>,
    world: Res<LoadedChunks>,
    mut player: Query<PlayerMotion, With<Player>>,
    mut joints: Query<(&Joint, &mut Transform), Without<Player>>,
) {
    let Ok((
        body,
        transform,
        motion,
        flying,
        facing,
        look,
        intent,
        smoothing,
        crouch,
        attack,
        mut state,
    )) = player.single_mut()
    else {
        return;
    };
    seed(&mut state, &time);
    let position = transform.translation;
    let moved = state
        .last_position
        .map_or(Vec3::ZERO, |last| position - last);
    let travel = moved.with_y(0.0);
    let dt = time.delta_secs();
    let climb = if dt > 0.0 { moved.y / dt } else { 0.0 };
    let grounded = motion.grounded();
    let turn = state
        .last_yaw
        .map_or(0.0, |last| super::facing::wrap_angle(facing.yaw - last));
    let moving = intent.horizontal != Vec3::ZERO;
    let look_at = look_target(look.yaw, look.pitch, facing.yaw, moving);

    // The common case: standing (or hovering) still, not turning, with every
    // part of the pose settled and the head already where it's looking.
    // Nothing to move, and leaving the joints untouched keeps their
    // transforms from being marked changed. Never while falling: the air
    // pose has to fade in.
    let steady = grounded == state.grounded && (grounded || flying.0);
    let looking_there = state.look.distance_squared(look_at) < 1e-8;
    let no_step = smoothing.0 == 0.0;
    let crouch_settled = crouch.0 == state.sneak;
    let punching = attack.pressed || attack.held;
    if travel == Vec3::ZERO
        && crouch_settled
        && !punching
        && turn == 0.0
        && steady
        && looking_there
        && no_step
        && state.is_at_rest()
    {
        state.last_position = Some(position);
        state.last_yaw = Some(facing.yaw);
        return;
    }

    let next = step(
        *state,
        Frame {
            travel,
            facing: transform.rotation,
            grounded,
            flying: flying.0,
            vertical: motion.vertical_velocity(),
            turn,
            look: look_at,
            step: smoothing.0,
            climb,
            sneak: crouch.0,
            punch_pressed: attack.pressed,
            punch_held: attack.held,
            // Only flying needs it, and it's a short column walk.
            ground_below: flying
                .0
                .then(|| world.ground_below(position, GROUND_SEARCH_DEPTH))
                .flatten(),
            against_wall: flying.0 && motion.horizontal_collision(),
            dt,
        },
    );
    *state = Locomotion {
        last_position: Some(position),
        last_yaw: Some(facing.yaw),
        ..next
    };

    write_pose(body, &state, &mut joints);
}

/// Idles every [`Figure`]: breathing, and the occasional idle action. A
/// figure never moves, so every frame is the same still frame.
pub(super) fn animate_figures(
    time: Res<Time>,
    mut figures: Query<(Entity, &Transform, &mut Locomotion), With<Figure>>,
    mut joints: Query<(&Joint, &mut Transform), Without<Figure>>,
) {
    for (body, transform, mut state) in &mut figures {
        seed(&mut state, &time);
        let next = step(
            *state,
            Frame {
                travel: Vec3::ZERO,
                facing: transform.rotation,
                grounded: true,
                flying: false,
                vertical: 0.0,
                turn: 0.0,
                look: Vec3::ZERO,
                step: 0.0,
                climb: 0.0,
                sneak: 0.0,
                punch_pressed: false,
                punch_held: false,
                ground_below: None,
                against_wall: false,
                dt: time.delta_secs(),
            },
        );
        *state = next;
        write_pose(body, &state, &mut joints);
    }
}

/// Seeds the random layers once, from the clock, so each run picks its own
/// sequence of idle actions and flight quirks.
fn seed(state: &mut Locomotion, time: &Time) {
    if state.idle.needs_seed() {
        state.idle = state.idle.seeded(time.elapsed().subsec_nanos());
    }
    if state.flight.needs_seed() {
        // A different seed from the idle layer's, so the two don't mirror
        // each other's choices.
        state.flight = state
            .flight
            .seeded(time.elapsed().subsec_nanos().rotate_left(16) ^ 0x9e37_79b9);
    }
}

/// Sets `body`'s joints to its pose for `state`.
fn write_pose<F: bevy::ecs::query::QueryFilter>(
    body: Entity,
    state: &Locomotion,
    joints: &mut Query<(&Joint, &mut Transform), F>,
) {
    let pose = body_pose(state);
    for (joint, mut joint_transform) in joints {
        if joint.body != body {
            continue;
        }
        joint_transform.rotation = pose.rotation(joint.bone);
        if joint.bone == Bone::Pelvis {
            joint_transform.translation =
                joint.rest + Vec3::Y * pose.pelvis_lift + pose.pelvis_shift;
        }
    }
}
