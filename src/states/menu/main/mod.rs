//! The main menu's title screen: the game's name, Play, and Settings.
//!
//! Keyed off [`MenuState::Main`], so it only exists inside the menu, in front
//! of the menu's backdrop.

mod screen;

use bevy::prelude::*;

use crate::states::MenuState;

/// Owns the title screen.
pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MenuState::Main), screen::spawn)
            .add_systems(OnExit(MenuState::Main), screen::despawn)
            // Not gated on the state: the buttons it answers to only exist
            // while this screen does.
            .add_observer(screen::handle_actions);
    }
}
