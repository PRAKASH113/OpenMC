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
//!   spread falling;
//! - **the landing** — a squat as deep as the fall was hard, with the feet
//!   kept planted under the hips;
//! - **the look** — the head, helped by a twist of the chest, turned toward
//!   where the camera looks, within its limits. Turning the body on the spot
//!   when that isn't enough is `facing`'s job; this shuffles the feet for it.
//!
//! `locomotion` tracks what the body is doing from frame to frame; `pose`
//! turns that into joint angles. Both are plain functions, tested without an
//! `App`. This module is only the system that feeds them and writes the
//! result.
//!
//! Standing still on the ground (or hovering in flight) with everything
//! settled costs a few reads a frame and writes nothing.

mod locomotion;
mod pose;

use bevy::prelude::*;

pub(crate) use locomotion::Locomotion;
use locomotion::{Frame, step};
use pose::{body_pose, look_target};

use super::facing::BodyFacing;
use super::physics::{Motion, StepSmoothing};
use super::rig::{Bone, Joint};
use super::{Flying, LookAngles, MovementIntent, Player};

/// Everything about the player the animation reads.
type PlayerMotion = (
    &'static Transform,
    &'static Motion,
    &'static Flying,
    &'static BodyFacing,
    &'static LookAngles,
    &'static MovementIntent,
    &'static StepSmoothing,
    &'static mut Locomotion,
);

/// Moves the body's joints to match what it did this frame.
pub(super) fn animate_body(
    time: Res<Time>,
    mut player: Query<PlayerMotion, With<Player>>,
    mut joints: Query<(&Joint, &mut Transform), Without<Player>>,
) {
    let Ok((transform, motion, flying, facing, look, intent, smoothing, mut state)) =
        player.single_mut()
    else {
        return;
    };
    let position = transform.translation;
    let travel = state
        .last_position
        .map_or(Vec3::ZERO, |last| (position - last).with_y(0.0));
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
    if travel == Vec3::ZERO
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
            dt: time.delta_secs(),
        },
    );
    *state = Locomotion {
        last_position: Some(position),
        last_yaw: Some(facing.yaw),
        ..next
    };

    let pose = body_pose(&state);
    for (joint, mut joint_transform) in &mut joints {
        joint_transform.rotation = pose.rotation(joint.bone);
        if joint.bone == Bone::Pelvis {
            joint_transform.translation = joint.rest + Vec3::Y * pose.pelvis_lift;
        }
    }
}
