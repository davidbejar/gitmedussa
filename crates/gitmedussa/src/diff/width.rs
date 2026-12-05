//! How wide the content of the diff is, found a little at a time.
//!
//! Scrolling sideways needs the width of the widest line, but a line that was never shown has not
//! been shaped. Counting bytes is cheap, though not free: for a large file it is a pass over every
//! line of every hunk, and it must not be done on the UI thread in one go. [`WidthScan`] does it in
//! slices (the view asks for one slice per frame and draws again until it is done) and stops
//! after [`MAX_SCANNED_LINES`] lines; lines past that widen the content when they are shown.
//!
//! Pure: no GPUI.

use super::display::MAX_LINE_BYTES;
use gitmedussa_core::diff::FileDiff;

/// The most lines a scan looks at in all. Past this the width grows as wide lines are shown.
pub const MAX_SCANNED_LINES: u32 = 50_000;

/// The lines one slice looks at.
pub const SLICE_LINES: u32 = 4_096;

/// The longest line of the hunks of a diff, in bytes (capped at [`MAX_LINE_BYTES`], what is ever
/// shaped), found in slices.
#[derive(Clone, Debug, Default)]
pub struct WidthScan {
    hunk: usize,
    /// 0 for the old side of the hunk, 1 for the new side.
    side: u8,
    line: u32,
    scanned: u32,
    widest: u32,
    done: bool,
}

impl WidthScan {
    /// The widest line seen so far, in bytes.
    pub fn widest(&self) -> u32 {
        self.widest
    }

    /// Whether the scan has looked at every line it will.
    pub fn done(&self) -> bool {
        self.done
    }

    /// Looks at up to `budget` more lines of the hunks of `diff` (the old side of a hunk, then
    /// its new side), from the buffers that were diffed.
    pub fn advance(&mut self, diff: &FileDiff, old: &[u8], new: &[u8], mut budget: u32) {
        while budget > 0 && !self.done {
            let Some(hunk) = diff.hunks().get(self.hunk) else {
                self.done = true;
                break;
            };
            let range = if self.side == 0 {
                hunk.old_range()
            } else {
                hunk.new_range()
            };
            self.line = self.line.max(range.start);
            if self.line >= range.end {
                if self.side == 0 {
                    self.side = 1;
                } else {
                    self.side = 0;
                    self.hunk += 1;
                }
                self.line = 0;
                continue;
            }
            let line = if self.side == 0 {
                diff.old_line(old, self.line)
            } else {
                diff.new_line(new, self.line)
            };
            if let Some(line) = line {
                self.widest = self.widest.max(line.text.len().min(MAX_LINE_BYTES) as u32);
            }
            self.line += 1;
            self.scanned += 1;
            budget -= 1;
            if self.scanned >= MAX_SCANNED_LINES {
                self.done = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::{Context, DiffOptions};

    fn diff(old: &str, new: &str) -> FileDiff {
        FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions {
                context: Context::Lines(3),
                ignore_whitespace: false,
            },
        )
        .unwrap()
    }

    fn scan(old: &str, new: &str) -> WidthScan {
        let d = diff(old, new);
        let mut scan = WidthScan::default();
        scan.advance(&d, old.as_bytes(), new.as_bytes(), u32::MAX);
        scan
    }

    #[test]
    fn the_widest_line_is_found_in_both_sides_of_the_hunks() {
        let scan = scan("short\na much longer old line\n", "short\nnew\n");
        assert_eq!(scan.widest(), 22);
        assert!(scan.done());
    }

    #[test]
    fn the_widest_line_is_capped_at_what_is_shaped() {
        let long = "x".repeat(1_000_000);
        let scan = scan("a\n", &format!("a\n{long}\n"));
        assert_eq!(scan.widest() as usize, MAX_LINE_BYTES);
    }

    #[test]
    fn lines_outside_every_hunk_are_not_measured() {
        let mut old = String::from("a very long line that is far from any change........\n");
        old.push_str(&"filler\n".repeat(50));
        old.push_str("changed\n");
        let new = old.replace("changed", "CHANGED");
        assert!(scan(&old, &new).widest() < 20);
    }

    #[test]
    fn a_slice_looks_at_no_more_than_its_budget_and_the_scan_goes_on_from_there() {
        let old: String = (0..1000).map(|i| format!("line {i}\n")).collect();
        let long = format!("{}\n", "y".repeat(300));
        let new = old
            .replacen("line 900\n", &long, 1)
            .replacen("line 1\n", "L\n", 1);
        let d = diff(&old, &new);
        let mut scan = WidthScan::default();
        scan.advance(&d, old.as_bytes(), new.as_bytes(), 3);
        assert!(!scan.done());
        assert!(scan.widest() < 20, "the long line is far away");
        let mut slices = 0;
        while !scan.done() {
            scan.advance(&d, old.as_bytes(), new.as_bytes(), 3);
            slices += 1;
            assert!(slices < 100);
        }
        assert_eq!(scan.widest(), 300);
        // A finished scan does nothing more.
        scan.advance(&d, old.as_bytes(), new.as_bytes(), u32::MAX);
        assert_eq!(scan.widest(), 300);
    }

    #[test]
    fn a_scan_stops_after_the_most_lines_it_looks_at() {
        let old: String = (0..80_000).map(|i| format!("line {i}\n")).collect();
        let new = old.replace("line 79999\n", &format!("{}\n", "z".repeat(500)));
        let d = FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions {
                context: Context::WholeFile,
                ignore_whitespace: false,
            },
        )
        .unwrap();
        let mut scan = WidthScan::default();
        scan.advance(&d, old.as_bytes(), new.as_bytes(), u32::MAX);
        assert!(scan.done());
        // The old side alone has 80,000 lines: the scan gave up before the long last line.
        assert!(scan.widest() < 500);
    }

    #[test]
    fn the_last_line_the_scan_looks_at_counts_and_the_next_one_does_not() {
        let new: String = (0..60_000).map(|i| format!("line {i}\n")).collect();
        let long = format!("{}\n", "z".repeat(500));
        for (index, counted) in [(MAX_SCANNED_LINES - 1, true), (MAX_SCANNED_LINES, false)] {
            // The long line is in the old file only: the old side is scanned first.
            let old = new.replace(&format!("line {index}\n"), &long);
            let d = FileDiff::compute(
                Some(old.as_bytes()),
                Some(new.as_bytes()),
                DiffOptions {
                    context: Context::WholeFile,
                    ignore_whitespace: false,
                },
            )
            .unwrap();
            let mut scan = WidthScan::default();
            scan.advance(&d, old.as_bytes(), new.as_bytes(), u32::MAX);
            assert!(scan.done());
            assert_eq!(scan.widest() == 500, counted, "line {index}");
        }
    }

    #[test]
    fn a_diff_without_hunks_is_done_at_once() {
        let d = diff("a\n", "a\n");
        let mut scan = WidthScan::default();
        scan.advance(&d, b"a\n", b"a\n", 10);
        assert!(scan.done());
        assert_eq!(scan.widest(), 0);
    }
}
