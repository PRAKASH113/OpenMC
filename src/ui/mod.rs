//! Shared interface pieces: the widgets and colours every screen builds from.
//!
//! Each screen still owns its own layout and decides what its buttons *do*;
//! this module owns what they *look like*, so a button on the menu and one on
//! the pause screen can't drift into two styles. The screens themselves live
//! with their states, under [`crate::states`], and this module knows nothing
//! about states at all — a screen attaches its own marker to say what a
//! button does, and this module never sees it.

mod button;
// Debug-only tooling, compiled out of release builds entirely.
#[cfg(debug_assertions)]
mod debug_window;
pub(crate) mod theme;

use bevy::prelude::*;

pub(crate) use button::{Activate, ButtonKind, button};

/// Keeps every button's colours in step with how the mouse is touching it.
///
/// Named `GameUiPlugin` rather than `UiPlugin` because Bevy already has one of
/// those — the same reason the controls are `GameInputPlugin`.
pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        // Not gated on any state: buttons appear on the menu and over a
        // paused world alike, and its change filters already make this
        // free on every frame nobody is touching one.
        app.add_systems(Update, button::style_buttons);

        #[cfg(debug_assertions)]
        debug_window::register(app);
    }
}
