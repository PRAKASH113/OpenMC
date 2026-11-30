//! Working out the debug window's numbers and writing them as text.
//!
//! Everything here runs only when the window refreshes. Each number comes
//! from something the engine tracks anyway — its frame counter, the clock,
//! the world's archetypes — so nothing is measured in between.

use std::time::Duration;

use bevy::diagnostic::FrameCount;
use bevy::ecs::archetype::Archetypes;
use bevy::ecs::component::Components;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::DebugWindow;
use super::census::{self, CATEGORIES, Census};
use crate::render::ChunkTriangles;
use crate::world::LoadedChunks;

/// The longest gap between two refreshes that still gives a meaningful frame
/// rate. A longer one means the window was closed in between, and an average
/// over that stretch would say nothing about right now.
const MAX_FPS_SAMPLE_SECONDS: f64 = 1.0;

/// What a row shows when its number isn't available.
const NO_VALUE: &str = "--";

/// The column every number starts at, in characters. The window's font is
/// monospaced, so padding labels to this lines the numbers up.
const VALUE_COLUMN: usize = 20;

/// Indent of a row that breaks down the row above it.
const INDENT: &str = "  ";

/// The frame number and clock reading at the previous refresh, which the
/// next one measures the frame rate against.
#[derive(Clone, Copy)]
pub(super) struct FpsSample {
    frame: u32,
    at: Duration,
}

/// What the frame rate is read from.
#[derive(SystemParam)]
pub(super) struct FrameRate<'w, 's> {
    frame: Res<'w, FrameCount>,
    time: Res<'w, Time<Real>>,
    previous: Local<'s, Option<FpsSample>>,
}

impl FrameRate<'_, '_> {
    /// The average frame rate since the last call, and remembers this call
    /// for the next one.
    fn sample(&mut self) -> Option<u64> {
        let now = FpsSample {
            frame: self.frame.0,
            at: self.time.elapsed(),
        };
        let fps = self.previous.and_then(|previous| {
            average_fps(
                now.frame.wrapping_sub(previous.frame),
                now.at.saturating_sub(previous.at).as_secs_f64(),
            )
        });
        *self.previous = Some(now);
        fps
    }
}

/// What the world's counts are read from.
#[derive(SystemParam)]
pub(super) struct WorldCounts<'w, 's> {
    chunks: Res<'w, LoadedChunks>,
    chunk_triangles: Query<'w, 's, &'static ChunkTriangles>,
    archetypes: &'w Archetypes,
    components: &'w Components,
}

/// The numbers one refresh shows.
struct Report {
    fps: Option<u64>,
    chunks_loaded: u64,
    triangles: u64,
    census: Census,
}

/// Rewrites the window's text from the current numbers.
///
/// The existing `String` is cleared and refilled, so a refresh allocates
/// nothing once the text has reached its usual length.
pub(super) fn refresh(
    window: Res<DebugWindow>,
    mut frame_rate: FrameRate,
    world: WorldCounts,
    mut texts: Query<&mut Text>,
) {
    let Some(parts) = window.0 else {
        return;
    };
    let Ok(mut text) = texts.get_mut(parts.text) else {
        return;
    };

    let report = Report {
        fps: frame_rate.sample(),
        chunks_loaded: world.chunks.positions().count() as u64,
        triangles: world
            .chunk_triangles
            .iter()
            .map(|triangles| u64::from(triangles.0))
            .sum(),
        census: census::take(world.archetypes, world.components),
    };

    text.0.clear();
    write_report(&mut text.0, &report);
}

/// Appends the whole report to `out`, one row per line.
fn write_report(out: &mut String, report: &Report) {
    push_row(out, "", "FPS", report.fps);
    push_row(out, "", "Chunks loaded", Some(report.chunks_loaded));
    push_row(out, "", "Triangles", Some(report.triangles));

    out.push('\n');
    let census = &report.census;
    push_row(out, "", "Entities", Some(u64::from(census.total())));
    for (category, &count) in CATEGORIES.iter().zip(&census.counts) {
        // A kind with none of it would only be noise.
        if count > 0 {
            push_row(out, INDENT, category.label, Some(u64::from(count)));
        }
    }
    if census.other > 0 {
        push_row(out, INDENT, "Other", Some(u64::from(census.other)));
    }

    out.push('\n');
    push_row(
        out,
        "",
        "Engine resources",
        Some(u64::from(census.resources)),
    );
}

/// The average frame rate over a stretch of `frames` frames that took
/// `seconds`, rounded to a whole number.
///
/// `None` when the stretch is no use: no time passed, or more than
/// [`MAX_FPS_SAMPLE_SECONDS`] did.
fn average_fps(frames: u32, seconds: f64) -> Option<u64> {
    if seconds <= 0.0 || seconds > MAX_FPS_SAMPLE_SECONDS {
        return None;
    }
    Some((f64::from(frames) / seconds).round() as u64)
}

/// Appends one line to `out`: `indent`, the label padded out to
/// [`VALUE_COLUMN`], then `value` with thousands separators, or
/// [`NO_VALUE`] when there is none.
fn push_row(out: &mut String, indent: &str, label: &str, value: Option<u64>) {
    out.push_str(indent);
    out.push_str(label);
    let used = indent.len() + label.len();
    // Always at least one space, so a long label never runs into its number.
    for _ in 0..VALUE_COLUMN.saturating_sub(used).max(1) {
        out.push(' ');
    }
    match value {
        Some(value) => push_grouped(out, value),
        None => out.push_str(NO_VALUE),
    }
    out.push('\n');
}

/// Appends `value` to `out` with a comma every three digits (`1,234,567`),
/// without allocating.
fn push_grouped(out: &mut String, value: u64) {
    // `u64::MAX` has 20 digits. Filled least-significant digit first.
    let mut digits = [0u8; 20];
    let mut count = 0;
    let mut rest = value;
    loop {
        digits[count] = b'0' + (rest % 10) as u8;
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }

    for index in (0..count).rev() {
        out.push(char::from(digits[index]));
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grouped(value: u64) -> String {
        let mut out = String::new();
        push_grouped(&mut out, value);
        out
    }

    fn row(indent: &str, label: &str, value: Option<u64>) -> String {
        let mut out = String::new();
        push_row(&mut out, indent, label, value);
        out
    }

    #[test]
    fn small_numbers_have_no_separator() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
    }

    #[test]
    fn a_separator_goes_between_every_three_digits() {
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(12_345), "12,345");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn the_largest_value_fits() {
        assert_eq!(grouped(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn appending_keeps_what_was_already_there() {
        let mut out = String::from("x");
        push_grouped(&mut out, 7);
        assert_eq!(out, "x7");
    }

    #[test]
    fn a_rows_number_starts_at_the_value_column() {
        assert_eq!(row("", "FPS", Some(60)), "FPS                 60\n");
    }

    #[test]
    fn an_indented_rows_number_starts_at_the_same_column() {
        let plain = row("", "Entities", Some(1));
        let indented = row(INDENT, "Cameras", Some(1));
        assert_eq!(plain.find('1'), indented.find('1'));
    }

    #[test]
    fn a_row_with_no_value_shows_the_placeholder() {
        assert!(row("", "FPS", None).ends_with("--\n"));
    }

    #[test]
    fn a_label_longer_than_the_column_still_gets_a_space() {
        let long = "A label well past the value column";
        assert_eq!(row("", long, Some(5)), format!("{long} 5\n"));
    }

    #[test]
    fn fps_is_frames_divided_by_seconds() {
        assert_eq!(average_fps(15, 0.25), Some(60));
        assert_eq!(average_fps(36, 0.25), Some(144));
    }

    #[test]
    fn fps_is_unknown_when_no_time_passed() {
        assert_eq!(average_fps(1, 0.0), None);
    }

    #[test]
    fn fps_is_unknown_across_a_stretch_the_window_was_closed_for() {
        assert_eq!(average_fps(6_000, 100.0), None);
    }

    #[test]
    fn the_report_hides_kinds_with_no_entities() {
        let mut counts = [0; CATEGORIES.len()];
        counts[0] = 200;
        let report = Report {
            fps: Some(60),
            chunks_loaded: 226,
            triangles: 54_344,
            census: Census {
                counts,
                other: 0,
                resources: 310,
            },
        };
        let mut out = String::new();
        write_report(&mut out, &report);

        assert!(out.contains(CATEGORIES[0].label));
        assert!(!out.contains(CATEGORIES[1].label));
        assert!(!out.contains("Other"));
    }
}
