//! Sky configuration: the sky's colours and where the sun sits.
//!
//! Plain constants, like the rest of `config`. A fixed midday sky for now;
//! the day/night cycle and seasons will move these from constants to the
//! starting point of something that changes over time.

use bevy::color::Color;

/// The sky straight overhead.
pub const ZENITH_COLOR: Color = Color::srgb(0.27, 0.52, 0.93);

/// The sky at the horizon: paler, the way the air thickens toward it.
pub const HORIZON_COLOR: Color = Color::srgb(0.70, 0.83, 0.98);

/// The sky below the horizon, only ever seen past the edge of the loaded
/// world: a haze close to the horizon colour, so the fogged-out edge of the
/// land blends into it rather than showing a line.
pub const BELOW_HORIZON_COLOR: Color = Color::srgb(0.64, 0.75, 0.90);

/// How quickly the horizon colour gives way to the zenith colour going up:
/// below `1` the deep blue takes over sooner, above `1` the pale band at
/// the horizon is wider.
pub const SKY_GRADIENT_EXPONENT: f32 = 0.6;

/// The sky's radius around the camera, in blocks. Has to be past the
/// furthest loaded terrain (`RENDER_DISTANCE` chunks, about 270 blocks to a
/// corner) or the sky would hide it, and inside the camera's far plane
/// (1000) or the sky itself would be cut off.
pub const SKY_RADIUS: f32 = 600.0;

/// How far around the compass the sun is, in degrees: `0` north (−Z), `90`
/// east (+X), `180` south (+Z).
pub const SUN_AZIMUTH_DEGREES: f32 = 150.0;

/// How high the sun is above the horizon, in degrees. Also where the
/// sunlight — and so every shadow — comes from.
pub const SUN_ELEVATION_DEGREES: f32 = 40.0;

/// How far from the camera the sun is drawn, in blocks: inside
/// [`SKY_RADIUS`], so it's in front of the sky.
pub const SUN_DISTANCE: f32 = 500.0;

/// The sun cube's edge length, in blocks. At [`SUN_DISTANCE`], 45 is about
/// five degrees across — big and blocky, on purpose.
pub const SUN_SIZE: f32 = 45.0;

/// How the sun cube is turned from facing the viewer square on, in
/// degrees: yaw, pitch, roll. Off-square, so three faces show and it reads
/// as a cube rather than a flat square.
pub const SUN_TILT_DEGREES: [f32; 3] = [35.0, 25.0, 20.0];

/// The sun's colour, on its brightest face. The other faces are shaded
/// darker so its edges show.
pub const SUN_COLOR: Color = Color::srgb(1.0, 0.92, 0.55);

/// How much brighter than [`SUN_COLOR`] the sun is drawn. Above `1` on
/// purpose: the camera's tone mapping dulls anything at plain full
/// brightness, and the sun should glow, not look painted on.
pub const SUN_GLOW: f32 = 3.0;

/// How strong the sunlight is, in lux.
pub const SUNLIGHT_ILLUMINANCE: f32 = 10_000.0;

/// The light that comes from the whole sky rather than the sun: what
/// lights everything in shade — a wall facing away from the sun, the land
/// in a mountain's shadow. Bluish, the colour of the sky it comes from.
pub const SKYLIGHT_COLOR: Color = Color::srgb(0.72, 0.82, 1.0);

/// How strong the skylight is, in cd/m². Shade is lit by this alone, so
/// it sets how dark shadows get: Bevy's default of 80 left them nearly
/// black against the sunlight.
pub const SKYLIGHT_BRIGHTNESS: f32 = 1_500.0;

// ---- fog

/// Where the distance fog starts, as a fraction of the render distance:
/// everything nearer is clear.
pub const FOG_START: f32 = 0.45;

/// Where the fog is complete — the land fully the horizon colour — as a
/// fraction of the render distance. Under `1`, so the edge of the loaded
/// world is already hidden.
pub const FOG_END: f32 = 0.92;

/// The glow of sunlight in the fog, looking toward the sun. Its alpha is
/// how strong it is.
pub const FOG_SUN_GLOW: Color = Color::srgba(1.0, 0.93, 0.75, 0.5);

/// How tightly that glow gathers around the sun: higher is a smaller halo.
pub const FOG_SUN_GLOW_EXPONENT: f32 = 20.0;
