//! The sun: a tilted cube in the sky, the sunlight that comes from it, and
//! the skylight that fills in the shade.
//!
//! The cube is unlit, its faces shaded by fixed amounts in its vertex
//! colours so its edges show. The light is a directional light shining
//! from the same direction, so shadows fall away from where the sun is
//! drawn.

use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::config::sky as config;

/// Marks the sunlight, so it can be removed with the world.
#[derive(Component)]
pub(super) struct Sunlight;

/// How bright each face of the cube is, by its local normal, as a fraction
/// of [`config::SUN_COLOR`]: the face toward the viewer brightest, the
/// others stepped down like the sides of a block.
const FACE_SHADES: [(Vec3, f32); 6] = [
    (Vec3::Z, 1.0),
    (Vec3::NEG_Z, 0.7),
    (Vec3::Y, 0.92),
    (Vec3::NEG_Y, 0.75),
    (Vec3::X, 0.84),
    (Vec3::NEG_X, 0.8),
];

/// Which way the sun is from the viewer, as a unit vector, from
/// [`config::SUN_AZIMUTH_DEGREES`] and [`config::SUN_ELEVATION_DEGREES`].
pub(super) fn sun_direction() -> Vec3 {
    let azimuth = config::SUN_AZIMUTH_DEGREES.to_radians();
    let elevation = config::SUN_ELEVATION_DEGREES.to_radians();
    Vec3::new(
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
        -elevation.cos() * azimuth.cos(),
    )
}

/// The sun cube's place relative to the viewer: [`config::SUN_DISTANCE`]
/// out along [`sun_direction`], its `+z` face turned to the viewer and then
/// tilted by [`config::SUN_TILT_DEGREES`].
fn sun_transform() -> Transform {
    let direction = sun_direction();
    let [yaw, pitch, roll] = config::SUN_TILT_DEGREES.map(f32::to_radians);
    let facing = Transform::from_translation(direction * config::SUN_DISTANCE)
        .looking_to(direction, Vec3::Y);
    facing.with_rotation(facing.rotation * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll))
}

/// The sun entity, a child of `SkyRoot`.
pub(super) fn bundle(mesh: Handle<Mesh>, material: Handle<StandardMaterial>) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        sun_transform(),
        NotShadowCaster,
        NotShadowReceiver,
    )
}

/// The sun's cube mesh, each face coloured by [`FACE_SHADES`].
pub(super) fn mesh() -> Mesh {
    let mut mesh = Cuboid::from_length(config::SUN_SIZE)
        .mesh()
        .build()
        .with_removed_attribute(Mesh::ATTRIBUTE_UV_0);
    let color = LinearRgba::from(config::SUN_COLOR) * config::SUN_GLOW;
    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(normals) => normals
            .as_float3()
            .unwrap_or_default()
            .iter()
            .map(|&normal| (color * face_shade(Vec3::from(normal))).to_f32_array())
            .collect(),
        None => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    mesh
}

/// How bright the face with this outward `normal` is.
fn face_shade(normal: Vec3) -> f32 {
    FACE_SHADES
        .iter()
        .find(|(face, _)| face.dot(normal) > 0.9)
        .map_or(1.0, |&(_, shade)| shade)
}

/// The light from the whole sky: lights everything the sun doesn't reach,
/// so shade is dim rather than black. A global resource, one constant term
/// in the shading — no cost per light or per pixel beyond that.
pub(super) fn skylight() -> GlobalAmbientLight {
    GlobalAmbientLight {
        color: config::SKYLIGHT_COLOR,
        brightness: config::SKYLIGHT_BRIGHTNESS,
        ..default()
    }
}

/// Lights the world from the sun's direction.
pub(super) fn spawn_sunlight(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            illuminance: config::SUNLIGHT_ILLUMINANCE,
            shadow_maps_enabled: true,
            ..default()
        },
        // A directional light shines along its forward; its position
        // doesn't matter.
        Transform::default().looking_to(-sun_direction(), Vec3::Y),
        Sunlight,
    ));
}

pub(super) fn despawn_sunlight(mut commands: Commands, lights: Query<Entity, With<Sunlight>>) {
    for entity in &lights {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_up_and_where_the_compass_says() {
        let direction = sun_direction();
        assert!((direction.length() - 1.0).abs() < 1e-5);
        assert!(direction.y > 0.0);
        // 150°: east of south, so +x and +z.
        assert!(direction.x > 0.0 && direction.z > 0.0);
    }

    #[test]
    fn the_sun_sits_out_along_its_direction_tilted_off_square() {
        let transform = sun_transform();
        let expected = sun_direction() * config::SUN_DISTANCE;
        assert!(transform.translation.abs_diff_eq(expected, 1e-3));
        // Tilted: its +z face no longer points straight back at the viewer.
        let face = transform.rotation * Vec3::Z;
        assert!(face.dot(-sun_direction()) < 0.99);
        assert!(face.dot(-sun_direction()) > 0.5);
    }

    #[test]
    fn every_face_of_the_sun_has_a_shade() {
        for (face, shade) in FACE_SHADES {
            assert_eq!(face_shade(face), shade);
        }
    }

    #[test]
    fn sunlight_shines_away_from_the_sun() {
        let light = Transform::default().looking_to(-sun_direction(), Vec3::Y);
        assert!(light.forward().dot(-sun_direction()) > 0.999);
    }
}
