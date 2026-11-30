//! The settings screen: a panel with a heading, a note, and a way back.

use bevy::prelude::*;

use crate::states::MenuState;
use crate::ui::{self, Activate, ButtonKind, theme};

/// Marks this screen's entities so they can be cleared on exit.
#[derive(Component)]
pub(super) struct SettingsScreen;

/// What a button on this screen does when pressed.
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum SettingsAction {
    /// Return to the main menu.
    Back,
}

const HEADING: &str = "Settings";

/// Shown until there's something to configure from inside the game.
const NOTE: &str =
    "Nothing to change here yet.\nSettings are still set in the game's config files.";

/// Spawns the screen when it's entered.
pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        SettingsScreen,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            // The card that holds the screen's content, so it reads as one
            // panel in front of the backdrop rather than loose text.
            Node {
                width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(28.0),
                padding: UiRect::axes(Val::Px(48.0), Val::Px(40.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(theme::PANEL),
            BorderColor::all(theme::PANEL_BORDER),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.45),
                Val::Px(0.0),
                Val::Px(8.0),
                Val::Px(0.0),
                Val::Px(24.0),
            ),
            children![
                (
                    Text::new(HEADING),
                    TextFont {
                        font_size: FontSize::Px(theme::HEADING_SIZE),
                        ..default()
                    },
                    TextColor(theme::TEXT),
                    TextShadow {
                        offset: Vec2::new(0.0, 4.0),
                        color: theme::TEXT_SHADOW,
                    },
                ),
                (
                    Text::new(NOTE),
                    TextFont {
                        font_size: FontSize::Px(theme::BODY_SIZE),
                        ..default()
                    },
                    TextColor(theme::TEXT_MUTED),
                    TextLayout::justify(Justify::Center),
                ),
                (
                    ui::button("Back", ButtonKind::Secondary),
                    SettingsAction::Back
                ),
            ],
        )],
    ));
}

/// Despawns the screen when it's left.
pub(super) fn despawn(mut commands: Commands, screens: Query<Entity, With<SettingsScreen>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

/// Acts on a click of one of this screen's buttons. An observer, so it
/// runs only on a click; one on another screen's button is ignored, since
/// that entity carries no [`SettingsAction`]. Colouring is `ui`'s job.
pub(super) fn handle_actions(
    activate: On<Activate>,
    actions: Query<&SettingsAction>,
    mut menu: ResMut<NextState<MenuState>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match action {
        SettingsAction::Back => menu.set(MenuState::Main),
    }
}

/// Returns to the main menu — Escape's shortcut for [`SettingsAction::Back`].
pub(super) fn go_back(mut menu: ResMut<NextState<MenuState>>) {
    menu.set(MenuState::Main);
}
