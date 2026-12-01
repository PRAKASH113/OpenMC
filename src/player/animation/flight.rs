//! How the body moves when flying (Creative): less like walking on air, more
//! like something that owns the sky.
//!
//! - **Leaning from the chest.** Moving, the body tips into its direction of
//!   travel, pivoting at the chest so the legs swing out behind — further the
//!   faster it goes, nearly flat at sprint-flying speed. The lean swings
//!   round slowly, like a body with weight.
//! - **A bent knee, sometimes.** Starting to move, there's a chance one knee
//!   bends: the one on the side it's heading toward (moving left, the left
//!   knee), a random one going straight forward or back. Stopping
//!   straightens it; moving it to the other leg folds it away first.
//! - **The launch, then the soar.** Rising fast pulls one knee up high, arms
//!   down and out, chest up. Keep rising for
//!   [`config::FLY_SOAR_AFTER_SECONDS`] and it becomes a soar: body straight,
//!   legs together, one fist punched up overhead.
//! - **The dive.** Flying down points the body head-first along its path —
//!   straight down is head-down — arms swept back along the sides, legs
//!   together. Only with room to dive: it stays off within
//!   [`config::FLY_DIVE_MIN_HEIGHT`] of the ground and eases out on the way
//!   down to it, so the body arrives upright for a soft landing.
//! - **The wall.** Flying into a wall, the body clings to it: one hand
//!   flat on it, one foot planted on it, the other limbs loose.
//! - **Banking.** Turning rolls the body into the turn.
//! - **Hovering.** Still in the air, the body floats gently up and down,
//!   legs loose, arms a little out.
//!
//! [`step_flight`] and [`flight_pose`] are plain functions, tested below
//! without an `App`.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::locomotion::smoothstep;
use super::pose::Pose;
use super::random::Random;
use crate::config::input as controls;
use crate::config::player as config;
use crate::player::rig::Bone;

/// The chest's pivot height above the pelvis, in blocks: 8 model pixels.
/// Leaning turns the body about this point rather than about the hips.
const CHEST_ABOVE_PELVIS: f32 = 0.5;

/// Moving slower than this, in blocks per second, counts as hovering.
const MOVING_SPEED: f32 = 0.5;

/// How quickly the launch pose lets go once the body stops rising fast, per
/// second. Slow, so it reads as a pose struck rather than a twitch.
const LAUNCH_RELEASE_RATE: f32 = 2.5;

/// Rising faster than this share of [`config::FLY_LAUNCH_SPEED`] counts as
/// rising, for how long it's been going on.
const RISING_SHARE: f32 = 0.5;

/// How quickly the bent knee comes and goes, per second.
const KNEE_RATE: f32 = 5.0;

/// A bent knee waiting to move to the other leg swaps over once it's folded
/// this far away.
const KNEE_SWAP_BELOW: f32 = 0.05;

/// How quickly the body takes hold of a wall, and lets go, per second.
const CLING_RATE: f32 = 8.0;

/// The dive eases out over this many blocks above
/// [`config::FLY_DIVE_MIN_HEIGHT`], so it has let go by the time the body is
/// that close to the ground.
const DIVE_FADE_HEIGHT: f32 = 3.0;

/// Radians of roll per radian-per-second of turning, before the cap.
const BANK_PER_TURN: f32 = 0.15;

/// Hovering, the legs bend a little at the hip (degrees) and more at the
/// knee, and drift by this much (degrees) as the body floats.
const HOVER_HIP_DEGREES: f32 = 8.0;
const HOVER_KNEE_DEGREES: f32 = 18.0;
const HOVER_LEG_DRIFT_DEGREES: f32 = 4.0;

/// Hovering, the arms hang this far out from the sides (degrees), elbows
/// soft (degrees).
const HOVER_ARMS_OUT_DEGREES: f32 = 16.0;
const HOVER_ELBOW_DEGREES: f32 = 22.0;

/// Moving, the arms sweep back by this much (degrees); at sprint-flying
/// speed by this much more.
const ARMS_BACK_DEGREES: f32 = 25.0;
const SPRINT_ARMS_BACK_DEGREES: f32 = 35.0;

/// Leaning in, the chest lifts back by this much of the lean and the head
/// by this much, so the body arches and the eyes stay ahead.
const CHEST_ARCH: f32 = 0.15;
const HEAD_LEVEL: f32 = 0.7;

/// Diving, the arms sweep back along the sides by this much (degrees) and a
/// little out (degrees), and the head lifts to see ahead (degrees).
const DIVE_ARMS_BACK_DEGREES: f32 = 25.0;
const DIVE_ARMS_OUT_DEGREES: f32 = 10.0;
const DIVE_HEAD_DEGREES: f32 = 15.0;

/// The launch: arms down and out (degrees), chest back and head up
/// (degrees).
const LAUNCH_ARMS_OUT_DEGREES: f32 = 28.0;
const LAUNCH_ARMS_BACK_DEGREES: f32 = 15.0;
const LAUNCH_CHEST_DEGREES: f32 = 10.0;
const LAUNCH_HEAD_DEGREES: f32 = 12.0;

/// The soar: one arm straight up overhead (degrees), the other a little
/// back (degrees), chest and head up (degrees).
const SOAR_FIST_DEGREES: f32 = 170.0;
const SOAR_OTHER_ARM_BACK_DEGREES: f32 = 15.0;
const SOAR_CHEST_DEGREES: f32 = 5.0;
const SOAR_HEAD_DEGREES: f32 = 15.0;

/// Clinging to a wall: the hand on it reaches forward (degrees) with a bent
/// elbow (degrees); the foot on it comes up (hip, degrees) with the knee
/// folded (degrees); the free arm swings back and out (degrees), the free
/// leg hangs (hip and knee, degrees); the back leans in and the head turns
/// away from the wall (degrees).
const CLING_HAND_DEGREES: f32 = 100.0;
const CLING_ELBOW_DEGREES: f32 = 35.0;
const CLING_HIP_DEGREES: f32 = 70.0;
const CLING_KNEE_DEGREES: f32 = 85.0;
const CLING_FREE_ARM_BACK_DEGREES: f32 = 30.0;
const CLING_FREE_ARM_OUT_DEGREES: f32 = 30.0;
const CLING_FREE_HIP_DEGREES: f32 = 10.0;
const CLING_FREE_KNEE_DEGREES: f32 = 25.0;
const CLING_LEAN_DEGREES: f32 = 10.0;
const CLING_HEAD_DEGREES: f32 = 25.0;

/// One side of the body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    /// The body's own left: `−x`, where the bones named `R` are.
    Left,
    /// The body's own right: `+x`, where the bones named `L` are.
    Right,
}

impl Side {
    /// The hip and knee on this side.
    fn leg(self) -> (Bone, Bone) {
        match self {
            Side::Left => (Bone::HipR, Bone::KneeR),
            Side::Right => (Bone::HipL, Bone::KneeL),
        }
    }

    /// The shoulder and elbow on this side.
    pub(super) fn arm(self) -> (Bone, Bone) {
        match self {
            Side::Left => (Bone::ShoulderR, Bone::ElbowR),
            Side::Right => (Bone::ShoulderL, Bone::ElbowL),
        }
    }

    /// The other side.
    pub(super) fn other(self) -> Self {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    /// Which way roll swings a limb on this side away from the body: `+x`
    /// is the right.
    pub(super) fn outward(self) -> f32 {
        match self {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }
}

/// The flying pose's state, carried in `Locomotion` between frames.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Flight {
    /// How much the body is flying, `0` to `1`. Scales the whole layer.
    pub(super) weight: f32,
    /// The direction and speed the body leans into: body-space velocity
    /// (`x` right, `y` forward) over flying speed, eased.
    pub(super) lean: Vec2,
    /// Vertical speed, blocks per second, positive up, eased.
    pub(super) vertical: f32,
    /// How much of the launch pose is showing, `0` to `1`.
    pub(super) launch: f32,
    /// Seconds the body has kept rising fast, for when the launch becomes a
    /// soar.
    pub(super) rising_for: f32,
    /// How much of the soar is showing, `0` to `1`.
    pub(super) soar: f32,
    /// How much of the dive is showing, `0` to `1`.
    pub(super) dive: f32,
    /// How much the body is clinging to a wall, `0` to `1`.
    pub(super) cling: f32,
    /// The side whose hand and foot are on the wall, while clinging.
    pub(super) cling_side: Option<Side>,
    /// Roll into a turn, in radians, positive leaning left.
    pub(super) bank: f32,
    /// Position in the hover's float, in radians.
    pub(super) hover: f32,
    /// The knee bent while moving, if one is.
    pub(super) knee: Option<Side>,
    /// How far that knee is bent in, `0` to `1`.
    pub(super) knee_weight: f32,
    /// Whether the body was moving last frame, to notice it starting.
    moving: bool,
    /// Decides whether to bend a knee, and which, and which hand takes a
    /// wall.
    rng: Random,
}

impl Flight {
    pub(super) fn needs_seed(&self) -> bool {
        self.rng.needs_seed()
    }

    pub(super) fn seeded(self, seed: u32) -> Self {
        Self {
            rng: Random::seeded(seed),
            ..self
        }
    }
}

/// One frame of flight, as `step_flight` needs it.
#[derive(Clone, Copy, Debug)]
pub(super) struct FlightFrame {
    pub(super) flying: bool,
    /// Horizontal velocity in body space, blocks per second: `x` right, `y`
    /// forward.
    pub(super) velocity: Vec2,
    /// Vertical speed, blocks per second, positive up.
    pub(super) climb: f32,
    /// How fast the body is turning, radians per second, positive left.
    pub(super) turn_rate: f32,
    /// How far below the feet the ground is, in blocks, if it's close
    /// enough to have been found.
    pub(super) ground_below: Option<f32>,
    /// Whether the last move ran into a wall.
    pub(super) against_wall: bool,
    pub(super) dt: f32,
}

/// The flying state after `frame`.
pub(super) fn step_flight(flight: Flight, frame: FlightFrame) -> Flight {
    let dt = frame.dt;
    let blend = |rate: f32| 1.0 - (-rate * dt).exp();
    let ease = |current: f32, target: f32, rate: f32| {
        let next = current + (target - current) * blend(rate);
        if target == 0.0 && next.abs() < 1e-3 {
            0.0
        } else {
            next
        }
    };
    let weight = ease(
        flight.weight,
        if frame.flying { 1.0 } else { 0.0 },
        config::FLY_BLEND_RATE,
    );
    let hover = (flight.hover + TAU / config::FLY_HOVER_SECONDS * dt) % TAU;
    if !frame.flying {
        return Flight {
            weight,
            hover,
            lean: flight.lean * (1.0 - blend(config::FLY_LEAN_RATE)),
            vertical: flight.vertical * (1.0 - blend(config::FLY_LEAN_RATE)),
            launch: ease(flight.launch, 0.0, LAUNCH_RELEASE_RATE),
            rising_for: 0.0,
            soar: ease(flight.soar, 0.0, config::FLY_BLEND_RATE),
            dive: ease(flight.dive, 0.0, config::FLY_BLEND_RATE),
            cling: ease(flight.cling, 0.0, CLING_RATE),
            bank: ease(flight.bank, 0.0, config::FLY_LEAN_RATE),
            knee_weight: ease(flight.knee_weight, 0.0, KNEE_RATE),
            knee: flight.knee.filter(|_| flight.knee_weight > 1e-3),
            moving: false,
            ..flight
        };
    }

    let max_lean = controls::SPRINT_MULTIPLIER;
    let target_lean = (frame.velocity / controls::FLY_SPEED).clamp_length_max(max_lean);
    let lean = flight.lean.lerp(target_lean, blend(config::FLY_LEAN_RATE));
    let vertical = flight
        .vertical
        .lerp(frame.climb, blend(config::FLY_LEAN_RATE));

    // Rising: the launch, and after long enough the soar.
    let rising = frame.climb > config::FLY_LAUNCH_SPEED * RISING_SHARE;
    let rising_for = if rising { flight.rising_for + dt } else { 0.0 };
    let soaring = rising_for > config::FLY_SOAR_AFTER_SECONDS;
    let soar = ease(
        flight.soar,
        if soaring { 1.0 } else { 0.0 },
        config::FLY_BLEND_RATE,
    );
    let launch_target = (frame.climb / config::FLY_LAUNCH_SPEED).clamp(0.0, 1.0) * (1.0 - soar);
    let launch = if launch_target > flight.launch {
        ease(flight.launch, launch_target, config::FLY_BLEND_RATE)
    } else {
        ease(flight.launch, launch_target, LAUNCH_RELEASE_RATE)
    };

    // Falling: the dive, given room for it and not up against a wall.
    let descent = (-frame.climb / config::FLY_DIVE_SPEED).clamp(0.0, 1.0);
    let room = frame.ground_below.map_or(1.0, |height| {
        smoothstep(
            config::FLY_DIVE_MIN_HEIGHT,
            config::FLY_DIVE_MIN_HEIGHT + DIVE_FADE_HEIGHT,
            height,
        )
    });
    let walled = if frame.against_wall { 0.0 } else { 1.0 };
    let dive = ease(flight.dive, descent * room * walled, config::FLY_BLEND_RATE);

    // Up against a wall: cling, with whichever hand chance picks.
    let (cling_side, rng) = match (frame.against_wall, flight.cling_side) {
        (true, None) => {
            let (pick, rng) = flight.rng.next();
            let side = if pick < 0.5 { Side::Left } else { Side::Right };
            (Some(side), rng)
        }
        (_, side) => (side, flight.rng),
    };
    let cling = ease(
        flight.cling,
        if frame.against_wall { 1.0 } else { 0.0 },
        CLING_RATE,
    );
    let cling_side = cling_side.filter(|_| frame.against_wall || cling > 0.0);

    let bank_limit = config::FLY_BANK_DEGREES.to_radians();
    let bank = ease(
        flight.bank,
        (frame.turn_rate * BANK_PER_TURN).clamp(-bank_limit, bank_limit),
        config::FLY_LEAN_RATE,
    );

    let moving = frame.velocity.length() > MOVING_SPEED;
    let (wanted, rng) = next_knee(Flight { rng, ..flight }, frame.velocity, moving);
    // Stopped, no knee is wanted: the bent one unbends, and is forgotten
    // once straight, so the next move rolls afresh.
    let wanted = wanted.filter(|_| moving);
    // Moving the bend to the other leg: fold the current knee away first,
    // and swap once it's nearly straight, so the bend never jumps across.
    let swapping = matches!((flight.knee, wanted), (Some(now), Some(next)) if now != next);
    let knee_weight = ease(
        flight.knee_weight,
        if moving && wanted.is_some() && !swapping {
            1.0
        } else {
            0.0
        },
        KNEE_RATE,
    );
    let knee = if swapping && knee_weight > KNEE_SWAP_BELOW {
        flight.knee
    } else if wanted.is_some() {
        wanted
    } else {
        flight.knee.filter(|_| knee_weight > 0.0)
    };

    Flight {
        weight,
        lean,
        vertical,
        launch,
        rising_for,
        soar,
        dive,
        cling,
        cling_side,
        bank,
        hover,
        knee,
        knee_weight,
        moving,
        rng,
    }
}

/// Which knee is bent after this frame. Starting to move rolls for one; a
/// clear swing to the other side moves it across; otherwise it stays.
fn next_knee(flight: Flight, velocity: Vec2, moving: bool) -> (Option<Side>, Random) {
    let sideways = velocity.x.abs() > velocity.y.abs() * 0.5;
    let toward = if velocity.x < 0.0 {
        Side::Left
    } else {
        Side::Right
    };
    if moving && !flight.moving {
        let (roll, rng) = flight.rng.next();
        if roll >= config::FLY_KNEE_CHANCE {
            return (None, rng);
        }
        if sideways {
            return (Some(toward), rng);
        }
        let (pick, rng) = rng.next();
        let side = if pick < 0.5 { Side::Left } else { Side::Right };
        return (Some(side), rng);
    }
    match flight.knee {
        Some(side) if moving && sideways && side != toward => (Some(toward), flight.rng),
        knee => (knee, flight.rng),
    }
}

/// How far the body tips from upright, in radians, to point head-first along
/// a path `horizontal` blocks per second across and `descent` down: a
/// quarter turn flying level, a half turn — head down — falling straight.
fn path_tilt(horizontal: f32, descent: f32) -> f32 {
    FRAC_PI_2 + descent.max(0.0).atan2(horizontal.max(1e-3))
}

/// Adds the flying pose to `pose`, scaled by how much the body is flying.
pub(super) fn flight_pose(pose: &mut Pose, flight: &Flight) {
    let weight = flight.weight;
    if weight == 0.0 {
        return;
    }
    let deg = |degrees: f32| degrees.to_radians() * weight;
    let speed = flight.lean.length();
    // `moving` is 0 hovering, 1 at flying speed; `sprint` adds 0 to 1 more
    // between flying and sprint-flying speed.
    let moving = speed.min(1.0);
    let sprint = ((speed - 1.0) / (controls::SPRINT_MULTIPLIER - 1.0)).clamp(0.0, 1.0);
    let direction = flight.lean.normalize_or_zero();
    let lean = config::FLY_LEAN_DEGREES.to_radians() * moving
        + (config::FLY_SPRINT_LEAN_DEGREES - config::FLY_LEAN_DEGREES).to_radians() * sprint;
    let dive = flight.dive;
    let soar = flight.soar;
    let cling = flight.cling;

    // The whole body tips about the chest: into the travel direction by the
    // lean, and in a dive further, head-first along its path. Tip the
    // pelvis, the root, and move it so the chest stays put.
    let tilt = lean.lerp(
        path_tilt(speed * controls::FLY_SPEED, -flight.vertical),
        dive,
    );
    let heading = if direction == Vec2::ZERO {
        Vec2::Y
    } else {
        direction
    };
    let tip = Vec3::new(-tilt * heading.y, 0.0, -tilt * heading.x + flight.bank) * weight;
    pose.add(Bone::Pelvis, tip);
    let rotation = Quat::from_rotation_x(tip.x) * Quat::from_rotation_z(tip.z);
    let chest = Vec3::Y * CHEST_ABOVE_PELVIS;
    pose.pelvis_shift += chest - rotation * chest;
    // Arched a touch, eyes kept on where it's going.
    pose.pitch(Bone::Chest, lean * CHEST_ARCH * weight);
    pose.pitch(Bone::Head, lean * direction.y * HEAD_LEVEL * weight);

    // Legs: loose and drifting hovering; straight and together moving,
    // diving, soaring, or held against a wall.
    let drift = flight.hover.sin();
    let hovering = (1.0 - moving) * (1.0 - dive) * (1.0 - soar) * (1.0 - cling);
    for (hip, knee, sign) in [
        (Bone::HipL, Bone::KneeL, 1.0),
        (Bone::HipR, Bone::KneeR, -1.0),
    ] {
        pose.pitch(
            hip,
            deg(HOVER_HIP_DEGREES + HOVER_LEG_DRIFT_DEGREES * drift * sign) * hovering,
        );
        pose.pitch(knee, -deg(HOVER_KNEE_DEGREES) * hovering);
    }
    if let Some(side) = flight.knee {
        let (hip, knee) = side.leg();
        // Diving, soaring or clinging all draw the legs into their own
        // shapes, so they mostly straighten this knee.
        let other_poses = (dive + soar + cling).min(1.0);
        let bend = deg(config::FLY_KNEE_DEGREES) * flight.knee_weight * (1.0 - 0.8 * other_poses);
        pose.pitch(hip, bend * 0.55);
        pose.pitch(knee, -bend);
    }

    // Arms: a little out hovering, swept back moving, further back flat out;
    // diving, swept back along the sides.
    let out = deg(HOVER_ARMS_OUT_DEGREES) * hovering + deg(DIVE_ARMS_OUT_DEGREES) * dive;
    let back = (deg(ARMS_BACK_DEGREES) * moving + deg(SPRINT_ARMS_BACK_DEGREES) * sprint)
        * (1.0 - dive)
        + deg(DIVE_ARMS_BACK_DEGREES) * dive;
    let free = (1.0 - soar) * (1.0 - cling);
    pose.add(Bone::ShoulderL, Vec3::new(-back, 0.0, out) * free);
    pose.add(Bone::ShoulderR, Vec3::new(-back, 0.0, -out) * free);
    let elbows = deg(HOVER_ELBOW_DEGREES) * (1.0 - dive) * free;
    pose.pitch(Bone::ElbowL, elbows);
    pose.pitch(Bone::ElbowR, elbows);
    pose.pitch(Bone::Head, deg(DIVE_HEAD_DEGREES) * dive);

    launch_pose(pose, flight);
    soar_pose(pose, flight);
    cling_pose(pose, flight);

    // Floating gently up and down, hovering.
    pose.pelvis_lift += config::FLY_HOVER_BOB * flight.hover.sin() * hovering * weight;
}

/// Rising fast: one knee pulled up high — on the bent side if there is one,
/// else the left — arms down and out, chest and head up.
fn launch_pose(pose: &mut Pose, flight: &Flight) {
    let launch = flight.launch * flight.weight;
    if launch == 0.0 {
        return;
    }
    let (hip, knee) = flight.knee.unwrap_or(Side::Left).leg();
    let bend = config::FLY_LAUNCH_KNEE_DEGREES.to_radians() * launch;
    pose.pitch(hip, bend * 0.6);
    pose.pitch(knee, -bend);
    let arms_out = LAUNCH_ARMS_OUT_DEGREES.to_radians() * launch;
    let arms_back = LAUNCH_ARMS_BACK_DEGREES.to_radians() * launch;
    pose.add(Bone::ShoulderL, Vec3::new(-arms_back, 0.0, arms_out));
    pose.add(Bone::ShoulderR, Vec3::new(-arms_back, 0.0, -arms_out));
    pose.pitch(Bone::Chest, LAUNCH_CHEST_DEGREES.to_radians() * launch);
    pose.pitch(Bone::Head, LAUNCH_HEAD_DEGREES.to_radians() * launch);
}

/// Rising for a while: straight up like an arrow, legs together, one fist
/// overhead — the bent-knee side's arm if a knee was bent, else the right —
/// the other arm a little back.
fn soar_pose(pose: &mut Pose, flight: &Flight) {
    let soar = flight.soar * flight.weight;
    if soar == 0.0 {
        return;
    }
    let side = flight.knee.unwrap_or(Side::Right);
    let (fist, _) = side.arm();
    let (other, _) = side.other().arm();
    pose.pitch(fist, SOAR_FIST_DEGREES.to_radians() * soar);
    pose.pitch(other, -SOAR_OTHER_ARM_BACK_DEGREES.to_radians() * soar);
    pose.pitch(Bone::Chest, SOAR_CHEST_DEGREES.to_radians() * soar);
    pose.pitch(Bone::Head, SOAR_HEAD_DEGREES.to_radians() * soar);
}

/// Up against a wall: one hand flat on it and one foot planted on it, the
/// free arm and leg loose, leaning in, looking back over the free shoulder.
fn cling_pose(pose: &mut Pose, flight: &Flight) {
    let cling = flight.cling * flight.weight;
    let Some(side) = flight.cling_side else {
        return;
    };
    if cling == 0.0 {
        return;
    }
    let deg = |degrees: f32| degrees.to_radians() * cling;
    let free = side.other();
    let (hand, elbow) = side.arm();
    let (hip, knee) = side.leg();
    let (free_hand, free_elbow) = free.arm();
    let (free_hip, free_knee) = free.leg();
    pose.pitch(hand, deg(CLING_HAND_DEGREES));
    pose.pitch(elbow, deg(CLING_ELBOW_DEGREES));
    pose.pitch(hip, deg(CLING_HIP_DEGREES));
    pose.pitch(knee, -deg(CLING_KNEE_DEGREES));
    pose.add(
        free_hand,
        Vec3::new(
            -deg(CLING_FREE_ARM_BACK_DEGREES),
            0.0,
            deg(CLING_FREE_ARM_OUT_DEGREES) * free.outward(),
        ),
    );
    pose.pitch(free_elbow, deg(HOVER_ELBOW_DEGREES));
    pose.pitch(free_hip, -deg(CLING_FREE_HIP_DEGREES));
    pose.pitch(free_knee, -deg(CLING_FREE_KNEE_DEGREES));
    pose.pitch(Bone::Spine, -deg(CLING_LEAN_DEGREES));
    // Turning toward the free side: positive yaw is to the left.
    pose.add(
        Bone::Head,
        Vec3::Y * deg(CLING_HEAD_DEGREES) * -free.outward(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at 60 FPS.
    const DT: f32 = 1.0 / 60.0;

    fn flying(velocity: Vec2) -> FlightFrame {
        FlightFrame {
            flying: true,
            velocity,
            climb: 0.0,
            turn_rate: 0.0,
            ground_below: None,
            against_wall: false,
            dt: DT,
        }
    }

    fn run_for(flight: Flight, frame: FlightFrame, seconds: f32) -> Flight {
        (0..(seconds / DT) as u32).fold(flight, |flight, _| step_flight(flight, frame))
    }

    fn seeded(seed: u32) -> Flight {
        Flight::default().seeded(seed)
    }

    fn posed(flight: &Flight) -> Pose {
        let mut pose = Pose::rest();
        flight_pose(&mut pose, flight);
        pose
    }

    /// Where the feet end up relative to the pelvis's rest position, for the
    /// pelvis's rotation and shift in `pose`.
    fn feet(pose: &Pose) -> Vec3 {
        pose.rotation(Bone::Pelvis) * Vec3::NEG_Y * 0.75 + pose.pelvis_shift
    }

    #[test]
    fn taking_off_brings_the_flying_pose_in_and_landing_lets_it_go() {
        let up = run_for(seeded(1), flying(Vec2::ZERO), 2.0);
        assert!(up.weight > 0.99);
        let down = run_for(
            up,
            FlightFrame {
                flying: false,
                ..flying(Vec2::ZERO)
            },
            2.0,
        );
        assert_eq!(down.weight, 0.0);
    }

    #[test]
    fn the_body_leans_further_the_faster_it_flies() {
        let cruising = run_for(seeded(1), flying(Vec2::Y * controls::FLY_SPEED), 3.0);
        let sprinting = run_for(
            seeded(1),
            flying(Vec2::Y * controls::FLY_SPEED * controls::SPRINT_MULTIPLIER),
            3.0,
        );
        assert!(sprinting.lean.length() > cruising.lean.length());
        assert!(cruising.lean.y > 0.9);
    }

    #[test]
    fn leaning_forward_pivots_at_the_chest() {
        let pose = posed(&Flight {
            weight: 1.0,
            lean: Vec2::Y,
            ..Flight::default()
        });
        // The chest point, carried by the pelvis's rotation and shift, ends
        // up where it was.
        let chest = Vec3::Y * CHEST_ABOVE_PELVIS;
        let moved = pose.rotation(Bone::Pelvis) * chest + pose.pelvis_shift;
        assert!(moved.distance(chest) < 1e-4, "{moved}");
        // And the feet swing back: the body tips forward.
        assert!(feet(&pose).z > 0.0);
    }

    #[test]
    fn moving_sideways_can_only_bend_the_knee_on_that_side() {
        for seed in 1..40 {
            let left = run_for(seeded(seed), flying(Vec2::NEG_X * controls::FLY_SPEED), 1.0);
            assert!(
                left.knee.is_none() || left.knee == Some(Side::Left),
                "{seed}"
            );
            let right = run_for(seeded(seed), flying(Vec2::X * controls::FLY_SPEED), 1.0);
            assert!(
                right.knee.is_none() || right.knee == Some(Side::Right),
                "{seed}"
            );
        }
    }

    #[test]
    fn a_bent_knee_happens_some_of_the_time_not_every_time() {
        let bent = (1..200)
            .filter(|&seed| {
                run_for(seeded(seed), flying(Vec2::Y * controls::FLY_SPEED), 0.5)
                    .knee
                    .is_some()
            })
            .count();
        assert!((40..160).contains(&bent), "{bent} of 199");
    }

    #[test]
    fn stopping_straightens_the_knee() {
        let seed = (1..200)
            .find(|&seed| {
                run_for(seeded(seed), flying(Vec2::Y * controls::FLY_SPEED), 0.5)
                    .knee
                    .is_some()
            })
            .expect("some seed bends a knee");
        let moving = run_for(seeded(seed), flying(Vec2::Y * controls::FLY_SPEED), 1.0);
        let stopped = run_for(moving, flying(Vec2::ZERO), 2.0);
        assert_eq!(stopped.knee_weight, 0.0);
        assert!(stopped.knee.is_none());
    }

    #[test]
    fn switching_sides_folds_the_knee_away_before_bending_the_other() {
        let seed = (1..400)
            .find(|&seed| {
                run_for(seeded(seed), flying(Vec2::NEG_X * controls::FLY_SPEED), 0.5).knee
                    == Some(Side::Left)
            })
            .expect("some seed bends the left knee going left");
        let mut flight = run_for(seeded(seed), flying(Vec2::NEG_X * controls::FLY_SPEED), 1.0);
        assert!(flight.knee_weight > 0.9);
        // Now head right: the left knee must fade before the right one shows.
        let mut swapped_at = None;
        for frame in 0..120 {
            let before = flight;
            flight = step_flight(flight, flying(Vec2::X * controls::FLY_SPEED));
            if before.knee == Some(Side::Left) && flight.knee == Some(Side::Right) {
                assert!(
                    before.knee_weight <= KNEE_SWAP_BELOW + 0.05,
                    "swapped at {}",
                    before.knee_weight
                );
                swapped_at = Some(frame);
            }
        }
        assert!(swapped_at.is_some(), "never swapped");
        assert_eq!(flight.knee, Some(Side::Right));
        assert!(flight.knee_weight > 0.9);
    }

    #[test]
    fn rising_fast_strikes_the_launch_pose_and_it_lets_go_after() {
        let rising = run_for(
            seeded(1),
            FlightFrame {
                climb: controls::FLY_SPEED,
                ..flying(Vec2::ZERO)
            },
            1.0,
        );
        assert!(rising.launch > 0.9, "{}", rising.launch);
        assert_eq!(rising.soar, 0.0);
        let hovering = run_for(rising, flying(Vec2::ZERO), 4.0);
        assert!(hovering.launch < 0.01, "{}", hovering.launch);
    }

    #[test]
    fn rising_long_enough_turns_the_launch_into_a_soar() {
        let rising = FlightFrame {
            climb: controls::FLY_SPEED,
            ..flying(Vec2::ZERO)
        };
        let soaring = run_for(seeded(1), rising, config::FLY_SOAR_AFTER_SECONDS + 1.5);
        assert!(soaring.soar > 0.95, "{}", soaring.soar);
        assert!(soaring.launch < 0.1, "{}", soaring.launch);
        // One fist straight up overhead.
        let pose = posed(&soaring);
        let fist = pose.rotation(Bone::ShoulderL) * Vec3::NEG_Y;
        assert!(fist.y > 0.9, "{fist}");
    }

    #[test]
    fn diving_straight_down_points_the_body_head_down_arms_back() {
        let diving = run_for(
            seeded(1),
            FlightFrame {
                climb: -controls::FLY_SPEED,
                ..flying(Vec2::ZERO)
            },
            1.5,
        );
        assert!(diving.dive > 0.95, "{}", diving.dive);
        let pose = posed(&diving);
        // Head-down: the feet are above the pelvis's rest position.
        assert!(feet(&pose).y > 0.5, "{}", feet(&pose));
        // The arms point back along the body toward the feet — not overhead.
        let arm = pose.rotation(Bone::ShoulderL).to_axis_angle().1;
        assert!(arm < 1.0, "{arm}");
        let level = run_for(diving, flying(Vec2::ZERO), 2.0);
        assert_eq!(level.dive, 0.0);
    }

    #[test]
    fn a_dive_points_along_its_path() {
        // Level: a quarter turn. Straight down: a half turn. Both at 45°
        // down: in between.
        assert!((path_tilt(12.0, 0.0) - FRAC_PI_2).abs() < 1e-3);
        assert!((path_tilt(0.0, 12.0) - TAU / 2.0).abs() < 1e-3);
        assert!((path_tilt(12.0, 12.0) - 3.0 * TAU / 8.0).abs() < 1e-3);
    }

    #[test]
    fn there_is_no_dive_close_to_the_ground() {
        let low = run_for(
            seeded(1),
            FlightFrame {
                climb: -controls::FLY_SPEED,
                ground_below: Some(config::FLY_DIVE_MIN_HEIGHT - 0.5),
                ..flying(Vec2::ZERO)
            },
            1.5,
        );
        assert_eq!(low.dive, 0.0);
        let high = run_for(
            seeded(1),
            FlightFrame {
                climb: -controls::FLY_SPEED,
                ground_below: Some(config::FLY_DIVE_MIN_HEIGHT + DIVE_FADE_HEIGHT + 5.0),
                ..flying(Vec2::ZERO)
            },
            1.5,
        );
        assert!(high.dive > 0.95);
    }

    #[test]
    fn flying_into_a_wall_clings_with_one_hand_and_one_foot() {
        let against = FlightFrame {
            against_wall: true,
            ..flying(Vec2::ZERO)
        };
        let clinging = run_for(seeded(5), against, 1.0);
        assert!(clinging.cling > 0.95);
        let side = clinging.cling_side.expect("a hand on the wall");
        let pose = posed(&clinging);
        let (hand, _) = side.arm();
        let (free_hand, _) = side.other().arm();
        let (hip, _) = side.leg();
        assert!(pose.rotation(hand).to_axis_angle().1 > 1.2);
        assert!(pose.rotation(free_hand).to_axis_angle().1 < 1.0);
        assert!(pose.rotation(hip).to_axis_angle().1 > 0.9);

        let away = run_for(clinging, flying(Vec2::ZERO), 1.5);
        assert_eq!(away.cling, 0.0);
        assert!(away.cling_side.is_none());
    }

    #[test]
    fn turning_banks_into_the_turn_within_the_limit() {
        let turning = run_for(
            seeded(1),
            FlightFrame {
                turn_rate: 20.0,
                ..flying(Vec2::Y * controls::FLY_SPEED)
            },
            3.0,
        );
        assert!(turning.bank > 0.0);
        assert!(turning.bank <= config::FLY_BANK_DEGREES.to_radians() + 1e-5);
    }

    #[test]
    fn hovering_floats_up_and_down() {
        let up = Flight {
            weight: 1.0,
            hover: TAU / 4.0,
            ..Flight::default()
        };
        let down = Flight {
            hover: 3.0 * TAU / 4.0,
            ..up
        };
        assert!(posed(&up).pelvis_lift > 0.0 && posed(&down).pelvis_lift < 0.0);
    }

    #[test]
    fn not_flying_adds_nothing() {
        assert_eq!(posed(&Flight::default()), Pose::rest());
    }
}
