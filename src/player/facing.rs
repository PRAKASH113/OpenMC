//! Which way the body faces, as opposed to where the player looks.
//!
//! The camera orbits freely: [`LookAngles`] is where the player looks, and
//! the camera sits behind that. The body keeps its own facing,
//! [`BodyFacing`], and turns only for a reason:
//!
//! - **while moving**, it turns to face the way it's going — movement keys
//!   are relative to the camera, so `W` walks away from the camera and `S`
//!   turns round and walks toward it;
//! - **standing**, it stays put while the head and chest look round (that's
//!   `animation`'s job), and turns on the spot only once the look is further
//!   round than they can reach, stopping when the look is near straight ahead
//!   again.
//!
//! Turning always takes the shorter way round. The decision is a plain
//! function, [`next_facing`], tested below without an `App`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{LookAngles, MovementIntent, Player};
use crate::config::player as config;

/// The direction the body faces, and whether it's turning on the spot.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct BodyFacing {
    /// Rotation about the vertical, in radians. `0` faces −z, Bevy's forward,
    /// and positive turns to the left.
    pub(crate) yaw: f32,
    /// Whether the body is turning on the spot to catch up with the look,
    /// standing. Once started it carries on until the look is nearly straight
    /// ahead again.
    turning_in_place: bool,
}

impl BodyFacing {
    pub(crate) fn new(yaw: f32) -> Self {
        Self {
            yaw,
            turning_in_place: false,
        }
    }
}

/// How far round the body can look without turning: head plus chest.
pub(crate) fn look_reach() -> f32 {
    (config::HEAD_YAW_LIMIT_DEGREES + config::CHEST_LOOK_DEGREES).to_radians()
}

/// `angle` brought into −π..π: the same direction, the shorter way round.
pub(crate) fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Turns the body each frame and keeps its transform in step.
pub(super) fn turn_body(
    time: Res<Time>,
    mut player: Query<
        (
            &LookAngles,
            &MovementIntent,
            &mut BodyFacing,
            &mut Transform,
        ),
        With<Player>,
    >,
) {
    let Ok((look, intent, mut facing, mut transform)) = player.single_mut() else {
        return;
    };
    let moving = intent.horizontal.xz();
    let next = next_facing(*facing, look.yaw, moving, time.delta_secs());
    // Facing ahead and not turning is the common case: leave the transform
    // alone so it isn't marked changed.
    if next != *facing {
        *facing = next;
        transform.rotation = Quat::from_rotation_y(next.yaw);
    }
}

/// The body's facing after `dt` seconds, given where the player looks
/// (`look_yaw`) and the horizontal direction it's moving in, in world `x`
/// and `z` (`moving`, zero when standing).
pub(crate) fn next_facing(facing: BodyFacing, look_yaw: f32, moving: Vec2, dt: f32) -> BodyFacing {
    if moving != Vec2::ZERO {
        // Facing −z is yaw 0; a turn to the left is positive.
        let target = (-moving.x).atan2(-moving.y);
        return BodyFacing {
            yaw: turn_toward(facing.yaw, target, config::BODY_TURN_RATE_DEGREES, dt),
            turning_in_place: false,
        };
    }

    let offset = wrap_angle(look_yaw - facing.yaw).abs();
    let turning = if facing.turning_in_place {
        offset > config::TURN_IN_PLACE_SETTLE_DEGREES.to_radians()
    } else {
        offset > look_reach()
    };
    if !turning {
        return BodyFacing {
            turning_in_place: false,
            ..facing
        };
    }
    BodyFacing {
        yaw: turn_toward(facing.yaw, look_yaw, config::TURN_IN_PLACE_RATE_DEGREES, dt),
        turning_in_place: true,
    }
}

/// `yaw` turned toward `target` the shorter way round, by at most
/// `rate_degrees` per second over `dt` seconds. Kept within −π..π.
fn turn_toward(yaw: f32, target: f32, rate_degrees: f32, dt: f32) -> f32 {
    let remaining = wrap_angle(target - yaw);
    let limit = rate_degrees.to_radians() * dt;
    wrap_angle(yaw + remaining.clamp(-limit, limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at 60 FPS.
    const DT: f32 = 1.0 / 60.0;

    fn run_for(facing: BodyFacing, look_yaw: f32, moving: Vec2, frames: u32) -> BodyFacing {
        (0..frames).fold(facing, |facing, _| {
            next_facing(facing, look_yaw, moving, DT)
        })
    }

    fn close(a: f32, b: f32) -> bool {
        wrap_angle(a - b).abs() < 1e-3
    }

    #[test]
    fn wrapping_keeps_the_direction_and_takes_the_short_way() {
        assert!(close(wrap_angle(TAU + 0.5), 0.5));
        assert!(close(wrap_angle(-TAU - 0.5), -0.5));
        assert!(wrap_angle(PI + 0.1) < 0.0);
    }

    #[test]
    fn moving_turns_the_body_to_face_the_way_it_goes() {
        // Moving along +x is facing a quarter turn to the right: yaw −π/2.
        let facing = run_for(BodyFacing::new(0.0), 0.0, Vec2::new(1.0, 0.0), 60);
        assert!(close(facing.yaw, -PI / 2.0), "{}", facing.yaw);
    }

    #[test]
    fn walking_toward_the_camera_turns_the_body_round() {
        // Looking along −z (yaw 0); moving toward the camera is +z.
        let facing = run_for(BodyFacing::new(0.0), 0.0, Vec2::new(0.0, 1.0), 60);
        assert!(close(facing.yaw.abs(), PI), "{}", facing.yaw);
    }

    #[test]
    fn standing_still_the_body_stays_while_the_look_is_within_reach() {
        let look = look_reach() - 0.1;
        let facing = run_for(BodyFacing::new(0.0), look, Vec2::ZERO, 60);
        assert_eq!(facing.yaw, 0.0);
    }

    #[test]
    fn standing_still_the_body_turns_once_the_look_is_out_of_reach_then_settles() {
        let look = look_reach() + 0.2;
        let facing = run_for(BodyFacing::new(0.0), look, Vec2::ZERO, 120);
        let offset = wrap_angle(look - facing.yaw).abs();
        assert!(offset <= config::TURN_IN_PLACE_SETTLE_DEGREES.to_radians() + 1e-4);
        assert!(!facing.turning_in_place);
    }

    #[test]
    fn turning_takes_the_shorter_way_round() {
        // From facing a little left of straight behind to a little right of
        // it is a short turn across the back, not most of a circle.
        let start = PI - 0.1;
        let turned = turn_toward(start, -PI + 0.1, 720.0, DT);
        assert!(close(wrap_angle(turned - start), 0.2), "{turned}");
    }

    #[test]
    fn turning_is_capped_by_the_rate() {
        // Asked for two radians (about 115°) at 60° a second, for a second.
        let turned = turn_toward(0.0, 2.0, 60.0, 1.0);
        assert!(close(turned, 60f32.to_radians()));
    }
}
