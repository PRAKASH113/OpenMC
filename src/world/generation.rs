//! Turning a chunk column into its blocks: the generated terrain.
//!
//! The surface is a heightmap built from several noise fields layered
//! together, each answering one question about a place:
//!
//! - **Continents** — very broad: is this low ground (basins that will be
//!   seas once there's water) or high inland ground? Turned into a base
//!   height through [`config::CONTINENT_HEIGHTS`], a curve, so plains are
//!   wide and coasts are short slopes rather than everything being a ramp.
//! - **Erosion** — broad: is this land worn flat or rugged? Low erosion
//!   inland is where mountains rise.
//! - **Mountains** — ridged noise, sharp crests and long spurs, scaled by
//!   how mountainous erosion and continents make a place.
//! - **Hills** — rolling ground everywhere, calmer where it's flat and
//!   under the mountains.
//! - **Detail** — small bumps, so nothing is perfectly smooth.
//!
//! All of them are sampled through a **domain warp** — the position pushed
//! around by two more low-frequency noises first — which bends coastlines
//! and ridges into natural curves instead of the blobby, grid-aligned look
//! raw noise has.
//!
//! Everything is sampled in world space, so neighbouring chunks line up at
//! the seam. A whole column of chunks is generated at once
//! ([`generate_column`]) so its heightmap is worked out once, not once per
//! chunk. What the ground is made of at each height — grass, dirt, stone,
//! sand, snow, water — is `surface`'s job; this only decides how high it
//! is, and how steep.

use noise::{Fbm, MultiFractal, NoiseFn, Perlin, RidgedMulti};

use super::chunk::Chunk;
use super::surface::{Column, chunks_from_columns, column, jitter};
use crate::config::world as config;

/// The terrain's noise fields, built once per column (they're cheap to
/// build, and holding no shared state keeps generation a pure function of
/// position).
pub(super) struct Terrain {
    warp_x: Fbm<Perlin>,
    warp_z: Fbm<Perlin>,
    continents: Fbm<Perlin>,
    erosion: Fbm<Perlin>,
    mountains: RidgedMulti<Perlin>,
    hills: Fbm<Perlin>,
    detail: Fbm<Perlin>,
}

impl Terrain {
    /// The terrain for [`config::TERRAIN_SEED`]. Each field gets its own
    /// seed, so none of them line up with another.
    pub(super) fn new() -> Self {
        let seed = config::TERRAIN_SEED;
        let fbm = |offset: u32, frequency: f64, octaves: usize| {
            Fbm::<Perlin>::new(seed.wrapping_add(offset))
                .set_frequency(frequency)
                .set_octaves(octaves)
        };
        Self {
            warp_x: fbm(1, config::WARP_FREQUENCY, 2),
            warp_z: fbm(2, config::WARP_FREQUENCY, 2),
            continents: fbm(3, config::CONTINENT_FREQUENCY, 4),
            erosion: fbm(4, config::EROSION_FREQUENCY, 3),
            mountains: RidgedMulti::<Perlin>::new(seed.wrapping_add(5))
                .set_frequency(config::MOUNTAIN_FREQUENCY)
                .set_octaves(5),
            hills: fbm(6, config::HILL_FREQUENCY, 3),
            detail: fbm(7, config::DETAIL_FREQUENCY, 2),
        }
    }

    /// The surface's absolute height at world `(x, z)`, in blocks: the
    /// column is solid below it and air above.
    pub(super) fn height(&self, x: f64, z: f64) -> f64 {
        let point = [x, z];
        let warped = [
            x + self.warp_x.get(point) * config::WARP_STRENGTH,
            z + self.warp_z.get(point) * config::WARP_STRENGTH,
        ];
        let continent = spread(self.continents.get(warped));
        let erosion = spread(self.erosion.get(warped));

        let base = curve(&config::CONTINENT_HEIGHTS, continent);
        // Mountains where the land is rugged (low erosion) and inland.
        let mountainous = smoothstep(-0.2, 0.4, -erosion) * smoothstep(-0.3, 0.2, continent);
        let mountains = if mountainous > 0.0 {
            // Ridged noise runs about −0.9 to 0.7, the crests at the top:
            // brought to 0..1 and squared, so the peaks are sharp and the
            // valleys between them wide.
            let ridge = ((self.mountains.get(warped) + 0.9) / 1.6).clamp(0.0, 1.0);
            ridge * ridge * config::MOUNTAIN_HEIGHT * mountainous
        } else {
            0.0
        };
        let hills =
            spread(self.hills.get(warped)) * config::HILL_HEIGHT * (1.0 - 0.6 * mountainous);
        let detail = spread(self.detail.get(point)) * config::DETAIL_HEIGHT;
        base + mountains + hills + detail
    }
}

/// Every chunk of the column at chunk `(column_x, column_z)`, bottom to
/// top — one per layer from `-CHUNKS_BELOW_SEA_LEVEL` up.
///
/// A pure function — no ECS, no I/O — so it is unit-testable directly and
/// runs on a background thread (see `world::PendingColumns`).
pub(super) fn generate_column(column_x: i32, column_z: i32) -> Vec<Chunk> {
    let terrain = Terrain::new();
    let heights = bordered_heightmap(&terrain, column_x, column_z);
    chunks_from_columns(&columns(&heights, column_x, column_z))
}

/// The surface height of every `(x, z)` in a column and one block past it
/// on every side, row by row (`x` fastest), as whole blocks: the first air
/// block's height. The border is so every column has all four neighbours
/// to measure its slope against.
fn bordered_heightmap(terrain: &Terrain, column_x: i32, column_z: i32) -> Vec<i32> {
    let size = config::CHUNK_SIZE as i32;
    let (origin_x, origin_z) = (column_x * size, column_z * size);
    (-1..=size)
        .flat_map(|z| (-1..=size).map(move |x| (x, z)))
        .map(|(x, z)| {
            terrain
                .height(f64::from(origin_x + x), f64::from(origin_z + z))
                .floor() as i32
        })
        .collect()
}

/// What each `(x, z)` in the column is made of (row by row, `x` fastest),
/// from a [`bordered_heightmap`]: its height, and its slope — how much the
/// ground climbs per block across it, the steeper of the two axes. Measured
/// across the column (neighbour to neighbour, halved), not to its single
/// steepest neighbour: on a staircase of a slope that would flip from
/// column to column, and the top would come out a checkerboard.
fn columns(heights: &[i32], column_x: i32, column_z: i32) -> Vec<Column> {
    let size = config::CHUNK_SIZE as i32;
    let row = (size + 2) as usize;
    let at = |x: i32, z: i32| heights[(z + 1) as usize * row + (x + 1) as usize];
    (0..size)
        .flat_map(|z| (0..size).map(move |x| (x, z)))
        .map(|(x, z)| {
            let height = at(x, z);
            let across_x = (at(x + 1, z) - at(x - 1, z)).abs();
            let across_z = (at(x, z + 1) - at(x, z - 1)).abs();
            // Halved, rounding up: the climb per block.
            let slope = (across_x.max(across_z) + 1) / 2;
            let jitter = jitter(column_x * size + x, column_z * size + z);
            column(height, slope, jitter)
        })
        .collect()
}

/// The height the curve `points` gives at `value`: straight lines between
/// the points, which run from the lowest value to the highest, and flat
/// past either end.
fn curve(points: &[(f64, f64)], value: f64) -> f64 {
    let Some(&(first_at, first)) = points.first() else {
        return 0.0;
    };
    if value <= first_at {
        return first;
    }
    for pair in points.windows(2) {
        let ((from_at, from), (to_at, to)) = (pair[0], pair[1]);
        if value <= to_at {
            let t = (value - from_at) / (to_at - from_at);
            return from + (to - from) * t;
        }
    }
    points.last().map_or(0.0, |&(_, last)| last)
}

/// How far fBm noise usually strays from zero: nine samples in ten fall
/// within about ±0.45, so the raw values only ever use the middle of any
/// curve or threshold meant for −1..1.
const NOISE_SPREAD: f64 = 0.5;

/// fBm noise rescaled to use about −1..1, clamped there.
fn spread(value: f64) -> f64 {
    (value / NOISE_SPREAD).clamp(-1.0, 1.0)
}

/// `0` below `start`, `1` past `end`, and a smooth S-curve between.
fn smoothstep(start: f64, end: f64, value: f64) -> f64 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::Block;

    const LAYERS: usize =
        (config::CHUNKS_BELOW_SEA_LEVEL + config::CHUNKS_ABOVE_SEA_LEVEL) as usize;

    #[test]
    fn generation_is_deterministic() {
        let terrain = Terrain::new();
        let again = Terrain::new();
        for (x, z) in [(0.0, 0.0), (123.0, -456.0), (-2000.0, 999.0)] {
            assert_eq!(terrain.height(x, z), again.height(x, z));
        }
    }

    #[test]
    fn the_surface_varies_and_stays_inside_the_world() {
        let terrain = Terrain::new();
        let size = config::CHUNK_SIZE as f64;
        let top = config::CHUNKS_ABOVE_SEA_LEVEL as f64 * size;
        let bottom = -(config::CHUNKS_BELOW_SEA_LEVEL as f64) * size;
        let heights: Vec<f64> = (-40..40)
            .flat_map(|x| (-40..40).map(move |z| (x, z)))
            .map(|(x, z)| terrain.height(f64::from(x) * 37.0, f64::from(z) * 37.0))
            .collect();
        let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(highest - lowest > 40.0, "{lowest}..{highest}: too flat");
        assert!(lowest > bottom && highest < top, "{lowest}..{highest}");
    }

    #[test]
    fn somewhere_there_are_mountains_and_somewhere_lowlands() {
        let terrain = Terrain::new();
        let heights: Vec<f64> = (-60..60)
            .flat_map(|x| (-60..60).map(move |z| (x, z)))
            .map(|(x, z)| terrain.height(f64::from(x) * 64.0, f64::from(z) * 64.0))
            .collect();
        assert!(heights.iter().any(|&height| height > 60.0));
        assert!(heights.iter().any(|&height| height < -5.0));
    }

    #[test]
    fn a_column_has_one_chunk_per_layer_stone_below_and_air_above() {
        let column = generate_column(3, -2);
        assert_eq!(column.len(), LAYERS);
        assert_eq!(column[0].uniform(), Some(Block::Stone));
        assert_eq!(column[LAYERS - 1].uniform(), Some(Block::Air));
    }

    #[test]
    fn steep_ground_measures_its_slope_against_its_neighbours() {
        let size = config::CHUNK_SIZE as usize;
        let row = size + 2;
        let mut heights = vec![10; row * row];
        // Column (0, 0) sits beside a 6-block drop at (1, 0).
        heights[row + 2] = 4;
        let columns = columns(&heights, 0, 0);
        assert_eq!(columns[0].top, Block::Stone);
        assert_eq!(columns[2 + size].top, Block::Grass);
    }

    #[test]
    fn the_curve_joins_its_points_with_straight_lines() {
        let points = [(-1.0, -10.0), (0.0, 0.0), (1.0, 30.0)];
        assert_eq!(curve(&points, -5.0), -10.0);
        assert_eq!(curve(&points, -0.5), -5.0);
        assert_eq!(curve(&points, 0.5), 15.0);
        assert_eq!(curve(&points, 5.0), 30.0);
    }
}
