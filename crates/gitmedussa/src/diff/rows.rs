//! Rows of a diff and where they are on the screen: the row heights, the visible range for a
//! scroll position, and the reading position that survives a change of layout.
//!
//! The engine ([`FileDiff`]) numbers the rows of each layout and hands out row `n` in logarithmic
//! time. This module adds the part a view needs and the engine does not give: a line is 20 px
//! high, but a hunk header is taller (and, from the second hunk on, has a gap above it, as in the
//! mockup), so the pixel position of a row is not `row * 20`. One small table per layout, with one
//! entry per hunk, turns rows into pixels and back in logarithmic time. Nothing here is
//! proportional to the number of rows.
//!
//! Pure: no GPUI.

use gitmedussa_core::diff::{ChangeBlock, FileDiff, SplitRow, UnifiedRow};
use std::ops::Range;

/// The height of a line row, in logical pixels.
pub const LINE_H: f64 = 20.;
/// The height of a hunk header (without the gap above it).
pub const HEADER_H: f64 = 34.;
/// The gap above every hunk header but the first (hunks mode only).
pub const HUNK_GAP: f64 = 14.;

/// Which rows a diff has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One column: removed lines, then added lines.
    Unified,
    /// Two columns: the old side and the new side next to each other.
    Split,
}

/// One hunk of a [`RowMap`].
#[derive(Clone, Copy, Debug)]
struct HunkRows {
    /// The row of the header.
    header_row: u32,
    /// The index of the hunk's first change block in [`FileDiff::change_blocks`].
    first_block: u32,
    /// The gap above the header, in pixels.
    gap: f64,
    /// How much taller than `row * LINE_H` everything above this header is made by the headers
    /// before it.
    extra_before: f64,
}

impl HunkRows {
    fn header_height(&self) -> f64 {
        HEADER_H + self.gap
    }

    /// The top of the header row, in pixels.
    fn top(&self) -> f64 {
        f64::from(self.header_row) * LINE_H + self.extra_before
    }

    /// The extra height of everything below this header.
    fn extra_after(&self) -> f64 {
        self.extra_before + self.header_height() - LINE_H
    }
}

/// The rows of one layout of one diff, in pixels.
#[derive(Clone, Debug)]
pub struct RowMap {
    layout: Layout,
    row_count: u32,
    hunks: Vec<HunkRows>,
}

impl RowMap {
    /// The map of `diff` in `layout`. With `hunk_gap`, every hunk after the first has a
    /// [`HUNK_GAP`] above its header (the hunks mode; the whole-file mode has none).
    ///
    /// Costs one pass over the change blocks, once per document and layout; the map itself has one
    /// entry per hunk.
    pub fn new(diff: &FileDiff, layout: Layout, hunk_gap: bool) -> RowMap {
        let mut hunks = Vec::with_capacity(diff.hunks().len());
        let (mut row, mut block, mut extra) = (0u64, 0u32, 0.);
        for (i, hunk) in diff.hunks().iter().enumerate() {
            let blocks = diff.hunk_blocks(hunk);
            let gap = if hunk_gap && i > 0 { HUNK_GAP } else { 0. };
            let entry = HunkRows {
                header_row: row as u32,
                first_block: block,
                gap,
                extra_before: extra,
            };
            extra = entry.extra_after();
            hunks.push(entry);
            let new_len = u64::from(hunk.new_range().len() as u32);
            let removed: u64 = blocks.iter().map(|b| b.removed().len() as u64).sum();
            row += 1 + match layout {
                Layout::Unified => new_len + removed,
                Layout::Split => {
                    let added: u64 = blocks.iter().map(|b| b.added().len() as u64).sum();
                    let widest: u64 = blocks
                        .iter()
                        .map(|b| b.removed().len().max(b.added().len()) as u64)
                        .sum();
                    new_len - added + widest
                }
            };
            block += blocks.len() as u32;
        }
        RowMap {
            layout,
            row_count: row as u32,
            hunks,
        }
    }

    /// The number of rows.
    pub fn row_count(&self) -> u32 {
        self.row_count
    }

    /// The height of everything, in pixels.
    pub fn content_height(&self) -> f64 {
        let extra = self.hunks.last().map_or(0., HunkRows::extra_after);
        f64::from(self.row_count) * LINE_H + extra
    }

    /// The hunk whose header is row `row`, if it is one.
    fn header_at(&self, row: u32) -> Option<&HunkRows> {
        let after = self.hunks.partition_point(|h| h.header_row <= row);
        self.hunks
            .get(after.checked_sub(1)?)
            .filter(|h| h.header_row == row)
    }

    /// The top of row `row`, in pixels from the top of the content.
    pub fn row_top(&self, row: u32) -> f64 {
        let after = self.hunks.partition_point(|h| h.header_row <= row);
        let extra = match after.checked_sub(1).and_then(|i| self.hunks.get(i)) {
            None => 0.,
            Some(h) if h.header_row == row => h.extra_before,
            Some(h) => h.extra_after(),
        };
        f64::from(row) * LINE_H + extra
    }

    /// The height of row `row`: [`LINE_H`], or the header's height with its gap.
    pub fn row_height(&self, row: u32) -> f64 {
        self.header_at(row).map_or(LINE_H, HunkRows::header_height)
    }

    /// The row at `y` pixels from the top of the content; the last row when `y` is past the end,
    /// the first when it is before the start, 0 when there is no row.
    pub fn row_at(&self, y: f64) -> u32 {
        let Some(last) = self.row_count.checked_sub(1) else {
            return 0;
        };
        if y.is_nan() || y <= 0. {
            return 0;
        }
        let after = self.hunks.partition_point(|h| h.top() <= y);
        let row = match after.checked_sub(1).and_then(|i| self.hunks.get(i)) {
            None => (y / LINE_H) as u64,
            Some(h) => {
                let below = y - h.top() - h.header_height();
                if below < 0. {
                    u64::from(h.header_row)
                } else {
                    u64::from(h.header_row) + 1 + (below / LINE_H) as u64
                }
            }
        };
        row.min(u64::from(last)) as u32
    }

    /// The rows that show in a viewport `height` tall scrolled `top` pixels down: from the row at
    /// `top` to the row at the bottom edge, both included. Empty when there are no rows.
    pub fn visible(&self, top: f64, height: f64) -> Range<u32> {
        if self.row_count == 0 {
            return 0..0;
        }
        let first = self.row_at(top);
        let last = self.row_at(top + height.max(0.));
        first..last.max(first) + 1
    }

    /// The row of the header of hunk `hunk`.
    pub fn header_row(&self, hunk: usize) -> Option<u32> {
        self.hunks.get(hunk).map(|h| h.header_row)
    }
}

/// A place in the diff that keeps its meaning in both layouts: what a reader looks at, so that
/// switching layout shows the same line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// The header of this hunk.
    Header(usize),
    /// An unchanged line, by its index in the new file.
    Context {
        /// Index in the new file.
        new: u32,
    },
    /// The `line`-th removed line of change block `block`.
    Removed {
        /// Index into [`FileDiff::change_blocks`].
        block: usize,
        /// Which removed line of the block.
        line: u32,
    },
    /// The `line`-th added line of change block `block`.
    Added {
        /// Index into [`FileDiff::change_blocks`].
        block: usize,
        /// Which added line of the block.
        line: u32,
    },
}

/// The anchor of row `row` of `map`'s layout.
pub fn anchor_of(diff: &FileDiff, map: &RowMap, row: u32) -> Option<Anchor> {
    let blocks = diff.change_blocks();
    let removed = |old: u32| {
        let block = blocks.partition_point(|b| b.removed().end <= old);
        let start = blocks.get(block)?.removed().start;
        Some(Anchor::Removed {
            block,
            line: old - start,
        })
    };
    let added = |new: u32| {
        let block = blocks.partition_point(|b| b.added().end <= new);
        let start = blocks.get(block)?.added().start;
        Some(Anchor::Added {
            block,
            line: new - start,
        })
    };
    match map.layout {
        Layout::Unified => match diff.unified_row(row)? {
            UnifiedRow::Header(i) => Some(Anchor::Header(i)),
            UnifiedRow::Context { new, .. } => Some(Anchor::Context { new }),
            UnifiedRow::Removed { old } => removed(old),
            UnifiedRow::Added { new } => added(new),
        },
        Layout::Split => match diff.split_row(row)? {
            SplitRow::Header(i) => Some(Anchor::Header(i)),
            SplitRow::Context { new, .. } => Some(Anchor::Context { new }),
            SplitRow::Change { old: Some(old), .. } => removed(old),
            SplitRow::Change {
                old: None,
                new: Some(new),
            } => added(new),
            SplitRow::Change { .. } => None,
        },
    }
}

/// The row of `anchor` in `map`'s layout: the row that shows what the anchor names (an anchor that
/// names nothing in this diff gives the nearest row that exists).
pub fn row_of(diff: &FileDiff, map: &RowMap, anchor: Anchor) -> u32 {
    let last = map.row_count.saturating_sub(1);
    // How many rows the change blocks `before` take above the line that follows them, beyond the
    // lines of the new file they stand for: removed lines in the unified layout, the removed
    // lines that have no added line beside them in the split layout.
    let extra_rows = |before: &[ChangeBlock]| -> u32 {
        before
            .iter()
            .map(|b| match map.layout {
                Layout::Unified => b.removed().len(),
                Layout::Split => b.removed().len().saturating_sub(b.added().len()),
            } as u32)
            .sum()
    };
    let row = match anchor {
        Anchor::Header(i) => map.header_row(i).unwrap_or(last),
        Anchor::Context { new } => {
            let hunks = diff.hunks();
            let at = hunks.partition_point(|h| h.new_range().end <= new);
            match (hunks.get(at), map.hunks.get(at)) {
                (Some(hunk), Some(entry)) => {
                    let blocks = diff.hunk_blocks(hunk);
                    let before = blocks.partition_point(|b| b.added().end <= new);
                    entry.header_row
                        + 1
                        + (new - hunk.new_range().start)
                        + extra_rows(&blocks[..before])
                }
                _ => last,
            }
        }
        Anchor::Removed { block, line } | Anchor::Added { block, line } => {
            let hunk_index = map
                .hunks
                .partition_point(|h| h.first_block as usize <= block)
                .saturating_sub(1);
            match (diff.hunks().get(hunk_index), map.hunks.get(hunk_index)) {
                (Some(hunk), Some(entry)) => {
                    let blocks = diff.hunk_blocks(hunk);
                    if blocks.is_empty() {
                        return entry.header_row.min(last);
                    }
                    let local = (block - entry.first_block as usize).min(blocks.len() - 1);
                    let this = &blocks[local];
                    let first = entry.header_row
                        + 1
                        + (this.added().start - hunk.new_range().start)
                        + extra_rows(&blocks[..local]);
                    let (removed, added) = (this.removed().len() as u32, this.added().len() as u32);
                    match (map.layout, anchor) {
                        (Layout::Unified, Anchor::Removed { .. }) => {
                            first + line.min(removed.saturating_sub(1))
                        }
                        (Layout::Unified, _) => first + removed + line.min(added.saturating_sub(1)),
                        (Layout::Split, _) => {
                            first + line.min(removed.max(added).saturating_sub(1))
                        }
                    }
                }
                _ => last,
            }
        }
    };
    row.min(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::{Context, DiffOptions, SplitRow, UnifiedRow};

    fn compute(old: &str, new: &str, context: Context) -> FileDiff {
        FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions {
                context,
                ignore_whitespace: false,
            },
        )
        .unwrap()
    }

    fn numbered(n: usize) -> String {
        (1..=n).map(|i| format!("line {i}\n")).collect()
    }

    /// `old` is `n` numbered lines; `new` has them changed, deleted and inserted at random
    /// places, from a seed (a small generator: no dependency, the same on every run).
    fn edited(seed: u64, n: usize) -> (String, String) {
        let mut state = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u32
        };
        let old = numbered(n);
        let mut new = String::new();
        for i in 1..=n {
            match next() % 12 {
                0 => {}                                       // deleted
                1 => new.push_str(&format!("changed {i}\n")), // replaced
                2 => {
                    // replaced by several
                    for k in 0..=(next() % 3) {
                        new.push_str(&format!("changed {i} part {k}\n"));
                    }
                }
                3 => {
                    // inserted before
                    for k in 0..=(next() % 3) {
                        new.push_str(&format!("inserted {i} {k}\n"));
                    }
                    new.push_str(&format!("line {i}\n"));
                }
                _ => new.push_str(&format!("line {i}\n")),
            }
        }
        (old, new)
    }

    fn cases() -> Vec<(FileDiff, bool)> {
        let mut out = Vec::new();
        for seed in 0..6 {
            let (old, new) = edited(seed, 120);
            for context in [
                Context::Lines(0),
                Context::Lines(1),
                Context::Lines(3),
                Context::WholeFile,
            ] {
                out.push((compute(&old, &new, context), context != Context::WholeFile));
            }
        }
        // Edges: only an addition, only a removal, a change on the first and on the last line.
        let base = numbered(30);
        out.push((compute("", &base, Context::Lines(3)), true));
        out.push((compute(&base, "", Context::Lines(3)), true));
        out.push((
            compute(
                &base,
                &base.replacen("line 1\n", "one\n", 1),
                Context::Lines(3),
            ),
            true,
        ));
        out.push((
            compute(
                &base,
                &base.replace("line 30\n", "thirty\n"),
                Context::Lines(3),
            ),
            true,
        ));
        out
    }

    #[test]
    fn no_change_means_no_rows_and_no_height() {
        let diff = compute("same\n", "same\n", Context::Lines(3));
        for layout in [Layout::Unified, Layout::Split] {
            let map = RowMap::new(&diff, layout, true);
            assert_eq!(map.row_count(), 0);
            assert_eq!(map.content_height(), 0.);
            assert_eq!(map.row_at(10.), 0);
            assert!(map.visible(0., 500.).is_empty());
            assert_eq!(map.header_row(0), None);
        }
    }

    #[test]
    fn the_row_count_is_the_engines() {
        for (diff, gap) in cases() {
            assert_eq!(
                RowMap::new(&diff, Layout::Unified, gap).row_count(),
                diff.unified_row_count()
            );
            assert_eq!(
                RowMap::new(&diff, Layout::Split, gap).row_count(),
                diff.split_row_count()
            );
        }
    }

    #[test]
    fn every_hunk_header_is_where_the_engine_puts_it() {
        for (diff, gap) in cases() {
            let unified = RowMap::new(&diff, Layout::Unified, gap);
            let split = RowMap::new(&diff, Layout::Split, gap);
            for i in 0..diff.hunks().len() {
                let u = unified.header_row(i).expect("a header row");
                let s = split.header_row(i).expect("a header row");
                assert_eq!(diff.unified_row(u), Some(UnifiedRow::Header(i)));
                assert_eq!(diff.split_row(s), Some(SplitRow::Header(i)));
            }
            assert_eq!(unified.header_row(diff.hunks().len()), None);
        }
    }

    fn is_header(diff: &FileDiff, layout: Layout, row: u32) -> bool {
        match layout {
            Layout::Unified => matches!(diff.unified_row(row), Some(UnifiedRow::Header(_))),
            Layout::Split => matches!(diff.split_row(row), Some(SplitRow::Header(_))),
        }
    }

    #[test]
    fn rows_stack_without_gaps_and_headers_are_taller() {
        for (diff, gap) in cases() {
            for layout in [Layout::Unified, Layout::Split] {
                let map = RowMap::new(&diff, layout, gap);
                let mut y = 0.;
                for row in 0..map.row_count() {
                    assert_eq!(map.row_top(row), y, "top of row {row}");
                    let height = map.row_height(row);
                    if is_header(&diff, layout, row) {
                        let first = map.header_row(0) == Some(row);
                        let expected = if first || !gap {
                            HEADER_H
                        } else {
                            HEADER_H + HUNK_GAP
                        };
                        assert_eq!(height, expected, "header row {row}");
                    } else {
                        assert_eq!(height, LINE_H, "line row {row}");
                    }
                    y += height;
                }
                assert_eq!(map.content_height(), y);
            }
        }
    }

    #[test]
    fn a_position_maps_back_to_its_row() {
        let mut checked = 0;
        for (diff, gap) in cases() {
            for layout in [Layout::Unified, Layout::Split] {
                let map = RowMap::new(&diff, layout, gap);
                for row in 0..map.row_count() {
                    let top = map.row_top(row);
                    let height = map.row_height(row);
                    assert_eq!(map.row_at(top), row, "top of row {row}");
                    assert_eq!(map.row_at(top + height / 2.), row, "middle of row {row}");
                    assert_eq!(map.row_at(top + height - 0.25), row, "bottom of row {row}");
                    checked += 1;
                }
                if map.row_count() > 0 {
                    assert_eq!(map.row_at(-5.), 0);
                    assert_eq!(map.row_at(map.content_height() + 100.), map.row_count() - 1);
                }
            }
        }
        assert!(checked > 5000, "only {checked} rows were checked");
    }

    #[test]
    fn the_visible_rows_cover_the_viewport_and_little_more() {
        let (old, new) = edited(9, 400);
        let diff = compute(&old, &new, Context::Lines(3));
        let map = RowMap::new(&diff, Layout::Unified, true);
        for top in [
            0.,
            1.,
            333.3,
            map.content_height() / 2.,
            map.content_height() - 400.,
        ] {
            let range = map.visible(top, 400.);
            assert!(!range.is_empty());
            assert!(map.row_top(range.start) <= top);
            assert!(map.row_top(range.start) + map.row_height(range.start) > top);
            let last = range.end - 1;
            assert!(map.row_top(last) < top + 400.);
            // A header is up to 48 px; with 20 px rows, 400 px never needs more than 21 rows plus
            // the rows a boundary adds.
            assert!(range.len() <= 22, "{} rows for 400 px", range.len());
        }
        // At the very end.
        let end = map.visible(map.content_height() - 400., 400.);
        assert_eq!(end.end, map.row_count());
        // Past the end: still the last rows, never out of range.
        let beyond = map.visible(map.content_height() + 1000., 400.);
        assert!(beyond.end <= map.row_count());
    }

    #[test]
    fn a_huge_whole_file_diff_is_as_cheap_as_a_small_one() {
        // One hunk, 200,000 rows: the map has one entry and the first row is found at once.
        let old = numbered(200_000);
        let new = old.replacen("line 100000\n", "middle\n", 1);
        let diff = compute(&old, &new, Context::WholeFile);
        let map = RowMap::new(&diff, Layout::Unified, false);
        assert_eq!(map.row_count(), diff.unified_row_count());
        let middle = map.content_height() / 2.;
        let range = map.visible(middle, 800.);
        assert!(range.len() <= 42, "{}", range.len());
    }

    /// The line numbers a row shows: `(is header, old, new)`.
    fn shown(
        diff: &FileDiff,
        layout: Layout,
        row: u32,
    ) -> (Option<usize>, Option<u32>, Option<u32>) {
        match layout {
            Layout::Unified => match diff.unified_row(row).unwrap() {
                UnifiedRow::Header(i) => (Some(i), None, None),
                UnifiedRow::Context { old, new } => (None, Some(old), Some(new)),
                UnifiedRow::Removed { old } => (None, Some(old), None),
                UnifiedRow::Added { new } => (None, None, Some(new)),
            },
            Layout::Split => match diff.split_row(row).unwrap() {
                SplitRow::Header(i) => (Some(i), None, None),
                SplitRow::Context { old, new } => (None, Some(old), Some(new)),
                SplitRow::Change { old, new } => (None, old, new),
            },
        }
    }

    #[test]
    fn the_reading_position_survives_a_change_of_layout() {
        let mut checked = 0;
        for (diff, gap) in cases() {
            for (from, to) in [
                (Layout::Unified, Layout::Split),
                (Layout::Split, Layout::Unified),
                (Layout::Unified, Layout::Unified),
                (Layout::Split, Layout::Split),
            ] {
                let a = RowMap::new(&diff, from, gap);
                let b = RowMap::new(&diff, to, gap);
                for row in 0..a.row_count() {
                    checked += 1;
                    let anchor = anchor_of(&diff, &a, row).expect("an anchor");
                    let target = row_of(&diff, &b, anchor);
                    assert!(target < b.row_count(), "{from:?}->{to:?} row {row}");
                    let (header_a, old_a, new_a) = shown(&diff, from, row);
                    let (header_b, old_b, new_b) = shown(&diff, to, target);
                    assert_eq!(header_a, header_b, "{from:?}->{to:?} row {row}");
                    if header_a.is_some() {
                        continue;
                    }
                    // The same file line: a removed line keeps its old index, an added line its
                    // new index, an unchanged line both. (In split, a changed row can carry both a
                    // removed and an added line: the anchor names the removed one.)
                    match (old_a, new_a) {
                        (Some(o), _) => assert_eq!(old_b, Some(o), "{from:?}->{to:?} row {row}"),
                        (None, Some(n)) => assert_eq!(new_b, Some(n), "{from:?}->{to:?} row {row}"),
                        (None, None) => unreachable!(),
                    }
                }
            }
        }
        assert!(checked > 5000, "only {checked} rows were checked");
    }

    #[test]
    fn the_same_layout_gives_the_same_row_back() {
        let mut checked = 0;
        for (diff, gap) in cases() {
            for layout in [Layout::Unified, Layout::Split] {
                let map = RowMap::new(&diff, layout, gap);
                for row in 0..map.row_count() {
                    let anchor = anchor_of(&diff, &map, row).unwrap();
                    assert_eq!(row_of(&diff, &map, anchor), row);
                    checked += 1;
                }
            }
        }
        assert!(checked > 2000, "only {checked} rows were checked");
    }

    #[test]
    fn past_the_end_has_no_anchor() {
        let diff = compute("a\n", "b\n", Context::Lines(3));
        let map = RowMap::new(&diff, Layout::Unified, true);
        assert_eq!(anchor_of(&diff, &map, 99), None);
    }
}
