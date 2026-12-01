//! Punching: a click throws one punch, holding the button keeps punching.
//!
//! A single click throws a **cross** with the right hand: a short wind-up,
//! the fist driven straight out with the body twisting in behind it, and
//! the recovery back to guard. Still holding the button when a punch ends
//! chains into **jabs**, quicker and with less twist, alternating hands
//! until it's let go. A click during a punch queues the next one, so rapid
//! clicking chains full punches the same way. While punching, both fists
//! come up to guard; the guard drops once the last punch has recovered.
//!
//! Plain state and functions like the rest of `animation`: [`step_punch`]
//! advances it each frame and [`punch_pose`] turns it into joint angles.

use bevy::prelude::*;

use super::flight::Side;
use super::locomotion::{ease, smoothstep};
use super::pose::Pose;
use crate::config::player as config;
use crate::player::rig::Bone;

/// Which punch is being thrown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Blow {
    /// A full punch, from a click: a deeper wind-up and the whole body
    /// twisting in behind it.
    Cross,
    /// A quick punch, from holding the button: barely wound up, less twist.
    Jab,
}

/// One punch in progress.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Swing {
    /// The hand throwing it.
    pub(super) side: Side,
    pub(super) blow: Blow,
    /// Seconds since it started.
    pub(super) elapsed: f32,
}

impl Swing {
    fn new(side: Side, blow: Blow) -> Self {
        Self {
            side,
            blow,
            elapsed: 0.0,
        }
    }

    fn duration(self) -> f32 {
        match self.blow {
            Blow::Cross => config::PUNCH_CROSS_SECONDS,
            Blow::Jab => config::PUNCH_JAB_SECONDS,
        }
    }

    /// How far out the fist is: `1` fully extended, `0` at guard, and below
    /// `0` pulled back in the wind-up.
    pub(super) fn reach(self) -> f32 {
        let progress = (self.elapsed / self.duration()).min(1.0);
        let windup = match self.blow {
            Blow::Cross => CROSS_WINDUP,
            Blow::Jab => JAB_WINDUP,
        };
        if progress < WINDUP_END {
            -windup * smoothstep(0.0, WINDUP_END, progress)
        } else if progress < STRIKE_END {
            (-windup).lerp(1.0, smoothstep(WINDUP_END, STRIKE_END, progress))
        } else {
            1.0 - smoothstep(STRIKE_END, 1.0, progress)
        }
    }
}

/// The punching layer's state between frames.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Punch {
    /// The punch being thrown, if any.
    pub(super) swing: Option<Swing>,
    /// A click came during the current punch: throw another after it.
    queued: bool,
    /// The hand the next chained punch uses.
    next_side: Side,
    /// How far up the guard is, `0` to `1`.
    pub(super) guard: f32,
}

impl Default for Punch {
    fn default() -> Self {
        Self {
            swing: None,
            queued: false,
            next_side: Side::Right,
            guard: 0.0,
        }
    }
}

impl Punch {
    /// Not punching and the guard fully down: nothing to draw.
    pub(super) fn is_at_rest(&self) -> bool {
        self.swing.is_none() && self.guard == 0.0
    }
}

/// What the punch button did this frame.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct PunchFrame {
    /// Clicked this frame.
    pub(super) pressed: bool,
    /// Held down.
    pub(super) held: bool,
    pub(super) dt: f32,
}

/// Advances the punching by one frame.
pub(super) fn step_punch(state: Punch, frame: PunchFrame) -> Punch {
    let (swing, queued, next_side) = match state.swing {
        Some(swing) => {
            let queued = state.queued || frame.pressed;
            let elapsed = swing.elapsed + frame.dt;
            if elapsed < swing.duration() {
                (Some(Swing { elapsed, ..swing }), queued, state.next_side)
            } else if queued || frame.held {
                // A click chains another full punch; holding chains jabs.
                let blow = if queued { Blow::Cross } else { Blow::Jab };
                let side = state.next_side;
                (Some(Swing::new(side, blow)), false, side.other())
            } else {
                // Done: the next punch starts from the right hand again.
                (None, false, Side::Right)
            }
        }
        None if frame.pressed || frame.held => {
            let blow = if frame.pressed {
                Blow::Cross
            } else {
                Blow::Jab
            };
            let side = state.next_side;
            (Some(Swing::new(side, blow)), false, side.other())
        }
        None => (None, false, state.next_side),
    };
    let guard_target = if swing.is_some() { 1.0 } else { 0.0 };
    Punch {
        swing,
        queued,
        next_side,
        guard: ease(
            state.guard,
            guard_target,
            config::PUNCH_GUARD_BLEND_RATE,
            frame.dt,
        ),
    }
}

/// The fraction of a punch spent winding up, and by when the fist is fully
/// out; the rest is the recovery.
const WINDUP_END: f32 = 0.25;
const STRIKE_END: f32 = 0.45;

/// How far back the fist is drawn in the wind-up, as a fraction of the
/// guard-to-extended swing.
const CROSS_WINDUP: f32 = 0.35;
const JAB_WINDUP: f32 = 0.1;

/// At guard: the upper arm forward and in (degrees), the elbow folded so
/// the fist is up by the chin.
const GUARD_SHOULDER_DEGREES: f32 = 40.0;
const GUARD_INWARD_DEGREES: f32 = 15.0;
const GUARD_ELBOW_DEGREES: f32 = 110.0;

/// Fully extended: the arm straight out at shoulder height, aimed in at the
/// centre line, the elbow nearly straight.
const STRIKE_SHOULDER_DEGREES: f32 = 88.0;
const STRIKE_INWARD_DEGREES: f32 = 10.0;
const STRIKE_ELBOW_DEGREES: f32 = 5.0;

/// The jab twists the body this much of the cross's
/// [`config::PUNCH_TWIST_DEGREES`].
const JAB_TWIST: f32 = 0.4;

/// A full cross leans the back forward this far (degrees) at full reach.
const CROSS_LEAN_DEGREES: f32 = 8.0;

/// Shoulder and elbow angles for one arm `reach` of the way from guard to
/// fully out (negative: pulled back past guard).
fn arm_angles(side: Side, reach: f32) -> (Vec3, Vec3) {
    let deg = |degrees: f32| degrees.to_radians();
    let inward = -side.outward();
    let guard = Vec3::new(
        deg(GUARD_SHOULDER_DEGREES),
        0.0,
        deg(GUARD_INWARD_DEGREES) * inward,
    );
    let strike = Vec3::new(
        deg(STRIKE_SHOULDER_DEGREES),
        0.0,
        deg(STRIKE_INWARD_DEGREES) * inward,
    );
    let shoulder = guard.lerp(strike, reach);
    let elbow = deg(GUARD_ELBOW_DEGREES).lerp(deg(STRIKE_ELBOW_DEGREES), reach.max(0.0));
    (shoulder, Vec3::X * elbow)
}

/// Both fists up, and the punching one driven out with the body behind it.
pub(super) fn punch_pose(pose: &mut Pose, punch: &Punch) {
    let guard = punch.guard;
    if guard == 0.0 {
        return;
    }
    for side in [Side::Left, Side::Right] {
        let reach = punch
            .swing
            .filter(|swing| swing.side == side)
            .map_or(0.0, Swing::reach);
        let (shoulder, elbow) = side.arm();
        let (shoulder_angles, elbow_angles) = arm_angles(side, reach);
        pose.blend(shoulder, shoulder_angles, guard);
        pose.blend(elbow, elbow_angles, guard);
    }

    let Some(swing) = punch.swing else {
        return;
    };
    let reach = swing.reach();
    let (twist, lean) = match swing.blow {
        Blow::Cross => (1.0, CROSS_LEAN_DEGREES.to_radians()),
        Blow::Jab => (JAB_TWIST, 0.0),
    };
    // Turning toward `+y` brings the right shoulder forward; the head turns
    // back the other way to keep looking ahead.
    let turn = config::PUNCH_TWIST_DEGREES.to_radians() * twist * reach * swing.side.outward();
    pose.add(Bone::Spine, Vec3::new(-lean * reach.max(0.0), turn, 0.0));
    pose.add(Bone::Head, Vec3::new(lean * reach.max(0.0), -turn, 0.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(state: Punch, frame: PunchFrame, frames: usize) -> Punch {
        (0..frames).fold(state, |state, _| step_punch(state, frame))
    }

    fn click() -> PunchFrame {
        PunchFrame {
            pressed: true,
            held: true,
            dt: DT,
        }
    }

    fn held() -> PunchFrame {
        PunchFrame {
            pressed: false,
            held: true,
            dt: DT,
        }
    }

    fn released() -> PunchFrame {
        PunchFrame {
            pressed: false,
            held: false,
            dt: DT,
        }
    }

    fn frames_for(seconds: f32) -> usize {
        (seconds / DT).ceil() as usize + 1
    }

    #[test]
    fn a_click_throws_one_right_cross_and_stops() {
        let started = step_punch(Punch::default(), click());
        let swing = started.swing.expect("a punch");
        assert_eq!(swing.side, Side::Right);
        assert_eq!(swing.blow, Blow::Cross);
        let done = run(started, released(), frames_for(config::PUNCH_CROSS_SECONDS));
        assert_eq!(done.swing, None);
        let rested = run(done, released(), 120);
        assert!(rested.is_at_rest());
    }

    #[test]
    fn holding_chains_alternating_jabs() {
        let started = step_punch(Punch::default(), click());
        let second = run(started, held(), frames_for(config::PUNCH_CROSS_SECONDS));
        let swing = second.swing.expect("a second punch");
        assert_eq!(swing.blow, Blow::Jab);
        assert_eq!(swing.side, Side::Left);
        let third = run(second, held(), frames_for(config::PUNCH_JAB_SECONDS));
        assert_eq!(third.swing.expect("a third punch").side, Side::Right);
    }

    #[test]
    fn a_click_mid_punch_queues_another_cross() {
        let started = step_punch(Punch::default(), click());
        let clicked_again = step_punch(run(started, released(), 5), click());
        let next = run(
            clicked_again,
            released(),
            frames_for(config::PUNCH_CROSS_SECONDS),
        );
        let swing = next.swing.expect("the queued punch");
        assert_eq!(swing.blow, Blow::Cross);
        assert_eq!(swing.side, Side::Left);
    }

    #[test]
    fn the_fist_winds_back_strikes_out_and_returns() {
        let at = |seconds: f32| {
            Swing {
                elapsed: seconds,
                ..Swing::new(Side::Right, Blow::Cross)
            }
            .reach()
        };
        let duration = config::PUNCH_CROSS_SECONDS;
        assert!(at(duration * WINDUP_END) < 0.0);
        assert!((at(duration * STRIKE_END) - 1.0).abs() < 1e-5);
        assert!(at(duration).abs() < 1e-5);
    }

    #[test]
    fn a_full_cross_reaches_forward_and_twists_the_right_shoulder_in() {
        let punch = Punch {
            swing: Some(Swing {
                elapsed: config::PUNCH_CROSS_SECONDS * STRIKE_END,
                ..Swing::new(Side::Right, Blow::Cross)
            }),
            guard: 1.0,
            ..default()
        };
        let mut pose = Pose::rest();
        punch_pose(&mut pose, &punch);
        // The right arm (bones named `L`) points forward, along −z.
        let (shoulder, elbow) = Side::Right.arm();
        let hand = pose.rotation(shoulder) * (Vec3::NEG_Y + pose.rotation(elbow) * Vec3::NEG_Y);
        assert!(hand.z < -1.8, "{hand}");
        // The right shoulder turned forward: the spine yawed toward +y.
        assert!(pose.rotation(Bone::Spine).to_euler(EulerRot::YXZ).0 > 0.0);
    }
}
