//! How each block looks: its colour.
//!
//! Plain constants, like the rest of `config`. Flat colours for now — every
//! face of a block the same colour, shaded only by the lighting. A texture
//! atlas would replace these when blocks need more than a colour to tell
//! them apart.

use bevy::color::Color;

/// Grass, the top of most land.
pub const GRASS_COLOR: Color = Color::srgb(0.36, 0.64, 0.27);

/// Dirt, under grass.
pub const DIRT_COLOR: Color = Color::srgb(0.50, 0.36, 0.23);

/// Stone: cliffs, high peaks, and everything deep down.
pub const STONE_COLOR: Color = Color::srgb(0.50, 0.50, 0.52);

/// Sand: beaches and seabeds.
pub const SAND_COLOR: Color = Color::srgb(0.86, 0.79, 0.55);

/// Snow, above the snowline.
pub const SNOW_COLOR: Color = Color::srgb(0.94, 0.96, 1.0);

/// Slabs and stairs: worked stone, a little lighter than the raw rock.
pub const SHAPED_STONE_COLOR: Color = Color::srgb(0.62, 0.60, 0.58);

/// The water's colour, with its alpha how opaque it is: `0` clear, `1`
/// solid. Partly see-through, so the seabed shows in the shallows.
pub const WATER_COLOR: Color = Color::srgba(0.16, 0.42, 0.78, 0.7);

/// How far below the top of its block the water's surface sits, in blocks,
/// so a shore reads as water lapping at the ground rather than a flat lid.
pub const WATER_SURFACE_DROP: f32 = 0.125;
