//! Player settings: game mode, gravity, jumping, and the body's size.
//!
//! Plain values, like the rest of `config/`. Movement speeds and the keys
//! stay in [`crate::config::input`] with the other control settings.

/// The two sets of rules the player can play under.
///
/// A settings-surface enum like [`crate::config::input::SprintMode`]: the
/// type and the starting value live here, and what each mode *does* belongs
/// to `player`. The names are placeholders borrowed from Minecraft until this
/// game settles on its own. Renaming is a change to this enum and its uses,
/// nothing structural.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameMode {
    /// Gravity always applies, there's no flight, and the testing-tool keys
    /// are switched off.
    Survival,
    /// Gravity applies until the player takes off: double-tap
    /// [`crate::config::input::UP`] to fly, double-tap
    /// [`crate::config::input::DOWN`] to land again. Testing-tool keys work.
    Creative,
}

/// Which [`GameMode`] the game starts in.
pub const INITIAL_GAME_MODE: GameMode = GameMode::Creative;

/// Whether entering [`GameMode::Creative`] starts the player already flying,
/// rather than on foot waiting for a double-tap of Space. Applies every time
/// Creative is entered, whether at startup or through
/// [`crate::config::input::TOGGLE_GAME_MODE`].
pub const CREATIVE_STARTS_FLYING: bool = false;

/// Downward acceleration while not flying, in blocks per second squared.
/// Minecraft's is about 32.
pub const GRAVITY: f32 = 32.0;

/// Upward speed a jump starts with, in blocks per second. `8.9` clears a
/// one-block step with a little room to spare under [`GRAVITY`]
/// (peak height = speed² / 2g ≈ 1.24 blocks).
pub const JUMP_SPEED: f32 = 8.9;

/// The fastest the player can fall, in blocks per second, however long the
/// fall. Also keeps a long fall from covering so much ground in one frame
/// that collision has to take many small steps to follow it.
pub const TERMINAL_VELOCITY: f32 = 60.0;

/// Width of the player's collision box on both horizontal axes, in blocks.
/// Narrower than the 1-block-wide model (arms included), the same way
/// Minecraft's 0.6 hitbox is narrower than its player, so the player fits
/// through one-block gaps.
pub const HITBOX_WIDTH: f32 = 0.6;

/// Height of the player's collision box, in blocks, from the feet up.
/// Slightly under the model's 2 blocks, so the player fits through two-block
/// gaps without catching on the ceiling.
pub const HITBOX_HEIGHT: f32 = 1.9;

/// Whether hitting a wall cancels a `SprintMode::DoubleTap` sprint that's
/// already engaged, requiring a fresh double-tap to resume it once past the
/// obstacle.
///
/// Requested: running into a block and jumping over it, while still holding
/// the movement key, otherwise keeps the old sprint engaged the whole way —
/// it never got a chance to disengage, since sprint only turns off when
/// every movement key is released. Only affects `DoubleTap`: `Hold` mode
/// reads `SPRINT_HOLD_KEY` fresh every frame regardless, so there's no
/// sticky flag for a collision to reset. See `player::physics::Motion`,
/// which tracks whether the *last* move was stopped on `x`/`z` — never `y`,
/// since landing blocks that axis every frame while walking and must never
/// cancel sprint on its own.
pub const RESET_SPRINT_ON_COLLISION: bool = true;

// --------------------------------------------------------------- animation
//
// The body is animated procedurally: no animation file, just the model's
// joints turned each frame from how the body is actually moving. A walk and
// a run are timed by distance travelled and blend by speed; the stride turns
// to follow the direction of travel, so walking backwards or sideways looks
// it; and jumping, falling and landing each have a pose. See
// `player::animation`.

// ---- walk

/// How far each leg swings forward and back from the hip at a walk, in
/// degrees.
pub const LEG_SWING_DEGREES: f32 = 35.0;

/// How far each arm swings from the shoulder at a walk, in degrees. A little
/// less than the legs, the way arms follow rather than drive a stride.
pub const ARM_SWING_DEGREES: f32 = 28.0;

/// How far a knee folds at a walk, in degrees, at its deepest: as its leg
/// swings forward, lifting the foot clear. It straightens again as the leg
/// swings back.
pub const KNEE_BEND_DEGREES: f32 = 45.0;

/// How far an elbow folds at a walk, in degrees, at its deepest: as its arm
/// swings forward. It never fully straightens while walking, which keeps the
/// arms from looking stiff.
pub const ELBOW_BEND_DEGREES: f32 = 30.0;

/// How far the chest twists against the hips at a walk, in degrees: the
/// shoulder over the back leg comes forward. Small, or it reads as a swagger.
pub const CHEST_TWIST_DEGREES: f32 = 6.0;

/// Blocks travelled per full stride: left leg forward, back, and forward
/// again. Longer reads as slower, calmer steps for the same speed. At the
/// walking speed of 4.3 blocks per second, 2.4 is about 1.8 strides a
/// second.
pub const STRIDE_LENGTH: f32 = 2.4;

/// How quickly the stride fades in when the player starts moving and back to
/// rest when they stop, jump, or take off, and how quickly a walk turns into
/// a run. Higher is snappier. Roughly, a change is mostly done in
/// `1 / SWING_BLEND_RATE` seconds.
pub const SWING_BLEND_RATE: f32 = 10.0;

/// How far the lead leg steps out sideways when strafing, in degrees. Only
/// the leg on the side being moved towards steps out; the other follows by
/// lifting its knee, so the legs never cross through each other.
pub const SIDE_STEP_DEGREES: f32 = 16.0;

// ---- run

/// The speed, in blocks per second, at which a walk starts turning into a
/// run. Walking is 4.3.
pub const RUN_START_SPEED: f32 = 6.0;

/// The speed, in blocks per second, at which the gait is fully a run.
/// Sprinting is 12.9.
pub const RUN_FULL_SPEED: f32 = 10.0;

/// How far each leg swings from the hip at a run, in degrees.
pub const RUN_LEG_SWING_DEGREES: f32 = 55.0;

/// How far each arm swings from the shoulder at a run, in degrees.
pub const RUN_ARM_SWING_DEGREES: f32 = 50.0;

/// How far a knee folds at a run, in degrees, at its deepest: the heel kicks
/// up behind as the leg swings through.
pub const RUN_KNEE_BEND_DEGREES: f32 = 100.0;

/// How bent the knees stay through a run, in degrees, even on the leg
/// carrying the weight.
pub const RUN_KNEE_STANCE_DEGREES: f32 = 15.0;

/// How bent the elbows are at a run, in degrees: close to a right angle,
/// pumping with the shoulders.
pub const RUN_ELBOW_BEND_DEGREES: f32 = 85.0;

/// How far the body leans into a forward run, in degrees.
pub const RUN_LEAN_DEGREES: f32 = 12.0;

/// Blocks travelled per full stride at a run. Longer than the walk's
/// [`STRIDE_LENGTH`], so a run covers ground with bigger steps, not just
/// faster ones.
pub const RUN_STRIDE_LENGTH: f32 = 4.2;

/// How far the body bobs up as it leaves the ground between steps at a run,
/// in blocks.
pub const RUN_BOB: f32 = 0.05;

// ---- jumping, falling, landing

/// How quickly the body takes on, and drops, the jumping and falling pose.
/// Same sense as [`SWING_BLEND_RATE`].
pub const AIR_BLEND_RATE: f32 = 8.0;

/// How far the knees tuck up while rising from a jump, in degrees.
pub const JUMP_KNEE_TUCK_DEGREES: f32 = 55.0;

/// How far the arms raise while rising from a jump, in degrees.
pub const JUMP_ARM_RAISE_DEGREES: f32 = 35.0;

/// How far the arms spread out to the sides while falling, in degrees, for
/// balance.
pub const FALL_ARM_SPREAD_DEGREES: f32 = 40.0;

/// How deep a landing squat goes at its hardest, in blocks the hips drop.
/// The knees and hips bend to keep the feet planted under the body.
pub const LANDING_MAX_DROP: f32 = 0.22;

/// The falling speed, in blocks per second, that gives the deepest landing.
/// Softer landings squat less. A jump on flat ground lands at about 9.
pub const LANDING_FULL_IMPACT_SPEED: f32 = 16.0;

/// How long a landing squat takes to reach its deepest, in seconds. It
/// recovers over about five times that.
pub const LANDING_SQUAT_TIME: f32 = 0.07;

// ---- facing and looking

/// How fast the body turns to face the way it's moving, in degrees per
/// second. Fast, so pressing a new direction turns the body almost at once.
pub const BODY_TURN_RATE_DEGREES: f32 = 720.0;

/// How fast the body turns on the spot, standing, when the head can't look
/// far enough round, in degrees per second. Slower than turning while
/// moving: it shuffles round in small steps.
pub const TURN_IN_PLACE_RATE_DEGREES: f32 = 300.0;

/// How far the head turns left or right from the chest, at most, in degrees.
pub const HEAD_YAW_LIMIT_DEGREES: f32 = 70.0;

/// How far the head tilts up or down, at most, in degrees.
pub const HEAD_PITCH_LIMIT_DEGREES: f32 = 50.0;

/// How far the chest twists to help the head look round, at most, in
/// degrees. With [`HEAD_YAW_LIMIT_DEGREES`], this is how far round the body
/// can look without turning.
pub const CHEST_LOOK_DEGREES: f32 = 25.0;

/// Standing, once the body starts turning on the spot, it keeps turning
/// until the look is within this many degrees of straight ahead. Turning
/// only to the edge of reach would leave the head at its limit, ready to
/// trigger another turn at the slightest movement.
pub const TURN_IN_PLACE_SETTLE_DEGREES: f32 = 15.0;

/// How quickly the head and chest follow where the camera looks. Same sense
/// as [`SWING_BLEND_RATE`].
pub const LOOK_BLEND_RATE: f32 = 12.0;

// ---- stepping up

/// The tallest step the player walks straight onto without jumping, in
/// blocks: a slab or a stair. A full block is a jump.
pub const STEP_HEIGHT: f32 = 0.5;

/// How quickly the body and camera catch up after stepping up, which moves
/// the player's position at once. Higher is snappier. Same sense as
/// [`SWING_BLEND_RATE`].
pub const STEP_SMOOTHING_RATE: f32 = 14.0;

/// How far the leading knee lifts to climb a step, in degrees, at the moment
/// of stepping up. The hip lifts by half as much.
pub const CLIMB_KNEE_LIFT_DEGREES: f32 = 60.0;

// ---- falling and idling

/// How far a fall has to drop, in blocks, before the arms start spreading
/// out for balance. A jump comes down about 1.2 blocks, so jumping on flat
/// ground and stepping off a single block barely spread them.
pub const FALL_SPREAD_START_HEIGHT: f32 = 1.5;

/// How far a fall has to drop, in blocks, for the arms to spread all the
/// way ([`FALL_ARM_SPREAD_DEGREES`]).
pub const FALL_SPREAD_FULL_HEIGHT: f32 = 12.0;

/// Standing still, how long the body waits before maybe doing something —
/// stretching, tapping a foot, looking at a hand — in seconds. A random wait
/// between this and [`IDLE_MAX_SECONDS`], fresh each time.
pub const IDLE_MIN_SECONDS: f32 = 8.0;

/// The longest wait between idle actions, in seconds.
pub const IDLE_MAX_SECONDS: f32 = 20.0;

/// When a wait runs out, the chance an idle action actually plays, `0` to
/// `1`. Otherwise the body just keeps standing and waits again, so actions
/// stay occasional rather than back to back.
pub const IDLE_ACTION_CHANCE: f32 = 0.6;

/// One breath in and out while standing still, in seconds.
pub const BREATH_SECONDS: f32 = 4.2;

/// How far the chest rises with each breath, in degrees. Subtle.
pub const BREATH_DEGREES: f32 = 2.0;

// ---- running jumps

/// A running jump becomes a leap: the leg swinging forward at take-off
/// reaches forward by this much at the hip, in degrees, the other back by
/// three quarters of it. Scaled by how fast the jump was.
pub const LEAP_HIP_DEGREES: f32 = 40.0;

/// How far the back leg's knee folds in a leap, heel kicked up, in degrees.
/// The front knee folds a little over half as much.
pub const LEAP_KNEE_DEGREES: f32 = 75.0;

// ---- flying

/// How quickly the flying pose takes over, and lets go, per second.
pub const FLY_BLEND_RATE: f32 = 6.0;

/// How quickly the body leans into a new direction of flight, per second.
/// Slower than walking: a flying body swings round like it has weight.
pub const FLY_LEAN_RATE: f32 = 4.0;

/// How far the body leans into its direction of flight at flying speed, in
/// degrees. It pivots at the chest, so the legs swing out behind.
pub const FLY_LEAN_DEGREES: f32 = 35.0;

/// How far it leans at full sprint-flying speed, in degrees: close to
/// horizontal.
pub const FLY_SPRINT_LEAN_DEGREES: f32 = 70.0;

/// When the body starts moving in the air, the chance it bends one knee —
/// the one on the side it's heading toward — until it stops, `0` to `1`.
pub const FLY_KNEE_CHANCE: f32 = 0.5;

/// How far that knee folds, in degrees. Its hip lifts a bit over half as
/// much.
pub const FLY_KNEE_DEGREES: f32 = 95.0;

/// Rising fast, one knee pulls up high and the arms go down and out — a
/// launch. How far the knee folds at full launch, in degrees.
pub const FLY_LAUNCH_KNEE_DEGREES: f32 = 105.0;

/// The rising speed, in blocks per second, that gives a full launch pose.
/// Flying up is 12.
pub const FLY_LAUNCH_SPEED: f32 = 10.0;

/// How far the body rolls into a turn at most, in degrees.
pub const FLY_BANK_DEGREES: f32 = 25.0;

/// One slow float up and down, hovering, in seconds.
pub const FLY_HOVER_SECONDS: f32 = 2.6;

/// How far the body floats up and down hovering, in blocks.
pub const FLY_HOVER_BOB: f32 = 0.05;

/// The falling speed, in blocks per second, that gives a full dive: the body
/// pointing head-first along its path, arms swept back. Flying down is 12.
pub const FLY_DIVE_SPEED: f32 = 10.0;

/// No dive within this many blocks of the ground: flying down that low keeps
/// the body upright, and a dive from higher eases out on the way down, so it
/// arrives ready for a soft landing.
pub const FLY_DIVE_MIN_HEIGHT: f32 = 4.0;

/// Rising fast for this many seconds turns the launch pose into a soar: body
/// straight up, legs together, one fist overhead.
pub const FLY_SOAR_AFTER_SECONDS: f32 = 2.0;

/// Touching down out of flight squats no harder than this, `0` to `1` of the
/// hardest landing: a flier sets down, it doesn't crash.
pub const FLY_LANDING_MAX_IMPACT: f32 = 0.3;

// ---- sneaking

/// How far the hips drop when sneaking, in blocks. The knees and hips bend
/// to keep the feet planted.
pub const SNEAK_DROP: f32 = 0.15;

/// How far the back hunches forward when sneaking, in degrees. The head
/// tilts most of the way back up, to keep looking ahead.
pub const SNEAK_LEAN_DEGREES: f32 = 20.0;

/// How quickly the body crouches down and stands back up, per second.
pub const SNEAK_BLEND_RATE: f32 = 12.0;

/// Height of the collision box while crouched, in blocks: low enough to
/// sneak under a 1.5-block gap. Letting go of sneak under a ceiling keeps
/// the player crouched until there's room to stand.
pub const CROUCHED_HITBOX_HEIGHT: f32 = 1.5;

/// Sneaking on the ground never walks off a drop deeper than this, in
/// blocks: the player stops at the edge instead and slides along it.
/// Over half a block, so stepping down off a slab or stair still works.
pub const SNEAK_EDGE_DEPTH: f32 = 0.6;

/// How far the third-person camera's pivot lowers when fully crouched, in
/// blocks — the head drops further than the hips, since the back hunches.
pub const SNEAK_CAMERA_DROP: f32 = 0.3;

// ---- punching

/// How long one full punch (a click) takes, wind-up to recovery, seconds.
pub const PUNCH_CROSS_SECONDS: f32 = 0.4;

/// How long one jab takes while the button is held, seconds: holding
/// punches at about four a second.
pub const PUNCH_JAB_SECONDS: f32 = 0.25;

/// How far the body twists into a full punch, degrees. A jab twists less.
pub const PUNCH_TWIST_DEGREES: f32 = 25.0;

/// How quickly the fists come up to guard and drop again, per second.
pub const PUNCH_GUARD_BLEND_RATE: f32 = 10.0;
