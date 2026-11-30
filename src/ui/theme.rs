//! The interface's palette and type sizes.
//!
//! One place for every colour and size the screens share, so the menu, the
//! settings screen, and the pause overlay read as one game. These aren't
//! player preferences, so they live with the interface rather than in
//! `config/` — the same reasoning that keeps camera draw order out of it.

use bevy::prelude::*;

/// Main text colour: a warm off-white, softer on a dark background than pure
/// white.
pub(crate) const TEXT: Color = Color::srgb(0.94, 0.95, 0.91);

/// Secondary text: captions, notes, the version line.
pub(crate) const TEXT_MUTED: Color = Color::srgba(0.94, 0.95, 0.91, 0.55);

/// Shadow under large text, so a title stays legible over any backdrop.
pub(crate) const TEXT_SHADOW: Color = Color::srgba(0.0, 0.0, 0.0, 0.6);

/// The game's accent: the same green as the terrain (`render::material`), so
/// the menu's main action looks like part of the world it leads into.
pub(crate) const ACCENT: Color = Color::srgb(0.25, 0.65, 0.25);

/// Top of the menu backdrop's fallback gradient — what shows before the menu
/// art has loaded: a deep dusk blue.
pub(crate) const BACKDROP_TOP: Color = Color::srgb(0.10, 0.16, 0.30);

/// Bottom of the fallback gradient: near-black.
pub(crate) const BACKDROP_BOTTOM: Color = Color::srgb(0.03, 0.04, 0.08);

/// Background of a panel that groups content on a screen (the settings card).
pub(crate) const PANEL: Color = Color::srgba(0.06, 0.08, 0.13, 0.85);

/// Edge of a panel, just visible against the backdrop.
pub(crate) const PANEL_BORDER: Color = Color::srgba(0.94, 0.95, 0.91, 0.12);

/// The game's name on the main menu.
pub(crate) const TITLE_SIZE: f32 = 96.0;

/// A screen's own heading ("Settings", "Paused").
pub(crate) const HEADING_SIZE: f32 = 56.0;

/// Text inside a button.
pub(crate) const BUTTON_TEXT_SIZE: f32 = 26.0;

/// Body text and taglines.
pub(crate) const BODY_SIZE: f32 = 20.0;

/// Small print: the version line.
pub(crate) const CAPTION_SIZE: f32 = 15.0;
