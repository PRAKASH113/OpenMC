//! The sky: everything above the world — the sky's colour, the sun, the
//! sunlight that lights the terrain, and the distance fog ([`fog`]) that
//! fades far land into the horizon.
//!
//! Exists as its own domain because it's going to grow: a day/night cycle,
//! seasons, and sky events like meteor showers and auroras all belong here,
//! not in `render/` (which turns chunks into meshes) or `world/` (which is
//! blocks).
//!
//! **How it's drawn, and why it's cheap.** The sky is a low-poly sphere
//! ([`dome`]) with its gradient baked into vertex colours, under an unlit
//! material: no lighting, no textures, no shadows, one draw call. The sun
//! ([`sun`]) is one more unlit cube. Both hang off a [`SkyRoot`] that sits
//! on the camera — moved only on frames the camera moved, which is the one
//! piece of per-frame work. Drawn opaque and far away, the sky is drawn
//! only where no terrain is in front of it.
//!
//! A day/night cycle can recolour the sky by changing the one material's
//! tint, or rewrite the dome's few hundred vertex colours when the gradient
//! itself has to change (a sunset), and move the sun and its light.

mod dome;
mod fog;
mod sun;

use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::camera::{PlaceWorldCamera, WorldCamera};
use crate::states::GameState;

/// The entity the sky's parts hang from. Kept on the camera's position, not
/// its rotation, so the sky's "up" stays up.
#[derive(Component)]
struct SkyRoot;

/// Spawns the sky with each world, keeps it around the camera, and removes
/// it afterwards.
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(sun::skylight())
            .add_observer(fog::add_fog)
            .add_systems(OnEnter(GameState::InGame), (spawn_sky, sun::spawn_sunlight))
            .add_systems(
                OnExit(GameState::InGame),
                (despawn_sky, sun::despawn_sunlight),
            )
            // After the camera is placed for this frame and before transforms
            // propagate, so the sky is centred on where the camera is now.
            .add_systems(
                PostUpdate,
                center_sky_on_camera
                    .after(PlaceWorldCamera)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::InGame)),
            );
    }
}

fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // One material for both: everything in the sky is its own colour,
    // unlit, from vertex colours.
    let material = materials.add(StandardMaterial {
        unlit: true,
        // The dome is seen from inside, so its back faces are the ones
        // that show.
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SkyRoot,
        Transform::default(),
        Visibility::default(),
        children![
            dome::bundle(meshes.add(dome::mesh()), material.clone()),
            sun::bundle(meshes.add(sun::mesh()), material),
        ],
    ));
}

fn despawn_sky(mut commands: Commands, skies: Query<Entity, With<SkyRoot>>) {
    for entity in &skies {
        commands.entity(entity).despawn();
    }
}

/// Moves the sky to the camera. Skipped on any frame the camera didn't move.
fn center_sky_on_camera(
    camera: Query<&Transform, (With<WorldCamera>, Changed<Transform>)>,
    mut sky: Query<&mut Transform, (With<SkyRoot>, Without<WorldCamera>)>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let Ok(mut sky) = sky.single_mut() else {
        return;
    };
    sky.translation = camera.translation;
}
