//! The main menu state, and the screens inside it.
//!
//! `menu/` owns the backdrop every menu screen sits on, spawned once for the
//! whole of [`GameState::Menu`], and registers one folder per
//! [`crate::states::MenuState`] — `main/` and `settings/` — the same way
//! `ingame/` holds `paused/`. Switching screens swaps what's in front of the
//! backdrop without tearing it down.

mod backdrop;
mod main;
mod settings;

use bevy::prelude::*;

use crate::states::GameState;

use main::MainMenuPlugin;
use settings::SettingsMenuPlugin;

/// Owns the menu's backdrop and registers each of its screens.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MainMenuPlugin, SettingsMenuPlugin))
            .add_systems(Startup, backdrop::load_art)
            .add_systems(OnEnter(GameState::Menu), backdrop::spawn)
            .add_systems(OnExit(GameState::Menu), backdrop::despawn);
    }
}
