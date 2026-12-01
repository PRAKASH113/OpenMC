//! The title screen: the game's name over a column of buttons — Play for
//! the real world, Test World for the playground, and Settings.
//!
//! The buttons' look comes from [`crate::ui`]; what each one does is this
//! screen's business, carried by [`MainMenuAction`].

use bevy::prelude::*;

use crate::config::window;
use crate::states::{GameState, MenuState};
use crate::ui::{self, Activate, ButtonKind, theme};
use crate::world::{ActiveWorld, WorldKind};

/// Marks this screen's entities so they can be cleared on exit.
#[derive(Component)]
pub(super) struct MainMenuScreen;

/// What a button on this screen does when pressed.
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum MainMenuAction {
    /// Start the real, generated world.
    Play,
    /// Start the test world: flat, with slabs, stairs and a ledge.
    TestWorld,
    /// Open the settings screen.
    Settings,
}

/// The line under the game's name.
const TAGLINE: &str = "A voxel sandbox";

/// Spawns the screen when it's entered.
pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        MainMenuScreen,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![
            (
                // The window title is the game's name; one constant, so the
                // menu and the window can never disagree about it.
                Text::new(window::TITLE),
                TextFont {
                    font_size: FontSize::Px(theme::TITLE_SIZE),
                    ..default()
                },
                TextColor(theme::TEXT),
                TextShadow {
                    offset: Vec2::new(0.0, 6.0),
                    color: theme::TEXT_SHADOW,
                },
            ),
            (
                Text::new(TAGLINE),
                TextFont {
                    font_size: FontSize::Px(theme::BODY_SIZE),
                    ..default()
                },
                // Full-strength text with a shadow, not the muted colour:
                // it sits over the brightest part of the menu art.
                TextColor(theme::TEXT),
                TextShadow {
                    offset: Vec2::new(0.0, 2.0),
                    color: theme::TEXT_SHADOW,
                },
                Node {
                    margin: UiRect::bottom(Val::Px(56.0)),
                    ..default()
                },
            ),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    ..default()
                },
                children![
                    (
                        ui::button("Play", ButtonKind::Primary),
                        MainMenuAction::Play
                    ),
                    (
                        ui::button("Test World", ButtonKind::Secondary),
                        MainMenuAction::TestWorld,
                    ),
                    (
                        ui::button("Settings", ButtonKind::Secondary),
                        MainMenuAction::Settings,
                    ),
                ],
            ),
        ],
    ));
}

/// Despawns the screen when it's left.
pub(super) fn despawn(mut commands: Commands, screens: Query<Entity, With<MainMenuScreen>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

/// Acts on a click of one of this screen's buttons.
///
/// An observer, not a system: it runs only when a button is actually
/// clicked, and never otherwise. A click on any other screen's button gets
/// here too and is ignored, since that entity carries no [`MainMenuAction`].
/// Colouring the buttons is `ui`'s job, not this one's.
pub(super) fn handle_actions(
    activate: On<Activate>,
    actions: Query<&MainMenuAction>,
    mut game: ResMut<NextState<GameState>>,
    mut menu: ResMut<NextState<MenuState>>,
    mut world: ResMut<ActiveWorld>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match action {
        MainMenuAction::Play => {
            world.0 = WorldKind::Terrain;
            game.set(GameState::InGame);
        }
        MainMenuAction::TestWorld => {
            world.0 = WorldKind::Playground;
            game.set(GameState::InGame);
        }
        MainMenuAction::Settings => menu.set(MenuState::Settings),
    }
}
