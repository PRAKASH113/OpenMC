//! What the body does standing still: it breathes, and now and then it does
//! something — stretches its back, taps a foot, looks at a hand or a foot,
//! brushes off a shoulder, shrugs, sways, or waves.
//!
//! Actions are kept occasional on purpose. After standing still for a random
//! [`config::IDLE_MIN_SECONDS`] to [`config::IDLE_MAX_SECONDS`], an action
//! plays only with chance [`config::IDLE_ACTION_CHANCE`] (otherwise it waits
//! again), and never the same one twice in a row. Moving fades the whole
//! idle layer out, and a half-played action with it.
//!
//! [`step_idle`] and [`idle_pose`] are plain functions, tested below without
//! an `App`. The randomness is a seeded [`Random`] carried in [`Idle`], so a
//! given seed always plays out the same way in a test.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::pose::Pose;
use super::random::Random;
use crate::config::player as config;
use crate::player::rig::Bone;

/// How quickly the idle layer fades in once the body stands still, per
/// second. Slow, so breathing doesn't start with a jolt.
const FADE_IN_RATE: f32 = 2.0;

/// How quickly the idle layer fades out once the body moves, per second.
/// Fast, so an action never drags into a walk.
const FADE_OUT_RATE: f32 = 12.0;

/// How long an action takes to ease in, and to ease back out, in seconds.
const ACTION_RAMP: f32 = 0.4;

/// Breathing lifts the arms out from the body by this much of the chest's
/// rise, so the shoulders seem to rise with it.
const BREATH_ARMS: f32 = 0.5;

/// Something the body does now and then, standing still.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum IdleAction {
    /// Taps a foot a few times.
    FootTap,
    /// Raises both arms overhead, arches back, and twists to crack it.
    BackStretch,
    /// Brings a hand up and looks it over.
    LookAtHand,
    /// Lifts a foot forward and looks down at it.
    LookAtFoot,
    /// Reaches across and brushes the dust off the other shoulder.
    BrushShoulder,
    /// Shrugs, forearms out, head tilted.
    Shrug,
    /// Sways side to side with the head tilted: a cute one.
    Sway,
    /// Raises an arm and waves: a cute one.
    Wave,
}

impl IdleAction {
    const ALL: [IdleAction; 8] = [
        IdleAction::FootTap,
        IdleAction::BackStretch,
        IdleAction::LookAtHand,
        IdleAction::LookAtFoot,
        IdleAction::BrushShoulder,
        IdleAction::Shrug,
        IdleAction::Sway,
        IdleAction::Wave,
    ];

    /// How long the action plays, ramps included, in seconds.
    fn duration(self) -> f32 {
        match self {
            IdleAction::FootTap => 2.6,
            IdleAction::BackStretch => 3.0,
            IdleAction::LookAtHand => 2.8,
            IdleAction::LookAtFoot => 2.8,
            IdleAction::BrushShoulder => 2.4,
            IdleAction::Shrug => 1.8,
            IdleAction::Sway => 3.2,
            IdleAction::Wave => 2.6,
        }
    }
}

/// An idle action part-way through.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Playing {
    pub(super) action: IdleAction,
    /// Seconds since it started.
    pub(super) elapsed: f32,
}

/// The idle layer's state, carried in `Locomotion` between frames.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Idle {
    /// How much the body is idling, `0` to `1`: eases in standing still,
    /// out when moving. Scales the whole idle layer.
    pub(super) weight: f32,
    /// Position in the breath, in radians.
    pub(super) breath: f32,
    /// The action playing, if any.
    pub(super) playing: Option<Playing>,
    /// Seconds stood still since the last action, or the last roll.
    still_for: f32,
    /// Seconds to stand still before the next roll for an action.
    wait: f32,
    /// The last action played, so the next is different.
    last: Option<IdleAction>,
    /// Picks actions and waits.
    rng: Random,
}

impl Default for Idle {
    fn default() -> Self {
        Self {
            weight: 0.0,
            breath: 0.0,
            playing: None,
            still_for: 0.0,
            wait: config::IDLE_MIN_SECONDS,
            last: None,
            rng: Random::default(),
        }
    }
}

impl Idle {
    /// Whether the random generator still needs a seed.
    pub(super) fn needs_seed(&self) -> bool {
        self.rng.needs_seed()
    }

    /// This state with its random generator seeded from `seed`.
    pub(super) fn seeded(self, seed: u32) -> Self {
        Self {
            rng: Random::seeded(seed),
            ..self
        }
    }

    /// A random number from `0` up to (not including) `1`, and the state
    /// moved on past it.
    fn random(self) -> (f32, Self) {
        let (value, rng) = self.rng.next();
        (value, Self { rng, ..self })
    }
}

/// The idle layer after `dt` seconds, given whether the body is standing
/// `still` (on the ground, not moving, not turning, not landing).
pub(super) fn step_idle(idle: Idle, still: bool, dt: f32) -> Idle {
    let rate = if still { FADE_IN_RATE } else { FADE_OUT_RATE };
    let target = if still { 1.0 } else { 0.0 };
    let mut weight = idle.weight + (target - idle.weight) * (1.0 - (-rate * dt).exp());
    if !still && weight < 1e-3 {
        weight = 0.0;
    }
    let breath = (idle.breath + TAU / config::BREATH_SECONDS * dt) % TAU;
    let idle = Idle {
        weight,
        breath,
        ..idle
    };

    if let Some(playing) = idle.playing {
        let elapsed = playing.elapsed + dt;
        let over = elapsed >= playing.action.duration() || (!still && weight == 0.0);
        return Idle {
            playing: (!over).then_some(Playing { elapsed, ..playing }),
            still_for: 0.0,
            ..idle
        };
    }
    if !still {
        return Idle {
            still_for: 0.0,
            ..idle
        };
    }

    let still_for = idle.still_for + dt;
    if still_for < idle.wait {
        return Idle { still_for, ..idle };
    }
    // The wait is up: roll for an action, and for how long the next wait is.
    let (roll, idle) = idle.random();
    let (pick, idle) = idle.random();
    let (next_wait, idle) = idle.random();
    let wait = config::IDLE_MIN_SECONDS.lerp(config::IDLE_MAX_SECONDS, next_wait);
    let playing = (roll < config::IDLE_ACTION_CHANCE).then(|| Playing {
        action: pick_action(pick, idle.last),
        elapsed: 0.0,
    });
    Idle {
        playing,
        last: playing.map(|playing| playing.action).or(idle.last),
        still_for: 0.0,
        wait,
        ..idle
    }
}

/// An action chosen by `pick` (`0` to `1`) from all of them except `last`.
fn pick_action(pick: f32, last: Option<IdleAction>) -> IdleAction {
    let choices: Vec<IdleAction> = IdleAction::ALL
        .into_iter()
        .filter(|&action| Some(action) != last)
        .collect();
    let index = ((pick * choices.len() as f32) as usize).min(choices.len() - 1);
    choices[index]
}

/// How much an action is showing at `elapsed` seconds into `duration`: eases
/// in over [`ACTION_RAMP`], holds, and eases out to nothing by the end.
fn envelope(elapsed: f32, duration: f32) -> f32 {
    let ease = |t: f32| {
        let t = (t / ACTION_RAMP).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    ease(elapsed) * ease(duration - elapsed)
}

/// Adds breathing and any idle action to `pose`, scaled by how much the body
/// is idling.
pub(super) fn idle_pose(pose: &mut Pose, idle: &Idle) {
    let weight = idle.weight;
    if weight == 0.0 {
        return;
    }

    // Breathing: the chest rises and tips back a touch, the head stays
    // level, the arms lift out a little.
    let breath = config::BREATH_DEGREES.to_radians() * idle.breath.sin() * weight;
    pose.pitch(Bone::Chest, breath);
    pose.pitch(Bone::Head, -breath);
    pose.add(Bone::ShoulderL, Vec3::Z * breath * BREATH_ARMS);
    pose.add(Bone::ShoulderR, -Vec3::Z * breath * BREATH_ARMS);

    if let Some(playing) = idle.playing {
        let amount = envelope(playing.elapsed, playing.action.duration()) * weight;
        if amount > 0.0 {
            action_pose(pose, playing.action, playing.elapsed, amount);
        }
    }
}

/// Adds `action` at `t` seconds in, at strength `amount`.
///
/// Angles follow `pose`'s conventions: pitch `x` swings a hanging limb
/// forward and tips an upright one back, yaw `y` turns left, roll `z` swings
/// a hanging limb toward `+x`. The `L` limbs are on the `+x` side.
fn action_pose(pose: &mut Pose, action: IdleAction, t: f32, amount: f32) {
    let deg = |degrees: f32| degrees.to_radians() * amount;
    let wave = |hertz: f32| (t * TAU * hertz).sin();
    match action {
        IdleAction::FootTap => {
            // The −x foot taps out a beat, the head nodding along.
            let tap = wave(2.5).max(0.0);
            pose.pitch(Bone::HipR, deg(8.0) * tap);
            pose.pitch(Bone::KneeR, -deg(22.0) * tap);
            pose.pitch(Bone::Head, -deg(4.0) * tap);
        }
        IdleAction::BackStretch => {
            // Arms up overhead and the back arched, then a twist each way
            // in the middle of it.
            pose.pitch(Bone::ShoulderL, deg(160.0));
            pose.pitch(Bone::ShoulderR, deg(160.0));
            pose.pitch(Bone::ElbowL, deg(20.0));
            pose.pitch(Bone::ElbowR, deg(20.0));
            pose.pitch(Bone::Spine, deg(10.0));
            pose.pitch(Bone::Chest, deg(8.0));
            pose.pitch(Bone::Head, deg(10.0));
            let twisting = ((t - 1.0) / 1.4).clamp(0.0, 1.0);
            pose.add(Bone::Chest, Vec3::Y * deg(18.0) * (twisting * TAU).sin());
        }
        IdleAction::LookAtHand => {
            // The +x hand comes up in front, turned over slowly while the
            // head looks down at it.
            pose.pitch(Bone::ShoulderL, deg(65.0));
            pose.add(Bone::ShoulderL, -Vec3::Z * deg(15.0));
            pose.pitch(Bone::ElbowL, deg(95.0));
            pose.add(Bone::ElbowL, Vec3::Z * deg(10.0) * wave(0.8));
            pose.add(Bone::Head, Vec3::new(-deg(15.0), -deg(25.0), 0.0));
        }
        IdleAction::LookAtFoot => {
            // The −x foot lifts forward and wiggles; the body leans over to
            // look at it.
            pose.pitch(Bone::HipR, deg(30.0));
            pose.pitch(Bone::KneeR, -deg(30.0));
            pose.add(Bone::HipR, Vec3::Z * deg(5.0) * wave(1.5));
            pose.pitch(Bone::Spine, -deg(15.0));
            pose.add(Bone::Head, Vec3::new(-deg(30.0), deg(15.0), 0.0));
        }
        IdleAction::BrushShoulder => {
            // The −x hand reaches across to the +x shoulder and brushes it a
            // few times; the head turns to watch.
            pose.pitch(Bone::ShoulderR, deg(95.0));
            pose.add(Bone::ShoulderR, Vec3::Z * deg(35.0));
            pose.pitch(Bone::ElbowR, deg(105.0) + deg(15.0) * wave(3.0));
            pose.add(Bone::Chest, -Vec3::Y * deg(8.0));
            pose.add(Bone::Head, Vec3::new(-deg(10.0), -deg(25.0), 0.0));
        }
        IdleAction::Shrug => {
            // Arms out from the sides, forearms forward, head tilted.
            pose.add(Bone::ShoulderL, Vec3::Z * deg(20.0));
            pose.add(Bone::ShoulderR, -Vec3::Z * deg(20.0));
            pose.pitch(Bone::ElbowL, deg(75.0));
            pose.pitch(Bone::ElbowR, deg(75.0));
            pose.pitch(Bone::Chest, deg(4.0));
            pose.add(Bone::Head, Vec3::Z * deg(10.0));
        }
        IdleAction::Sway => {
            // The whole body rocks side to side, the legs kept upright and
            // the head tilting the other way.
            let sway = wave(0.9);
            pose.add(Bone::Pelvis, Vec3::Z * deg(4.0) * sway);
            pose.add(Bone::HipL, -Vec3::Z * deg(4.0) * sway);
            pose.add(Bone::HipR, -Vec3::Z * deg(4.0) * sway);
            pose.add(Bone::Chest, -Vec3::Z * deg(3.0) * sway);
            pose.add(Bone::Head, Vec3::Z * deg(10.0) * sway);
            pose.add(Bone::ShoulderL, Vec3::Z * deg(6.0) * sway);
            pose.add(Bone::ShoulderR, Vec3::Z * deg(6.0) * sway);
        }
        IdleAction::Wave => {
            // The −x arm goes up and out to the side and the hand waves.
            pose.add(Bone::ShoulderR, -Vec3::Z * deg(140.0));
            pose.pitch(Bone::ElbowR, deg(30.0));
            pose.add(Bone::ElbowR, -Vec3::Z * deg(25.0) * wave(2.2));
            pose.add(Bone::Head, Vec3::new(0.0, deg(10.0), -deg(8.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at 60 FPS.
    const DT: f32 = 1.0 / 60.0;

    fn run_for(idle: Idle, still: bool, seconds: f32) -> Idle {
        let frames = (seconds / DT) as u32;
        (0..frames).fold(idle, |idle, _| step_idle(idle, still, DT))
    }

    fn seeded(seed: u32) -> Idle {
        Idle::default().seeded(seed)
    }

    #[test]
    fn standing_still_fades_the_idle_layer_in_and_moving_fades_it_out() {
        let standing = run_for(seeded(7), true, 3.0);
        assert!(standing.weight > 0.99, "{}", standing.weight);
        let moving = run_for(standing, false, 1.0);
        assert_eq!(moving.weight, 0.0);
    }

    #[test]
    fn nothing_plays_before_the_shortest_wait() {
        let idle = run_for(seeded(7), true, config::IDLE_MIN_SECONDS - 0.5);
        assert!(idle.playing.is_none());
    }

    #[test]
    fn standing_long_enough_plays_something_eventually() {
        // Several waits in a row: with a 60% chance each, a few seeds would
        // have to be very unlucky to play nothing at all.
        let played = (1..=10).any(|seed| {
            let mut idle = seeded(seed);
            (0..(120.0 / DT) as u32).any(|_| {
                idle = step_idle(idle, true, DT);
                idle.playing.is_some()
            })
        });
        assert!(played);
    }

    #[test]
    fn the_same_action_never_plays_twice_in_a_row() {
        for last in IdleAction::ALL {
            for step in 0..20 {
                let pick = step as f32 / 20.0;
                assert_ne!(pick_action(pick, Some(last)), last);
            }
        }
    }

    #[test]
    fn every_action_is_reachable() {
        for (index, action) in IdleAction::ALL.into_iter().enumerate() {
            let pick = (index as f32 + 0.5) / IdleAction::ALL.len() as f32;
            assert_eq!(pick_action(pick, None), action);
        }
    }

    #[test]
    fn an_action_ends_on_its_own() {
        let playing = Idle {
            weight: 1.0,
            playing: Some(Playing {
                action: IdleAction::Shrug,
                elapsed: 0.0,
            }),
            ..seeded(3)
        };
        let after = run_for(playing, true, IdleAction::Shrug.duration() + 0.1);
        assert!(after.playing.is_none());
    }

    #[test]
    fn moving_cancels_an_action_once_it_has_faded_out() {
        let playing = Idle {
            weight: 1.0,
            playing: Some(Playing {
                action: IdleAction::BackStretch,
                elapsed: 0.5,
            }),
            ..seeded(3)
        };
        let moved = run_for(playing, false, 1.0);
        assert!(moved.playing.is_none());
        assert_eq!(moved.weight, 0.0);
    }

    #[test]
    fn an_action_eases_in_and_out_to_nothing() {
        for action in IdleAction::ALL {
            let duration = action.duration();
            assert_eq!(envelope(0.0, duration), 0.0);
            assert_eq!(envelope(duration, duration), 0.0);
            assert!((envelope(duration / 2.0, duration) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn breathing_moves_the_chest_while_idling_and_nothing_while_moving() {
        let breathing = Idle {
            weight: 1.0,
            breath: TAU / 4.0,
            ..Idle::default()
        };
        let mut pose = Pose::rest();
        idle_pose(&mut pose, &breathing);
        assert!(pose.rotation(Bone::Chest).angle_between(Quat::IDENTITY) > 0.01);

        let moving = Idle {
            weight: 0.0,
            ..breathing
        };
        let mut still = Pose::rest();
        idle_pose(&mut still, &moving);
        assert_eq!(still, Pose::rest());
    }

    #[test]
    fn every_action_moves_the_body_mid_way() {
        for action in IdleAction::ALL {
            let idle = Idle {
                weight: 1.0,
                breath: 0.0,
                playing: Some(Playing {
                    action,
                    elapsed: action.duration() / 2.0 + 0.05,
                }),
                ..Idle::default()
            };
            let mut pose = Pose::rest();
            idle_pose(&mut pose, &idle);
            assert_ne!(pose, Pose::rest(), "{action:?}");
        }
    }

    #[test]
    fn the_same_seed_plays_out_the_same_way() {
        let a = run_for(seeded(42), true, 60.0);
        let b = run_for(seeded(42), true, 60.0);
        assert_eq!(a, b);
    }
}
