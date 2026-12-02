//! The game's camera.
//!
//! - `camera_world` spawns the one camera. It draws the 3D view and the
//!   interface on top, from startup to exit.
//! - `follow` keeps it behind the player while in a world.

mod camera_world;
mod follow;

use bevy::prelude::*;

use camera_world::WorldCameraPlugin;

pub(crate) use camera_world::WorldCamera;

/// The system that places the camera behind the player each frame. Anything
/// that must follow the camera (the sky) runs after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlaceWorldCamera;

/// Registers the camera.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(WorldCameraPlugin);
    }
}
