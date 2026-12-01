//! Distance fog: the air between the camera and the far terrain.
//!
//! Fades the land into the horizon colour as it gets far away, which does
//! two jobs: it gives the world depth, and it hides the edge of the loaded
//! world, so the terrain never just stops against the sky. It ends just
//! inside the render distance, worked out from it, so raising the render
//! distance pushes the fog back with it.
//!
//! A per-pixel step of the terrain's own shading, no extra pass. The sky's
//! own material opts out (`fog_enabled: false`), since the sky *is* the
//! colour the fog fades to.

use bevy::prelude::*;

use crate::camera::WorldCamera;
use crate::config::sky as config;
use crate::config::world::{CHUNK_SIZE, RENDER_DISTANCE};

/// Gives the world camera its fog as soon as it's spawned.
pub(super) fn add_fog(added: On<Add<WorldCamera>>, mut commands: Commands) {
    commands.entity(added.entity).insert(fog());
}

/// The fog: clear up to [`config::FOG_START`] of the render distance, fully
/// the horizon colour at [`config::FOG_END`] of it, with a soft glow of
/// sunlight in it looking toward the sun.
fn fog() -> DistanceFog {
    let (start, end) = fog_distances();
    DistanceFog {
        color: config::HORIZON_COLOR,
        directional_light_color: config::FOG_SUN_GLOW,
        directional_light_exponent: config::FOG_SUN_GLOW_EXPONENT,
        falloff: FogFalloff::Linear { start, end },
    }
}

/// Where the fog starts and where it's complete, in blocks from the camera.
fn fog_distances() -> (f32, f32) {
    let reach = (RENDER_DISTANCE * CHUNK_SIZE) as f32;
    (reach * config::FOG_START, reach * config::FOG_END)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fog_is_complete_before_the_edge_of_the_loaded_world() {
        let (start, end) = fog_distances();
        assert!(start > 0.0 && start < end);
        assert!(end < (RENDER_DISTANCE * CHUNK_SIZE) as f32);
        assert!(end < config::SKY_RADIUS);
    }
}
