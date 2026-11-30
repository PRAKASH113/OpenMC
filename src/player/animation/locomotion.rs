//! What the body is doing, tracked frame to frame: how far into its stride,
//! how hard it's moving and in which direction, whether it's walking or
//! running, in the air, or just landed.
//!
//! [`step`] is a plain function from last frame's [`Locomotion`] and this
//! frame's movement to the next, so all of it is tested below without an
//! `App`. Turning it into joint angles is `pose`'s job.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::config::input as controls;
use crate::config::player as config;

/// A blend this small counts as finished, and is snapped the rest of the way.
const SETTLED: f32 = 1e-3;

/// Turning on the spot steps the feet as if walking this many blocks for each
/// radian turned: a lever arm turning the body's turn into a shuffle.
const TURN_STEP_RADIUS: f32 = 0.5;

/// A landing softer than this, as a fraction of the hardest, gets no squat.
const MIN_LANDING_IMPACT: f32 = 0.05;

/// How many [`config::LANDING_SQUAT_TIME`]s a landing squat lasts before it
/// counts as over: by then it has all but recovered.
const LANDING_DURATION: f32 = 6.0;

/// The body's animation state, carried on the player between frames.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(crate) struct Locomotion {
    /// Position in the stride, in radians. One full turn is one stride.
    pub(super) phase: f32,
    /// How strongly the body strides: `0` at rest, `1` at walking speed and
    /// above.
    pub(super) swing: f32,
    /// How much the gait is a run rather than a walk, `0` to `1`.
    pub(super) run: f32,
    /// The direction of travel relative to where the body faces: `x` to its
    /// right, `y` straight ahead. Eased, so a change of direction turns the
    /// stride rather than snapping it; it keeps its last value at a stop.
    pub(super) heading: Vec2,
    /// How much the body is in its jumping-or-falling pose, `0` to `1`.
    pub(super) air: f32,
    /// Vertical speed, blocks per second, positive up, as of this frame.
    pub(super) vertical: f32,
    /// Whether the body was on the ground as of this frame.
    pub(super) grounded: bool,
    /// The landing squat in progress, if any.
    pub(super) landing: Option<Landing>,
    /// Where the head and chest are turned to look: `x` head yaw, `y` head
    /// pitch, `z` chest yaw, all in radians. Eased toward where the camera
    /// looks; see `pose::look_target`.
    pub(super) look: Vec3,
    /// How far below its true position the body is drawn just after stepping
    /// up, in blocks: `0` normally, negative and easing back after a step.
    /// See `physics::StepSmoothing`.
    pub(super) step: f32,
    /// Where the body was this frame, to measure the next frame's travel.
    pub(super) last_position: Option<Vec3>,
    /// Which way the body faced this frame, to measure the next frame's turn.
    pub(super) last_yaw: Option<f32>,
}

impl Default for Locomotion {
    fn default() -> Self {
        Self {
            phase: 0.0,
            swing: 0.0,
            run: 0.0,
            heading: Vec2::Y,
            air: 0.0,
            vertical: 0.0,
            grounded: false,
            landing: None,
            look: Vec3::ZERO,
            step: 0.0,
            last_position: None,
            last_yaw: None,
        }
    }
}

impl Locomotion {
    /// Whether every part of the pose has settled to rest, so the joints
    /// need nothing written.
    pub(super) fn is_at_rest(&self) -> bool {
        self.swing == 0.0 && self.air == 0.0 && self.landing.is_none() && self.step == 0.0
    }
}

/// A landing squat: how hard the landing was, and how long ago.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Landing {
    /// `0` to `1`: the falling speed as a fraction of
    /// [`config::LANDING_FULL_IMPACT_SPEED`].
    pub(super) impact: f32,
    /// Seconds since touching down.
    pub(super) elapsed: f32,
}

/// One frame of the body's movement, as `step` needs it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    /// How far the body moved horizontally this frame, in world space.
    pub(super) travel: Vec3,
    /// Which way the body faces.
    pub(super) facing: Quat,
    pub(super) grounded: bool,
    pub(super) flying: bool,
    /// Vertical speed, blocks per second, positive up.
    pub(super) vertical: f32,
    /// How far the body turned this frame, in radians, positive to the left.
    pub(super) turn: f32,
    /// Where the head and chest should be turned to look this frame.
    pub(super) look: Vec3,
    /// How far below its true position the body is drawn, after stepping up.
    pub(super) step: f32,
    /// Seconds since last frame.
    pub(super) dt: f32,
}

/// The body's state after `frame`, given what it was before.
pub(super) fn step(state: Locomotion, frame: Frame) -> Locomotion {
    let dt = frame.dt;
    let local = frame.facing.inverse() * frame.travel;
    // Body space: `x` to the right, `y` forward. Forward is −z.
    let travel = Vec2::new(local.x, -local.z);
    let on_foot = frame.grounded && !frame.flying;
    // Standing still but turning on the spot shuffles the feet: count the
    // turn as a short sideways walk, toward the side being turned to.
    let (travel, distance) = if travel.length() < 1e-5 && frame.turn != 0.0 && on_foot {
        let shuffle = frame.turn.abs() * TURN_STEP_RADIUS;
        (Vec2::new(-frame.turn.signum() * shuffle, 0.0), shuffle)
    } else {
        (travel, travel.length())
    };
    let speed = if dt > 0.0 { distance / dt } else { 0.0 };

    let swing_target = if on_foot {
        (speed / controls::WALK_SPEED).min(1.0)
    } else {
        0.0
    };
    // Held in the air, so a running jump lands back into a run.
    let run_target = if on_foot {
        smoothstep(config::RUN_START_SPEED, config::RUN_FULL_SPEED, speed)
    } else {
        state.run
    };
    let heading = if distance > 1e-5 {
        state
            .heading
            .lerp(travel / distance, blend(config::SWING_BLEND_RATE, dt))
    } else {
        state.heading
    };
    let air_target = if !frame.grounded && !frame.flying {
        1.0
    } else {
        0.0
    };

    let run = ease(state.run, run_target, config::SWING_BLEND_RATE, dt);
    let stride = config::STRIDE_LENGTH.lerp(config::RUN_STRIDE_LENGTH, run);

    Locomotion {
        phase: (state.phase + distance / stride * TAU) % TAU,
        swing: ease(state.swing, swing_target, config::SWING_BLEND_RATE, dt),
        run,
        heading,
        air: ease(state.air, air_target, config::AIR_BLEND_RATE, dt),
        vertical: frame.vertical,
        grounded: frame.grounded,
        landing: next_landing(state, frame),
        look: state
            .look
            .lerp(frame.look, blend(config::LOOK_BLEND_RATE, dt)),
        step: frame.step,
        last_position: state.last_position,
        last_yaw: state.last_yaw,
    }
}

/// The landing squat after `frame`: a new one on touching down from a fall,
/// otherwise the current one a little further on, until it's over.
fn next_landing(state: Locomotion, frame: Frame) -> Option<Landing> {
    let touched_down = frame.grounded && !state.grounded && !frame.flying;
    // The fall speed from last frame: physics zeroes it on the frame it lands.
    let impact = (-state.vertical / config::LANDING_FULL_IMPACT_SPEED).clamp(0.0, 1.0);
    let landing = if touched_down && impact > MIN_LANDING_IMPACT {
        Some(Landing {
            impact,
            elapsed: 0.0,
        })
    } else {
        state.landing
    };
    landing
        .map(|landing| Landing {
            elapsed: landing.elapsed + frame.dt,
            ..landing
        })
        .filter(|landing| landing.elapsed < config::LANDING_SQUAT_TIME * LANDING_DURATION)
}

/// `current` moved toward `target` at `rate` per second, snapped onto a
/// target of `0` once it's close enough to count as there.
fn ease(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    let next = current + (target - current) * blend(rate, dt);
    if target == 0.0 && next.abs() < SETTLED {
        0.0
    } else {
        next
    }
}

/// How far toward its target an exponential ease at `rate` per second gets
/// in `dt` seconds, `0` to `1`. Frame-rate independent.
fn blend(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

/// `0` below `start`, `1` above `end`, and a smooth S-curve between.
fn smoothstep(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at 60 FPS.
    const DT: f32 = 1.0 / 60.0;

    /// A frame on the ground, facing −z, moving at `velocity` (body space:
    /// `x` right, `y` forward) in blocks per second.
    fn on_ground(velocity: Vec2) -> Frame {
        Frame {
            travel: Vec3::new(velocity.x, 0.0, -velocity.y) * DT,
            facing: Quat::IDENTITY,
            grounded: true,
            flying: false,
            vertical: 0.0,
            turn: 0.0,
            look: Vec3::ZERO,
            step: 0.0,
            dt: DT,
        }
    }

    fn run_for(state: Locomotion, frame: Frame, frames: u32) -> Locomotion {
        (0..frames).fold(state, |state, _| step(state, frame))
    }

    fn settled() -> Locomotion {
        run_for(Locomotion::default(), on_ground(Vec2::ZERO), 1)
    }

    #[test]
    fn standing_still_stays_at_rest() {
        let state = run_for(settled(), on_ground(Vec2::ZERO), 60);
        assert!(state.is_at_rest());
    }

    #[test]
    fn walking_forward_settles_on_a_full_walking_stride() {
        let state = run_for(settled(), on_ground(Vec2::Y * controls::WALK_SPEED), 120);
        assert!((state.swing - 1.0).abs() < 0.01, "{}", state.swing);
        assert!(state.run < 0.01, "{}", state.run);
        assert!(state.heading.distance(Vec2::Y) < 0.01);
    }

    #[test]
    fn sprinting_becomes_a_full_run() {
        let sprint = controls::WALK_SPEED * controls::SPRINT_MULTIPLIER;
        let state = run_for(settled(), on_ground(Vec2::Y * sprint), 120);
        assert!(state.run > 0.99, "{}", state.run);
    }

    #[test]
    fn the_heading_follows_backward_and_sideways_travel() {
        let back = run_for(settled(), on_ground(-Vec2::Y * controls::WALK_SPEED), 120);
        assert!(back.heading.distance(-Vec2::Y) < 0.01, "{}", back.heading);
        let right = run_for(settled(), on_ground(Vec2::X * controls::WALK_SPEED), 120);
        assert!(right.heading.distance(Vec2::X) < 0.01, "{}", right.heading);
    }

    #[test]
    fn the_heading_is_measured_from_where_the_body_faces() {
        // Facing +x (a quarter turn), moving along world +x is forward.
        let facing = Quat::from_rotation_y(-TAU / 4.0);
        let frame = Frame {
            travel: Vec3::X * controls::WALK_SPEED * DT,
            facing,
            ..on_ground(Vec2::ZERO)
        };
        let state = run_for(settled(), frame, 120);
        assert!(state.heading.distance(Vec2::Y) < 0.01, "{}", state.heading);
    }

    #[test]
    fn a_run_takes_longer_strides_than_a_walk() {
        let walk = Locomotion {
            run: 0.0,
            ..settled()
        };
        let run = Locomotion {
            run: 1.0,
            ..settled()
        };
        let frame = on_ground(Vec2::Y * controls::WALK_SPEED);
        // Same distance; the walk gets further through its stride.
        assert!(step(walk, frame).phase > step(run, frame).phase);
    }

    #[test]
    fn leaving_the_ground_takes_on_the_air_pose_and_landing_drops_it() {
        let falling = Frame {
            grounded: false,
            vertical: -5.0,
            ..on_ground(Vec2::ZERO)
        };
        let airborne = run_for(settled(), falling, 60);
        assert!(airborne.air > 0.99, "{}", airborne.air);
        let landed = run_for(airborne, on_ground(Vec2::ZERO), 120);
        assert_eq!(landed.air, 0.0);
    }

    #[test]
    fn landing_from_a_fall_starts_a_squat_as_hard_as_the_fall() {
        let falling = Frame {
            grounded: false,
            vertical: -8.0,
            ..on_ground(Vec2::ZERO)
        };
        let landed = step(run_for(settled(), falling, 2), on_ground(Vec2::ZERO));
        let landing = landed.landing.expect("a landing squat");
        assert!((landing.impact - 8.0 / config::LANDING_FULL_IMPACT_SPEED).abs() < 1e-5);
    }

    #[test]
    fn a_landing_squat_ends() {
        let falling = Frame {
            grounded: false,
            vertical: -8.0,
            ..on_ground(Vec2::ZERO)
        };
        let landed = step(run_for(settled(), falling, 2), on_ground(Vec2::ZERO));
        let later = run_for(landed, on_ground(Vec2::ZERO), 60);
        assert!(later.landing.is_none());
        assert!(later.is_at_rest());
    }

    #[test]
    fn stepping_off_while_flying_never_lands_with_a_squat() {
        let flying = Frame {
            grounded: false,
            flying: true,
            ..on_ground(Vec2::ZERO)
        };
        let hovering = run_for(settled(), flying, 30);
        assert_eq!(hovering.air, 0.0);
        let touched = step(hovering, on_ground(Vec2::ZERO));
        assert!(touched.landing.is_none());
    }

    #[test]
    fn turning_on_the_spot_shuffles_the_feet_sideways() {
        let turning = Frame {
            turn: 300f32.to_radians() * DT,
            ..on_ground(Vec2::ZERO)
        };
        let state = run_for(settled(), turning, 60);
        assert!(state.swing > 0.3, "{}", state.swing);
        // Turning left steps toward the left, −x in body space.
        assert!(state.heading.x < -0.9, "{}", state.heading);
    }

    #[test]
    fn the_look_eases_toward_its_target() {
        let target = Vec3::new(0.5, -0.2, 0.1);
        let looking = Frame {
            look: target,
            ..on_ground(Vec2::ZERO)
        };
        let first = step(settled(), looking);
        assert!(first.look.length() > 0.0 && first.look.length() < target.length());
        let later = run_for(settled(), looking, 120);
        assert!(later.look.distance(target) < 1e-3);
    }

    #[test]
    fn smoothstep_is_flat_outside_its_range_and_smooth_inside() {
        assert_eq!(smoothstep(6.0, 10.0, 4.0), 0.0);
        assert_eq!(smoothstep(6.0, 10.0, 12.0), 1.0);
        assert!((smoothstep(6.0, 10.0, 8.0) - 0.5).abs() < 1e-6);
    }
}
