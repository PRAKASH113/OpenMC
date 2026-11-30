//! The game's states: the state machine, and one folder per state.
//!
//! [`GameState`] is where the player is. Each of its two sub-states only
//! exists while its parent does: [`InGameState`] is what is happening inside
//! a loaded world, and [`MenuState`] is which menu screen is showing. So
//! "paused with no world loaded" or "on the settings screen outside the
//! menu" are not states the program can represent.
//!
//! The folder layout mirrors that hierarchy. Each top-level state has a
//! folder here, and a sub-state lives *inside* its parent's folder — which
//! is why `paused/` is in `ingame/`, and `main/` and `settings/` are in
//! `menu/`. What a state shows and runs lives in its own folder, so adding
//! behaviour to a state never means editing this file.

mod ingame;
mod loading;
mod menu;

use bevy::prelude::*;

use ingame::InGamePlugin;
use loading::LoadingPlugin;
use menu::MenuPlugin;

/// Where the player is.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    /// Solid loading at startup: preparing what the game needs before the
    /// menu can appear. Moves on to [`GameState::Menu`] by itself once done.
    ///
    /// This is *boot* loading only. Generating a world belongs inside
    /// [`GameState::InGame`] as its first sub-state, because the world must
    /// exist while it is being built — see `docs/LOADING.md`.
    #[default]
    Loading,
    /// Main menu.
    Menu,
    /// A world is loaded.
    InGame,
}

/// What is happening inside a loaded world.
///
/// A sub-state of [`GameState::InGame`]: Bevy only creates it on entering
/// that state and removes it on leaving, so pausing cannot be reached from
/// the menu or the loading screen. That constraint is structural, not a
/// runtime check — there is no code path to write wrongly.
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameState = GameState::InGame)]
pub enum InGameState {
    /// The world is live and accepting input.
    #[default]
    Playing,
    /// Suspended. The world stays loaded; its systems stop.
    Paused,
}

/// Which screen of the main menu is showing.
///
/// A sub-state of [`GameState::Menu`], for the same reason [`InGameState`] is
/// one of `InGame`: it only exists while the menu does. Moving between these
/// never leaves `Menu`, so the menu's backdrop stays up while only the screen
/// in front of it changes — and every visit to the menu starts back on
/// [`MenuState::Main`].
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameState = GameState::Menu)]
pub enum MenuState {
    /// The title screen: Play and Settings.
    #[default]
    Main,
    /// Settings, reached from [`MenuState::Main`] and back again.
    Settings,
}

/// Installs the state machine and every state.
///
/// Each state folder registers its own children in turn — `ingame` registers
/// `paused`, `menu` registers `main` and `settings` — so this lists only the
/// top level.
pub struct GameStatePlugin;

impl Plugin for GameStatePlugin {
    fn build(&self, app: &mut App) {
        // The machine first: every state plugin below registers systems
        // against these states' schedules.
        app.init_state::<GameState>()
            .add_sub_state::<InGameState>()
            .add_sub_state::<MenuState>()
            .add_systems(
                Update,
                (
                    log_state_change::<GameState>,
                    log_state_change::<InGameState>,
                    log_state_change::<MenuState>,
                ),
            );

        app.add_plugins((LoadingPlugin, MenuPlugin, InGamePlugin));
    }
}

/// Logs every change of state `S`.
///
/// Generic so both the top-level state and the in-game sub-state report
/// through one implementation. Identity transitions are skipped —
/// re-entering the state you are already in is not a change worth a line.
fn log_state_change<S: States>(mut transitions: MessageReader<StateTransitionEvent<S>>) {
    for transition in transitions.read() {
        if transition.exited == transition.entered {
            continue;
        }

        match (&transition.exited, &transition.entered) {
            (Some(from), Some(to)) => info!("state: {from:?} -> {to:?}"),
            (None, Some(to)) => info!("state: entering {to:?}"),
            (Some(from), None) => info!("state: leaving {from:?}"),
            (None, None) => {}
        }
    }
}
