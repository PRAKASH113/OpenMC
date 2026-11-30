//! The pause screen.
//!
//! A translucent overlay rather than an opaque screen: the world is still
//! loaded underneath, and showing it is what distinguishes pausing from
//! leaving to the menu. The Exit button leaves the world entirely, back to
//! [`GameState::Menu`] — pausing suspends the world, Exit tears it down.

use bevy::prelude::*;

use crate::states::GameState;
use crate::ui::{self, Activate, ButtonKind, theme};

/// Dark wash over the world. The alpha is what makes the world readable
/// behind it while still dimming it enough for the text to carry.
///
/// Earlier values (0.75, then 0.45 and 0.3) all looked solid black. That was
/// never the alpha: the UI camera's texture was not being cleared, so the
/// overlay piled up on itself frame after frame until it was opaque (see
/// `camera::camera_ui` and `docs/IMPROVEMENTS.md`). With that fixed, the
/// alpha means what it says.
const OVERLAY: Color = Color::srgba(0.05, 0.03, 0.08, 0.5);
const LABEL: &str = "Paused";

/// Marks this screen's entities so they can be cleared on exit.
#[derive(Component)]
pub(crate) struct PausedScreen;

/// The button that leaves the world for the menu. Its look comes from
/// [`crate::ui`]; this marker is only what pressing it does.
#[derive(Component)]
pub(crate) struct ExitButton;

/// Spawns the screen when the state is entered.
pub(crate) fn spawn(mut commands: Commands) {
    commands.spawn((
        PausedScreen,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(32.0),
            ..default()
        },
        BackgroundColor(OVERLAY),
        children![
            (
                Text::new(LABEL),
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
            (ui::button("Exit", ButtonKind::Danger), ExitButton),
        ],
    ));
}

/// Despawns the screen when the state is left.
pub(crate) fn despawn(mut commands: Commands, screens: Query<Entity, With<PausedScreen>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

/// Leaves for [`GameState::Menu`] when Exit is clicked. Colouring the
/// button is `ui`'s job.
///
/// An observer, so it runs only on a click; one on any other button is
/// ignored, since that entity isn't the [`ExitButton`].
pub(crate) fn handle_exit_button(
    activate: On<Activate>,
    exit_buttons: Query<(), With<ExitButton>>,
    mut next: ResMut<NextState<GameState>>,
) {
    if exit_buttons.contains(activate.entity) {
        next.set(GameState::Menu);
    }
}
