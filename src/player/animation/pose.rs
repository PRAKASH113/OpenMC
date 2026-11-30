//! Turning the body's [`Locomotion`] into joint angles.
//!
//! A [`Pose`] is built in layers that add together: the stride (a walk
//! blending into a run, turned to the direction of travel), the jumping and
//! falling pose, and the landing squat. Each layer is scaled by its own
//! weight from [`Locomotion`], so they blend without special cases: a
//! running jump fades the stride out as the air pose fades in.
//!
//! Angles are per bone, in radians, about each axis of the bone's rest
//! frame — which, with every bone resting at no rotation, is the body's own:
//!
//! - `x`, pitch: positive swings a hanging limb forward, and tips an upright
//!   one (the spine, the head) back;
//! - `y`, yaw: positive turns to the left;
//! - `z`, roll: positive swings a hanging limb's end toward `+x`, the side
//!   the `L` limbs are on.
//!
//! All pure functions, tested below without an `App`.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::locomotion::Locomotion;
use crate::config::player as config;
use crate::player::facing::{look_reach, wrap_angle};
use crate::player::rig::Bone;

/// Leg length, hip to sole, in blocks: 12 model pixels. Thigh and shin are
/// half each.
const LEG_LENGTH: f32 = 0.75;

/// The stride's elbow keeps this much of its bend at a walk even with its
/// arm back, adding the rest as the arm comes forward.
const WALK_ELBOW_REST: f32 = 0.4;

/// Rising from a jump, the hips lift by this much of the knees' tuck.
const JUMP_HIP_LIFT: f32 = 0.5;

/// Rising from a jump, the elbows bend by this much of the arms' raise.
const JUMP_ELBOW_BEND: f32 = 0.6;

/// Falling, the legs reach a little forward (hip, degrees) with the knees
/// slightly soft (degrees), ready to land.
const FALL_HIP_DEGREES: f32 = 10.0;
const FALL_KNEE_DEGREES: f32 = 20.0;

/// Falling, the elbows soften by this many degrees.
const FALL_ELBOW_DEGREES: f32 = 25.0;

/// Climbing a step, the hip lifts by this much of the knee's lift.
const CLIMB_HIP_LIFT: f32 = 0.5;

/// In a landing squat, the spine leans forward by this much of the hips'
/// bend, and the arms come forward by this much, for balance.
const SQUAT_LEAN: f32 = 0.5;
const SQUAT_ARMS: f32 = 0.6;

/// Every joint's angles for one frame, and how far the pelvis is lifted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pose {
    /// Per bone, indexed like [`Bone::ALL`]: pitch, yaw, roll in radians.
    angles: [Vec3; Bone::ALL.len()],
    /// How far the pelvis sits above its rest position, in blocks. Negative
    /// is a squat.
    pub(super) pelvis_lift: f32,
}

impl Pose {
    fn rest() -> Self {
        Self {
            angles: [Vec3::ZERO; Bone::ALL.len()],
            pelvis_lift: 0.0,
        }
    }

    fn add(&mut self, bone: Bone, angles: Vec3) {
        self.angles[bone.joint_index() as usize] += angles;
    }

    fn pitch(&mut self, bone: Bone, angle: f32) {
        self.add(bone, Vec3::X * angle);
    }

    fn angles(&self, bone: Bone) -> Vec3 {
        self.angles[bone.joint_index() as usize]
    }

    /// `bone`'s rotation: yaw, then pitch, then roll.
    pub(super) fn rotation(&self, bone: Bone) -> Quat {
        let angles = self.angles(bone);
        Quat::from_rotation_y(angles.y)
            * Quat::from_rotation_x(angles.x)
            * Quat::from_rotation_z(angles.z)
    }
}

/// The whole body's pose for `state`.
pub(super) fn body_pose(state: &Locomotion) -> Pose {
    let mut pose = Pose::rest();
    stride(&mut pose, state);
    airborne(&mut pose, state);
    landing_squat(&mut pose, state);
    climb(&mut pose, state);
    look(&mut pose, state);
    pose
}

/// Just after stepping up, the body is drawn lower, where it was, and rises
/// to its new height as the step eases out; the leg mid-stride lifts its
/// knee onto the step as it goes.
fn climb(pose: &mut Pose, state: &Locomotion) {
    if state.step == 0.0 {
        return;
    }
    pose.pelvis_lift += state.step;
    let lift = (-state.step / config::STEP_HEIGHT).clamp(0.0, 1.0);
    let knee = config::CLIMB_KNEE_LIFT_DEGREES.to_radians() * lift;
    // The leg swinging forward is the one stepping up: the left while the
    // stride's cosine is positive, as in `stride`.
    let (hip, leading_knee) = if state.phase.cos() >= 0.0 {
        (Bone::HipL, Bone::KneeL)
    } else {
        (Bone::HipR, Bone::KneeR)
    };
    pose.pitch(hip, knee * CLIMB_HIP_LIFT);
    pose.pitch(leading_knee, -knee);
}

/// Where the head and chest should turn to look, for a camera looking along
/// `look_yaw` and `look_pitch` at a body facing `body_yaw`: head yaw, head
/// pitch, chest yaw, in radians.
///
/// Always the shorter way round. The chest takes its share of the turn as
/// the head does, so both reach their limits together, and together they
/// reach as far as [`look_reach`]. Past that the head stays at its limit
/// while standing — `facing` turns the body to catch up — but looks ahead
/// while `moving`, since the body is facing the way it's going and won't
/// turn for the camera.
pub(super) fn look_target(look_yaw: f32, look_pitch: f32, body_yaw: f32, moving: bool) -> Vec3 {
    let reach = look_reach();
    let offset = wrap_angle(look_yaw - body_yaw);
    let yaw = if moving && offset.abs() > reach {
        0.0
    } else {
        offset.clamp(-reach, reach)
    };
    let chest = yaw * config::CHEST_LOOK_DEGREES.to_radians() / reach;
    let pitch_limit = config::HEAD_PITCH_LIMIT_DEGREES.to_radians();
    Vec3::new(
        yaw - chest,
        look_pitch.clamp(-pitch_limit, pitch_limit),
        chest,
    )
}

/// The head and chest turned toward where the camera looks.
fn look(pose: &mut Pose, state: &Locomotion) {
    let look = state.look;
    if look == Vec3::ZERO {
        return;
    }
    pose.add(Bone::Head, Vec3::new(look.y, look.x, 0.0));
    pose.add(Bone::Chest, Vec3::Y * look.z);
}

/// The stride: a walk blending into a run by `state.run`, swinging along
/// the direction of travel.
///
/// Travel forward or back swings the legs and arms forward and back — back
/// walking is the same swing reversed. Travel sideways steps the leading
/// leg out to that side; the other leg follows only by lifting its knee, so
/// the legs never cross through each other. A diagonal does some of each.
fn stride(pose: &mut Pose, state: &Locomotion) {
    let weight = state.swing;
    if weight == 0.0 {
        return;
    }
    let run = state.run;
    let forward = state.heading.y;
    let side = state.heading.x;
    let (sin, cos) = state.phase.sin_cos();
    let deg = |walk: f32, running: f32| walk.lerp(running, run).to_radians();

    // Legs.
    let leg = deg(config::LEG_SWING_DEGREES, config::RUN_LEG_SWING_DEGREES) * sin * forward;
    pose.pitch(Bone::HipL, leg * weight);
    pose.pitch(Bone::HipR, -leg * weight);
    let side_step = config::SIDE_STEP_DEGREES.to_radians() * weight;
    pose.add(
        Bone::HipL,
        Vec3::Z * side_step * side.max(0.0) * sin.max(0.0),
    );
    pose.add(
        Bone::HipR,
        -Vec3::Z * side_step * (-side).max(0.0) * (-sin).max(0.0),
    );
    // A knee folds while its leg swings through, lifting the foot clear;
    // a run also keeps both knees a little bent throughout.
    let fold = deg(config::KNEE_BEND_DEGREES, config::RUN_KNEE_BEND_DEGREES);
    let stance = config::RUN_KNEE_STANCE_DEGREES.to_radians() * run;
    pose.pitch(Bone::KneeL, -(fold * cos.max(0.0) + stance) * weight);
    pose.pitch(Bone::KneeR, -(fold * (-cos).max(0.0) + stance) * weight);

    // Arms: each opposite its own leg.
    let arm = deg(config::ARM_SWING_DEGREES, config::RUN_ARM_SWING_DEGREES) * sin * forward;
    pose.pitch(Bone::ShoulderL, -arm * weight);
    pose.pitch(Bone::ShoulderR, arm * weight);
    let elbow = |arm_forward: f32| {
        let walk = config::ELBOW_BEND_DEGREES.to_radians()
            * (WALK_ELBOW_REST + (1.0 - WALK_ELBOW_REST) * arm_forward.max(0.0));
        walk.lerp(config::RUN_ELBOW_BEND_DEGREES.to_radians(), run) * weight
    };
    pose.pitch(Bone::ElbowL, elbow(-sin));
    pose.pitch(Bone::ElbowR, elbow(sin));

    // Body: the chest twists so the shoulder over the back leg leads, more
    // at a run; a forward run leans in, with the head kept level.
    let twist = config::CHEST_TWIST_DEGREES.to_radians() * (1.0 + run) * sin * forward;
    pose.add(Bone::Chest, -Vec3::Y * twist * weight);
    let lean = config::RUN_LEAN_DEGREES.to_radians() * run * forward.max(0.0) * weight;
    pose.pitch(Bone::Spine, -lean);
    pose.pitch(Bone::Head, lean);
    // A run bobs up between steps: lowest with the legs passing under the
    // body, highest at full stretch.
    pose.pelvis_lift += config::RUN_BOB * run * sin.abs() * weight;
}

/// Rising from a jump, the knees tuck and the arms lift; falling, the arms
/// spread for balance and the legs reach a little ahead for the landing.
/// Which, and how much, follows the vertical speed.
fn airborne(pose: &mut Pose, state: &Locomotion) {
    let weight = state.air;
    if weight == 0.0 {
        return;
    }
    let up = (state.vertical / config::JUMP_SPEED).clamp(-1.0, 1.0);
    let rising = up.max(0.0) * weight;
    let falling = (-up).max(0.0) * weight;

    let tuck = config::JUMP_KNEE_TUCK_DEGREES.to_radians() * rising;
    let raise = config::JUMP_ARM_RAISE_DEGREES.to_radians() * rising;
    let reach = FALL_HIP_DEGREES.to_radians() * falling;
    let soft = FALL_KNEE_DEGREES.to_radians() * falling;
    for (hip, knee) in [(Bone::HipL, Bone::KneeL), (Bone::HipR, Bone::KneeR)] {
        pose.pitch(hip, tuck * JUMP_HIP_LIFT + reach);
        pose.pitch(knee, -(tuck + soft));
    }
    let spread = config::FALL_ARM_SPREAD_DEGREES.to_radians() * falling;
    let elbows = raise * JUMP_ELBOW_BEND + FALL_ELBOW_DEGREES.to_radians() * falling;
    pose.add(Bone::ShoulderL, Vec3::new(raise, 0.0, spread));
    pose.add(Bone::ShoulderR, Vec3::new(raise, 0.0, -spread));
    pose.pitch(Bone::ElbowL, elbows);
    pose.pitch(Bone::ElbowR, elbows);
}

/// After a landing, the hips drop and spring back up. The hips and knees
/// bend so each foot stays directly under its hip, planted where it landed:
/// the thigh tips forward by `θ` and the shin back by `2θ`, which keeps the
/// two halves of the leg mirror images.
fn landing_squat(pose: &mut Pose, state: &Locomotion) {
    let Some(landing) = state.landing else {
        return;
    };
    let time = landing.elapsed / config::LANDING_SQUAT_TIME;
    // Rises to 1 at `time` = 1, then eases back to 0.
    let depth = landing.impact * time * (1.0 - time).exp();
    let drop = config::LANDING_MAX_DROP * depth;
    let bend = squat_hip_angle(drop);

    pose.pelvis_lift -= drop;
    for (hip, knee) in [(Bone::HipL, Bone::KneeL), (Bone::HipR, Bone::KneeR)] {
        pose.pitch(hip, bend);
        pose.pitch(knee, -2.0 * bend);
    }
    pose.pitch(Bone::Spine, -bend * SQUAT_LEAN);
    pose.pitch(Bone::Head, bend * SQUAT_LEAN);
    pose.pitch(Bone::ShoulderL, bend * SQUAT_ARMS);
    pose.pitch(Bone::ShoulderR, bend * SQUAT_ARMS);
}

/// How far the thighs tip forward for the hips to sit `drop` blocks lower
/// with the feet still on the ground beneath them, in radians.
fn squat_hip_angle(drop: f32) -> f32 {
    let height = (LEG_LENGTH - drop).clamp(0.0, LEG_LENGTH);
    (height / LEG_LENGTH).acos().min(TAU / 4.0)
}

#[cfg(test)]
mod tests {
    use super::super::locomotion::Landing;
    use super::*;

    fn striding(phase: f32, heading: Vec2, run: f32) -> Locomotion {
        Locomotion {
            phase,
            swing: 1.0,
            run,
            heading,
            ..default()
        }
    }

    fn pitch(pose: &Pose, bone: Bone) -> f32 {
        pose.angles(bone).x
    }

    /// Where the foot ends up relative to its hip, in blocks, for the hip
    /// and knee rotations in `pose`.
    fn foot(pose: &Pose, hip: Bone, knee: Bone) -> Vec3 {
        let half = Vec3::NEG_Y * LEG_LENGTH / 2.0;
        pose.rotation(hip) * (half + pose.rotation(knee) * half)
    }

    #[test]
    fn at_rest_every_joint_is_untouched() {
        let pose = body_pose(&Locomotion::default());
        for bone in Bone::ALL {
            assert_eq!(pose.rotation(bone), Quat::IDENTITY, "{bone:?}");
        }
        assert_eq!(pose.pelvis_lift, 0.0);
    }

    #[test]
    fn walking_backwards_swings_the_legs_the_other_way() {
        let forward = body_pose(&striding(TAU / 4.0, Vec2::Y, 0.0));
        let backward = body_pose(&striding(TAU / 4.0, -Vec2::Y, 0.0));
        assert!(pitch(&forward, Bone::HipL) > 0.0);
        assert!((pitch(&backward, Bone::HipL) + pitch(&forward, Bone::HipL)).abs() < 1e-5);
    }

    #[test]
    fn strafing_steps_only_the_leading_leg_out_and_never_crosses() {
        for step in 0..16 {
            let phase = step as f32 / 16.0 * TAU;
            let right = body_pose(&striding(phase, Vec2::X, 0.0));
            // No forward swing at all.
            assert!(pitch(&right, Bone::HipL).abs() < 1e-6);
            // The +x leg only ever moves out to +x; the other doesn't move
            // sideways.
            assert!(right.angles(Bone::HipL).z >= 0.0);
            assert_eq!(right.angles(Bone::HipR).z, 0.0);
        }
        let left = body_pose(&striding(-TAU / 4.0, -Vec2::X, 0.0));
        assert!(left.angles(Bone::HipR).z < 0.0);
    }

    #[test]
    fn a_run_bends_the_knees_and_elbows_far_more_than_a_walk() {
        let walk = body_pose(&striding(0.0, Vec2::Y, 0.0));
        let run = body_pose(&striding(0.0, Vec2::Y, 1.0));
        assert!(pitch(&run, Bone::KneeL) < pitch(&walk, Bone::KneeL) * 1.5);
        let run_elbow = pitch(&run, Bone::ElbowL);
        assert!((run_elbow - config::RUN_ELBOW_BEND_DEGREES.to_radians()).abs() < 1e-5);
        assert!(run_elbow > pitch(&walk, Bone::ElbowL) * 2.0);
    }

    #[test]
    fn a_run_never_fully_straightens_the_knees() {
        for step in 0..16 {
            let phase = step as f32 / 16.0 * TAU;
            let run = body_pose(&striding(phase, Vec2::Y, 1.0));
            for knee in [Bone::KneeL, Bone::KneeR] {
                assert!(pitch(&run, knee) < -0.1, "{knee:?} at {phase}");
            }
        }
    }

    #[test]
    fn only_a_forward_run_leans_in_and_the_head_stays_level() {
        let forward = body_pose(&striding(0.3, Vec2::Y, 1.0));
        assert!(pitch(&forward, Bone::Spine) < 0.0);
        assert!((pitch(&forward, Bone::Spine) + pitch(&forward, Bone::Head)).abs() < 1e-6);
        let backward = body_pose(&striding(0.3, -Vec2::Y, 1.0));
        assert_eq!(pitch(&backward, Bone::Spine), 0.0);
    }

    #[test]
    fn rising_from_a_jump_tucks_the_knees_and_falling_spreads_the_arms() {
        let rising = body_pose(&Locomotion {
            air: 1.0,
            vertical: config::JUMP_SPEED,
            ..default()
        });
        assert!(pitch(&rising, Bone::KneeL) < 0.0);
        assert!(pitch(&rising, Bone::ShoulderL) > 0.0);
        let falling = body_pose(&Locomotion {
            air: 1.0,
            vertical: -config::JUMP_SPEED,
            ..default()
        });
        assert!(falling.angles(Bone::ShoulderL).z > 0.0);
        assert!(falling.angles(Bone::ShoulderR).z < 0.0);
    }

    #[test]
    fn a_landing_squat_keeps_the_feet_planted_under_the_hips() {
        let state = Locomotion {
            landing: Some(Landing {
                impact: 1.0,
                elapsed: config::LANDING_SQUAT_TIME,
            }),
            ..default()
        };
        let pose = body_pose(&state);
        let drop = -pose.pelvis_lift;
        assert!((drop - config::LANDING_MAX_DROP).abs() < 1e-5, "{drop}");
        for (hip, knee) in [(Bone::HipL, Bone::KneeL), (Bone::HipR, Bone::KneeR)] {
            let foot = foot(&pose, hip, knee);
            assert!(foot.x.abs() < 1e-5 && foot.z.abs() < 1e-5, "{foot}");
            assert!((foot.y + (LEG_LENGTH - drop)).abs() < 1e-5, "{foot}");
        }
    }

    #[test]
    fn just_after_a_step_the_body_is_drawn_low_and_the_leading_knee_lifts() {
        let pose = body_pose(&Locomotion {
            step: -config::STEP_HEIGHT,
            phase: 0.0,
            ..default()
        });
        assert!((pose.pelvis_lift + config::STEP_HEIGHT).abs() < 1e-6);
        assert!(pitch(&pose, Bone::KneeL) < 0.0);
        assert!(pitch(&pose, Bone::HipL) > 0.0);
        assert_eq!(pitch(&pose, Bone::KneeR), 0.0);
    }

    #[test]
    fn the_head_and_chest_share_a_look_and_stop_at_their_limits() {
        let head_limit = config::HEAD_YAW_LIMIT_DEGREES.to_radians();
        let chest_limit = config::CHEST_LOOK_DEGREES.to_radians();
        let near = look_target(0.3, 0.0, 0.0, false);
        assert!(near.x > 0.0 && near.z > 0.0 && near.x > near.z);
        assert!((near.x + near.z - 0.3).abs() < 1e-5);
        let far = look_target(3.0, 0.0, 0.0, false);
        assert!((far.x - head_limit).abs() < 1e-5 && (far.z - chest_limit).abs() < 1e-5);
    }

    #[test]
    fn the_look_takes_the_shorter_way_round() {
        // Body facing just left of straight back, camera just right of it:
        // a small turn across the back, not most of a circle.
        let target = look_target(-TAU / 2.0 + 0.1, 0.0, TAU / 2.0 - 0.1, false);
        assert!((target.x + target.z - 0.2).abs() < 1e-4, "{target}");
    }

    #[test]
    fn moving_away_from_where_the_camera_looks_faces_the_head_ahead() {
        let target = look_target(3.0, 0.2, 0.0, true);
        assert_eq!(target.x, 0.0);
        assert_eq!(target.z, 0.0);
    }

    #[test]
    fn the_head_tilts_with_the_camera_up_to_its_limit() {
        let limit = config::HEAD_PITCH_LIMIT_DEGREES.to_radians();
        assert!((look_target(0.0, 0.3, 0.0, false).y - 0.3).abs() < 1e-6);
        assert_eq!(look_target(0.0, -1.5, 0.0, false).y, -limit);
    }

    #[test]
    fn the_squat_angle_is_zero_standing_and_capped_at_a_right_angle() {
        assert_eq!(squat_hip_angle(0.0), 0.0);
        assert!(squat_hip_angle(LEG_LENGTH * 2.0) <= TAU / 4.0 + 1e-6);
    }
}
