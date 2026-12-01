//! The two materials every chunk is drawn with: the terrain's, and the
//! water's.
//!
//! Each is built once at startup and shared by every chunk — one handle
//! each, so all terrain batches together and all water does too. The
//! terrain's colours come from its vertices (`palette`), so its material is
//! plain white; a texture atlas would replace that when blocks need more
//! than a colour.

use bevy::prelude::*;

use crate::config::blocks as config;

/// The material every chunk's terrain mesh is given.
#[derive(Resource)]
pub(super) struct ChunkMaterial(pub Handle<StandardMaterial>);

/// The material every chunk's water surface is given.
#[derive(Resource)]
pub(super) struct WaterMaterial(pub Handle<StandardMaterial>);

/// Creates [`ChunkMaterial`] and [`WaterMaterial`].
pub(super) fn build_chunk_materials(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let terrain = materials.add(StandardMaterial {
        // White: the vertex colours are the block colours.
        base_color: Color::WHITE,
        // Matte, like ground: no sheen of sunlight across flat land.
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    let water = materials.add(StandardMaterial {
        base_color: config::WATER_COLOR,
        alpha_mode: AlphaMode::Blend,
        // Glossy, so the sun glints off it.
        perceptual_roughness: 0.15,
        reflectance: 0.3,
        // Seen from underwater too.
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(ChunkMaterial(terrain));
    commands.insert_resource(WaterMaterial(water));
}
