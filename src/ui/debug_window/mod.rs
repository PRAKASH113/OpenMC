//! Testing-only: a second OS window showing live numbers about the running
//! game — frame rate, loaded chunks, chunk-mesh triangles, and how many
//! entities of each kind exist.
//!
//! A window of its own rather than a panel over the game, so it can sit on
//! another part of the screen and never covers what it is measuring.
//!
//! Compiled out of release entirely, and inert even in a debug build unless
//! [`crate::config::debug::TESTING_TOOLS_ENABLED`] is `true` — the same two
//! gates as every other testing tool (see `world::debug`). It belongs to no
//! state, so it works in the menus and in a world alike.
//!
//! **Nothing is measured while the window is closed.** Its three entities
//! (the window, a camera drawing into it, one text node) exist only while it
//! is open, every number is worked out at refresh time (see [`report`]), and
//! triangle counting — the one number that needs bookkeeping of its own — is
//! switched on and off with the window (`render::ChunkTriangleCounting`).
//! Closed, the whole feature costs the key check and a flag read a frame.

mod census;
mod report;

use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::input::common_conditions::input_just_pressed;
use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use bevy::window::{PresentMode, WindowRef, WindowResolution};

use super::theme;
use crate::config::debug as debug_config;
use crate::config::input;
use crate::player::in_creative;
use crate::render::ChunkTriangleCounting;

/// How often the numbers are rewritten. Four times a second is steady enough
/// to read; every frame would be a blur, and would cost a text re-layout
/// each time.
const REFRESH_INTERVAL: Duration = Duration::from_millis(250);

/// The window's title bar text.
const TITLE: &str = "OpenMC debug";

/// The window's starting size, in logical pixels. Tall and narrow: the
/// content is a list.
const WIDTH: u32 = 340;
const HEIGHT: u32 = 520;

/// Gap between the text and the window's edges, in logical pixels.
const PADDING: f32 = 14.0;

/// The entities that make up an open debug window.
#[derive(Clone, Copy)]
struct Parts {
    window: Entity,
    camera: Entity,
    text: Entity,
}

/// The open debug window, or `None` while it is closed.
#[derive(Resource, Default)]
struct DebugWindow(Option<Parts>);

/// Registers the debug window, if testing tools are enabled.
///
/// A plain `if` around registration, not a run condition on each system: with
/// testing tools off, none of this exists in the schedule at all.
pub(super) fn register(app: &mut App) {
    if !debug_config::TESTING_TOOLS_ENABLED {
        return;
    }

    app.init_resource::<DebugWindow>().add_systems(
        Update,
        (
            toggle.run_if(input_just_pressed(input::TOGGLE_DEBUG_WINDOW).and_then(in_creative)),
            // Skipped outright while closed, timer included.
            (
                notice_closed_window,
                report::refresh.run_if(on_timer(REFRESH_INTERVAL)),
            )
                .chain()
                .run_if(window_open),
        ),
    );

    // Only scheduled at all when the setting asks for it.
    if debug_config::DEBUG_WINDOW_INITIALLY_OPEN {
        app.add_systems(Startup, open_at_startup);
    }
}

/// Run condition: whether the debug window is open.
fn window_open(window: Res<DebugWindow>) -> bool {
    window.0.is_some()
}

fn open_at_startup(
    mut commands: Commands,
    mut window: ResMut<DebugWindow>,
    mut counting: ResMut<ChunkTriangleCounting>,
) {
    window.0 = Some(open(&mut commands));
    counting.0 = true;
}

/// Opens the window if it is closed and closes it if it is open, switching
/// triangle counting with it.
fn toggle(
    mut commands: Commands,
    mut window: ResMut<DebugWindow>,
    mut counting: ResMut<ChunkTriangleCounting>,
) {
    window.0 = match window.0 {
        Some(parts) => {
            close(&mut commands, parts);
            None
        }
        None => Some(open(&mut commands)),
    };
    counting.0 = window.0.is_some();
    info!(
        "ui: debug window {}",
        if counting.0 { "opened" } else { "closed" }
    );
}

/// Catches the window being closed with its own close button: Bevy despawns
/// the window entity, and this clears up the rest as if the key had been
/// pressed.
fn notice_closed_window(
    mut commands: Commands,
    mut window: ResMut<DebugWindow>,
    mut counting: ResMut<ChunkTriangleCounting>,
    windows: Query<(), With<Window>>,
) {
    let Some(parts) = window.0 else {
        return;
    };
    if windows.contains(parts.window) {
        return;
    }
    close(&mut commands, parts);
    window.0 = None;
    counting.0 = false;
    info!("ui: debug window closed");
}

/// Spawns the window, a camera that draws into it, and the text it shows.
fn open(commands: &mut Commands) -> Parts {
    let window = commands
        .spawn(Window {
            title: TITLE.to_string(),
            resolution: WindowResolution::new(WIDTH, HEIGHT),
            // Never vsync, whatever the game's own window does: a window
            // waiting on the screen's refresh would cap the very frame rate
            // it is here to show.
            present_mode: PresentMode::AutoNoVsync,
            // Opening it must not take the keyboard away from the game.
            focused: false,
            ..default()
        })
        .id();

    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                clear_color: ClearColorConfig::Custom(theme::BACKDROP_BOTTOM),
                ..default()
            },
            RenderTarget::Window(WindowRef::Entity(window)),
            // Text and a flat background: nothing here has edges to smooth.
            Msaa::Off,
        ))
        .id();

    let text = commands
        .spawn((
            Node {
                padding: UiRect::all(Val::Px(PADDING)),
                ..default()
            },
            Text::default(),
            TextFont {
                font_size: FontSize::Px(theme::CAPTION_SIZE),
                ..default()
            },
            TextColor(theme::TEXT),
            UiTargetCamera(camera),
        ))
        .id();

    Parts {
        window,
        camera,
        text,
    }
}

/// Despawns whatever is left of the window. `try_despawn`, because the
/// window entity is already gone when its own close button did the closing.
fn close(commands: &mut Commands, parts: Parts) {
    for entity in [parts.window, parts.camera, parts.text] {
        commands.entity(entity).try_despawn();
    }
}
