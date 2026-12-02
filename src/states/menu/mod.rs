//! The main menu state, and the screens inside it.
//!
//! `menu/` owns the backdrop every menu screen sits on (a small 3D scene),
//! spawned once for the whole of [`GameState::Menu`], and registers one
//! folder per [`crate::states::MenuState`]: `main/` and `settings/`.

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
            .add_systems(
                OnEnter(GameState::Menu),
                (backdrop::spawn, backdrop::frame_camera),
            )
            .add_systems(OnExit(GameState::Menu), backdrop::despawn);
    }
}
