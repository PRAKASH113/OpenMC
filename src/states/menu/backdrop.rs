//! The backdrop behind every menu screen: the menu art, shown as it is, and
//! the version line in the corner.
//!
//! The art isn't darkened or tinted: text in front of it stays readable
//! through drop shadows ([`theme::TEXT_SHADOW`]) and the buttons' own solid
//! fills, so the image keeps its full colour.
//!
//! Spawned once for the whole of `GameState::Menu` rather than by each screen,
//! so moving between Main and Settings changes only what's in front of it.

use bevy::prelude::*;

use crate::ui::theme;

/// The menu art, relative to the `assets/` folder: a 16:9 pixel-art landscape,
/// the same shape as the default window, so stretching it to fill the screen
/// doesn't visibly distort it.
const ART_PATH: &str = "textures/ui/menu_background.png";

/// The version line in the corner, read from `Cargo.toml` at compile time so
/// it can never disagree with the build.
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// The menu art, loaded once at startup and held for the whole run.
///
/// Held in a resource rather than loaded when the menu opens, because a
/// handle that nothing holds is freed: loading it per visit would decode the
/// whole image again every time the player returns to the menu, and it would
/// pop in late each time.
#[derive(Resource)]
pub(super) struct MenuArt(Handle<Image>);

/// Marks the backdrop so it can be cleared when the menu is left.
#[derive(Component)]
pub(super) struct MenuBackdrop;

/// Starts loading [`MenuArt`].
pub(super) fn load_art(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(MenuArt(assets.load(ART_PATH)));
}

/// Spawns the backdrop when the menu is entered.
pub(super) fn spawn(mut commands: Commands, art: Res<MenuArt>) {
    commands.spawn((
        MenuBackdrop,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        // Drawn under the art: what shows in the moment before the image has
        // finished loading, instead of a blank screen.
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(theme::BACKDROP_TOP),
            ColorStop::auto(theme::BACKDROP_BOTTOM),
        ])),
        ImageNode {
            image: art.0.clone(),
            // Fill the window exactly, whatever its shape, rather than
            // keeping the image's own aspect ratio and leaving bars.
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        // Behind every screen, whatever order the two happen to be spawned
        // in: the backdrop is entered with `GameState::Menu`, a screen with
        // its `MenuState`, and relying on that ordering to decide what draws
        // on top would be fragile.
        GlobalZIndex(-1),
        children![(
            Text::new(VERSION),
            TextFont {
                font_size: FontSize::Px(theme::CAPTION_SIZE),
                ..default()
            },
            TextColor(theme::TEXT),
            TextShadow {
                offset: Vec2::new(0.0, 2.0),
                color: theme::TEXT_SHADOW,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                bottom: Val::Px(16.0),
                ..default()
            },
        )],
    ));
}

/// Despawns the backdrop when the menu is left. [`MenuArt`] stays loaded.
pub(super) fn despawn(mut commands: Commands, backdrops: Query<Entity, With<MenuBackdrop>>) {
    for entity in &backdrops {
        commands.entity(entity).despawn();
    }
}
