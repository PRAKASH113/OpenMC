//! Third-person view: keeps the world camera behind the player.
//!
//! The camera circles a point at the player's head, at a fixed distance, and
//! always looks at it. Looking around swings the camera around the player.
//! It has no collision yet, so it can clip into hills (`docs/AUDIT.md`, 4.4).

use bevy::prelude::*;

use super::WorldCamera;
use crate::config::camera as config;
use crate::config::player::SNEAK_CAMERA_DROP;
use crate::player::{Crouch, LookAngles, Player, StepSmoothing};

/// What the camera reads from the player.
type PlayerView = (
    Ref<'static, Transform>,
    Ref<'static, LookAngles>,
    Ref<'static, StepSmoothing>,
    Ref<'static, Crouch>,
);

/// Moves the world camera behind the player, following the body as drawn:
/// lower just after a step up ([`StepSmoothing`]) and while crouched
/// ([`SNEAK_CAMERA_DROP`]).
pub(super) fn follow_player(
    player: Query<PlayerView, With<Player>>,
    mut camera: Query<&mut Transform, (With<WorldCamera>, Without<Player>)>,
) {
    let Ok((player_transform, angles, smoothing, crouch)) = player.single() else {
        return;
    };
    // IMP: skip the frame unless something the camera reads changed. Covers
    // standing still and all of `Paused`, before the camera is touched.
    if !player_transform.is_changed()
        && !angles.is_changed()
        && !smoothing.is_changed()
        && !crouch.is_changed()
    {
        return;
    }
    let Ok(mut camera_transform) = camera.single_mut() else {
        return;
    };

    let drawn_at =
        player_transform.translation + Vec3::Y * (smoothing.0 - SNEAK_CAMERA_DROP * crouch.0);
    *camera_transform = third_person_transform(drawn_at, *angles);
}

/// The camera's place for a player at `player_position` looking along
/// `angles`: [`config::THIRD_PERSON_DISTANCE`] behind a pivot
/// [`config::THIRD_PERSON_PIVOT_HEIGHT`] above the feet, facing the pivot.
/// Looking down swings the camera up and over the player.
fn third_person_transform(player_position: Vec3, angles: LookAngles) -> Transform {
    let rotation = Quat::from_euler(EulerRot::YXZ, angles.yaw, angles.pitch, 0.0);
    let pivot = player_position + Vec3::Y * config::THIRD_PERSON_PIVOT_HEIGHT;
    let offset = rotation * Vec3::Z * config::THIRD_PERSON_DISTANCE;

    Transform::from_translation(pivot + offset).with_rotation(rotation)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 1e-4;

    fn pivot_of(player_position: Vec3) -> Vec3 {
        player_position + Vec3::Y * config::THIRD_PERSON_PIVOT_HEIGHT
    }

    #[test]
    fn looking_straight_ahead_puts_the_camera_directly_behind() {
        let player = Vec3::new(3.0, 10.0, -2.0);
        let camera = third_person_transform(player, LookAngles::default());

        // Facing −Z, so "behind" is +Z, at pivot height.
        let expected = pivot_of(player) + Vec3::Z * config::THIRD_PERSON_DISTANCE;
        assert!(camera.translation.abs_diff_eq(expected, EPSILON));
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Z, EPSILON));
    }

    #[test]
    fn the_camera_is_always_the_configured_distance_from_the_pivot() {
        let player = Vec3::new(-7.0, 4.0, 11.0);
        for (yaw, pitch) in [(0.0, 0.0), (1.2, -0.6), (-2.5, 0.9), (4.0, -1.4)] {
            let camera = third_person_transform(player, LookAngles { yaw, pitch });
            let distance = camera.translation.distance(pivot_of(player));
            assert!(
                (distance - config::THIRD_PERSON_DISTANCE).abs() < EPSILON,
                "yaw {yaw}, pitch {pitch}: camera {distance} from the pivot"
            );
        }
    }

    #[test]
    fn the_camera_always_looks_at_the_pivot() {
        let player = Vec3::new(5.0, 0.0, 5.0);
        for (yaw, pitch) in [(0.3, -0.4), (-1.7, 0.2), (3.0, -1.1)] {
            let camera = third_person_transform(player, LookAngles { yaw, pitch });
            let toward_pivot = (pivot_of(player) - camera.translation).normalize();
            assert!(
                camera.forward().abs_diff_eq(toward_pivot, EPSILON),
                "yaw {yaw}, pitch {pitch}: camera doesn't face the player"
            );
        }
    }

    #[test]
    fn looking_down_raises_the_camera_above_the_pivot() {
        let player = Vec3::ZERO;
        let camera = third_person_transform(
            player,
            LookAngles {
                yaw: 0.0,
                pitch: -0.5,
            },
        );
        assert!(camera.translation.y > pivot_of(player).y);
    }
}
