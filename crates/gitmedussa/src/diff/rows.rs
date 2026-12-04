//! Rows of a diff and where they are on the screen: the rows of each layout, the row heights, the
//! visible range for a scroll position, and the reading position that survives a change of layout,
//! of context or of document.
//!
//! The engine hands out the rows of three layouts in logarithmic time: the unified rows of a
//! [`FileDiff`], and the [`AlignedSplitLayout`] and [`InlineLayout`] built on it (a removed line
//! and the line it was compared with share one row there, so the number of rows depends on the
//! pairs). [`RowMap`] puts them behind one [`Row`] type and adds what a view needs and the
//! engine does not give: a line is 20 px high, but a hunk header is taller (and, from the second
//! hunk on in the hunks mode, has a gap above it, as in the mockup), so the pixel position of a
//! row is not `row * 20`. One small table per layout, with one entry per hunk, turns rows into
//! pixels and back in logarithmic time. Nothing here is proportional to the number of rows,
//! except building the engine layouts, which the caller may do off the UI thread
//! ([`RowMap::build`] is `Send`).
//!
//! The engine layouts do not say where their hunk headers are: [`RowMap::build`] finds them, one
//! binary search per hunk, on what a row says about the file lines it shows (see `at_or_after`).
//!
//! Pure: no GPUI.

use super::model::Side;
use gitmedussa_core::diff::{
    AlignedSplitLayout, AlignedSplitRow, FileDiff, InlineLayout, InlineRow, UnifiedRow,
};
use std::ops::Range;
use std::sync::Arc;

/// The height of a line row, in logical pixels.
pub const LINE_H: f64 = 20.;
/// The height of a hunk header (without the gap above it).
pub const HEADER_H: f64 = 34.;
/// The gap above every hunk header but the first (hunks mode only).
pub const HUNK_GAP: f64 = 14.;

/// How many rows after a probe are looked at to find the next row that shows a line of the side
/// that is searched. A run of rows without such a line (a block that only adds lines, when an old
/// line is searched) is at most a pair window and a block of unpaired lines: past this the search
/// settles for the start of the run.
const SCAN_CAP: u32 = 512;

/// Which rows a diff has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One column: removed lines, then added lines.
    Unified,
    /// Two columns, a removed line level with the line it was compared with.
    Split,
    /// One column, a removed line and the line it was compared with merged into one row.
    Inline,
}

/// A row of any layout. Line indices are 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The header of the hunk with this index in [`FileDiff::hunks`].
    Header(usize),
    /// An unchanged line.
    Context {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// A removed line alone on its row (unified and inline layouts).
    Removed {
        /// Index in the old file.
        old: u32,
    },
    /// An added line alone on its row (unified and inline layouts).
    Added {
        /// Index in the new file.
        new: u32,
    },
    /// A removed line and the added line it was compared with: side by side in the split layout,
    /// one merged row in the inline layout.
    Pair {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// Lines of a change block that are not compared with each other (split layout): the removed
    /// line on the left and the added line on the right, one of them missing when the other side
    /// has more lines.
    Change {
        /// The removed line.
        old: Option<u32>,
        /// The added line.
        new: Option<u32>,
    },
}

impl Row {
    /// The line of the old file this row shows, if any.
    pub fn old(self) -> Option<u32> {
        match self {
            Row::Context { old, .. } | Row::Removed { old } | Row::Pair { old, .. } => Some(old),
            Row::Change { old, .. } => old,
            Row::Header(_) | Row::Added { .. } => None,
        }
    }

    /// The line of the new file this row shows, if any.
    #[allow(clippy::wrong_self_convention, clippy::new_ret_no_self)]
    pub fn new(self) -> Option<u32> {
        match self {
            Row::Context { new, .. } | Row::Added { new } | Row::Pair { new, .. } => Some(new),
            Row::Change { new, .. } => new,
            Row::Header(_) | Row::Removed { .. } => None,
        }
    }

    fn line(self, side: Side) -> Option<u32> {
        match side {
            Side::Old => self.old(),
            Side::New => self.new(),
        }
    }
}

/// The engine's rows for one layout.
#[derive(Clone, Debug)]
enum Source {
    Unified,
    Split(AlignedSplitLayout),
    Inline(InlineLayout),
}

/// One hunk of a [`RowMap`].
#[derive(Clone, Copy, Debug)]
struct HunkRows {
    /// The row of the header.
    header_row: u32,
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

/// The rows of one layout of one diff, in pixels. Cheap to share: the diff is behind an `Arc`.
#[derive(Clone, Debug)]
pub struct RowMap {
    diff: Arc<FileDiff>,
    layout: Layout,
    source: Source,
    row_count: u32,
    hunks: Vec<HunkRows>,
}

/// Whether row `row` is the header of hunk `h` or comes after it: the question the header search
/// asks. It is monotone in the row number: the rows before a hunk's header show lines before the
/// hunk, the rows after it show its lines or later ones.
fn at_or_after(diff: &FileDiff, h: usize, row: Row) -> bool {
    let hunk = &diff.hunks()[h];
    let (old, new) = (hunk.old_range().start, hunk.new_range().start);
    match row {
        Row::Header(k) => k >= h,
        Row::Context { new: n, .. } | Row::Added { new: n } => n >= new,
        Row::Removed { old: o } | Row::Pair { old: o, .. } => o >= old,
        Row::Change { old: Some(o), .. } => o >= old,
        Row::Change {
            old: None,
            new: Some(n),
        } => n >= new,
        Row::Change {
            old: None,
            new: None,
        } => false,
    }
}

impl RowMap {
    /// The map of `diff` in `layout`, from the buffers that were diffed. With `hunk_gap`, every
    /// hunk after the first has a [`HUNK_GAP`] above its header (the hunks mode; the whole-file
    /// modes have none).
    ///
    /// The split and inline layouts pair every block of the file once (about 2.4 ms per 20,000
    /// lines): call this off the UI thread for a very large diff. Build it again after
    /// [`FileDiff::set_context`].
    pub fn build(
        diff: Arc<FileDiff>,
        old: &[u8],
        new: &[u8],
        layout: Layout,
        hunk_gap: bool,
    ) -> RowMap {
        let source = match layout {
            Layout::Unified => Source::Unified,
            Layout::Split => Source::Split(AlignedSplitLayout::new(&diff, old, new)),
            Layout::Inline => Source::Inline(InlineLayout::new(&diff, old, new)),
        };
        let row_count = match &source {
            Source::Unified => diff.unified_row_count(),
            Source::Split(s) => s.row_count(),
            Source::Inline(i) => i.row_count(),
        };
        let mut map = RowMap {
            diff,
            layout,
            source,
            row_count,
            hunks: Vec::new(),
        };
        let mut hunks = Vec::with_capacity(map.diff.hunks().len());
        let (mut from, mut extra) = (0u32, 0.);
        for h in 0..map.diff.hunks().len() {
            // The smallest row, after the previous header, that is at or after hunk `h`.
            let (mut lo, mut hi) = (from, map.row_count);
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let after = map
                    .row(mid)
                    .is_some_and(|row| at_or_after(&map.diff, h, row));
                if after {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            let gap = if hunk_gap && h > 0 { HUNK_GAP } else { 0. };
            let entry = HunkRows {
                header_row: lo,
                gap,
                extra_before: extra,
            };
            extra = entry.extra_after();
            hunks.push(entry);
            from = lo + 1;
        }
        map.hunks = hunks;
        map
    }

    /// The diff this map is of.
    pub fn diff(&self) -> &Arc<FileDiff> {
        &self.diff
    }

    /// The layout this map is for.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Row `row`, or `None` past the end.
    pub fn row(&self, row: u32) -> Option<Row> {
        match &self.source {
            Source::Unified => self.diff.unified_row(row).map(|r| match r {
                UnifiedRow::Header(h) => Row::Header(h),
                UnifiedRow::Context { old, new } => Row::Context { old, new },
                UnifiedRow::Removed { old } => Row::Removed { old },
                UnifiedRow::Added { new } => Row::Added { new },
            }),
            Source::Split(layout) => layout.row(row).map(|r| match r {
                AlignedSplitRow::Header(h) => Row::Header(h),
                AlignedSplitRow::Context { old, new } => Row::Context { old, new },
                AlignedSplitRow::Change { old, new } => Row::Change { old, new },
                AlignedSplitRow::Paired { old, new } => Row::Pair { old, new },
            }),
            Source::Inline(layout) => layout.row(row).map(|r| match r {
                InlineRow::Header(h) => Row::Header(h),
                InlineRow::Context { old, new } => Row::Context { old, new },
                InlineRow::Removed { old } => Row::Removed { old },
                InlineRow::Added { new } => Row::Added { new },
                InlineRow::Changed { old, new } => Row::Pair { old, new },
            }),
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
    #[cfg(test)]
    pub fn header_row(&self, hunk: usize) -> Option<u32> {
        self.hunks.get(hunk).map(|h| h.header_row)
    }

    /// The hunk whose header is the last one at or above `row`, if any header is.
    #[cfg(test)]
    pub fn hunk_at(&self, row: u32) -> Option<usize> {
        self.hunks
            .partition_point(|h| h.header_row <= row)
            .checked_sub(1)
    }

    /// The top of the header strip of `hunk` (below its gap), in pixels from the top of the
    /// content.
    #[cfg(test)]
    pub fn header_strip_top(&self, hunk: usize) -> Option<f64> {
        self.hunks.get(hunk).map(|h| h.top() + h.gap)
    }

    /// The hunk header to pin at the top of a viewport scrolled `top` pixels down, if any: the
    /// last hunk whose header strip begins above `top`, so a header that is scrolled out stays in
    /// view while its hunk is, until the next header comes up and pushes it out.
    pub fn sticky(&self, top: f64) -> Option<Sticky> {
        let h = self
            .hunks
            .partition_point(|h| h.top() + h.gap < top)
            .checked_sub(1)?;
        let next = self
            .hunks
            .get(h + 1)
            .map_or(f64::INFINITY, |n| n.top() + n.gap - top);
        let y = (next - HEADER_H).min(0.);
        (y > -HEADER_H).then_some(Sticky { hunk: h, y })
    }

    /// Where line `n` of `side` is: `(start, row)`, where `row` is the first row that shows a
    /// line of `side` at or after `n` (the line itself, or the next shown one when `n` is in no
    /// row, such as a line outside the hunks), and `start` is the first row, at or before it,
    /// that comes after the line before `n`: the rows from `start` to `row` show nothing of
    /// `side`.
    fn find_line(&self, side: Side, n: u32) -> (u32, u32) {
        let last = self.row_count;
        // The smallest probe whose next row with a line of `side` has a line at or after `n`.
        let (mut lo, mut hi) = (0, last);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let mut ok = true;
            for i in mid..last.min(mid.saturating_add(SCAN_CAP)) {
                if let Some(line) = self.row(i).and_then(|r| r.line(side)) {
                    ok = line >= n;
                    break;
                }
            }
            if ok {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        // From there on to the row that has a line of `side`.
        let mut at = lo;
        while at < last.min(lo.saturating_add(SCAN_CAP)) {
            if self.row(at).and_then(|r| r.line(side)).is_some() {
                return (lo, at);
            }
            at += 1;
        }
        let end = lo.min(last.saturating_sub(1));
        (end, end)
    }
}

/// A hunk header pinned at the top of the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sticky {
    /// The hunk.
    pub hunk: usize,
    /// The top of the pinned strip, in pixels from the top of the viewport: 0, or less while the
    /// next header pushes it out.
    pub y: f64,
}

/// A place in the diff that keeps its meaning in every layout and across a change of context or
/// of whitespace option: a line of one of the files. What a reader looks at, so that switching
/// layout shows the same line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    /// Which file the line is in.
    pub side: Side,
    /// Its index.
    pub index: u32,
    /// The anchor was a hunk header: it names the header in front of the line.
    pub header: bool,
}

/// The anchor of row `row` of `map`'s layout.
pub fn anchor_of(map: &RowMap, row: u32) -> Option<Anchor> {
    let anchor = |side, index, header| {
        Some(Anchor {
            side,
            index,
            header,
        })
    };
    match map.row(row)? {
        Row::Header(h) => {
            let hunk = map.diff.hunks().get(h)?;
            let (new, old) = (hunk.new_range(), hunk.old_range());
            if new.is_empty() {
                anchor(Side::Old, old.start, true)
            } else {
                anchor(Side::New, new.start, true)
            }
        }
        // An unchanged line is named by the new file (its index in both files is the same
        // reading position); a removed line, and a pair, by the old file; an added line by the
        // new one.
        Row::Context { new, .. } => anchor(Side::New, new, false),
        row => match (row.old(), row.new()) {
            (Some(old), _) => anchor(Side::Old, old, false),
            (None, Some(new)) => anchor(Side::New, new, false),
            (None, None) => None,
        },
    }
}

/// The row of `anchor` in `map`'s layout: the row that shows the line, or the next row that shows
/// a line of the same file when the line is in no row; the last row when there is none.
pub fn row_of(map: &RowMap, anchor: Anchor) -> u32 {
    let last = map.row_count.saturating_sub(1);
    let (start, row) = map.find_line(anchor.side, anchor.index);
    if anchor.header {
        // The header in front of the line: the last one among the rows that show nothing of the
        // line's file before it.
        if let Some(header) = (start..=row)
            .rev()
            .take(SCAN_CAP as usize)
            .find(|&r| matches!(map.row(r), Some(Row::Header(_))))
        {
            return header.min(last);
        }
    }
    row.min(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::{Context, DiffOptions};

    fn compute(old: &str, new: &str, context: Context) -> Arc<FileDiff> {
        Arc::new(
            FileDiff::compute(
                Some(old.as_bytes()),
                Some(new.as_bytes()),
                DiffOptions {
                    context,
                    ignore_whitespace: false,
                },
            )
            .unwrap(),
        )
    }

    const LAYOUTS: [Layout; 3] = [Layout::Unified, Layout::Split, Layout::Inline];

    /// One diff of two texts, with what is needed to build its maps.
    struct Case {
        old: String,
        new: String,
        diff: Arc<FileDiff>,
        gap: bool,
    }

    impl Case {
        fn new(old: &str, new: &str, context: Context) -> Case {
            Case {
                old: old.to_string(),
                new: new.to_string(),
                diff: compute(old, new, context),
                gap: !matches!(context, Context::WholeFile | Context::WholeFileWithHeaders),
            }
        }

        fn map(&self, layout: Layout) -> RowMap {
            RowMap::build(
                self.diff.clone(),
                self.old.as_bytes(),
                self.new.as_bytes(),
                layout,
                self.gap,
            )
        }
    }

    fn numbered(n: usize) -> String {
        (1..=n).map(|i| format!("line {i}\n")).collect()
    }

    /// `old` is `n` lines of code; `new` has them changed (some of them into similar lines, so
    /// that they are paired), deleted and inserted at random places, from a seed (a small
    /// generator: no dependency, the same on every run).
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
        let line = |i: usize, v: usize| format!("let value_{i} = compute({i}, {v});\n");
        let old: String = (1..=n).map(|i| line(i, 1)).collect();
        let mut new = String::new();
        for i in 1..=n {
            match next() % 12 {
                0 => {}                         // deleted
                1 => new.push_str(&line(i, 2)), // changed into a similar line
                2 => {
                    // replaced by several similar lines
                    for k in 0..=(next() % 3) {
                        new.push_str(&line(i, 3 + k as usize));
                    }
                }
                3 => {
                    // replaced by an unrelated line
                    new.push_str(&format!("// note {i}\n"));
                }
                4 => {
                    // inserted before
                    for k in 0..=(next() % 3) {
                        new.push_str(&format!("// inserted {i} {k}\n"));
                    }
                    new.push_str(&line(i, 1));
                }
                _ => new.push_str(&line(i, 1)),
            }
        }
        (old, new)
    }

    fn cases() -> Vec<Case> {
        let mut out = Vec::new();
        for seed in 0..5 {
            let (old, new) = edited(seed, 120);
            for context in [
                Context::Lines(0),
                Context::Lines(1),
                Context::Lines(3),
                Context::WholeFile,
                Context::WholeFileWithHeaders,
            ] {
                out.push(Case::new(&old, &new, context));
            }
        }
        // Edges: only an addition, only a removal, a change on the first and on the last line.
        let base = numbered(30);
        for context in [Context::Lines(3), Context::WholeFileWithHeaders] {
            out.push(Case::new("", &base, context));
            out.push(Case::new(&base, "", context));
            out.push(Case::new(
                &base,
                &base.replacen("line 1\n", "one\n", 1),
                context,
            ));
            out.push(Case::new(
                &base,
                &base.replace("line 30\n", "thirty\n"),
                context,
            ));
        }
        out
    }

    #[test]
    fn no_change_means_no_rows_and_no_height() {
        let case = Case::new("same\n", "same\n", Context::Lines(3));
        for layout in LAYOUTS {
            let map = case.map(layout);
            assert_eq!(map.row_count(), 0);
            assert_eq!(map.content_height(), 0.);
            assert_eq!(map.row_at(10.), 0);
            assert!(map.visible(0., 500.).is_empty());
            assert_eq!(map.header_row(0), None);
            assert_eq!(map.hunk_at(0), None);
        }
    }

    #[test]
    fn the_layouts_have_the_rows_the_engine_gives() {
        let mut paired = false;
        for case in cases() {
            let unified = case.map(Layout::Unified);
            assert_eq!(unified.row_count(), case.diff.unified_row_count());
            let split = case.map(Layout::Split);
            let inline = case.map(Layout::Inline);
            for map in [&split, &inline] {
                assert!(
                    (0..map.row_count()).all(|r| map.row(r).is_some())
                        && map.row(map.row_count()).is_none()
                );
            }
            // Pairs put two lines on one row: fewer rows than the plain layouts.
            paired |= inline.row_count() < unified.row_count();
            assert!(
                (0..split.row_count()).any(|r| matches!(split.row(r), Some(Row::Pair { .. })))
                    == (0..inline.row_count())
                        .any(|r| matches!(inline.row(r), Some(Row::Pair { .. })))
            );
        }
        assert!(paired, "no case had a pair");
    }

    #[test]
    fn every_hunk_header_is_found_in_every_layout_and_context() {
        for case in cases() {
            for layout in LAYOUTS {
                let map = case.map(layout);
                let hunks = case.diff.hunks().len();
                for h in 0..hunks {
                    let row = map.header_row(h).expect("a header row");
                    assert_eq!(map.row(row), Some(Row::Header(h)), "{layout:?} hunk {h}");
                }
                assert_eq!(map.header_row(hunks), None);
                let headers = (0..map.row_count())
                    .filter(|&r| matches!(map.row(r), Some(Row::Header(_))))
                    .count();
                assert_eq!(headers, hunks, "{layout:?}");
            }
        }
    }

    #[test]
    fn the_whole_file_with_headers_has_context_rows_above_its_first_header() {
        let old = numbered(40);
        let new = old.replace("line 20\n", "twenty\n");
        let case = Case::new(&old, &new, Context::WholeFileWithHeaders);
        for layout in LAYOUTS {
            let map = case.map(layout);
            let header = map.header_row(0).unwrap();
            assert_eq!(header, 16, "{layout:?}: 16 context lines, then the header");
            assert_eq!(map.row(0), Some(Row::Context { old: 0, new: 0 }));
            assert_eq!(map.row_top(0), 0.);
            assert_eq!(map.row_top(header), 16. * LINE_H);
            assert_eq!(map.row_height(header), HEADER_H);
            // No gap in the whole-file form.
            assert_eq!(map.hunk_at(5), None);
            assert_eq!(map.hunk_at(header), Some(0));
        }
    }

    #[test]
    fn rows_stack_without_gaps_and_headers_are_taller() {
        for case in cases() {
            for layout in LAYOUTS {
                let map = case.map(layout);
                let mut y = 0.;
                for row in 0..map.row_count() {
                    assert_eq!(map.row_top(row), y, "top of row {row}");
                    let height = map.row_height(row);
                    if matches!(map.row(row), Some(Row::Header(_))) {
                        let first = map.header_row(0) == Some(row);
                        let expected = if first || !case.gap {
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
        for case in cases() {
            for layout in LAYOUTS {
                let map = case.map(layout);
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
        assert!(checked > 10_000, "only {checked} rows were checked");
    }

    #[test]
    fn the_visible_rows_cover_the_viewport_and_little_more() {
        let (old, new) = edited(9, 400);
        let case = Case::new(&old, &new, Context::Lines(3));
        for layout in LAYOUTS {
            let map = case.map(layout);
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
                assert!(range.len() <= 22, "{} rows for 400 px", range.len());
            }
            let end = map.visible(map.content_height() - 400., 400.);
            assert_eq!(end.end, map.row_count());
            let beyond = map.visible(map.content_height() + 1000., 400.);
            assert!(beyond.end <= map.row_count());
        }
    }

    #[test]
    fn a_huge_whole_file_diff_is_as_cheap_as_a_small_one() {
        // One hunk, 200,000 rows: the map has one entry and the first row is found at once.
        let old = numbered(200_000);
        let new = old.replacen("line 100000\n", "middle\n", 1);
        let case = Case::new(&old, &new, Context::WholeFile);
        let map = case.map(Layout::Unified);
        assert_eq!(map.row_count(), case.diff.unified_row_count());
        let middle = map.content_height() / 2.;
        let range = map.visible(middle, 800.);
        assert!(range.len() <= 42, "{}", range.len());
    }

    #[test]
    fn the_same_layout_gives_the_same_row_back() {
        let mut checked = 0;
        for case in cases() {
            for layout in LAYOUTS {
                let map = case.map(layout);
                for row in 0..map.row_count() {
                    let anchor = anchor_of(&map, row).unwrap();
                    assert_eq!(row_of(&map, anchor), row, "{layout:?} row {row} {anchor:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 10_000, "only {checked} rows were checked");
    }

    #[test]
    fn the_reading_position_survives_a_change_of_layout() {
        let mut checked = 0;
        for case in cases() {
            for from in LAYOUTS {
                for to in LAYOUTS {
                    let (a, b) = (case.map(from), case.map(to));
                    for row in 0..a.row_count() {
                        checked += 1;
                        let anchor = anchor_of(&a, row).expect("an anchor");
                        let target = row_of(&b, anchor);
                        assert!(target < b.row_count(), "{from:?}->{to:?} row {row}");
                        let (shown_a, shown_b) = (a.row(row).unwrap(), b.row(target).unwrap());
                        if let Row::Header(_) = shown_a {
                            assert!(matches!(shown_b, Row::Header(_)), "{from:?}->{to:?} {row}");
                            continue;
                        }
                        // The same file line, on the side the anchor names.
                        assert_eq!(
                            shown_b.line(anchor.side),
                            Some(anchor.index),
                            "{from:?}->{to:?} row {row}: {shown_a:?} became {shown_b:?}"
                        );
                    }
                }
            }
        }
        assert!(checked > 30_000, "only {checked} rows were checked");
    }

    #[test]
    fn the_reading_position_survives_a_change_of_context() {
        let (old, new) = edited(3, 200);
        let hunks = Case::new(&old, &new, Context::Lines(3));
        let whole = Case::new(&old, &new, Context::WholeFileWithHeaders);
        for layout in LAYOUTS {
            let (a, b) = (hunks.map(layout), whole.map(layout));
            for row in 0..a.row_count() {
                let anchor = anchor_of(&a, row).unwrap();
                let target = row_of(&b, anchor);
                match a.row(row).unwrap() {
                    Row::Header(_) => assert!(matches!(b.row(target), Some(Row::Header(_)))),
                    shown => assert_eq!(
                        b.row(target).unwrap().line(anchor.side),
                        shown.line(anchor.side)
                    ),
                }
            }
            // And back: a line that is outside the hunks gives the next one that is shown.
            for row in (0..b.row_count()).step_by(7) {
                let anchor = anchor_of(&b, row).unwrap();
                if anchor.header {
                    continue;
                }
                let target = row_of(&a, anchor);
                let line = a.row(target).unwrap().line(anchor.side);
                assert!(
                    line.is_none_or(|l| l >= anchor.index) || target == a.row_count() - 1,
                    "{layout:?} row {row}: {anchor:?} -> {:?}",
                    a.row(target)
                );
            }
        }
    }

    #[test]
    fn past_the_end_has_no_anchor() {
        let case = Case::new("a\n", "b\n", Context::Lines(3));
        for layout in LAYOUTS {
            assert_eq!(anchor_of(&case.map(layout), 99), None);
        }
    }

    #[test]
    fn a_long_run_of_rows_without_the_searched_side_does_not_make_the_search_slow() {
        // 5,000 added lines in one block: no old line is on any of their rows.
        let old = numbered(10);
        let added: String = (0..5000).map(|i| format!("added {i}\n")).collect();
        let new = old.replacen("line 5\n", &(added + "line 5\n"), 1);
        let case = Case::new(&old, &new, Context::WholeFile);
        for layout in LAYOUTS {
            let map = case.map(layout);
            let anchor = Anchor {
                side: Side::Old,
                index: 6,
                header: false,
            };
            let row = row_of(&map, anchor);
            assert!(
                matches!(
                    map.row(row),
                    Some(Row::Context { old: 6, .. })
                        | Some(Row::Added { .. })
                        | Some(Row::Change { .. })
                ),
                "{layout:?}: {:?}",
                map.row(row)
            );
        }
    }

    #[test]
    fn a_header_that_scrolled_out_is_pinned_until_the_next_one_pushes_it_out() {
        let old = numbered(60);
        let new = old
            .replace("line 5\n", "five\n")
            .replace("line 40\n", "forty\n");
        let case = Case::new(&old, &new, Context::Lines(3));
        for layout in LAYOUTS {
            let map = case.map(layout);
            assert_eq!(case.diff.hunks().len(), 2);
            let strip = |h| map.header_strip_top(h).unwrap();
            // At the top, and while the first strip is fully in view, nothing is pinned.
            assert_eq!(map.sticky(0.), None);
            assert_eq!(map.sticky(strip(0)), None);
            // Below the first strip's top: it is pinned.
            assert_eq!(map.sticky(strip(0) + 1.), Some(Sticky { hunk: 0, y: 0. }));
            assert_eq!(map.sticky(strip(0) + 100.), Some(Sticky { hunk: 0, y: 0. }));
            // The second strip comes up: it pushes the first one out, 1 px at a time.
            let second = strip(1);
            assert_eq!(map.sticky(second - HEADER_H - 5.).map(|s| s.hunk), Some(0));
            assert_eq!(map.sticky(second - HEADER_H - 5.).unwrap().y, 0.);
            let pushed = map.sticky(second - 10.).unwrap();
            assert_eq!(pushed.hunk, 0);
            assert_eq!(pushed.y, 10. - HEADER_H);
            // Its own top reached: the second is not pinned yet, the first is gone.
            assert_eq!(map.sticky(second), None);
            assert_eq!(map.sticky(second + 1.), Some(Sticky { hunk: 1, y: 0. }));
            assert_eq!(map.sticky(second + 500.), Some(Sticky { hunk: 1, y: 0. }));
        }
    }

    #[test]
    fn nothing_is_pinned_in_a_diff_without_hunks_and_the_pin_never_leaves_the_viewport_top() {
        let none = Case::new("a\n", "a\n", Context::Lines(3));
        assert_eq!(none.map(Layout::Unified).sticky(100.), None);
        for case in cases() {
            let map = case.map(Layout::Split);
            let mut top = 0.;
            while top < map.content_height() + 40. {
                if let Some(pin) = map.sticky(top) {
                    assert!(pin.y <= 0. && pin.y > -HEADER_H, "{pin:?} at {top}");
                    let strip = map.header_strip_top(pin.hunk).unwrap();
                    assert!(strip < top);
                    if let Some(next) = map.header_strip_top(pin.hunk + 1) {
                        assert!(next >= top);
                        assert!(pin.y + HEADER_H <= next - top + 1e-9);
                    }
                }
                top += 13.;
            }
        }
    }
}
