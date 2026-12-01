# Architecture

High-level design of openmc_b: how the pieces fit together and why. Per-item
API documentation lives in rustdoc (`///` comments) instead — this document
covers the things rustdoc cannot, like cross-module structure and the
reasoning behind it.

> Status: early. Sections describing systems that do not exist yet are marked
> **planned**. Everything unmarked reflects code that is in the repo today.

## Module layout

```text
src/
├── main.rs                  # The only loose file: module declarations, crate attributes
├── app/                     # How the game is assembled
│   ├── mod.rs               #   run()
│   └── plugin.rs            #   AppPlugin: the composition root
├── states/                  # The state machine and every state
│   ├── mod.rs               #   GameState, InGameState, MenuState, GameStatePlugin
│   ├── loading/             #   Boot loading (solid), exits to Menu
│   │   ├── mod.rs
│   │   └── screen.rs
│   ├── menu/                #   The main menu
│   │   ├── mod.rs
│   │   ├── backdrop.rs      #     Menu art + version line, behind every menu screen
│   │   ├── main/            #     Sub-state: title, Play, Test World, Settings
│   │   │   ├── mod.rs
│   │   │   └── screen.rs
│   │   └── settings/        #     Sub-state: settings panel (placeholder), Back
│   │       ├── mod.rs
│   │       └── screen.rs
│   └── ingame/              #   A loaded world
│       ├── mod.rs
│       ├── pause.rs         #     Escape toggles Playing <-> Paused
│       └── paused/          #     Sub-state: lives inside its parent
│           ├── mod.rs
│           └── screen.rs
├── player/                  # The player: its entity, model, game mode, physics, animation
│   ├── mod.rs               #   Player, LookAngles, MovementIntent, Flying, PlayerPlugin
│   ├── game_mode.rs         #   Active mode, F4 toggle, in_creative run condition
│   ├── physics.rs           #   Gravity, jumping, collision with block shapes, step-up, tests
│   ├── facing.rs            #   Which way the body faces: toward movement, or turning on the spot, tests
│   ├── rig.rs               #   Binds the model's meshes to its skeleton: skin weights, tests
│   ├── animation/           #   Procedural animation: the stride, the air, the landing
│   │   ├── mod.rs           #     The system: reads movement, writes joints
│   │   ├── locomotion.rs    #     What the body is doing, frame to frame, tests
│   │   ├── idle.rs          #     Standing still: breathing and occasional idle actions, tests
│   │   ├── flight.rs        #     Flying (Creative): chest-pivot lean, knee, launch, bank, hover, tests
│   │   ├── random.rs        #     A small seeded generator for animation choices, tests
│   │   └── pose.rs          #     Turning that into joint angles, tests
│   └── debug.rs             #   F5 noclip toggle (debug builds only)
├── camera/                  # The camera entities, and the third-person follow
│   ├── mod.rs               #   CameraPlugin: registers every camera
│   ├── camera_ui.rs         #   Draws the interface
│   ├── camera_world.rs      #   Renders the world
│   └── follow.rs            #   Keeps the world camera behind the player, tests
├── input/                   # Player controls: what input does to the player
│   ├── mod.rs               #   GameInputPlugin: all gated on Playing
│   ├── look.rs              #   Mouse -> look angles and body yaw, pitch clamp
│   ├── movement.rs          #   Keys -> MovementIntent, double-tap gestures, tests
│   └── cursor.rs            #   Lock/hide the cursor while playing
├── config/                  # Every configurable value, grouped by what it configures
│   ├── window.rs            #   Title, size, borderless, fullscreen, present mode
│   ├── input.rs             #   Key bindings, sensitivity, speed, sprint mode
│   ├── camera.rs            #   Field of view, third-person distance and pivot
│   ├── player.rs            #   Game mode, gravity, jump, hitbox
│   ├── world.rs             #   Chunk size, render distance, world height, terrain noise
│   ├── sky.rs               #   Sky colours, sun direction, size, tilt, sunlight, fog
│   ├── blocks.rs            #   Each block's colour, the water's colour and surface drop
│   └── debug.rs             #   TESTING_TOOLS_ENABLED (debug builds only)
├── window/                  # Building the window, and changing it at runtime
│   ├── mod.rs               #   Shared fullscreen mode
│   ├── setup.rs             #   Builds the window, once, at startup
│   └── toggles.rs           #   F10/F11 at runtime
├── world/                   # Voxel/chunk data: coordinates, storage, generation
│   ├── mod.rs               #   LoadedChunks, ChunkLock, load/evict, tests
│   ├── chunk.rs             #   ChunkPos (+ face_neighbors), Chunk (uniform or flat array), tests
│   ├── block.rs             #   The Block type and each block's shape (boxes), tests
│   ├── generation.rs        #   A column of chunks from layered noise terrain, tests
│   ├── playground.rs        #   The flat test world: slab and stair structures, tests
│   ├── surface.rs           #   What a column is made of: grass, dirt, stone, sand, snow, water, tests
│   └── debug.rs             #   Chunk-lock hotkey (debug builds only)
├── render/                  # Turning loaded chunks into what's on screen
│   ├── mod.rs               #   RenderPlugin: spawns/despawns/re-meshes chunk meshes
│   ├── mesh.rs              #   Chunk -> Mesh: full cubes via binary_greedy_meshing, tests
│   ├── partial_blocks.rs    #   Slabs and stairs drawn box by box into the same mesh, tests
│   ├── palette.rs           #   Block -> mesher voxel id, and each id's colour, tests
│   ├── water.rs             #   The see-through water surface mesh, tests
│   ├── material.rs          #   The shared terrain and water materials
│   └── debug.rs             #   Wireframe/chunk-grid/sea-level toggles (debug builds only)
├── sky/                     # Everything above the world
│   ├── mod.rs               #   SkyPlugin: SkyRoot kept on the camera
│   ├── dome.rs              #   The sky sphere, gradient in vertex colours, tests
│   └── sun.rs               #   The tilted cube sun and the sunlight, tests
├── ui/                      # Shared interface pieces: the look, never the behaviour
│   ├── mod.rs               #   GameUiPlugin: keeps button colours in step with the mouse
│   ├── button.rs            #   button(label, kind), ButtonKind, tests
│   └── theme.rs             #   The palette and type sizes every screen shares
└── utils/                   # Small, complete, unrelated-to-each-other pieces
    └── log.rs               #   Log filters
```

**The top level separates states from infrastructure.** Everything under
`states/` is a place the player can be; everything beside it is machinery
that serves every state. A new state never adds a top-level folder.

**Inside `states/`, the folders mirror the state hierarchy.** A top-level
state gets a folder in `states/`; a sub-state gets a folder *inside its
parent's* — which is why `paused/` is in `ingame/`. The layout and the state
machine describe the same shape, so neither can drift from the other
without it being visible.

**Registration follows the same nesting.** `AppPlugin` adds
`GameStatePlugin`; that adds the machine plus the top-level states; each
state adds its own sub-states (`InGamePlugin` adds `PausedPlugin`). Adding a
state touches its parent's `mod.rs` and nothing above it.

`main.rs` stays deliberately thin. It holds only what Rust requires the crate
root to hold: `mod` declarations for top-level modules, and crate-level
attributes — currently `windows_subsystem`, which hides the console window in
release builds while keeping it in dev builds so logs stay visible. Setup
logic belongs in `app`, never here.

Modules use the `mod.rs` style: every module is a folder, and `mod.rs` is its
root. `main.rs` is the only file sitting loose in `src/`.

Both this and the sibling-file style (`menu.rs` next to `menu/`) are valid in
current Rust. This one is used here because every module in this project has
submodules, so the sibling style would pair each folder with a file and
double the tree for no benefit — and because Bevy itself is written this way,
which keeps our layout and the engine's readable as one.

`ui/` exists for shared widgets and the palette (see Interface below), plus
the debug window (`ui/debug_window/`, debug builds only — see
[`DEBUG.md`](DEBUG.md)); the HUD is **planned** to live there too. Block
interaction, when it comes, belongs in `player/`. Reading movement *intent* from the keys stays in `input/`, and
`player/` owns what that intent does to a body in the world.
Assets live in `assets/` at the crate root, which is where Bevy's asset
server looks when run through `cargo run` — currently
`assets/models/player.glb` and `assets/textures/ui/menu_background.png`.
Running the `.exe` directly makes Bevy look beside the executable instead
(`target/debug/assets/`), so assets go missing that way; `cargo run`, or
setting `CARGO_MANIFEST_DIR` to the crate folder, finds them.

## Composition

Every domain is a Bevy `Plugin`, and `app::plugin::AppPlugin` is the single
place they are registered. `app::run` does nothing but add `AppPlugin` and
run, so the list of what the game is made of reads top-to-bottom in one file
— including Bevy's own plugins. `AppPlugin` builds `DefaultPlugins` with our
window and logging swapped in and the unused ones (`AudioPlugin`,
`GilrsPlugin`) disabled, then adds our domains. Configuring which engine
plugins run was tried as a separate `utils::engine` adapter and folded back
in: deciding what the app is made of is composition, not adaptation, whether
the plugin is ours or Bevy's — see `IMPROVEMENTS.md`.

Plugins are a build-time tool, not a runtime one — `Plugin::build` runs once
at startup and a system registered through a plugin runs exactly as fast as
one registered inline. So splitting by domain costs nothing at runtime; it is
purely for keeping each domain's wiring in its own file. Performance work
belongs in data layout and query design, not here.

## States

`states::GameState` is the top-level state machine: `Loading`, `Menu`,
`InGame`. `Loading` is the default, so it is what the game starts in, and it
moves on to `Menu` by itself once boot loading is done — today that is the
first frame, since there is nothing to load yet. `GameStatePlugin` in the
same module installs the machine and every state.

`Loading` is *boot* loading only. World generation and the soft loading
overlay are designed but not built; see [`LOADING.md`](LOADING.md).

`InGameState` (`Playing` / `Paused`) is a **sub-state** of `GameState::InGame`.
Bevy inserts it on entering that state and removes it on leaving, so pausing
outside a loaded world is unrepresentable rather than merely discouraged —
there is no state to write to. No code guards this; the `#[source(...)]`
attribute on the enum is the whole enforcement.

`MenuState` (`Main` / `Settings`) is the second sub-state, of
`GameState::Menu`, built the same way. Every visit to the menu starts on
`Main`, and moving between its screens never leaves `Menu`.

Each state has a matching module owning what it shows and what runs while it
is active, registered against `OnEnter`/`OnExit` for its own variant, so
adding behaviour to a state means working inside that state's folder and
nowhere else. `paused/` keys off `InGameState::Paused`, and `main/` and
`settings/` off `MenuState`, rather than a `GameState` variant.

These places in the crate change state:

- `states::loading::finish` — `Loading -> Menu`.
- `states::menu::main::screen::handle_actions` — Play (`Menu -> InGame`) and
  Settings (`Main -> Settings`).
- `states::menu::settings::screen` — Back, or Escape (`Settings -> Main`).
- `states::ingame::pause::toggle` — Escape, `Playing <-> Paused`.
- `states::ingame::paused::screen::handle_exit_button` — Exit,
  `Paused -> Menu`.

### Screens

Each screen owns its layout and what its buttons do. How the buttons *look*
comes from `ui/` (see Interface).

- **`loading/`** renders a placeholder: a full-screen opaque colour with the
  state's name.
- **`menu/`** owns a backdrop shared by every menu screen (`backdrop.rs`). It
  shows the menu art (`assets/textures/ui/menu_background.png`), stretched to
  fill the window and shown as-is with no tint, plus the version line from
  `Cargo.toml` in the corner. It's spawned once for the whole of
  `GameState::Menu` with `GlobalZIndex(-1)`, so it stays behind whichever
  screen is in front however the two happen to be spawned. The art is loaded
  once at `Startup` and held in a `MenuArt` resource. A handle nobody holds
  gets freed, so loading it per visit would decode the whole image again on
  every return to the menu, popping in late each time. A dusk gradient under
  the image covers the moment before it has loaded.
  - **`main/`** is the game's name (`config::window::TITLE`, so the menu and
    the window can't disagree), a tagline, and three buttons: Play (the
    generated world), Test World (the playground), and Settings. The two
    world buttons set `world::ActiveWorld` before entering the game.
  - **`settings/`** is a panel saying there's nothing to change yet, since
    every setting is still a compile-time constant. It has a Back button,
    and Escape goes back too. It reuses `config::input::PAUSE`, since
    pausing only exists in a world and this only in the menu.
- **`paused/`** renders a *translucent* overlay with an Exit button. The
  world is still loaded underneath, and showing it is what distinguishes
  pausing from leaving.
- **`ingame/`** renders the 3D scene rather than a screen.

Each screen has its own marker component, so the screens stay independent.

One temporary piece to delete later, marked in the source: the placeholder
screen in `loading/`.

## Interface

`ui/` owns what the interface *looks like*, and nothing about what it does.
It never imports `states/`. A screen spawns `ui::button(label, kind)` together
with its own marker component (`MainMenuAction`, `SettingsAction`,
`ExitButton`) and reacts to that marker's `Interaction` itself. `ui`'s one
system, `style_buttons`, recolours every button on `Changed<Interaction>` —
fill by kind and interaction, and a border that lights up under the mouse —
so a button on the menu and one over a paused world can't drift into two
styles.

`ButtonKind` names what a button *means*, not how it looks:

- **`Primary`** is the one thing a screen is mostly for, like Play, in the
  terrain's own green.
- **`Secondary`** is moving around the menus: Settings, Back.
- **`Danger`** is leaving something behind for good: Exit.

The colour choice is the pure `colours(kind, interaction)`, tested so every
kind looks different idle, hovered and pressed. `ui::theme` holds the shared
palette and type sizes. They're interface details, not player preferences,
so they stay out of `config/`.

This is where the "each screen is self-contained" rule was amended (see
`IMPROVEMENTS.md`, Reversals): screens still own their layout and actions,
but four copies of the same button had made the widget the obvious thing to
share.

## Cameras

`camera/mod.rs` registers one plugin per camera kind:

- `camera_ui` draws the interface. Spawned at startup, lives for the whole
  run, `order: 1`, no MSAA. It clears its *own* texture to transparent and
  is composited over the world (see below). It is built
  from Bevy's `Camera2d` component, but it is a UI camera rather than a 2D
  game camera — nothing draws sprites through it.
- `camera_world` renders the world. Spawned on entering `InGame` and
  despawned on leaving, so nothing 3D renders while in a menu. `order: 0`,
  `Sample4` MSAA, and it does the clearing.

Both are named for *what they show*, not how they render — `camera_ui` and
`camera_world` rather than 2D and 3D.

**Why UI renders through `camera_ui` and not `camera_world`, once both exist
at once.** Neither camera carries Bevy's `IsDefaultUiCamera` marker. With
that marker absent, `bevy_ui`'s `DefaultUiCamera::get` (verified against
source, not assumed) falls back to the camera with the highest `order`
targeting the primary window — which is `camera_ui` at `order: 1`, above
`camera_world`'s `0`. So the draw-order convention already documented above
is doing double duty: it also decides where UI renders. `InGame`/`Paused` is
the first state where both cameras are alive together, so this path was
unexercised before then; if a third camera is ever added, whichever has the
highest order becomes the UI target unless one is marked
`IsDefaultUiCamera` explicitly.

`camera/` owns the camera entities, plus one runtime behaviour in its own
file: **`follow.rs`, the third-person view.** Each frame the world camera
is placed `config::camera::THIRD_PERSON_DISTANCE` back from a pivot at
`THIRD_PERSON_PIVOT_HEIGHT` above the player's feet, along the player's
`LookAngles`, and faces the pivot. Looking around therefore swings the
camera around the player instead of turning it in place, and the player
stays centred. The maths is the pure `third_person_transform`, covered by
unit tests: the camera sits directly behind at neutral angles, is always the
configured distance from the pivot, always faces it, and rises above it when
looking down. The system runs in `PostUpdate` before
`TransformSystems::Propagate`, after `input/` has moved and turned the
player in `Update`, so the camera lands on where the player is this frame
rather than lagging one behind. It skips itself when neither the player's
transform nor its look angles changed. There's no camera collision yet, so
it can clip into terrain behind the player.

Nothing in `camera/` reads input. Dependencies: `camera/` reads `player/`,
and `input/` writes to `player/`. Neither touches the other.

## Input

`input/` holds the player's controls — code that *interprets* input every
frame and applies it to the player. One file per control:

- **`look.rs`** turns the mouse into the player's `LookAngles` and turns the
  body to match. Only yaw reaches the body's transform, so the model never
  tilts; pitch only moves the camera. The pitch clamp that stops the view
  flipping over lives in the pure `apply_look(angles, delta) -> LookAngles`,
  tested at both limits and in between.
- **`movement.rs`** turns held keys into the player's `MovementIntent`:
  which way to walk or fly, at what speed, and whether to jump. It doesn't
  move anything itself. Forward, back and strafe follow the body's own
  `forward()`/`right()`, which are always level because the body only has
  yaw, so walking forward while looking down stays along the ground. It's
  also where double-taps are read. A double-tap of a movement key sprints.
  In Creative, a double-tap of Space takes off, and a double-tap of Space
  while flying rises at double speed while held. A double-tap of Left Shift
  lands. Each piece is a plain helper with its own tests: `register_taps`,
  `update_gestures`, `update_sprint`, `movement_intent`, `axis`.
  `update_sprint` takes its `SprintMode` as a parameter rather than reading
  `controls::SPRINT_MODE` directly, specifically so both modes are testable
  regardless of which one the constant currently selects.
- **`attack.rs`** turns the attack button (left click,
  `config::input::ATTACK`) into the player's `AttackIntent`: `pressed` the
  frame it's clicked, `held` while it's down. Like `movement`, intent only —
  the animation plays it as punches.
- **`cursor.rs`** locks the mouse while playing, which only exists so looking
  works.

`GameInputPlugin` registers them, all gated on `InGameState::Playing` so
pausing freezes the player.

What deliberately lives elsewhere:

- **Which key does what** is a setting, in `config::input`. Inside `input/`
  it is imported as `controls`, because a bare `input::` there would read as
  the module itself.
- **One-shot key actions** belong to what they change, with the key as a run
  condition: Escape is in `states::ingame::pause`, F10/F11 in
  `window::toggles`. The split is continuous interpretation (here)
  versus a single action triggered by a key (with its target).

The controls run before `player::PlayerPhysics` each frame, so physics
acts on this frame's keys.

## Player

`player/` owns the player entity: a `Player` marker, its `LookAngles` (yaw
and pitch in radians, stored rather than read back from a quaternion so they
don't drift and pitch clamps cleanly), a `Transform` at its feet, and a
`WorldAssetRoot` that loads `assets/models/player.glb`. In Bevy 0.19,
`WorldAssetRoot` is the component formerly called `SceneRoot`. The model is
a Blockbench export, 2 blocks tall with its origin between the feet, built
facing north in Blockbench, which is −Z: Bevy's forward. Its editable source
is the Blockbench project `Player.bbmodel`. It goes straight onto the player
entity with no rotation offset, and Bevy's glTF loader applies no coordinate
conversion by default. It is spawned on entering `InGame` and despawned on
leaving, a block above the ground (`world::surface_height`) at
`SPAWN_COLUMN`, looking level toward the world origin. Until the ground
there has loaded it counts as solid, so the player waits in place, then
drops onto it.

`world/` loads chunks around the player's position, and `render::debug`'s
chunk grid follows it. Both used to follow the camera. In third person, the
camera can be in a different chunk from the body it's following.

**`rig.rs`: one body that bends at the joints.** The model is six box
meshes (`Torso`, `LegL`, `LegR`, `ArmL`, `ArmR`, and the head) cut into
rings where they bend, plus an armature of twelve bones: `Pelvis` → `Spine`
→ `Chest` → `Head`, the shoulders and elbows off `Chest`, the hips and
knees off `Pelvis`. Every bone rests at no rotation. The file carries no
skin weights; Blockbench's weight painting was skipped because the weights
follow a rule. When the model loads, an observer on Bevy's
`WorldInstanceReady` finds the bones inside the `armature` node, tags each
with a `Joint`, and gives every mesh weights by height: a vertex between
two rings belongs wholly to that segment's bone, a vertex on a ring is
split 50/50 between the bones above and below, and a limb's top ring is
shared with the body bone it hangs from. `MESH_RIGS` writes that rule out
per mesh, in model pixels. It then swaps each mesh for a skinned copy with
a `SkinnedMesh` and bind poses. Bevy's skinning shader builds a vertex's
position entirely from its joints and ignores the mesh's own transform, so
each bind pose maps the mesh into its joint's rest space; both come from
composing local transforms by hand, since the model was spawned that same
frame and `GlobalTransform` hasn't caught up. The skinned meshes carry
`NoFrustumCulling`: their rest-pose bounds stop fitting once the limbs move,
and there's one player.

**`animation/`: the body, animated procedurally.** There is no animation
file. Each playing frame, after physics, `animate_body` measures how the
body actually moved and steps a `Locomotion` on the player
(`locomotion.rs`), which `pose.rs` turns into joint angles. Three layers add
together, each scaled by its own weight, so they blend without special
cases:

- **The stride.** Phase advances by distance travelled, one stride per
  `STRIDE_LENGTH` at a walk and `RUN_STRIDE_LENGTH` at a run; the gait blends
  from walk to run between `RUN_START_SPEED` and `RUN_FULL_SPEED`. A walk
  swings the legs and arms opposite each other, folds each knee as its leg
  swings through, and keeps a slight elbow bend. A run swings further, kicks
  the heels up (`RUN_KNEE_BEND_DEGREES`), keeps the knees bent throughout,
  holds the elbows near a right angle, leans in, and bobs. The swing follows
  the direction of travel relative to where the body faces, eased so turning
  doesn't snap: backwards is the same swing reversed, and sideways steps the
  leading leg out while the other only lifts its knee, so the legs never
  cross through each other.
- **The air.** Off the ground and not flying, rising tucks the knees and
  lifts the arms, and falling reaches the legs forward, both following
  vertical speed. The arms spread for balance by how far the body has fallen
  since leaving the ground (`Locomotion::fallen`), between
  `FALL_SPREAD_START_HEIGHT` and `FALL_SPREAD_FULL_HEIGHT`: a jump or a
  one-block drop barely spreads them, a long fall all the way.
- **The landing.** Touching down from a fall starts a squat whose depth
  follows the fall speed (`LANDING_FULL_IMPACT_SPEED`), dipping over
  `LANDING_SQUAT_TIME` and springing back. The hips tip forward by `θ` and
  the knees back by `2θ`, so each foot stays planted directly under its hip
  however deep the squat.

Angles are about each bone's rest frame, which is the body's own because
every bone rests at no rotation. The pelvis also moves: down for the squat,
up for the run's bob, from the rest position `rig` recorded. Standing on the ground the body breathes, and flying it floats, so in
practice the joints are written every frame; the early return for a body
with every layer settled remains, but rarely applies.

**A running jump** becomes a leap rather than the standing jump's tuck:
taking off mid-stride records which leg was swinging forward, how hard it
was striding and how much of a run it was (`locomotion::Leap`). In the air
that leg reaches forward (`LEAP_HIP_DEGREES`), knee bent; the other trails
with its heel kicked up (`LEAP_KNEE_DEGREES`); the arms stay opposite and a
run keeps its lean. It's scaled by the take-off speed and fades with the air
pose after landing, so the stride resumes without the body ever snapping
straight. The standing jump's tuck gives way by as much as the leap shows.

**Flying** (`flight.rs`, Creative). The whole body leans into its direction
of travel, pivoting at the chest — the pelvis (the skeleton's root) tips and
is shifted so the chest stays put, which swings the legs out behind — by
`FLY_LEAN_DEGREES` at flying speed up to `FLY_SPRINT_LEAN_DEGREES` at
sprint-flying speed, eased by `FLY_LEAN_RATE` so it swings round with some
weight. Starting to move, with chance `FLY_KNEE_CHANCE` one knee bends: the
one on the side it's heading toward, or a random one going straight; it
straightens on stopping, and moving it to the other leg folds it away
before the other bends. Flying down points the body head-first along its path —
straight down is head-down (`path_tilt`) — arms swept back along the sides
and legs together, fully at `FLY_DIVE_SPEED`. It needs room: no dive within
`FLY_DIVE_MIN_HEIGHT` of the ground (`world::LoadedChunks::ground_below`,
looked up only while flying), easing out over the three blocks above that,
so the body arrives upright. Rising fast for `FLY_SOAR_AFTER_SECONDS` turns
the launch into a soar: body straight, legs together, one fist overhead.
Flying into a wall (`Motion::horizontal_collision`) clings to it — one hand
flat on it, one foot planted, the free arm and leg loose, looking back over
the free shoulder. Rising fast (`FLY_LAUNCH_SPEED`) strikes a launch
pose — a knee pulled high, arms down and out, chest and head up. Turning
banks into the turn (`FLY_BANK_DEGREES`). Hovering, the body floats up and
down (`FLY_HOVER_SECONDS`, `FLY_HOVER_BOB`) with loose legs and arms a little
out. The vertical rate comes from how far the body actually rose, since
physics keeps no vertical speed in flight. Choices use `random.rs`, shared
with the idle layer: xorshift, its seed scrambled so small seeds don't all
start near zero.

**Idling** (`idle.rs`). Standing still on the ground, an idle layer fades
in: the chest rises and falls with each breath (`BREATH_SECONDS`,
`BREATH_DEGREES`), and now and then the body does something — taps a foot,
stretches and twists its back, looks at a hand or a foot, brushes off a
shoulder, shrugs, sways side to side with its head tilted, or waves. They
are kept occasional: after a random `IDLE_MIN_SECONDS` to `IDLE_MAX_SECONDS`
standing still, an action plays only with chance `IDLE_ACTION_CHANCE` (else
the body keeps standing and waits again), never the same one twice running.
Each eases in and out, and moving fades the whole layer out, a half-played
action with it. The choices come from a small xorshift generator carried in
the state, seeded once from the clock, so a test can replay a seed exactly.

Two more layers react to the body's surroundings. **The look**: the head,
helped by a twist of the chest, turns toward where the camera looks, the
shorter way round, eased by `LOOK_BLEND_RATE`. `look_target` splits the
turn so head and chest reach `HEAD_YAW_LIMIT_DEGREES` and
`CHEST_LOOK_DEGREES` together; the head also tilts with the camera up to
`HEAD_PITCH_LIMIT_DEGREES`. While moving, a look further round than they
reach falls back to straight ahead rather than staring back over a
shoulder. **The climb**: just after stepping up a slab or stair, the body is
drawn at its old height (`physics::StepSmoothing`) and rises as that eases
out, with the leg mid-stride lifting its knee (`CLIMB_KNEE_LIFT_DEGREES`).
Turning on the spot is counted as a short sideways walk, so the feet shuffle
round with the body.

Feet aren't placed individually on the blocks under them: the stride, the
squat and the climb keep them roughly right, and true foot placement waits
until there's terrain it would visibly fix.

**`facing.rs`: the body's own facing.** The camera orbits freely from
`LookAngles`; the body keeps a separate `BodyFacing`, written to its
`Transform`. Movement keys are relative to the camera (`W` away from it), and
while moving the body turns to face the way it's going at
`BODY_TURN_RATE_DEGREES`. Standing, it stays put while the head and chest
look round, and once the look is further round than they can reach it turns
on the spot (`TURN_IN_PLACE_RATE_DEGREES`) until the look is within
`TURN_IN_PLACE_SETTLE_DEGREES` of straight ahead — overshooting the edge of
reach so it doesn't start another turn at the slightest mouse movement.
Turning always takes the shorter way round. `next_facing` is a plain
function, tested without an `App`.

**`game_mode.rs`: two sets of rules.** `config::player::GameMode` has two
variants, `Survival` and `Creative`. Those names are placeholders borrowed
from Minecraft until the game settles on its own. The active one is the
`ActiveGameMode` resource. It starts at `config::player::INITIAL_GAME_MODE`
and flips on `F4` (`config::input::TOGGLE_GAME_MODE`) while playing. A
resource, not a component on the player, because it outlives a visit to a
world, and systems that never touch the player need it as a run condition.
`in_creative` is that condition. Every testing-tool key (`world::debug`,
`render::debug`, `player::debug`) carries it, so those keys do nothing in
Survival. What they already turned on stays on until you're back in
Creative to turn it off. Switching mode
also resets flight (always off in Survival, and
`config::player::CREATIVE_STARTS_FLYING` — default `false` — in Creative)
and re-enables collision unconditionally, so leaving Creative with it
switched off (see `player::debug` below) can never strand the player
noclipping through Survival.

**`physics.rs`: gravity and terrain.** Each frame while playing, the player
moves by its `MovementIntent`:

- **On foot:** gravity (`config::player::GRAVITY`, capped at
  `TERMINAL_VELOCITY`) pulls it down, and a jump sets its upward speed to
  `JUMP_SPEED`, but only from the ground.
- **Flying** (`Flying`, Creative only): vertical speed comes straight from
  the intent and there's no gravity.

The player is a box, `HITBOX_WIDTH` by `HITBOX_HEIGHT`, standing on its
`Transform`. It moves one axis at a time, vertical first, and an axis that
would push it into something solid stops flush against the nearest box in
the way. That per-axis rule is what makes it slide along walls rather than
sticking. Moves are split into steps of under one block, so a fast fall or a
slow frame can't tunnel through a one-block floor. Blocks aren't all cubes:
each has a shape, a list of boxes (`world::Block::boxes` — a slab is the
bottom half, a stair two halves), and collision tests against those. Shapes
come from `world::LoadedChunks::collision_boxes`, which covers three cases:

- **Outside the world's vertical extent:** nothing, so the space above the
  world's top stays flyable.
- **An ungenerated chunk inside the world:** a full cube. Generation is
  async, so the player waits for a chunk rather than falling through ground
  that hasn't arrived. A player whose box already overlaps such a chunk is
  "stuck" and doesn't move at all until it loads.
- **A loaded block:** its actual shape.

**Landing from flight.** Flying down onto the ground ends flight: the
frame a downward move is stopped by something under the feet, `Flying`
switches off and the player is grounded, so the walking animation takes
over. Flying up into a ceiling doesn't. Landing out of flight is always soft:
the squat is capped at `FLY_LANDING_MAX_IMPACT`, however fast the descent.

**Sneaking.** On foot, holding the descend key (Left Shift) sneaks:
`MovementIntent::sneak`, at `config::input::SNEAK_MULTIPLIER` of walking
speed and never sprinting. The animation crouches (`SNEAK_DROP`, the hips
and knees bent to keep the feet planted, the back hunched by
`SNEAK_LEAN_DEGREES`, the head up). In flight the same key still descends.

Crouched, the collision box is `CROUCHED_HITBOX_HEIGHT` (1.5) tall, so the
player fits under lower gaps. Letting go of sneak under a ceiling too low to
stand keeps the player crouched (`Motion::crouched`), at sneaking pace,
until there's room. Sneaking on the ground never walks off a drop deeper
than `SNEAK_EDGE_DEPTH`: physics cancels each horizontal axis that would
leave the box with no ground under it (`hold_to_edges`), so the player stops
at the edge and slides along it, while stepping down a slab still works.
`physics::Crouch` eases how crouched the body looks (`SNEAK_BLEND_RATE`);
the animation crouches by it and the camera pivot lowers by
`SNEAK_CAMERA_DROP` times it.

**Punching.** Left click throws one punch: a right cross, wound up, driven
out with the body twisting in behind it (`PUNCH_TWIST_DEGREES`), then back
(`PUNCH_CROSS_SECONDS`). Still holding the button when it ends chains into
quicker jabs (`PUNCH_JAB_SECONDS`) alternating hands until it's let go; a
click during a punch queues another full one. While punching both fists are
up in guard. This is `animation::punch` — a layer that takes the arms over
(`Pose::blend`) rather than adding to them, so the stride's arm swing
doesn't fight it. Animation only: nothing is hit yet.

**Stepping up.** On the ground and not flying, a horizontal move that hits
something tries again lifted by `config::player::STEP_HEIGHT` (half a
block), then settles back down onto what's there; if that ends higher than
it started, the player has stepped up, so slabs and stairs are walked up at
any speed while a full block still needs a jump. It needs head room, and
never lifts more than the step. Physics moves the position up at once, so
`StepSmoothing` records how far below it the body and camera should be
drawn; `settle_step_smoothing` eases that back to zero at
`STEP_SMOOTHING_RATE`, never lagging more than one step behind (sprinting up
stairs steps faster than it eases), and both `animation` and
`camera::follow` read it.

`CollisionEnabled`, a resource, gates all of this at once — see
`player::debug` below. Off, a frame's `MovementIntent` is applied to the
`Transform` directly, with no block checks at all: noclip.

The collision maths is plain functions over a "which boxes is this block"
callback (`move_and_collide`, `move_axis`, `step_up`, `overlaps_solid`),
unit-tested without a world. `Motion`, the physics state carried between frames, also
tracks whether the *last* move was stopped by a wall — `x`/`z` only, never
`y`, since landing blocks that axis every frame while walking on flat ground
and must never read as a wall hit. `input::movement` reads that flag to
cancel a sticky `SprintMode::DoubleTap` sprint the frame after a collision
(`config::player::RESET_SPRINT_ON_COLLISION`): running into a block and
jumping over it, still holding the movement key throughout, would otherwise
keep the old sprint engaged forever, since it only turns off on its own when
every movement key is released. Standing still on the ground, or hovering in
flight, skips the system before it touches `Transform`. That matters beyond
the saved work: chunk loading and the camera follow both run only when the
player's `Transform` changes, so an idle player keeps all three idle.

**`player/debug.rs` (debug builds only): noclip.** One hotkey,
`F5`/`config::input::TOGGLE_COLLISION`, flips `CollisionEnabled`. Same shape
as `world::debug` and `render::debug` — `TESTING_TOOLS_ENABLED`-gated
registration, plus `in_creative` on the hotkey itself, plus an
`_INITIALLY_*` constant (`config::debug::COLLISION_INITIALLY_DISABLED`)
guarded the same way `CHUNK_LOCK_INITIALLY_ENGAGED` is: only takes effect
alongside `TESTING_TOOLS_ENABLED`, so collision can never start disabled
with no hotkey able to turn it back on.

Draw order is the one contract between them: the UI sits above the world.

**How the two cameras combine: separate textures, then compositing.** Bevy
gives each camera an intermediate texture keyed on its target, format *and
MSAA level*. The UI camera is `Msaa::Off` and the world camera is not, so
they draw into different textures, and each is then written to the window
in `order`: world first (replacing, after clearing the window), UI second
(blended on top). Two consequences, both verified against `bevy_render` /
`bevy_core_pipeline` source:

- **The UI camera must clear its texture every frame**, to `Color::NONE`.
  `ClearColorConfig::None` looks like "draw over the world", but the world is
  not in this texture. With `None` the texture is never cleared, so UI
  accumulates across frames and despawned UI stays on screen. This shipped
  as a real bug; see `IMPROVEMENTS.md`, 2026-09-26.
- **The composite uses premultiplied alpha**, because that is what UI
  blended onto a transparent texture leaves behind. Straight alpha would
  darken every translucent pixel.

The window itself is cleared by whichever camera writes to it first each
frame, so states without a world camera no longer need an opaque background
of their own.

## Configuration

`config/` is the single answer to "where do I change a setting?". It holds
plain values only, grouped by what they configure — `window.rs` for the
window, `input.rs` for controls, `camera.rs` for the camera, `world.rs` for
world generation and layout, `player.rs` for game mode and physics,
`debug.rs` for testing-only toggles — and adding a category later (graphics,
audio) means adding a file, not making a decision. See
[`docs/CONFIG.md`](CONFIG.md) for the conventions every file in it follows
(the settings-surface enum pattern, the two-gate debug pattern) in more
depth than fits here.

Nothing in `config/` knows about the engine beyond the types a value needs.
Turning values into engine settings belongs to whoever consumes them.

`config::window` holds title, size, borderless, and present mode, and uses
Bevy's own enums where the setting *is* engine vocabulary — `PresentMode`
rather than a mirrored copy. Mirroring would lose the fallback semantics —
`AutoVsync` resolves to `FifoRelaxed` → `Fifo` and `AutoNoVsync` to
`Immediate` → `Mailbox` → `Fifo`, whichever the driver supports — and would
need updating every time Bevy's enum grows. This also means "let Bevy
decide" is already a *value* (`AutoVsync`), not a separate mode of operation
needing its own wrapper. See the Window section below for how
`window::setup` turns these into Bevy's `WindowPlugin`.

`config::input` holds every key binding, so the full set is visible at once
and systems call `keys.pressed(input::FORWARD)` rather than naming a
`KeyCode` inline. A unit test there fails if two actions share a key. It
checks a hand-maintained list, so it is only as complete as whoever last
added a binding — that cost was accepted to keep the constants plainly
readable rather than generated by a macro.

`config::camera` holds field of view, in degrees — `camera_world` converts it
to radians when it builds the camera's `Projection`. Values that are not
player-facing settings stay with their owner instead: camera draw order is a
rendering detail, and the pitch clamp is a safety limit rather than a taste
setting, so both live in `camera_world`.

`config::debug` holds `TESTING_TOOLS_ENABLED`, the one switch every testing
feature's hotkey checks before registering itself — see World's `debug.rs`
paragraph for the two-gate shape this and `#[cfg(debug_assertions)]` form
together. It's the odd one out in `config/`: everything else here is a
player-facing setting; this exists purely for development. It also owns
`ChunkGridMode` (the three states `render::debug`'s chunk-bounds grid can
be in) and every testing feature's `_INITIALLY_*` starting-state constant —
a settings-surface enum lives here the same way `config::input::SprintMode`
does, with the behaviour that interprets it living in whichever module owns
the feature.

`config::world` holds chunk size and render distance, plus
`CHUNKS_ABOVE_SEA_LEVEL`/`CHUNKS_BELOW_SEA_LEVEL` (16 each), the terrain
shape constants `generation.rs` reads, and `COLUMNS_LOADED_PER_FRAME`. All of it is read by
`world/`; see the World section below.

`config::player` holds `GameMode` and its starting value, gravity, jump
speed, terminal velocity, the hitbox, and `RESET_SPRINT_ON_COLLISION` —
everything `player/` reads to decide how the player moves and collides. See
the Player section below.

Bindings are settings and live here; interpreting them is behaviour and
lives in `input/`. When action mapping, rebinding, or gamepad support arrive,
they go in `input/` too, and `config::input` keeps holding the values.

## Window

`window/` turns `config::window` into Bevy's window and keeps it updated, and
is split by lifecycle rather than kept as one file: `setup.rs` runs once,
before the app starts, to build the `WindowPlugin`; `toggles.rs` runs only on
the frame F10 or F11 is pressed (gated by run conditions, not an `if` inside
the system), mutating the live `Window` component, which is how Bevy expects
runtime window changes to be made. The one thing both need, the fullscreen
mode, sits in `window/mod.rs`.

It is a top-level module, a sibling of `camera/` and `input/`, rather than
tucked inside `utils/` — building and controlling the window is a whole
domain in its own right, not a small adapter alongside something else.

`config::window`'s constants describe **startup** only. Window size, present
mode, mode and decorations are all live-mutable on the `Window` component, so
anything changing them later mutates that component directly rather than
touching the constants — `toggles.rs` does exactly that for the borderless
and fullscreen toggles. Fullscreen uses `BorderlessFullscreen` rather than
exclusive `Fullscreen`: it alt-tabs instantly and does not change the
display's video mode, which is what a modern game is expected to do. Leaving
fullscreen explicitly restores `WIDTH` x `HEIGHT`, so the config values
double as the remembered windowed size. Both toggles are deliberately not
gated on any game state — being able to leave fullscreen should not depend on
where the player is in the game.

### Logical vs. physical size — the reason for the lifecycle split

`config::WIDTH`/`HEIGHT` are **logical pixels** (points): on a display at
150% OS scaling, "1280" is shown at 1920 real screen pixels, so the window is
the same visual size everywhere. That single fact is handled by two different
pieces of Bevy code depending on whether the window exists yet, which is
exactly why `setup.rs` and `toggles.rs` being separate files matters, not
just for lifecycle tidiness:

- **`setup.rs` (window creation).** With no scale factor override set — this
  project never sets one — Bevy hands winit a `LogicalSize` built from
  `window.width()`/`height()`. A freshly built `WindowResolution` defaults
  `scale_factor` to `1.0`, so those logical values equal `WIDTH`/`HEIGHT`
  numerically, and winit converts logical to physical using the real
  monitor DPI. Correct, and requires nothing extra from us.
- **`toggles.rs` (a live window).** Bevy instead compares
  `resolution.physical_width()`/`physical_height()` directly and requests
  that as an *exact* physical pixel size — no DPI conversion at all. Setting
  `window.resolution = WindowResolution::new(WIDTH, HEIGHT)` here — building
  a fresh value — resets `scale_factor` to its `1.0` default and feeds
  `WIDTH`/`HEIGHT` into this physical-pixels path, so the window comes back
  smaller than it opened at on any display above 100% scaling. This shipped
  as a real bug; see `IMPROVEMENTS.md`, 2026-09-26.
  The fix is `window.resolution.set(WIDTH as f32, HEIGHT as f32)`: `.set()`
  mutates the existing `WindowResolution` rather than replacing it, so it
  keeps the `scale_factor` Bevy has been tracking live from the OS, and
  performs the same logical-to-physical multiplication windows creation gets
  for free.

The rule this leaves behind: **never replace `window.resolution` wholesale
on a live window** (`window.resolution = WindowResolution::new(..)`) if the
values should be read as logical pixels — always `.set()`, which is
scale-factor-aware. `WindowResolution::new(..)` is only safe to reach for
during window *creation*, where Bevy's own conversion covers for it.

## World

`world/` owns voxel data: chunk coordinates, storage, and generation. It
knows nothing about turning that data into anything on screen — that's
`render/`'s job (below), and `world/` is written without depending on it,
the same way `input/` doesn't know `player/` is coming.

**Blocks and their shapes** (`block.rs`). A `Block` is air; a full cube —
`Grass`, `Dirt`, `Stone`, `Sand` or `Snow`; `Water`; a `Slab` (the bottom
half); or `Stairs` with a `Facing` (a bottom half plus a top half on the
side it climbs toward). `Block::boxes` lists each one's boxes in its own
unit cube; collision (`player::physics`) and the drawing of partial blocks
(`render::partial_blocks`) both read that one list, so what's drawn is
what's stood on. `Block::is_full` is what the greedy mesher and face
culling treat as a cube. Water has no boxes — nothing to stand on, so the
player sinks through it to the bottom (no swimming yet) — and isn't full,
so the terrain mesher draws the ground beneath it; it's drawn on its own
(`render::water`).

**What the ground is made of** (`surface.rs`). `generation.rs` decides how
high each column is; `surface.rs` decides what it's made of, from that
height and its slope (the climb per block across the column, measured
neighbour to neighbour so a staircase slope doesn't flip from column to
column). From the top down: water up to sea level wherever the ground is
below it; a top block — sand at or below `BEACH_HEIGHT` (beaches and every
seabed), snow above `SNOW_LINE`, bare stone on slopes of `CLIFF_SLOPE` or
more and above `ROCK_LINE`, grass everywhere else; `SOIL_DEPTH` blocks of
what goes under that (dirt under grass, sand under sand, stone under snow
and stone); then stone. The snowline and rock line wander by up to
`LINE_JITTER` blocks from column to column (`jitter`, a cheap integer
hash), so they're ragged rather than level. A column's chunks wholly in
stone, air or open water are stored uniform (`chunks_from_columns`).

**Which world** (`world::ActiveWorld`, a `WorldKind` the title screen sets:
Play for `Terrain`, Test World for `Playground`; read as each column is
queued, and handed to the generation task). `Terrain` is the generated
world (`generation.rs`). `Playground` (`playground.rs`) is a flat test
ground with a slab lane, a stairs lane, a slab pyramid, a stair mound with a
stair on each side, and a one-block ledge, laid out in front of the spawn
point for trying climbing. Its layout is one function of a column's
`(x, z)`, so it reads in one place. Both are pure and run on a background
thread.

**The world is 32 chunks tall** — `CHUNKS_BELOW_SEA_LEVEL` (16) below sea
level and `CHUNKS_ABOVE_SEA_LEVEL` (16) above, 1,024 blocks — and every
column within `RENDER_DISTANCE` loads its whole height: about 113 columns,
3,600 chunks. What keeps that cheap is that almost all of them are all air
or all solid, and three things exploit it:

1. **Storage.** A `Chunk` (`chunk.rs`) is either `Uniform(Block)` — one
   block, no allocation — or `Dense`, one flat array of
   [`config::world::CHUNK_SIZE`]³ blocks indexed `x` fastest, `y` slowest.
   `Chunk::from_blocks` stores uniform when every block matches;
   `set_block`/`fill_below_height` give a uniform chunk an array only when
   it stops being uniform. Only the band the surface passes through is
   dense: about 150 chunks' worth of memory, not 3,600. A chunk also
   remembers whether it holds any slab or stair (`has_partial_blocks`), so
   the block-by-block partial-block pass skips generated terrain outright.
2. **Generation by column.** One background task builds a whole column
   (`generate_column`), so its heightmap is worked out once, not once per
   chunk. Chunks wholly below the column's lowest point are
   `Chunk::filled(Solid)`, wholly above its highest `Chunk::empty()`;
   only the few in between are built block by block.
3. **Meshing only near the surface.** `render::mesh::nothing_to_draw`
   skips the mesher for an all-air chunk, and for an all-solid one whose six
   neighbours are all solid. An unloaded neighbour counts as solid
   (`world::solid_when_unloaded`) — anywhere inside the world or below it,
   never the open sky above its top — the same rule collision uses. So
   buried chunks never mesh, and no wall is drawn against ground that's
   still generating or past the render distance. Of 3,600 chunks, about 150
   get a mesh.

**`ChunkPos`**, also in `chunk.rs`, is a chunk coordinate (one unit =
`CHUNK_SIZE` blocks) kept as its own type rather than a bare `IVec3`, so a
chunk coordinate and a block coordinate can never be passed to the wrong
place by mistake — and a `Component`, since `render/` tags each chunk's mesh
entity with the position it renders. `ChunkPos::containing` finds the chunk
holding a world-space position by floor division, not truncation, which
would misplace negative coordinates at the origin; `ChunkPos::origin` is the
chunk's corner in world space; `ChunkPos::face_neighbors` returns the six
chunks sharing a face with this one.

**`generation.rs`** is the terrain: a heightmap — each `(x, z)` column solid
below its height, air above — built from several noise fields, each
answering one question about a place:

- **Continents** (`CONTINENT_FREQUENCY`, very broad): low ground or high?
  Turned into a base height through `CONTINENT_HEIGHTS`, a curve of points
  joined by straight lines, so plains are wide and coasts short slopes.
- **Erosion** (`EROSION_FREQUENCY`, broad): worn flat or rugged? Rugged
  inland ground is *mountainous*, a 0–1 weight.
- **Mountains** (ridged multifractal, `MOUNTAIN_FREQUENCY`): sharp crests
  and long spurs, up to `MOUNTAIN_HEIGHT`, times that weight.
- **Hills** (`HILL_FREQUENCY`, `HILL_HEIGHT`): rolling ground, calmer under
  mountains. **Detail** (`DETAIL_FREQUENCY`, `DETAIL_HEIGHT`): small bumps.
- A **domain warp** (`WARP_FREQUENCY`, `WARP_STRENGTH`): every field but the
  detail is read at a position pushed around by two more noises first,
  which bends coasts and ridges into curves instead of noise's blobby,
  grid-aligned look.

fBm noise mostly stays within ±0.45, so each field is rescaled to about
±1 (`spread`) before the curves and thresholds read it. Everything is
sampled in world space, so neighbouring columns line up at the seam. The
surface runs from about −64 to about 145; about 7% of the land is over 40
blocks, in distinct ranges. All of it is pure (no ECS, no I/O) and
unit-tested: determinism, the range staying inside the world, that both
mountains and lowlands exist, one chunk per layer, and the uniform/dense
split.

**`LoadedChunks`** (in `mod.rs`) is a plain resource holding every generated
chunk in a `HashMap<ChunkPos, Chunk>` — not one entity per chunk, because
nothing about a chunk's data needs querying or despawning through the ECS;
that's what the mesh entities `render/` spawns are for. Named `LoadedChunks`
rather than `World`, deliberately: this file also glob-imports
`bevy::prelude::*`, which exports Bevy's own ECS `World` type.

**Loading.** `load_chunks_around_player` does its work only on a frame the
player crossed into another chunk column (`LoadCenter`); `Changed<Transform>`
skips even that check while they stand still or the game is paused. Then it
evicts every loaded chunk and in-flight column outside the radius — first,
so no map briefly holds both — and queues a task for every missing column
within it, nearest first. In range is `column_in_range`: a circle by squared
distance, not the bounding square, whose corners are `radius * sqrt(2)`
away and would load about 27% more for nothing. One function used by the
queueing and both evictions, so they can't disagree at the boundary.

`apply_generated_columns` picks up finished tasks, at most
`COLUMNS_LOADED_PER_FRAME` a frame: each column's chunks go into
`LoadedChunks` with a `ChunkLoaded` each, and `render/` meshes them in the
same frame on the main thread, so the cap is what spreads a loading burst
over frames instead of one hitch. Entering a world loads all of it in about
half a second. It isn't gated on the chunk lock: locking stops new work
being requested, but work already dispatched still lands. Dropping a
still-running task (evicted) cancels it. In-flight columns live in
`PendingColumns` (`HashMap<IVec2, Task<Vec<Chunk>>>`).

On leaving `GameState::InGame`, `LoadedChunks`, `PendingColumns` and
`LoadCenter` are reset in one step rather than evicted chunk by chunk, so
re-entering generates fresh and a task from the last visit can't land in the
new one. This does **not** fire `ChunkUnloaded` for each dropped chunk; see
Render for why.

**`debug.rs` (debug builds only) freezes loading for testing.** `ChunkLock`
is a plain `bool` resource, defined unconditionally in `mod.rs` so
`load_chunks_around_player`'s run condition (`chunk_loading_unlocked`) reads
the same in every build — always unlocked in release, since nothing there
can ever set it otherwise. Only *toggling* it is debug-only: `world::debug`
registers a hotkey (`F9`, `config::input::TOGGLE_CHUNK_LOCK`) that flips it,
and registration itself is skipped unless
`config::debug::TESTING_TOOLS_ENABLED` is also `true` — a testing feature
existing at all (the `#[cfg(debug_assertions)]`) is a separate question from
whether it's active in this particular session (the `const bool`), so a
stray `F9` during ordinary debug-build play can't silently do something
unexpected. While locked, `load_chunks_around_player` does not run at all —
whichever chunks were loaded the moment it engaged stay loaded, however far
the player wanders, and nothing new generates or unloads. This is the shape
every future testing feature should follow: state that always exists
(cheap, uniform across builds), a toggle that only exists in debug
(`#[cfg(debug_assertions)]`), gated a second time by the shared
`TESTING_TOOLS_ENABLED` switch (`config::debug`) so debug builds don't
default to every testing feature being live.

`ChunkLock`'s `Default` starts it engaged rather than always `false` when
`config::debug::CHUNK_LOCK_INITIALLY_ENGAGED` says so — for testing a fixed
view without needing `F9` first. That constant is guarded by
`TESTING_TOOLS_ENABLED` too, not just its own value: without that guard, a
world could start permanently locked with no hotkey able to unlock it, since
the hotkey itself only exists when testing tools are enabled. In release
this is always `false`, unconditionally — there is no debug-only constant to
read, and no real build should ever start frozen.

## Sky

`sky/` owns everything above the world: the sky's colour, the sun, and the
sunlight the terrain is lit by. Its own domain because it's where the
day/night cycle, seasons, and sky events (meteor showers, auroras) are going
to go.

It's built to cost next to nothing:

- **The sky** (`dome.rs`) is a 24×16 sphere of `SKY_RADIUS`, its gradient —
  `BELOW_HORIZON_COLOR`, `HORIZON_COLOR` up to `ZENITH_COLOR` — baked into
  vertex colours once when it's built, under an unlit material. One draw
  call, no lighting, no textures, no shadows (`NotShadowCaster`,
  `NotShadowReceiver`). Drawn opaque and far away, it's only shaded where no
  terrain is in front of it.
- **The sun** (`sun.rs`) is one more unlit cube, `SUN_SIZE` across at
  `SUN_DISTANCE` along the sun's direction (`SUN_AZIMUTH_DEGREES`,
  `SUN_ELEVATION_DEGREES`), turned off-square by `SUN_TILT_DEGREES` so three
  faces show, each shaded a fixed amount so the edges read. Drawn at
  `SUN_GLOW` times its colour, since tone mapping dulls plain full
  brightness.
- **The sunlight** is a `DirectionalLight` shining from that same direction,
  so shadows fall away from where the sun is drawn. It used to be
  `render::WorldLight`, at a fixed angle.
- **The skylight** is Bevy's `GlobalAmbientLight`, set to
  `SKYLIGHT_COLOR` at `SKYLIGHT_BRIGHTNESS`: the light from the whole sky
  that fills everything the sun doesn't reach. It's what decides how dark
  shade is — at Bevy's default (80) a wall facing away from the sun, or the
  land in a mountain's shadow, was nearly black. One constant term in the
  shading, so it costs nothing extra.
- Both hang off a `SkyRoot` that `center_sky_on_camera` keeps on the
  camera's position (not its rotation, so up stays up). It runs after
  `camera::PlaceWorldCamera` and before transforms propagate, and only on
  frames the camera moved — the one piece of per-frame work.

`SKY_RADIUS` has to be past the furthest loaded terrain and inside the
camera's far plane (1000). Raising `RENDER_DISTANCE` past about 15 chunks
means raising it too.

**Later:** a day/night cycle can retint the one shared material, rewrite
the dome's few hundred vertex colours when the gradient itself changes (a
sunset), and move the sun and its light; anything per-pixel (auroras) is the
point to switch the dome to a small custom shader material.

## Render

`render/` owns turning `world/`'s chunk data into what the player sees:
meshing a chunk's blocks into a `Mesh`, giving it a material, and spawning
or despawning the entity that renders it as chunks load and unload. It
depends on `world/` — reading `LoadedChunks` and reacting to
`ChunkLoaded`/`ChunkUnloaded` — and `world/` has no idea `render/` exists,
the same direction as `input/` depending on `camera/`.

**`mesh.rs`** builds a `Mesh` from a chunk, using the
[`binary_greedy_meshing`](https://github.com/Inspirateur/binary-greedy-meshing)
crate — a Rust port of the reference algorithm at
[cgerikj/binary-greedy-meshing](https://github.com/cgerikj/binary-greedy-meshing)
— rather than a hand-rolled mesher (see Reversals in `IMPROVEMENTS.md`). It
doesn't just cull hidden faces, it *merges* adjacent faces of the same voxel
id into the largest quad it can, using bitwise operations — a flat 32×32
floor becomes one quad instead of 1,024. It's generic over chunk size (a
`const` parameter on `bgm::Mesher`), so it works with our own `CHUNK_SIZE`.

**Voxel ids and colour** (`palette.rs`). Each kind of full cube has its own
voxel id (`terrain_voxel`); air, water and partial blocks are `0`, empty to
the mesher. Faces merge only within one id, so grass and stone never share a
quad, and each quad's id finds its colour again (`terrain_color`, from
`config::blocks`, converted to linear once). Colours go into the mesh as
vertex colours, so every chunk still shares one plain white material and
batches together: colour costs no extra draw calls. Slabs and stairs take
`SHAPED_STONE_COLOR`. A `VoxelMap` (an id function plus what an unloaded
neighbour counts as) is what `greedy_quads` meshes by, so the water surface
reuses the same padded-buffer code with its own map.

The crate needs its input **padded**: a chunk's own blocks in the middle,
surrounded by one block of neighbouring data on every side, so it can tell
whether a boundary face is hidden by whatever's next door.
`write_neighbor_padding` fills that padding from the six face-adjacent
neighbours (never a diagonal: face culling only looks at a direct
neighbour). A neighbour that isn't loaded counts as solid
(`world::solid_when_unloaded` — inside the world or below it, never the sky
above it), so no wall is drawn against ground still generating or past the
render distance. `nothing_to_draw` skips the mesher outright for a chunk
that's all air or all water, or all full cubes buried on every side — most
of the world. Tests cover an empty chunk, a buried one, one in open air
merging into exactly six quads, unloaded ground hiding faces but the sky
not, and a loaded solid neighbour removing exactly one face.

**`water.rs`** draws the water surface: a separate mesh per chunk, because
it needs its own blended material. Only the top of the water is drawn —
water faces with air above, the `Up` quads of a greedy pass where water is
the one voxel — lowered by `WATER_SURFACE_DROP` so shores read as water
lapping at the ground. Generated water fills every gap below sea level, so
it never meets air at its sides. Chunks without water (`Chunk::has_water`)
skip it outright. Its entity carries a `WaterSurface` marker rather than
`ChunkPos`, so the debug triangle count stays terrain-only, and
`NotShadowCaster`, so the seabed stays lit.

**`material.rs`** builds the two shared materials at `Startup`: the
terrain's — white (the colour is in the vertices), matte, so flat land has
no sheen of sunlight — and the water's: `WATER_COLOR` with alpha blending,
glossy so the sun glints off it, double-sided so it's visible from
underwater. A texture atlas is what replaces the flat colours when blocks
need more than a colour.

**`mod.rs`** wires it together. `ChunkDrawing::draw` builds a chunk's two
meshes and brings its two entities in line with them through `place`:
update the mesh, spawn an entity, despawn it, or nothing. `ChunkEntities`
maps each chunk to its terrain entity and its water entity, so an unload is
two lookups rather than a scan. `spawn_chunk_meshes` draws every chunk that
loaded this frame, then re-draws each already-loaded neighbour it touches,
once: a neighbour meshed before this chunk existed is stale — a face it hid
against unloaded ground may now be open, or one it drew may now be covered
— which is also why a neighbour with nothing to draw before can get its
first entity here. `despawn_chunk_meshes` reacts to `ChunkUnloaded`;
`despawn_all_chunk_meshes` clears everything on leaving `InGame` in one
pass, independent of `ChunkUnloaded`, since `world/`'s whole-map reset
doesn't fire one message per chunk. The light the terrain is lit by is the
sun's, in `sky/`.

**`debug.rs` (debug builds only)** adds three visual testing aids, following
the same two-gate shape as `world::debug` (`#[cfg(debug_assertions)]` plus
`config::debug::TESTING_TOOLS_ENABLED`) and registered the same way — a
plain `if` around `app.add_systems(...)`, so with testing tools off none of
this exists in the schedule at all.

- **Wireframes** (`F8`) flip Bevy's own `WireframeConfig.global`, to check
  the greedy mesher is actually merging faces the way it claims to rather
  than drawing individual triangles. This needs GPU features
  (`POLYGON_MODE_LINE`, `IMMEDIATES`) requested up front, in `app::plugin`
  (debug builds only) via a custom `RenderPlugin`/`WgpuSettings` — an
  adapter that doesn't support them logs a warning and no-ops rather than
  crashing, so this is safe to leave configured even if it's ever run on
  hardware that can't do it.
- **The chunk-bounds grid** (`F7` to cycle, `Alt+F7` to lock) draws a
  gizmo cube around whichever chunk the player is currently in, in one of
  three modes owned by `config::debug::ChunkGridMode` (`None`, `Outline`,
  `OutlineAndAxes` — the outline, a line through the centre along each
  axis, and a matching "+" on each of the six faces, so the cube reads as
  eight sub-cubes). Locking (`ChunkGridLock`) freezes
  the grid on its current chunk instead of following the player, the same
  idea as `world::ChunkLock` freezing loading — both share the shape "press
  a key, something stops updating with the player's movement until pressed
  again." `F7` and `Alt+F7` share one physical key because they're the same
  gesture at two different commitment levels (cycle vs. lock), not two
  unrelated actions — the two systems that read `TOGGLE_CHUNK_GRID` guard
  against each other with `input_pressed(DEBUG_MODIFIER)`/`not(...)` so
  only one ever fires from the same keypress.
- **The sea-level marker** (`F6`) draws a grid at absolute world height `0`
  — one X-axis and one Z-axis line per currently-loaded chunk *column*
  (`LoadedChunks::positions`, deduplicated by `(x, z)` since every vertical
  layer of a column shares the same pair of lines), each spanning that
  column's own width and crossing at its centre. Adjacent columns' lines
  land edge to edge, so the individual crosses combine into one continuous
  grid over the whole loaded area, showing at a glance where
  `CHUNKS_BELOW_SEA_LEVEL` starts — the thing `generation.rs`'s terrain band
  is centred on — tied to world position rather than following the camera
  around (an earlier, camera-centred version is in Reversals).

Every gizmo here draws on its own render layer (`GIZMO_LAYER`), which is
added to the world camera only. Gizmos render to every camera whose layers
overlap theirs, and on the shared default layer the UI camera, a fixed
orthographic `Camera2d`, drew a flat copy of them pinned to the middle of
the screen. Any gizmo added elsewhere later needs the same treatment.

All three read an `_INITIALLY_*` constant from `config::debug` at startup
(`WIREFRAME_INITIALLY_VISIBLE`, `CHUNK_GRID_INITIAL_MODE`,
`SEA_LEVEL_LINE_INITIALLY_VISIBLE`), each itself only taking effect while
`TESTING_TOOLS_ENABLED` is on — the same reasoning `world::ChunkLock`'s
starting value uses. The chunk-grid lock's own starting state
(`CHUNK_GRID_INITIALLY_LOCKED`) is the odd one out: it can't just be a
`Default` impl, because locking needs an actual chunk position, and none
exists until the world camera has spawned. `apply_initial_chunk_grid_lock`
runs every frame while `InGame`, does nothing until a camera exists to read
a position from, and then applies the lock exactly once via a `Local<bool>`
"have I already done this" flag — a robust alternative to trying to order
this system after camera spawn explicitly, which would still race the first
time `InGame` is entered.

## Utilities

`utils/` holds small pieces that do one complete job and have no natural
domain of their own — currently just `log.rs`, which decides what log targets
print. The bar for belonging here is completeness, not size, so a folder
kept for exactly this purpose does not become a place where an in-progress
design collects by default.

`window/` and Bevy's own plugin configuration were both tried here first and
moved out: window setup grew into two files and a real lifecycle split, which
made it a domain rather than a small utility; and deciding which engine
plugins run is a composition decision, so it belongs in `AppPlugin` — see
`IMPROVEMENTS.md`.

## Logging

`app::log::log_plugin` configures Bevy's `LogPlugin`. It builds on
`bevy::log::DEFAULT_FILTER` rather than replacing it, so Bevy's own sensible
defaults survive and our entries are additive.

One target is currently silenced: `wgpu_hal::vulkan::instance`. The Vulkan
loader logs an ERROR for every overlay layer it cannot open, and Steam and
the Epic launcher both register layers that are often not installed. Five
errors fired on every startup, which buries real ones.

Log configuration lives beside the window translation rather than in
`main.rs` because `LogPlugin` is configured *on* `DefaultPlugins` — it has to
happen where the plugin group is built, and `main.rs` deliberately holds no
setup.

`states::log_state_change` logs every state transition, skipping
identity transitions.

## Decisions

Notable technical choices (chunk storage format, meshing algorithm, threading
model) get a short record in `decisions/` — context, decision, consequences —
once there is a decision worth recording. That folder does not exist yet.

## Keeping this current

A change that alters the structure described here updates this document in
the same commit. A stale architecture doc is worse than none, because it
misleads. See [`CLAUDE.md`](../../CLAUDE.md) for the full set of project
conventions.
