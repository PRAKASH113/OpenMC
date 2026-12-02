# Configuration

How `config/` is organized, the conventions every file in it follows, and —
below that — every setting it currently holds, grouped by file, with its
value and what it does.

The reference section is a snapshot: `config/`'s source, with its `///`
comments, is still the source of truth, and this file can drift out of date
the moment a value changes without the doc being updated in the same commit.
When in doubt, or when this file looks stale, read the constant itself —
its doc comment carries the full reasoning that a table row here only
summarizes.

## One file per thing configured

Each file in `config/` groups settings by *what they affect*, not by type:

| File | Owns |
| --- | --- |
| `window.rs` | Title, size, borderless, fullscreen, present mode |
| `input.rs` | Key bindings, mouse sensitivity, movement speeds, sprint |
| `camera.rs` | Field of view, third-person distance and pivot height |
| `world.rs` | Chunk size, render distance, world height, terrain noise |
| `player.rs` | Game mode, gravity, jump, terminal velocity, hitbox |
| `debug.rs` | The testing-tools master switch, and every testing feature's starting state |

Adding a setting means picking the file for what it configures — if none
fits, that's usually a sign a new domain needs its own file, not that an
existing one should absorb an unrelated concern.

## What belongs here vs. in the domain module

`config/` holds plain values: constants, and the occasional small enum for a
choice with more than two states. It never contains logic, and never touches
the engine — turning a value into an actual Bevy setting (a `Projection`, a
`WindowResolution`, a spawned entity) is the consuming module's job, not
`config`'s.

The reverse also holds: a value that isn't actually a *setting* — something
a person would tune — stays with the code that owns it instead of moving
here for its own sake. Camera draw order and the look-pitch clamp are both
examples: they're implementation details or safety limits, not preferences,
so they live in `camera_world.rs` and `input::look` respectively, not in
`config::camera`.

## The settings-surface enum pattern

A handful of settings are a choice between named modes, not a single value:
`config::input::SprintMode`, `config::debug::ChunkGridMode`,
`config::player::GameMode`. All three follow the same split:

- **The enum itself, and which variant is active, live in `config`.** That's
  the part someone would actually reach in to change.
- **What each variant *does* belongs to the module that acts on it** —
  `input::movement` for `SprintMode`, `render::debug` for `ChunkGridMode`,
  `player::game_mode` for `GameMode`.

This keeps a mode switch a one-line change in `config` (or, for `GameMode`
and `ChunkGridMode`, a runtime hotkey) without the module that interprets it
needing to change at all.

## The two-gate debug pattern

Every testing-only feature (`world::debug`, `render::debug`, `player::debug`)
is gated twice, not once:

1. **`#[cfg(debug_assertions)]`** — compiled out of release entirely. A
   testing tool that could theoretically reach a shipped build is one that
   wasn't gated tightly enough.
2. **`config::debug::TESTING_TOOLS_ENABLED`** — a plain runtime `bool`, debug
   builds only. Being a debug build isn't the same as *actively testing*
   right now, so this stays independent: with it `false`, a testing hotkey's
   system is never even added to the schedule, not merely skipped.

On top of both, every testing hotkey also requires
[`crate::config::player::GameMode::Creative`] — Survival is meant to play
the way the game ships, so testing tools stay out of it regardless of the
two gates above.

A few features go further and expose an `_INITIALLY_*` constant —
`CHUNK_LOCK_INITIALLY_ENGAGED`, `WIREFRAME_INITIALLY_VISIBLE`,
`COLLISION_INITIALLY_DISABLED`, and the like — so a feature can start already
active instead of needing its hotkey pressed first. Each of these is itself
gated on `TESTING_TOOLS_ENABLED`: without that guard, a feature could start
in a state its own hotkey doesn't exist to undo (a permanently locked world,
collision that never comes back on), since the hotkey is only registered
when testing tools are enabled in the first place.

The state a testing feature acts on (`world::ChunkLock`,
`player::physics::CollisionEnabled`) is itself a normal, unconditional
resource or component — only the *hotkey that changes it* lives behind
`#[cfg(debug_assertions)]`. That's what lets the systems that read it (chunk
loading, player physics) stay identical in every build: always "off" in
release, since nothing there can ever set it otherwise, rather than needing
an `Option` or a second code path.

## Adding a setting

- Decide which file it configures (the table above), or whether it needs a
  new one.
- If it's a genuine player-facing choice with more than two states, consider
  the settings-surface enum pattern.
- If it's a testing-only toggle, follow the two-gate pattern, including an
  `_INITIALLY_*` constant if starting pre-activated is useful.
- Document its contract with a `///` comment — what it does, its unit if
  it's a physical quantity, and *why* the default is what it is when that
  isn't obvious. That comment is the source of truth this file deliberately
  doesn't duplicate.

See [`docs/ARCHITECTURE.md`](ARCHITECTURE.md) for how each domain module
that *reads* these settings fits together, and
[`docs/IMPROVEMENTS.md`](IMPROVEMENTS.md) for why particular values or
patterns were chosen.

---

## Reference: every setting, by file

### `window.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `TITLE` | `"OpenMC"` | Shown in the window header and the OS task switcher. |
| `WIDTH` | `1280` | Starting window width, logical pixels (points). |
| `HEIGHT` | `720` | Starting window height, logical pixels. |
| `BORDERLESS` | `false` | Start without the OS title bar and border. Only the starting value — `F10` flips it at runtime. |
| `FULLSCREEN` | `false` | Start in fullscreen. Only the starting value — `F11` flips it at runtime; leaving it restores `WIDTH` x `HEIGHT`. |
| `PRESENT_MODE` | `PresentMode::AutoNoVsync` | How finished frames reach the display. `AutoVsync`/`AutoNoVsync` pick the best mode the driver supports; `Fifo`, `Mailbox`, `Immediate` force one specific mode. Vsync is off so the debug window shows the real frame rate; `AutoVsync` is the tear-free choice. |
| `MAX_FPS` | `Some(120.0)` | Most frames drawn per second, or `None` for no cap. Applied through the `bevy_framepace` crate; with vsync on, the lower of this and the screen's refresh rate wins. |

### `input.rs`

Movement:

| Constant | Value | What it does |
| --- | --- | --- |
| `FORWARD` | `W` | Move the way the player is facing, level with the ground. |
| `BACKWARD` | `S` | Move opposite the player's facing. |
| `LEFT` | `A` | Strafe left. |
| `RIGHT` | `D` | Strafe right. |
| `UP` | `Space` | Jump on foot; double-tap to take off in Creative; rise while flying (double-tap and hold for double speed). |
| `DOWN` | `Left Shift` | On foot: hold to sneak. Descend while flying; double-tap to land in Creative. |

Attack:

| Constant | Value | What it does |
| --- | --- | --- |
| `ATTACK` | Left mouse button | Click to throw one punch; hold to keep punching. |

Game:

| Constant | Value | What it does |
| --- | --- | --- |
| `PAUSE` | `Escape` | Pause and resume. |
| `TOGGLE_GAME_MODE` | `F4` | Switch between `config::player::GameMode`s. Works in every mode. |

Window:

| Constant | Value | What it does |
| --- | --- | --- |
| `TOGGLE_BORDERLESS` | `F10` | Toggle the OS title bar and border. |
| `TOGGLE_FULLSCREEN` | `F11` | Toggle fullscreen; leaving it restores the configured window size. |

Control settings:

| Constant | Value | What it does |
| --- | --- | --- |
| `LOOK_SENSITIVITY` | `0.002` | Radians of view rotation per pixel of mouse movement. |
| `WALK_SPEED` | `4.3` | Movement speed on foot, blocks/second (Minecraft: ~4.3). |
| `FLY_SPEED` | `12.0` | Movement speed while flying, blocks/second, every axis. |
| `FAST_ASCENT_MULTIPLIER` | `2.0` | Extra rise speed after a double-tap of `UP` while flying, held. |
| `SNEAK_MULTIPLIER` | `0.3` | Speed multiplier while sneaking (holding Left Shift on foot). No sprinting while sneaking. |
| `SPRINT_MULTIPLIER` | `3.0` | Speed multiplier while sprinting, on foot or flying. |
| `SprintMode` (enum) | — | `DoubleTap` (any movement key, stays engaged until all released) or `Hold` (a dedicated key). Which variant is live is a compile-time choice, not a runtime one. |
| `SPRINT_MODE` | `SprintMode::DoubleTap` | Which trigger is active. |
| `DOUBLE_TAP_WINDOW` | `0.3` (seconds) | How quickly two presses of a key must follow each other to count as a double-tap — sprint, take off, land, fast ascent. |
| `SPRINT_HOLD_KEY` | `Left Control` | Held to sprint when `SPRINT_MODE` is `Hold`. |

Debug (`#[cfg(debug_assertions)]`, and testing-tool keys additionally gated by `TESTING_TOOLS_ENABLED` and `GameMode::Creative` — see "The two-gate debug pattern" above):

| Constant | Value | What it does |
| --- | --- | --- |
| `TOGGLE_CHUNK_LOCK` | `F9` | Freeze whichever chunks are currently loaded. See `world::debug`. |
| `TOGGLE_WIREFRAME` | `F8` | Toggle wireframe rendering on every chunk mesh. See `render::debug`. |
| `TOGGLE_CHUNK_GRID` | `F7` | Cycle the chunk-bounds grid around the player's chunk. See `render::debug`. |
| `DEBUG_MODIFIER` | `Left Alt` | Held with `TOGGLE_CHUNK_GRID` to lock the grid instead of cycling it. |
| `TOGGLE_SEA_LEVEL_LINE` | `F6` | Toggle the sea-level marker grid. See `render::debug`. |
| `TOGGLE_COLLISION` | `F5` | Toggle the player's terrain collision (noclip). See `player::debug`. |
| `TOGGLE_DEBUG_WINDOW` | `F3` | Open or close the debug window (FPS, chunks, triangles, entity counts by kind). See `ui::debug_window`. |

A unit test (`no_key_is_bound_to_two_actions`) fails if any two of the above share a key.

### `camera.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `FOV_DEGREES` | `60.0` | Vertical field of view. Bevy's default is 45°; a common "FPS" feel is 90-110°. |
| `THIRD_PERSON_DISTANCE` | `4.0` (blocks) | How far the camera sits back from its pivot. Minecraft's own third-person view uses 4. |
| `THIRD_PERSON_PIVOT_HEIGHT` | `1.6` (blocks) | Height above the player's feet the camera orbits and looks at — roughly eye level on the 2-block model. |
| `MENU_CAMERA_OFFSET` | `[0.0, 1.4, 4.5]` (blocks) | Where the menu's camera stands, from the menu figure's feet: in front of it, a little above. |
| `MENU_LOOK_OFFSET` | `[-1.3, 1.0, 0.0]` (blocks) | Where the menu's camera looks, from the figure's feet: to its left, so it stands right of centre and the buttons have the left. |

### `player.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `GameMode` (enum) | — | `Survival` (gravity always applies, no flight, testing tools off) or `Creative` (can fly, testing tools on). Names are placeholders borrowed from Minecraft. |
| `INITIAL_GAME_MODE` | `GameMode::Creative` | Which `GameMode` the game starts in. |
| `CREATIVE_STARTS_FLYING` | `false` | Whether entering Creative starts the player already flying. |
| `GRAVITY` | `32.0` (blocks/s²) | Downward acceleration while not flying. Minecraft's is about 32. |
| `JUMP_SPEED` | `8.9` (blocks/s) | Upward speed a jump starts with. Clears a one-block step (peak height ≈ 1.24 blocks). |
| `TERMINAL_VELOCITY` | `60.0` (blocks/s) | Fastest the player can fall, however long the fall. |
| `HITBOX_WIDTH` | `0.6` (blocks) | Width of the player's collision box on both horizontal axes — narrower than the 1-block model, like Minecraft's 0.6 hitbox. |
| `HITBOX_HEIGHT` | `1.9` (blocks) | Height of the collision box from the feet up — slightly under the model's 2 blocks. |
| `CROUCHED_HITBOX_HEIGHT` | `1.5` (blocks) | Height of the collision box while crouched; under a ceiling lower than standing height the player stays crouched. |
| `RESET_SPRINT_ON_COLLISION` | `true` | Whether hitting a wall cancels a `SprintMode::DoubleTap` sprint already engaged. Only affects `DoubleTap`. |
| `LEG_SWING_DEGREES` | `35.0` | How far each leg swings forward and back from the hip at a walk. |
| `ARM_SWING_DEGREES` | `28.0` | How far each arm swings from the shoulder at a walk. |
| `KNEE_BEND_DEGREES` | `45.0` | Deepest knee fold at a walk, as the leg swings forward. Straightens as it swings back. |
| `ELBOW_BEND_DEGREES` | `30.0` | Deepest elbow fold at a walk, as the arm comes forward. Never fully straight while walking. |
| `CHEST_TWIST_DEGREES` | `6.0` | How far the chest twists against the hips at a walk; the shoulder over the back leg leads. |
| `STRIDE_LENGTH` | `2.4` (blocks) | Distance travelled per full stride (left leg forward, back, forward again). Longer reads as calmer steps. |
| `SWING_BLEND_RATE` | `10.0` (per second) | How quickly the stride fades in and out, and how quickly a walk turns into a run. Higher is snappier. |
| `SIDE_STEP_DEGREES` | `16.0` | How far the leading leg steps out when strafing. |
| `RUN_START_SPEED` | `6.0` (blocks/s) | Speed at which a walk starts turning into a run. Walking is 4.3. |
| `RUN_FULL_SPEED` | `10.0` (blocks/s) | Speed at which the gait is fully a run. Sprinting is 12.9. |
| `RUN_LEG_SWING_DEGREES` | `55.0` | Hip swing at a run. |
| `RUN_ARM_SWING_DEGREES` | `50.0` | Shoulder swing at a run. |
| `RUN_KNEE_BEND_DEGREES` | `100.0` | Deepest knee fold at a run: the heel kicks up behind. |
| `RUN_KNEE_STANCE_DEGREES` | `15.0` | How bent the knees stay through a run, even under load. |
| `RUN_ELBOW_BEND_DEGREES` | `85.0` | Elbow bend at a run, close to a right angle. |
| `RUN_LEAN_DEGREES` | `12.0` | Forward lean into a forward run. |
| `RUN_STRIDE_LENGTH` | `4.2` (blocks) | Distance per full stride at a run: bigger steps, not just faster ones. |
| `RUN_BOB` | `0.05` (blocks) | How far the body bobs up between steps at a run. |
| `AIR_BLEND_RATE` | `8.0` (per second) | How quickly the jumping and falling pose comes and goes. |
| `JUMP_KNEE_TUCK_DEGREES` | `55.0` | How far the knees tuck rising from a jump. |
| `JUMP_ARM_RAISE_DEGREES` | `35.0` | How far the arms lift rising from a jump. |
| `FALL_ARM_SPREAD_DEGREES` | `40.0` | How far the arms spread out at most while falling; how much of it depends on how far the fall has been. |
| `LANDING_MAX_DROP` | `0.22` (blocks) | How far the hips drop in the hardest landing squat. |
| `LANDING_FULL_IMPACT_SPEED` | `16.0` (blocks/s) | Fall speed that gives the deepest squat. A jump on flat ground lands at about 9. |
| `LANDING_SQUAT_TIME` | `0.07` (s) | How long a landing squat takes to reach its deepest; it recovers over about five times that. |
| `BODY_TURN_RATE_DEGREES` | `720.0` (°/s) | How fast the body turns to face the way it's moving. |
| `TURN_IN_PLACE_RATE_DEGREES` | `300.0` (°/s) | How fast the body turns on the spot, standing, when the head can't look far enough round. |
| `HEAD_YAW_LIMIT_DEGREES` | `70.0` | How far the head turns left or right, at most. |
| `HEAD_PITCH_LIMIT_DEGREES` | `50.0` | How far the head tilts up or down, at most. |
| `CHEST_LOOK_DEGREES` | `25.0` | How far the chest twists to help the head look round. With the head's limit, how far round the body looks before turning. |
| `TURN_IN_PLACE_SETTLE_DEGREES` | `15.0` | A turn on the spot carries on until the look is this close to straight ahead. |
| `LOOK_BLEND_RATE` | `12.0` (per second) | How quickly the head and chest follow the camera. |
| `STEP_HEIGHT` | `0.5` (blocks) | The tallest step walked straight onto without jumping: a slab or a stair. |
| `STEP_SMOOTHING_RATE` | `14.0` (per second) | How quickly the body and camera catch up after stepping up. |
| `CLIMB_KNEE_LIFT_DEGREES` | `60.0` | How far the leading knee lifts onto a step; the hip lifts half as much. |
| `FALL_SPREAD_START_HEIGHT` | `1.5` (blocks) | How far a fall must drop before the arms start spreading. A jump comes down about 1.2. |
| `FALL_SPREAD_FULL_HEIGHT` | `12.0` (blocks) | How far a fall must drop for the arms to spread all the way. |
| `IDLE_MIN_SECONDS` | `8.0` (s) | Shortest wait, standing still, before maybe doing an idle action. |
| `IDLE_MAX_SECONDS` | `20.0` (s) | Longest wait between idle actions. |
| `IDLE_ACTION_CHANCE` | `0.6` | When a wait runs out, the chance an action plays; otherwise the body keeps standing and waits again. |
| `BREATH_SECONDS` | `4.2` (s) | One breath in and out, standing still. |
| `BREATH_DEGREES` | `2.0` | How far the chest rises with each breath. |
| `LEAP_HIP_DEGREES` | `40.0` | In a running jump, how far the leading leg reaches forward at the hip; the other goes back three quarters as far. |
| `LEAP_KNEE_DEGREES` | `75.0` | In a running jump, how far the back knee folds; the front a little over half as far. |
| `FLY_BLEND_RATE` | `6.0` (per second) | How quickly the flying pose takes over and lets go. |
| `FLY_LEAN_RATE` | `4.0` (per second) | How quickly the body leans into a new direction of flight. |
| `FLY_LEAN_DEGREES` | `35.0` | Lean into the direction of flight at flying speed, pivoting at the chest. |
| `FLY_SPRINT_LEAN_DEGREES` | `70.0` | Lean at full sprint-flying speed. |
| `FLY_KNEE_CHANCE` | `0.5` | When the body starts moving in the air, the chance one knee bends (on the side it heads toward). |
| `FLY_KNEE_DEGREES` | `95.0` | How far that knee folds. |
| `FLY_LAUNCH_KNEE_DEGREES` | `105.0` | How far a knee pulls up in the launch pose, rising fast. |
| `FLY_LAUNCH_SPEED` | `10.0` (blocks/s) | Rising speed for a full launch pose. Flying up is 12. |
| `FLY_BANK_DEGREES` | `25.0` | How far the body rolls into a turn at most. |
| `FLY_HOVER_SECONDS` | `2.6` (s) | One slow float up and down, hovering. |
| `FLY_HOVER_BOB` | `0.05` (blocks) | How far the body floats up and down, hovering. |
| `FLY_DIVE_SPEED` | `10.0` (blocks/s) | Falling speed for a full dive: head-first along the path, arms swept back. Flying down is 12. |
| `FLY_DIVE_MIN_HEIGHT` | `4.0` (blocks) | No dive this close to the ground; a dive from higher eases out on the way down. |
| `FLY_SOAR_AFTER_SECONDS` | `2.0` (s) | Rising fast this long turns the launch pose into a soar, one fist overhead. |
| `FLY_LANDING_MAX_IMPACT` | `0.3` | Touching down out of flight squats no harder than this share of the hardest landing. |
| `SNEAK_DROP` | `0.15` (blocks) | How far the hips drop sneaking; the feet stay planted. |
| `SNEAK_LEAN_DEGREES` | `20.0` | How far the back hunches sneaking. |
| `SNEAK_BLEND_RATE` | `12.0` (per second) | How quickly the body crouches and stands back up. |
| `SNEAK_EDGE_DEPTH` | `0.6` (blocks) | Sneaking on the ground never walks off a drop deeper than this; stepping down a slab still works. |
| `SNEAK_CAMERA_DROP` | `0.3` (blocks) | How far the camera's pivot lowers fully crouched. |
| `PUNCH_CROSS_SECONDS` | `0.4` (s) | One full punch (a click), wind-up to recovery. |
| `PUNCH_JAB_SECONDS` | `0.25` (s) | One jab while the attack button is held. |
| `PUNCH_TWIST_DEGREES` | `25.0` | How far the body twists into a full punch; a jab twists less. |
| `PUNCH_GUARD_BLEND_RATE` | `10.0` (per second) | How quickly the fists come up to guard and drop again. |

### `world.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `CHUNK_SIZE` | `32` (blocks) | Side length of a chunk on all three axes. |
| `RENDER_DISTANCE` | `6` (chunks) | Horizontal load radius around the player's chunk column, as a circle (by squared distance), not a bounding square. |
| `CHUNKS_ABOVE_SEA_LEVEL` | `16` | Chunk layers above sea level (`y = 0` up to `y = 15`): 512 blocks. |
| `CHUNKS_BELOW_SEA_LEVEL` | `16` | Chunk layers below sea level: another 512 blocks. All-air and all-solid chunks cost no memory, so the height is cheap. |
| `TERRAIN_SEED` | `0` | Seed for the terrain noise. Same seed, same world, every time. |
| `WARP_STRENGTH` | `40.0` (blocks) | How far the domain warp pushes each sample point: bends coasts and ridges into curves. |
| `WARP_FREQUENCY` | `0.004` | How quickly the warp itself changes. |
| `CONTINENT_FREQUENCY` | `0.0012` | How broad continents (low and high ground) are. |
| `CONTINENT_HEIGHTS` | 7 points, −50 to 34 | Base height for each continent value (−1 to 1), joined by straight lines. Flat runs are plains, steep runs coasts. |
| `EROSION_FREQUENCY` | `0.0025` | How broad the flat-versus-rugged regions are; rugged inland ground grows mountains. |
| `MOUNTAIN_FREQUENCY` | `0.004` | How tightly packed mountain ridges are. |
| `MOUNTAIN_HEIGHT` | `110.0` (blocks) | How high the tallest peaks rise above the ground around them. |
| `HILL_FREQUENCY` | `0.008` | How broad rolling hills are. |
| `HILL_HEIGHT` | `12.0` (blocks) | How far hills rise and dip; calmer under mountains. |
| `DETAIL_FREQUENCY` | `0.04` | How fine the small surface bumps are. |
| `DETAIL_HEIGHT` | `2.5` (blocks) | How big those bumps are. |
| `BEACH_HEIGHT` | `2` | Ground no higher than this (sea level is 0) is sand on top: beaches and every seabed. |
| `SOIL_DEPTH` | `3` | Blocks of soil under the top block — dirt under grass, sand under sand — before stone. |
| `CLIFF_SLOPE` | `3` | Ground climbing at least this many blocks per block is a cliff: bare stone on top. |
| `ROCK_LINE` | `70` | Above this height the top is bare stone. |
| `SNOW_LINE` | `92` | Above this height the top is snow, even on steep summits. |
| `LINE_JITTER` | `3` | How far the rock line and snowline wander per column, so they aren't level. |
| `COLUMNS_LOADED_PER_FRAME` | `3` | Most freshly generated chunk columns added (and meshed) per frame, so loading bursts are spread out. |

### `blocks.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `GRASS_COLOR` | sRGB `(0.36, 0.64, 0.27)` | Grass, the top of most land. |
| `DIRT_COLOR` | sRGB `(0.50, 0.36, 0.23)` | Dirt, under grass. |
| `STONE_COLOR` | sRGB `(0.50, 0.50, 0.52)` | Stone: cliffs, high peaks, everything deep down. |
| `SAND_COLOR` | sRGB `(0.86, 0.79, 0.55)` | Sand: beaches and seabeds. |
| `SNOW_COLOR` | sRGB `(0.94, 0.96, 1.0)` | Snow, above the snowline. |
| `SHAPED_STONE_COLOR` | sRGB `(0.62, 0.60, 0.58)` | Slabs and stairs. |
| `WATER_COLOR` | sRGBA `(0.16, 0.42, 0.78, 0.7)` | The water; alpha is how opaque it is, so the seabed shows in the shallows. |
| `WATER_SURFACE_DROP` | `0.125` (blocks) | How far below the top of its block the water surface sits. |

### `sky.rs`

| Constant | Value | What it does |
| --- | --- | --- |
| `ZENITH_COLOR` | sRGB `(0.27, 0.52, 0.93)` | The sky straight overhead. |
| `HORIZON_COLOR` | sRGB `(0.70, 0.83, 0.98)` | The sky at the horizon. |
| `BELOW_HORIZON_COLOR` | sRGB `(0.64, 0.75, 0.90)` | The haze below the horizon, past the edge of the loaded world: close to the horizon colour, so fogged-out land blends into it. |
| `SKY_GRADIENT_EXPONENT` | `0.6` | Below `1` the deep blue takes over sooner going up; above `1` the pale band is wider. |
| `SKY_RADIUS` | `600.0` (blocks) | The sky sphere's radius: past the furthest terrain, inside the camera's far plane (1000). |
| `SUN_AZIMUTH_DEGREES` | `150.0` | Where the sun is around the compass: `0` north (−Z), `90` east (+X), `180` south (+Z). |
| `SUN_ELEVATION_DEGREES` | `40.0` | How high the sun is — and so where every shadow comes from. |
| `SUN_DISTANCE` | `500.0` (blocks) | How far out the sun is drawn; inside `SKY_RADIUS`. |
| `SUN_SIZE` | `45.0` (blocks) | The sun cube's edge, about five degrees across. |
| `SUN_TILT_DEGREES` | `[35, 25, 20]` | Yaw, pitch, roll off facing the viewer square on, so it reads as a cube. |
| `SUN_COLOR` | sRGB `(1.0, 0.92, 0.55)` | The sun's colour on its brightest face. |
| `SUN_GLOW` | `3.0` | How much brighter than `SUN_COLOR` it's drawn, so tone mapping doesn't dull it. |
| `SUNLIGHT_ILLUMINANCE` | `10000.0` (lux) | How strong the sunlight is. |
| `SKYLIGHT_COLOR` | sRGB `(0.72, 0.82, 1.0)` | The colour of the light from the whole sky, which lights everything in shade. |
| `SKYLIGHT_BRIGHTNESS` | `1500.0` (cd/m²) | How strong that is — sets how dark shadows get. Bevy's default, 80, left shade nearly black. |
| `FOG_START` | `0.45` | Where distance fog starts, as a fraction of the render distance. |
| `FOG_END` | `0.92` | Where the fog is complete — the land fully the horizon colour — as a fraction of the render distance. Under `1`, so the edge of the loaded world is hidden. |
| `FOG_SUN_GLOW` | sRGBA `(1.0, 0.93, 0.75, 0.5)` | The glow of sunlight in the fog looking toward the sun; alpha is its strength. |
| `FOG_SUN_GLOW_EXPONENT` | `20.0` | How tightly that glow gathers around the sun. |

### `debug.rs`

`#[cfg(debug_assertions)]` throughout — every constant here compiles out of release entirely.

| Constant | Value | What it does |
| --- | --- | --- |
| `TESTING_TOOLS_ENABLED` | `true` | Master switch for every testing feature's hotkey. `false` removes the hotkey systems from the schedule entirely, not just skips them. |
| `CHUNK_LOCK_INITIALLY_ENGAGED` | `false` | Whether chunk locking starts engaged on world load, instead of needing `F9` first. Only takes effect while `TESTING_TOOLS_ENABLED` is `true`. |
| `WIREFRAME_INITIALLY_VISIBLE` | `false` | Whether chunk wireframes are visible from the start, instead of needing `F8` first. |
| `ChunkGridMode` (enum) | — | `None` (default), `Outline`, or `OutlineAndAxes` — the chunk-bounds grid's display mode. |
| `CHUNK_GRID_INITIAL_MODE` | `ChunkGridMode::None` | Which mode the chunk-bounds grid starts in, instead of needing `F7` pressed first. |
| `CHUNK_GRID_INITIALLY_LOCKED` | `false` | Whether the chunk-bounds grid starts locked to the player's spawn chunk, instead of needing `Alt+F7` first. |
| `SEA_LEVEL_LINE_INITIALLY_VISIBLE` | `false` | Whether the sea-level marker is visible from the start, instead of needing `F6` first. |
| `COLLISION_INITIALLY_DISABLED` | `false` | Whether the player passes through terrain from the start, instead of needing `F5` first. Always re-enabled on entering Survival regardless. |
| `DEBUG_WINDOW_INITIALLY_OPEN` | `false` | Whether the debug window is open from the start, instead of needing `F3` first. |

Every `_INITIALLY_*` constant above only takes effect while `TESTING_TOOLS_ENABLED` is also `true` — see "The two-gate debug pattern" above.
