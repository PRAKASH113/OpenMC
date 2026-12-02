//! The scene behind every menu screen: one chunk of grass floating in the
//! sky, with a figure of the player idling on it, and the version line in
//! the corner.
//!
//! Spawned once for the whole of `GameState::Menu`, so moving between Main
//! and Settings changes only the screen in front of it.

use bevy::prelude::*;

use crate::camera::WorldCamera;
use crate::config::camera as camera_config;
use crate::player;
use crate::render::Scenery;
use crate::ui::theme;
use crate::world::{Block, Chunk};

/// The version line, read from `Cargo.toml` at compile time so it can never
/// disagree with the build.
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// How thick the island is, in blocks: grass on top, then dirt, then stone.
const ISLAND_HEIGHT: u32 = 8;
const DIRT_BELOW: u32 = 7;
const STONE_BELOW: u32 = 4;

/// Where the figure stands: the middle of the island's top.
const FIGURE_FEET: Vec3 = Vec3::new(16.0, ISLAND_HEIGHT as f32, 16.0);

/// Marks everything the backdrop spawned, so it can be cleared when the menu
/// is left.
#[derive(Component)]
pub(super) struct MenuBackdrop;

/// Spawns the scene and the version line when the menu is entered.
pub(super) fn spawn(mut commands: Commands, mut scenery: Scenery, asset_server: Res<AssetServer>) {
    if let Some(island) = scenery.lone_chunk(island(), Transform::default()) {
        commands.spawn((MenuBackdrop, island));
    }
    // The model faces −z; turned round to face the camera.
    let facing_camera = Transform::from_translation(FIGURE_FEET)
        .with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
    commands.spawn((MenuBackdrop, player::figure(&asset_server, facing_camera)));

    commands.spawn((
        MenuBackdrop,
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
    ));
}

/// Points the camera at the figure, from [`camera_config::MENU_CAMERA_OFFSET`].
pub(super) fn frame_camera(mut camera: Query<&mut Transform, With<WorldCamera>>) {
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };
    let eye = FIGURE_FEET + Vec3::from_array(camera_config::MENU_CAMERA_OFFSET);
    let target = FIGURE_FEET + Vec3::from_array(camera_config::MENU_LOOK_OFFSET);
    *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
}

/// Despawns the backdrop when the menu is left.
pub(super) fn despawn(mut commands: Commands, backdrops: Query<Entity, With<MenuBackdrop>>) {
    for entity in &backdrops {
        commands.entity(entity).despawn();
    }
}

/// The island: one chunk, the bottom [`ISLAND_HEIGHT`] blocks of it ground.
fn island() -> Chunk {
    let mut chunk = Chunk::empty();
    chunk.fill_below_height(ISLAND_HEIGHT, Block::Grass);
    chunk.fill_below_height(DIRT_BELOW, Block::Dirt);
    chunk.fill_below_height(STONE_BELOW, Block::Stone);
    chunk
}
