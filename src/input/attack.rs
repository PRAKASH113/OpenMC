//! Attacking: turning the attack button into the player's [`AttackIntent`].
//!
//! Intent only, like `movement`: a click asks for a punch and holding asks
//! to keep punching. What that looks like is `player::animation`'s job.

use bevy::prelude::*;

use crate::config::input as controls;
use crate::player::{AttackIntent, Player};

/// Reads [`controls::ATTACK`] into the player's [`AttackIntent`].
///
/// Not holding the button is the common case: one button lookup, and the
/// query only on the frame after letting go, to clear the intent.
pub(super) fn read_attack(
    buttons: Res<ButtonInput<MouseButton>>,
    mut player: Query<&mut AttackIntent, With<Player>>,
    mut active: Local<bool>,
) {
    let held = buttons.pressed(controls::ATTACK);
    // A click can go down and up within one frame: still a punch.
    let pressed = buttons.just_pressed(controls::ATTACK);
    if !held && !pressed && !*active {
        return;
    }
    let Ok(mut intent) = player.single_mut() else {
        return;
    };
    intent.set_if_neq(AttackIntent { pressed, held });
    *active = held || pressed;
}
