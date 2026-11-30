//! Procedural animation of the player model: the walk.
//!
//! No animation file. The model ships with a hinge (a "pivot" node) at each
//! hip and shoulder, and walking swings those on a sine wave. The wave is
//! timed by distance actually travelled, not by keys held, so walking into
//! a wall leaves the legs still and sprinting quickens the steps on its own.
//!
//! How strongly the limbs swing eases in when the player starts moving and
//! back to rest when they stop, jump, or fly, so nothing snaps. Standing
//! still with the limbs already at rest costs a few reads a frame and
//! writes nothing.
//!
//! The maths is plain functions over [`WalkCycle`], tested below without an
//! `App`; the systems only read the world and write the result.

use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::physics::Motion;
use super::{Flying, Player};
use crate::config::input as controls;
use crate::config::player as config;

/// A swing this weak counts as at rest, and is snapped the rest of the way.
const REST_THRESHOLD: f32 = 1e-3;

/// One of the model's four swinging limbs, put on its hinge entity.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Limb {
    LegLeft,
    LegRight,
    ArmLeft,
    ArmRight,
}

impl Limb {
    /// The limb whose hinge is the model node called `name`, if any. These
    /// are the pivot names Blockbench exported in `assets/models/player.glb`.
    fn from_node_name(name: &str) -> Option<Self> {
        match name {
            "LegL_pivot" => Some(Self::LegLeft),
            "LegR_pivot" => Some(Self::LegRight),
            "ArmL_pivot" => Some(Self::ArmLeft),
            "ArmR_pivot" => Some(Self::ArmRight),
            _ => None,
        }
    }
}

/// Where the player is in their stride, and how strongly the limbs swing.
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct WalkCycle {
    /// Position in the stride, in radians. One full turn is one stride.
    phase: f32,
    /// How strongly the limbs swing: `0` at rest, `1` at a walk, up to
    /// [`config::MAX_SWING_SCALE`] faster than that.
    swing: f32,
    /// Where the body was last frame, to measure how far it actually moved.
    /// `None` until the first frame.
    last_position: Option<Vec3>,
}

/// Tags the model's hip and shoulder hinges as [`Limb`]s once the model has
/// been loaded into the world. An observer, so it runs once per load, not
/// every frame.
pub(super) fn tag_limbs(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    players: Query<(), With<Player>>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    if !players.contains(ready.entity) {
        return;
    }
    let mut found = 0;
    for entity in children.iter_descendants(ready.entity) {
        let Some(limb) = names
            .get(entity)
            .ok()
            .and_then(|name| Limb::from_node_name(name.as_str()))
        else {
            continue;
        };
        commands.entity(entity).insert(limb);
        found += 1;
    }
    if found != 4 {
        warn!("player: found {found} of the model's 4 limb hinges; the walk will look wrong");
    }
}

/// Advances the walk by how far the player moved this frame and swings the
/// limbs to match.
pub(super) fn animate_walk(
    time: Res<Time>,
    mut player: Query<(&Transform, &Motion, &Flying, &mut WalkCycle), With<Player>>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Player>>,
) {
    let Ok((transform, motion, flying, mut cycle)) = player.single_mut() else {
        return;
    };
    let position = transform.translation;
    let distance = cycle
        .last_position
        .map_or(0.0, |last| (position - last).xz().length());

    // The common case: standing still, limbs already at rest. Nothing to
    // move, and leaving the limbs untouched keeps their transforms from
    // being marked changed.
    if distance == 0.0 && cycle.swing == 0.0 {
        cycle.last_position = Some(position);
        return;
    }

    let on_foot = motion.grounded() && !flying.0;
    let next = advance(*cycle, distance, on_foot, time.delta_secs());
    *cycle = WalkCycle {
        last_position: Some(position),
        ..next
    };

    for (limb, mut limb_transform) in &mut limbs {
        limb_transform.rotation = Quat::from_rotation_x(limb_angle(*limb, *cycle));
    }
}

/// The walk after moving `distance` blocks horizontally in `dt` seconds.
///
/// The stride advances by distance. The swing eases toward a target set by
/// speed — a walk is `1`, faster is more, up to
/// [`config::MAX_SWING_SCALE`] — or toward `0` when the player isn't
/// `on_foot` (jumping, falling, flying), so the legs settle in the air.
fn advance(cycle: WalkCycle, distance: f32, on_foot: bool, dt: f32) -> WalkCycle {
    let target = if on_foot && dt > 0.0 {
        (distance / dt / controls::WALK_SPEED).min(config::MAX_SWING_SCALE)
    } else {
        0.0
    };
    let blend = 1.0 - (-config::SWING_BLEND_RATE * dt).exp();
    let swing = cycle.swing + (target - cycle.swing) * blend;
    let swing = if target == 0.0 && swing < REST_THRESHOLD {
        0.0
    } else {
        swing
    };

    WalkCycle {
        phase: (cycle.phase + distance / config::STRIDE_LENGTH * TAU) % TAU,
        swing,
        ..cycle
    }
}

/// How far `limb` is rotated about the hinge's sideways axis, in radians.
/// Positive swings it forward.
///
/// The legs swing opposite each other, and each arm swings opposite the leg
/// on its own side, the way a body balances a stride.
fn limb_angle(limb: Limb, cycle: WalkCycle) -> f32 {
    let wave = cycle.phase.sin() * cycle.swing;
    let leg = config::LEG_SWING_DEGREES.to_radians() * wave;
    let arm = config::ARM_SWING_DEGREES.to_radians() * wave;
    match limb {
        Limb::LegLeft => leg,
        Limb::LegRight => -leg,
        Limb::ArmLeft => -arm,
        Limb::ArmRight => arm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at 60 FPS.
    const DT: f32 = 1.0 / 60.0;

    fn walking(cycle: WalkCycle, frames: u32) -> WalkCycle {
        (0..frames).fold(cycle, |cycle, _| {
            advance(cycle, controls::WALK_SPEED * DT, true, DT)
        })
    }

    fn standing(cycle: WalkCycle, frames: u32) -> WalkCycle {
        (0..frames).fold(cycle, |cycle, _| advance(cycle, 0.0, true, DT))
    }

    #[test]
    fn the_pivot_names_map_to_the_four_limbs() {
        assert_eq!(Limb::from_node_name("LegL_pivot"), Some(Limb::LegLeft));
        assert_eq!(Limb::from_node_name("LegR_pivot"), Some(Limb::LegRight));
        assert_eq!(Limb::from_node_name("ArmL_pivot"), Some(Limb::ArmLeft));
        assert_eq!(Limb::from_node_name("ArmR_pivot"), Some(Limb::ArmRight));
    }

    #[test]
    fn the_meshes_and_other_nodes_are_not_limbs() {
        for name in ["LegL", "ArmR", "Torso", "Head", ""] {
            assert_eq!(Limb::from_node_name(name), None, "{name}");
        }
    }

    #[test]
    fn walking_for_a_while_settles_on_a_full_swing() {
        let cycle = walking(WalkCycle::default(), 120);
        assert!((cycle.swing - 1.0).abs() < 0.01, "{}", cycle.swing);
    }

    #[test]
    fn the_swing_eases_in_rather_than_snapping() {
        let cycle = walking(WalkCycle::default(), 1);
        assert!(cycle.swing > 0.0 && cycle.swing < 0.5, "{}", cycle.swing);
    }

    #[test]
    fn stopping_settles_back_to_exactly_rest() {
        let cycle = standing(walking(WalkCycle::default(), 120), 120);
        assert_eq!(cycle.swing, 0.0);
        for limb in [Limb::LegLeft, Limb::LegRight, Limb::ArmLeft, Limb::ArmRight] {
            assert_eq!(limb_angle(limb, cycle), 0.0, "{limb:?}");
        }
    }

    #[test]
    fn leaving_the_ground_settles_the_legs() {
        let moving = walking(WalkCycle::default(), 120);
        let airborne = (0..120).fold(moving, |cycle, _| {
            advance(cycle, controls::WALK_SPEED * DT, false, DT)
        });
        assert_eq!(airborne.swing, 0.0);
    }

    #[test]
    fn sprinting_swings_harder_but_no_more_than_the_cap() {
        let sprint = controls::WALK_SPEED * controls::SPRINT_MULTIPLIER;
        let cycle = (0..120).fold(WalkCycle::default(), |cycle, _| {
            advance(cycle, sprint * DT, true, DT)
        });
        assert!(cycle.swing > 1.0);
        assert!(cycle.swing <= config::MAX_SWING_SCALE + 1e-4);
    }

    #[test]
    fn one_stride_length_is_one_full_cycle() {
        let start = WalkCycle {
            phase: 0.5,
            ..default()
        };
        let after = advance(start, config::STRIDE_LENGTH, true, DT);
        assert!((after.phase - start.phase).abs() < 1e-4, "{}", after.phase);
    }

    #[test]
    fn legs_swing_opposite_and_each_arm_opposes_its_own_leg() {
        let cycle = WalkCycle {
            phase: TAU / 4.0,
            swing: 1.0,
            last_position: None,
        };
        let leg_left = limb_angle(Limb::LegLeft, cycle);
        assert!(leg_left > 0.0);
        assert_eq!(limb_angle(Limb::LegRight, cycle), -leg_left);
        assert!(limb_angle(Limb::ArmLeft, cycle) < 0.0);
        assert!(limb_angle(Limb::ArmRight, cycle) > 0.0);
    }
}
