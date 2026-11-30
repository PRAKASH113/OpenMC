//! The settings screen, reached from the main menu.
//!
//! Keyed off [`MenuState::Settings`]. A placeholder for now: every setting is
//! still a compile-time constant in `config/`, so there's nothing that could
//! be changed here at runtime yet. The screen exists so the menu's shape —
//! and the way back out of it — is in place before the settings are.

mod screen;

use bevy::input::common_conditions::input_just_pressed;
use bevy::prelude::*;

use crate::config::input;
use crate::states::MenuState;

/// Owns the settings screen.
pub struct SettingsMenuPlugin;

impl Plugin for SettingsMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MenuState::Settings), screen::spawn)
            .add_systems(OnExit(MenuState::Settings), screen::despawn)
            // Not gated on the state: the button it answers to only
            // exists while this screen does.
            .add_observer(screen::handle_actions)
            .add_systems(
                Update,
                // Escape backs out too, the way it does on most menu
                // screens. It's `input::PAUSE`: pausing only exists inside a
                // world and this only inside the menu, so the two can never
                // compete for the same press.
                screen::go_back.run_if(
                    in_state(MenuState::Settings).and_then(input_just_pressed(input::PAUSE)),
                ),
            );
    }
}
