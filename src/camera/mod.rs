//! The game's cameras.
//!
//! Each camera kind gets its own submodule with its own plugin, and this
//! module registers them. The UI camera (`camera_ui`) draws the interface
//! and lives for the whole run; the world camera (`camera_world`) renders the
//! 3D world and exists only while one is loaded. Both are named for what they
//! show, not for how they render. `follow` is the world camera's runtime
//! half: the third-person view that keeps it behind the player each frame.
//!
//! Camera settings that only matter to one camera — draw order, MSAA — live
//! with that camera rather than in shared config, because they are exactly
//! the kind of thing the UI and world cameras disagree about. Their draw
//! orders are the one contract between them: the UI sits above the world.

mod camera_ui;
mod camera_world;
mod follow;

use bevy::prelude::*;

use camera_ui::UiCameraPlugin;
use camera_world::WorldCameraPlugin;

// The world camera's marker, for the few places outside this module that
// need to find it — `render::debug` puts its gizmos on a layer only this
// camera sees.
pub(crate) use camera_world::WorldCamera;

/// The system that puts the world camera in place each frame (in
/// `PostUpdate`, before transforms propagate). Anything that has to follow
/// the camera — the sky — runs after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlaceWorldCamera;

/// Registers every camera.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((UiCameraPlugin, WorldCameraPlugin));
    }
}
