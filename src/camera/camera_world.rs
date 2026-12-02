//! The game's camera: the 3D view, with the interface drawn on top of it.
//!
//! Spawned once at startup and never removed. The menu places it to frame
//! its scene; in a world, `follow` keeps it behind the player.

use bevy::prelude::*;
use bevy::render::view::Msaa;
use bevy::transform::TransformSystems;

use super::PlaceWorldCamera;
use super::follow::follow_player;
use crate::config::camera as config;
use crate::states::GameState;

/// Marks the camera.
#[derive(Component)]
pub struct WorldCamera;

/// Spawns the camera at startup and keeps it behind the player in a world.
pub struct WorldCameraPlugin;

impl Plugin for WorldCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_world_camera)
            // IMP: `PostUpdate`, before transforms propagate, so the camera
            // lands where the player is this frame. A frame late reads as
            // jitter.
            .add_systems(
                PostUpdate,
                follow_player
                    .in_set(PlaceWorldCamera)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::InGame)),
            );
    }
}

fn spawn_world_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // IMP: spawned explicitly so FOV comes from `config::camera`, not
        // Bevy's hidden default.
        Projection::Perspective(PerspectiveProjection {
            fov: config::FOV_DEGREES.to_radians(),
            ..default()
        }),
        // IMP: 3D edges really alias, so MSAA is worth its cost.
        Msaa::Sample4,
        Transform::default(),
        WorldCamera,
        // IMP: one camera draws both the world and the interface, so there's
        // no second camera to clear and blend onto the window every frame.
        // Said outright because the debug stats window has a camera too.
        IsDefaultUiCamera,
    ));
}
