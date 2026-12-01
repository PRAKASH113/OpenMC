# Debug keys and tools

Every debugging key and tool in the game, in one place. The keys are
constants in [`src/config/input.rs`](../src/config/input.rs) and the
switches are in [`src/config/debug.rs`](../src/config/debug.rs); when this
file disagrees with the source, the source wins.

## When the keys work

All of these must be true:

1. **Debug build.** `cargo run`, not `cargo run --release`. Every debug
   module is compiled out of release entirely.
2. **`TESTING_TOOLS_ENABLED` is `true`** in `config/debug.rs` (it is today).
   When `false`, the keys are never registered.
3. **Creative mode.** Press `F4` to switch game mode. Whatever a key
   switched on stays on in Survival, except collision, which Survival always
   re-enables.

Each key press logs a line to the console saying what changed.

## Testing keys (Creative only)

| Key | Feature | What it does | Code |
| --- | --- | --- | --- |
| `F3` | Debug window | Opens or closes a second window with live numbers. See "The debug window" below. | `ui/debug_window/` |
| `F5` | Collision (noclip) | Turns the player's terrain collision off, so you pass straight through blocks. Press again to turn it back on. | `player/debug.rs` |
| `F6` | Sea-level marker | Draws a grid at world height `0` across every loaded chunk column. Red lines run along X, blue along Z. | `render/debug.rs` |
| `F7` | Chunk grid | Cycles the outline around the chunk the player is in: off → yellow outline → outline plus axis lines (red X, green Y, blue Z) through the centre and across each face. | `render/debug.rs` |
| `Left Alt` + `F7` | Chunk grid lock | Pins the chunk grid to the current chunk so it stops following the player. Press again to release. | `render/debug.rs` |
| `F8` | Wireframe | Shows every chunk mesh as wireframe, to check the quads the greedy mesher produced. | `render/debug.rs` |
| `F9` | Chunk lock | Freezes chunk loading: nothing loads and nothing unloads, however far you move. Press again to release. | `world/debug.rs` |

If `F8` shows nothing, look for `WireframePlugin not loaded` in the startup
log: the graphics adapter does not support the GPU features wireframes need.

## The debug window (`F3`)

A second OS window, so it can sit beside the game instead of covering it.
Close it with `F3` again or with its own close button. It works in the menus
and in a world alike, and opening it does not take the keyboard away from
the game. The numbers refresh four times a second. Nothing is measured while
it is closed.

```text
FPS                 127
Chunks loaded       226
Triangles           54,344

Entities            308
  Chunk meshes      200
  Player            1
  Windows           2
  ...

Engine resources    314
```

| Row | What it counts |
| --- | --- |
| `FPS` | Frames per second, averaged over the last quarter second. Measured in a debug build, so it is lower than a release build would give. |
| `Chunks loaded` | Every chunk generated and held in memory, including ones that are all air. Chunks still generating are not counted. |
| `Triangles` | Triangles across every chunk mesh. The player model is not included. |
| `Entities` | Every entity in the game, then one indented row per kind. A kind with none is left out. |
| `Engine resources` | Bevy keeps each resource as an entity of its own. They are the engine's storage, not things in the game, so they are counted apart and are not in `Entities`. |

The kinds, in the order an entity is tested against them (the first match
wins, so every entity is counted exactly once):

| Kind | What it is |
| --- | --- |
| `Chunk meshes` | One per loaded chunk that has terrain to draw. `Chunks loaded` minus this is the chunks that are all air, all water or fully buried, which get no terrain entity. |
| `Water surfaces` | One per loaded chunk with a water surface to draw: the see-through top of the sea. |
| `Player` | The player. |
| `Windows` | The game window, plus the debug window while it is open. |
| `Monitors` | One per screen attached to the machine. Bevy's. |
| `Cameras` | The UI camera, the world camera while in a world, and the debug window's camera. |
| `Sun lights` / `Point lights` / `Spot lights` | Lights. The world has one sun light. |
| `UI text` / `UI nodes` | Interface elements: menu and pause screens, and the debug window's one text block. |
| `Model meshes` | The drawable pieces of loaded models (the player model has six). |
| `Model parts` | The other nodes of loaded models: the joints and groups the meshes hang from. |
| `Mouse pointers` | Bevy's record of the mouse, for clicking buttons. |
| `Observers` | Bevy's own event listeners. The game adds none. |
| `Stored systems` | Systems kept for running on demand. |
| `Other` | Anything matching none of the above. Today that is three name-only entities the engine creates. |

`FPS` shows `--` for the first quarter second after opening. `Triangles`
climbs for a moment after opening in a world: chunks that were already on
screen are counted 16 per frame.

**The frame cap.** `config::window::MAX_FPS` (120 today) caps `FPS`. Set it
to `None` to see the uncapped rate.

**Vsync and `FPS`.** `config::window::PRESENT_MODE` is `AutoNoVsync`, so the
frame rate is not tied to the screen. Set it back to `AutoVsync` for
tear-free play; `FPS` will then sit on the screen's refresh rate or an exact
fraction of it (60, 30, 20... on a 60 Hz screen), because a frame that
misses one refresh waits for the next.

## Starting with a tool already on

Constants in `config/debug.rs`. Change one and rebuild. They only take
effect while `TESTING_TOOLS_ENABLED` is `true`.

| Constant | Today | Effect when changed |
| --- | --- | --- |
| `TESTING_TOOLS_ENABLED` | `true` | `false` removes every testing key (`F3`, `F5`–`F9`). |
| `DEBUG_WINDOW_INITIALLY_OPEN` | `false` | `true` starts with the debug window open. |
| `COLLISION_INITIALLY_DISABLED` | `false` | `true` starts with collision off (Creative only). |
| `SEA_LEVEL_LINE_INITIALLY_VISIBLE` | `false` | `true` starts with the sea-level marker shown. |
| `CHUNK_GRID_INITIAL_MODE` | `None` | `Outline` or `OutlineAndAxes` starts with the chunk grid shown. |
| `CHUNK_GRID_INITIALLY_LOCKED` | `false` | `true` pins the chunk grid to the chunk you spawn in. |
| `WIREFRAME_INITIALLY_VISIBLE` | `false` | `true` starts with wireframes on. |
| `CHUNK_LOCK_INITIALLY_ENGAGED` | `false` | `true` starts with chunk loading frozen. |

## Related keys that are not debug-only

These also work in release builds.

| Key | What it does |
| --- | --- |
| `F4` | Switch game mode (Creative / Survival). |
| `F10` | Toggle the window's title bar and border. |
| `F11` | Toggle fullscreen. |

## Build-level debugging

Set up in [`Cargo.toml`](../Cargo.toml). Both are off unless asked for.

| Command | What it gives |
| --- | --- |
| `cargo run --profile profiling` | Release speed with debug info kept, so a profiler or a crash backtrace shows function names and line numbers. |
| `cargo run --profile profiling --features tracy` | The same, plus frame-by-frame system timings sent to the [Tracy](https://github.com/wolfpld/tracy) profiler app. |

The `profiling` profile has its own build folder, so its first build
compiles Bevy from scratch.

## Adding a debug tool

1. Put the key in `config/input.rs` under the debug section, behind
   `#[cfg(debug_assertions)]`, and add it to the clash test in that file.
2. Put any starting-state switch in `config/debug.rs`.
3. Put the system in the owning domain's `debug.rs`, registered only when
   `TESTING_TOOLS_ENABLED` is `true`, with the key as a run condition and
   `in_creative` beside it.
4. Make it cost nothing while switched off: anything it does every frame
   goes behind a run condition on its own on/off flag, and it measures or
   records nothing until it is on.
5. Anything only debug tools use (a helper, a run condition) is
   `#[cfg(debug_assertions)]` too, or release builds warn it is unused.
   Check with
   `cargo clippy --config 'profile.dev.package.openmc_b.debug-assertions=false' -- -D warnings`.
6. Add a row to this file.
