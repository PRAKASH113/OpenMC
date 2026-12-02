//! The player: the body in the world that the controls move and the camera
//! follows.
//!
//! Owns the player entity — its model, where it starts, which way it's
//! looking ([`LookAngles`]) — and what happens to it: the game mode it plays
//! under (`game_mode`), the gravity and terrain collision that act on it
//! (`physics`), how its model is bound to its skeleton (`rig`), and how
//! that skeleton moves (`animation`). What the keys *ask* for is read in
//! [`crate::input`], which writes it into [`MovementIntent`]; how the camera
//! follows lives in [`crate::camera`]. Both depend on this module, never the
//! reverse.

mod animation;
#[cfg(debug_assertions)]
mod debug;
mod facing;
mod game_mode;
mod physics;
mod rig;

use bevy::prelude::*;

pub(crate) use game_mode::ActiveGameMode;
#[cfg(debug_assertions)]
pub(crate) use game_mode::in_creative;
pub(crate) use physics::{Crouch, Motion, StepSmoothing};

use crate::states::{GameState, InGameState};
use crate::world::{ActiveWorld, surface_height};

/// Marks the player entity.
#[derive(Component)]
pub(crate) struct Player;

/// A stand-in for the player that only idles: the same model, rigged and
/// animated, with no controls, physics or camera. The menu stands one in its
/// scene; see [`figure`].
#[derive(Component)]
pub(crate) struct Figure;

/// Which way the player is looking, as accumulated angles in radians.
///
/// Stored rather than read back from a transform: recovering Euler angles
/// from a quaternion every frame is lossy and drifts, and it makes clamping
/// pitch awkward. The two angles drive different things. Yaw turns the
/// player's body, and pitch only tilts the camera, so the model always stays
/// upright. [`crate::input`] updates both from the mouse, and
/// [`crate::camera`] reads both to place the view.
#[derive(Component, Default, Clone, Copy)]
pub(crate) struct LookAngles {
    /// Rotation around the vertical axis. Unbounded — it wraps naturally.
    pub yaw: f32,
    /// Rotation around the horizontal axis. Kept just short of straight up
    /// and down by the look control, so the view can never flip over.
    pub pitch: f32,
}

/// What the controls are asking the player to do this frame.
///
/// Written by `input::movement` every frame the game is playing, and acted on
/// by `physics`, which decides what actually happens — a jump only counts
/// from the ground, and collision can stop any of it.
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct MovementIntent {
    /// Horizontal velocity to move at, in world space, blocks per second.
    /// Always level (`y` is `0`).
    pub horizontal: Vec3,
    /// Vertical velocity while flying, blocks per second, positive up.
    /// Ignored on foot, where gravity decides vertical motion.
    pub vertical: f32,
    /// Whether a jump was asked for this frame. Ignored while flying.
    pub jump: bool,
    /// Whether the player is sneaking: on foot, holding the descend key.
    /// Always `false` in flight, where that key descends instead.
    pub sneak: bool,
}

/// What the attack button is asking for this frame: written by
/// `input::attack`, played by `animation` as punches.
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct AttackIntent {
    /// Clicked this frame: throw a punch, or queue one after the current.
    pub pressed: bool,
    /// Held down: keep punching.
    pub held: bool,
}

/// Whether the player is flying: no gravity, and free vertical movement.
///
/// Only ever `true` in Creative. `input::movement` switches it with a
/// double-tap of Space or Left Shift, and `game_mode` resets it whenever the
/// mode changes.
#[derive(Component, Default)]
pub(crate) struct Flying(pub bool);

/// The systems that move the player. `input` runs its controls before this
/// set, so physics acts on this frame's keys rather than last frame's.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlayerPhysics;

/// The player model, relative to the `assets/` folder.
///
/// Exported from Blockbench, 2 blocks tall with its origin between the feet,
/// and facing −Z — the same way Bevy's `Transform::forward` points, so it
/// needs no rotation to face where the player is going. Built facing north
/// in Blockbench, which is −Z.
///
/// It holds six meshes cut into rings at the joints and a twelve-bone
/// armature, but no skin weights: `rig` adds those when it loads. The
/// editable source is the Blockbench project `Player.bbmodel`.
const MODEL_PATH: &str = "models/player.glb";

/// Which block column the player starts in when a world loads, `(x, z)`.
/// The height is the ground's there (`world::surface_height`), plus
/// [`SPAWN_ABOVE_GROUND`].
const SPAWN_COLUMN: IVec2 = IVec2::new(8, 16);

/// How far above the ground the player's feet start, in blocks. Until the
/// ground has loaded it counts as solid, so the player waits in place; then
/// they drop the rest of the way onto it.
const SPAWN_ABOVE_GROUND: f32 = 1.0;

/// Spawns the player with each world, runs its game mode and physics, and
/// removes it afterwards.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        game_mode::register(app);
        #[cfg(debug_assertions)]
        debug::register(app);

        app.init_resource::<physics::CollisionEnabled>()
            .add_systems(OnEnter(GameState::InGame), spawn_player)
            .add_systems(OnExit(GameState::InGame), despawn_player)
            // `Playing` only: pausing freezes the player mid-air rather
            // than letting gravity carry on under the pause overlay.
            .add_observer(rig::rig_player_model)
            .add_systems(
                Update,
                animation::animate_figures.run_if(any_with_component::<Figure>),
            )
            .add_systems(
                Update,
                (
                    physics::apply_physics.in_set(PlayerPhysics),
                    // After physics, so the body turns toward where it
                    // actually went, and the stride follows both.
                    (
                        physics::settle_step_smoothing,
                        physics::settle_crouch,
                        facing::turn_body,
                        animation::animate_body,
                    )
                        .chain()
                        .after(PlayerPhysics),
                )
                    .run_if(in_state(InGameState::Playing)),
            );
    }
}

fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mode: Res<ActiveGameMode>,
    world: Res<ActiveWorld>,
) {
    let ground = surface_height(world.0, SPAWN_COLUMN.x, SPAWN_COLUMN.y);
    let spawn = Vec3::new(
        SPAWN_COLUMN.x as f32 + 0.5,
        ground + SPAWN_ABOVE_GROUND,
        SPAWN_COLUMN.y as f32 + 0.5,
    );
    // Start out looking toward the world origin, level.
    let facing = Transform::from_translation(spawn).looking_at(Vec3::ZERO.with_y(spawn.y), Vec3::Y);
    let (yaw, pitch, _) = facing.rotation.to_euler(EulerRot::YXZ);

    commands.spawn((
        Player,
        LookAngles { yaw, pitch },
        MovementIntent::default(),
        AttackIntent::default(),
        Flying(game_mode::starts_flying(mode.0)),
        physics::Motion::default(),
        StepSmoothing::default(),
        Crouch::default(),
        animation::Locomotion::default(),
        // Starts facing where it looks. Yaw only: the body never tilts.
        facing::BodyFacing::new(yaw),
        Transform::from_translation(spawn).with_rotation(Quat::from_rotation_y(yaw)),
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH))),
    ));
}

/// A [`Figure`] standing at `place`. The model faces `place`'s forward (−z).
pub(crate) fn figure(asset_server: &AssetServer, place: Transform) -> impl Bundle + use<> {
    (
        Figure,
        animation::Locomotion::standing(),
        place,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH))),
    )
}

fn despawn_player(mut commands: Commands, players: Query<Entity, With<Player>>) {
    for entity in &players {
        commands.entity(entity).despawn();
    }
}
