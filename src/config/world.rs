//! World generation and layout configuration.
//!
//! Plain constants — no logic. Everything that controls how the world is
//! sized and laid out lives here so it can be found and tuned without reading
//! the generation code.

/// Side length of a chunk in blocks, applied to all three axes (X, Y, Z).
///
/// A chunk is always a cube: 32 × 32 × 32 blocks. Changing this value
/// changes the granularity of generation, meshing, and culling — larger
/// chunks mean fewer draw calls but more wasted work when only part of a
/// chunk is visible.
pub const CHUNK_SIZE: u32 = 32;

/// How many chunk *columns* are kept loaded around the player's current
/// column, horizontally.
///
/// A radius, not a bounding square: `0` means only the column the player is
/// standing in; `1` means every column within 1 chunk of it in a *circle*
/// (by squared distance) rather than the 3×3 square that bound would
/// suggest — a square's corners are `sqrt(2)` chunks away, noticeably
/// farther than the radius says, so a circle is what most games actually
/// load. At `1` that circle is a 5-column plus shape: the centre plus its
/// four straight-line neighbours, with the diagonal corners a square would
/// have included left out. See `world::column_in_range`. Raising this
/// further needs no code change, since the loading loop already scans the
/// real radius.
///
/// Purely horizontal: every column within range loads its *entire* height
/// (`CHUNKS_ABOVE_SEA_LEVEL` + `CHUNKS_BELOW_SEA_LEVEL` chunks), not just
/// the layer the player happens to be on — see those two constants below.
pub const RENDER_DISTANCE: u32 = 6;

/// Number of chunk layers above sea level. Chunk `y = 0` is the first layer
/// above sea level — it starts exactly at absolute block height `0`, chunk
/// `y = 1` at `CHUNK_SIZE`, and so on up to chunk `y = CHUNKS_ABOVE_SEA_LEVEL - 1`.
///
/// Together with [`CHUNKS_BELOW_SEA_LEVEL`] this sets the total world
/// height: `(CHUNKS_ABOVE_SEA_LEVEL + CHUNKS_BELOW_SEA_LEVEL) * CHUNK_SIZE`
/// blocks. Every column within [`RENDER_DISTANCE`] loads all of it — see
/// `world::in_vertical_range`.
///
/// 16 above and 16 below: 1,024 blocks from the bottom of the world to the
/// top, sea level halfway. Cheap despite the height, since a chunk that is
/// all air or all solid is stored as one block (`world::Chunk`).
pub const CHUNKS_ABOVE_SEA_LEVEL: u32 = 16;

/// Number of chunk layers below sea level (caves, bedrock, etc). Chunk
/// `y = -1` is the first layer below sea level, `y = -2` the next, down to
/// `y = -(CHUNKS_BELOW_SEA_LEVEL as i32)`. See [`CHUNKS_ABOVE_SEA_LEVEL`]
/// for the rest.
pub const CHUNKS_BELOW_SEA_LEVEL: u32 = 16;

// -------------------------------------------------------------------- terrain

/// Seed for the terrain noise. Same seed, same world, every time — change it
/// for a different one.
pub const TERRAIN_SEED: u32 = 0;

// ---- terrain shape
//
// The surface is several noise fields layered together — see
// `world::generation` for what each one does. Frequencies are cycles per
// block: smaller is broader.

/// How far, in blocks, the domain warp pushes each sample point before the
/// other fields are read. Bends coasts and ridges into curves.
pub const WARP_STRENGTH: f64 = 40.0;

/// How quickly the domain warp itself changes.
pub const WARP_FREQUENCY: f64 = 0.004;

/// How broad continents are: low ground and high ground, hundreds of blocks
/// across.
pub const CONTINENT_FREQUENCY: f64 = 0.0012;

/// The base height, in blocks, for each continent value (−1 lowest ground
/// to 1 highest), joined by straight lines. Long flat runs make plains;
/// steep runs make coasts.
pub const CONTINENT_HEIGHTS: [(f64, f64); 7] = [
    (-1.0, -50.0),
    (-0.35, -20.0),
    (-0.1, -4.0),
    (0.05, 3.0),
    (0.3, 10.0),
    (0.6, 22.0),
    (1.0, 34.0),
];

/// How broad the flat-versus-rugged regions are. Rugged inland ground is
/// where mountains rise.
pub const EROSION_FREQUENCY: f64 = 0.0025;

/// How tightly packed mountain ridges are.
pub const MOUNTAIN_FREQUENCY: f64 = 0.004;

/// How high the tallest peaks rise above the ground around them, in
/// blocks.
pub const MOUNTAIN_HEIGHT: f64 = 110.0;

/// How broad rolling hills are.
pub const HILL_FREQUENCY: f64 = 0.008;

/// How far hills rise and dip, in blocks. Calmer under mountains.
pub const HILL_HEIGHT: f64 = 12.0;

/// How fine the small bumps on every surface are.
pub const DETAIL_FREQUENCY: f64 = 0.04;

/// How big those bumps are, in blocks.
pub const DETAIL_HEIGHT: f64 = 2.5;

// ---- what the ground is made of
//
// See `world::surface`. Heights are absolute, in blocks; sea level is 0.

/// Ground no higher than this is sand on top: beaches, and every seabed.
pub const BEACH_HEIGHT: i32 = 2;

/// How many blocks of soil lie under the top block — dirt under grass, sand
/// under sand — before stone.
pub const SOIL_DEPTH: i32 = 3;

/// A column at least this many blocks higher or lower than a neighbour is
/// a cliff: bare stone on top instead of grass or snow.
pub const CLIFF_SLOPE: i32 = 3;

/// Above this height, nothing grows: the top is bare stone.
pub const ROCK_LINE: i32 = 70;

/// Above this height, the top is snow wherever it's flat enough to settle.
pub const SNOW_LINE: i32 = 92;

/// How far, in blocks, the rock line and snowline wander up and down from
/// column to column, so they aren't perfectly level.
pub const LINE_JITTER: i32 = 3;

// ---- loading

/// How many freshly generated chunk columns are added to the world per
/// frame, at most. Each one is meshed on the main thread as it arrives, so
/// this spreads a burst of loading — entering a world, crossing into new
/// ground — over several frames instead of one long hitch.
pub const COLUMNS_LOADED_PER_FRAME: usize = 3;
