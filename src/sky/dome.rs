//! The sky dome: a sphere around the camera, coloured from the horizon up.
//!
//! The gradient lives in the vertex colours, worked out once when the mesh
//! is built: pale at the horizon, deep blue overhead, a haze below. A coarse
//! sphere is enough, since the colour only changes with height.

use bevy::asset::RenderAssetUsages;
use bevy::color::Mix;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::config::sky as config;

/// Around and up the sphere. The gradient only changes going up, so the
/// rings carry it; the segments only need to make the outline round.
const SEGMENTS: u32 = 24;
const RINGS: u32 = 16;

/// Below the horizon, the haze is fully in by this far down (as the sine of
/// the angle), so the horizon line itself stays soft.
const HAZE_DEPTH: f32 = 0.15;

/// The dome entity, a child of `SkyRoot`.
pub(super) fn bundle(mesh: Handle<Mesh>, material: Handle<StandardMaterial>) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    )
}

/// The dome's mesh: a sphere of [`config::SKY_RADIUS`] with the sky's
/// gradient in its vertex colours. Kept only on the GPU — nothing reads it
/// back.
pub(super) fn mesh() -> Mesh {
    let mut mesh = Sphere::new(config::SKY_RADIUS)
        .mesh()
        .uv(SEGMENTS, RINGS)
        .with_removed_attribute(Mesh::ATTRIBUTE_UV_0);
    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(positions) => positions
            .as_float3()
            .unwrap_or_default()
            .iter()
            .map(|&[_, y, _]| sky_color(y / config::SKY_RADIUS).to_f32_array())
            .collect(),
        None => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    mesh
}

/// The sky's colour at `height`: the sine of the angle above the horizon,
/// `-1` straight down to `1` straight up. Mixed in linear space, so the
/// blend between colours doesn't dip darker in the middle.
fn sky_color(height: f32) -> LinearRgba {
    let horizon = LinearRgba::from(config::HORIZON_COLOR);
    if height >= 0.0 {
        let up = height.min(1.0).powf(config::SKY_GRADIENT_EXPONENT);
        horizon.mix(&LinearRgba::from(config::ZENITH_COLOR), up)
    } else {
        let down = (-height / HAZE_DEPTH).min(1.0);
        horizon.mix(&LinearRgba::from(config::BELOW_HORIZON_COLOR), down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: LinearRgba, b: Color) -> bool {
        let b = LinearRgba::from(b);
        (a.red - b.red).abs() < 1e-5
            && (a.green - b.green).abs() < 1e-5
            && (a.blue - b.blue).abs() < 1e-5
    }

    #[test]
    fn the_gradient_runs_from_haze_through_horizon_to_zenith() {
        assert!(close(sky_color(1.0), config::ZENITH_COLOR));
        assert!(close(sky_color(0.0), config::HORIZON_COLOR));
        assert!(close(sky_color(-1.0), config::BELOW_HORIZON_COLOR));
        assert!(close(sky_color(-HAZE_DEPTH), config::BELOW_HORIZON_COLOR));
    }

    #[test]
    fn every_vertex_gets_a_colour() {
        let mesh = mesh();
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .map_or(0, |attribute| attribute.len());
        let colors = mesh
            .attribute(Mesh::ATTRIBUTE_COLOR)
            .map_or(0, |attribute| attribute.len());
        assert!(positions > 0);
        assert_eq!(positions, colors);
    }
}
