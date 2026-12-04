//! The inline layout: a removed line and the added line it is compared with share one row.

use super::file::{FileDiff, Kind};
use super::pairing::LinePair;

/// A row of the inline layout. Line indices are 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineRow {
    /// The header of the hunk with this index in [`FileDiff::hunks`].
    Header(usize),
    /// An unchanged line, with its index in both files (show the new one).
    Context {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// A removed line without a partner.
    Removed {
        /// Index in the old file.
        old: u32,
    },
    /// An added line without a partner.
    Added {
        /// Index in the new file.
        new: u32,
    },
    /// A removed line and its partner on one row; [`FileDiff::word_diff`] with this pair gives
    /// the segments to show, in order: unchanged text (take it from the new line, whose ranges the
    /// segment carries; it differs from the old only in whitespace when whitespace is ignored),
    /// removed text (from the old line), added text (from the new line). The mockup shows the
    /// inline layout with word marks always on.
    Changed {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// `old` is the hunk index.
    Header,
    Context,
    Removed,
    Added,
    Changed,
}

/// A run of rows of one kind: 20 bytes.
#[derive(Clone, Copy, Debug)]
struct Run {
    part: Part,
    old: u32,
    new: u32,
    len: u32,
    /// The row number of the first row.
    start: u32,
}

/// The rows of a diff in the inline layout, built on a [`FileDiff`] and the pairs of
/// [`FileDiff::pair_block`].
///
/// A paired removed and added line share one row ([`InlineRow::Changed`]; the segments to show
/// come from [`FileDiff::word_diff`] for the pair). Within a change block the rows follow the
/// design mockup: going down the pairs, the removed lines before the pair, the added lines before
/// the pair, then the pair's row; after the last pair, the remaining removed lines and then the
/// remaining added lines. A block without pairs is its removed lines and then its added lines, as
/// in the unified layout. Everything else (headers, context rows, and so on) is as in
/// [`FileDiff::unified_row`].
///
/// # Cost
///
/// Unlike the unified and split layouts, the number of rows depends on the pairs of every block,
/// so [`InlineLayout::new`] pairs **all** the blocks of the file, once: no token is compared and
/// no line over the caps is read, only a bag of words per line of each block, and a block over
/// [`MAX_PAIRING_BLOCK_LINES`](super::MAX_PAIRING_BLOCK_LINES) is skipped. Build it when the user
/// chooses the inline layout (off the UI thread for a very large diff), not when the diff is
/// computed. The word-level changes of a pair stay lazy.
///
/// The layout follows the context mode the diff had when it was built; build it again after
/// [`FileDiff::set_context`].
///
/// Rows are found like those of the other layouts: a binary search over runs, then arithmetic.
#[derive(Clone, Debug)]
pub struct InlineLayout {
    runs: Vec<Run>,
    rows: u32,
}

impl InlineLayout {
    /// Builds the inline layout of `diff`, from the buffers that were diffed.
    pub fn new(diff: &FileDiff, old: &[u8], new: &[u8]) -> InlineLayout {
        let mut runs: Vec<Run> =
            Vec::with_capacity(diff.segments().len() + diff.change_blocks().len());
        let mut rows = 0u32;
        let mut push = |runs: &mut Vec<Run>, part, old, new, len: u32| {
            if len == 0 {
                return;
            }
            // Consecutive pairs are one run, not one run each.
            if let Some(last) = runs.last_mut() {
                if part == Part::Changed
                    && last.part == Part::Changed
                    && last.old + last.len == old
                    && last.new + last.len == new
                {
                    last.len += len;
                    rows += len;
                    return;
                }
            }
            runs.push(Run {
                part,
                old,
                new,
                len,
                start: rows,
            });
            rows += len;
        };
        let mut block_index = 0;
        for seg in diff.segments() {
            match seg.kind {
                Kind::Header => push(&mut runs, Part::Header, seg.old, 0, 1),
                Kind::Context => push(&mut runs, Part::Context, seg.old, seg.new, seg.old_len),
                Kind::Change => {
                    let block = &diff.change_blocks()[block_index];
                    block_index += 1;
                    let (mut old_at, mut new_at) = (seg.old, seg.new);
                    for LinePair { old: o, new: n } in diff.pair_block(old, new, block).pairs() {
                        push(&mut runs, Part::Removed, old_at, 0, o - old_at);
                        push(&mut runs, Part::Added, 0, new_at, n - new_at);
                        push(&mut runs, Part::Changed, *o, *n, 1);
                        (old_at, new_at) = (o + 1, n + 1);
                    }
                    push(
                        &mut runs,
                        Part::Removed,
                        old_at,
                        0,
                        seg.old + seg.old_len - old_at,
                    );
                    push(
                        &mut runs,
                        Part::Added,
                        0,
                        new_at,
                        seg.new + seg.new_len - new_at,
                    );
                }
            }
        }
        runs.shrink_to_fit();
        InlineLayout { runs, rows }
    }

    /// The number of rows, hunk headers included.
    pub fn row_count(&self) -> u32 {
        self.rows
    }

    /// Row `row`, or `None` past the end.
    pub fn row(&self, row: u32) -> Option<InlineRow> {
        if row >= self.rows {
            return None;
        }
        let at = self
            .runs
            .partition_point(|r| r.start <= row)
            .checked_sub(1)?;
        let run = self.runs.get(at)?;
        let offset = row - run.start;
        Some(match run.part {
            Part::Header => InlineRow::Header(run.old as usize),
            Part::Context => InlineRow::Context {
                old: run.old + offset,
                new: run.new + offset,
            },
            Part::Removed => InlineRow::Removed {
                old: run.old + offset,
            },
            Part::Added => InlineRow::Added {
                new: run.new + offset,
            },
            Part::Changed => InlineRow::Changed {
                old: run.old + offset,
                new: run.new + offset,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{Context, DiffOptions};

    fn diff(old: &str, new: &str, context: Context) -> FileDiff {
        FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions {
                context,
                ..DiffOptions::default()
            },
        )
        .unwrap()
    }

    fn rows(layout: &InlineLayout) -> Vec<InlineRow> {
        (0..layout.row_count())
            .map(|n| layout.row(n).unwrap())
            .collect()
    }

    #[test]
    fn a_pair_shares_a_row_and_the_others_keep_the_mockups_order() {
        // The third block of the mockup: a comment added, a line changed (paired with the
        // second added line), a line removed.
        let old = "a\nconst delay = RECONNECT * (this.retries + 1);\nthis.retries += 1;\nz\n";
        let new = "a\n// jitter keeps clients apart\nconst delay = nextDelay(this.retries++, this.backoff);\nz\n";
        let d = diff(old, new, Context::Lines(3));
        let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert_eq!(
            rows(&layout),
            [
                InlineRow::Header(0),
                InlineRow::Context { old: 0, new: 0 },
                InlineRow::Added { new: 1 },
                InlineRow::Changed { old: 1, new: 2 },
                InlineRow::Removed { old: 2 },
                InlineRow::Context { old: 3, new: 3 },
            ]
        );
        assert_eq!(layout.row_count(), d.unified_row_count() - 1);
        assert_eq!(layout.row(6), None);
    }

    #[test]
    fn a_block_without_pairs_is_the_unified_rows() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nX\nY\nZ\nd\n";
        let d = diff(old, new, Context::Lines(3));
        let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert_eq!(layout.row_count(), d.unified_row_count());
        for n in 0..d.unified_row_count() {
            let expected = match d.unified_row(n).unwrap() {
                crate::diff::UnifiedRow::Header(h) => InlineRow::Header(h),
                crate::diff::UnifiedRow::Context { old, new } => InlineRow::Context { old, new },
                crate::diff::UnifiedRow::Removed { old } => InlineRow::Removed { old },
                crate::diff::UnifiedRow::Added { new } => InlineRow::Added { new },
            };
            assert_eq!(layout.row(n), Some(expected));
        }
    }

    #[test]
    fn consecutive_pairs_are_consecutive_rows() {
        let old = "a\nlet x = 1;\nlet y = 2;\nlet z = 3;\nb\n";
        let new = "a\nlet x = 10;\nlet y = 20;\nlet z = 30;\nb\n";
        let d = diff(old, new, Context::Lines(3));
        let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert_eq!(layout.row_count(), 1 + 1 + 3 + 1);
        assert_eq!(layout.row(3), Some(InlineRow::Changed { old: 2, new: 2 }));
    }

    /// Each side replayed from the rows: every line once, in order.
    fn check_covers(d: &FileDiff, layout: &InlineLayout, what: &str) {
        let (mut old_at, mut new_at) = (0u32, 0u32);
        for n in 0..layout.row_count() {
            match layout.row(n).unwrap() {
                InlineRow::Header(h) => {
                    let hunk = &d.hunks()[h];
                    // Lines the layout skips (between hunks) are not rows; jump over them.
                    assert!(hunk.old_range().start >= old_at, "{what}");
                    old_at = hunk.old_range().start;
                    new_at = hunk.new_range().start;
                }
                InlineRow::Context { old, new } => {
                    assert_eq!((old, new), (old_at, new_at), "{what} row {n}");
                    old_at += 1;
                    new_at += 1;
                }
                InlineRow::Removed { old } => {
                    assert_eq!(old, old_at, "{what} row {n}");
                    old_at += 1;
                }
                InlineRow::Added { new } => {
                    assert_eq!(new, new_at, "{what} row {n}");
                    new_at += 1;
                }
                InlineRow::Changed { old, new } => {
                    assert_eq!((old, new), (old_at, new_at), "{what} row {n}");
                    old_at += 1;
                    new_at += 1;
                }
            }
        }
        assert_eq!(layout.row(layout.row_count()), None);
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as u32
        }
    }

    fn make_text(rng: &mut Rng, lines: u32) -> String {
        let words = ["let", "a", "b", "c", "x", "y", "(", ")"];
        (0..lines)
            .map(|_| {
                let n = 1 + rng.next() % 5;
                (0..n)
                    .map(|_| words[(rng.next() % 8) as usize])
                    .collect::<Vec<_>>()
                    .join(" ")
                    + "\n"
            })
            .collect()
    }

    #[test]
    fn every_line_of_both_files_is_in_the_rows_once_and_in_order() {
        let mut rng = Rng(5);
        for case in 0..200 {
            let (old_lines, new_lines) = (rng.next() % 40, rng.next() % 40);
            let old = make_text(&mut rng, old_lines);
            let new = make_text(&mut rng, new_lines);
            for context in [
                Context::Lines(0),
                Context::Lines(3),
                Context::WholeFile,
                Context::WholeFileWithHeaders,
            ] {
                let d = diff(&old, &new, context);
                let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
                check_covers(&d, &layout, &format!("case {case} {context:?}"));
                let pairs = (0..layout.row_count())
                    .filter(|&n| matches!(layout.row(n), Some(InlineRow::Changed { .. })))
                    .count() as u32;
                assert_eq!(layout.row_count(), d.unified_row_count() - pairs);
                if context == Context::WholeFileWithHeaders {
                    let last = layout
                        .row_count()
                        .checked_sub(1)
                        .and_then(|n| layout.row(n));
                    if let Some(last) = last {
                        assert!(!matches!(last, InlineRow::Header(_)));
                    }
                }
            }
        }
    }

    #[test]
    fn the_layout_of_a_whole_file_keeps_hunk_headers_and_pairs() {
        let old = "a\nb\nc\nlet x = 1;\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\n";
        let new = "a\nb\nc\nlet x = 2;\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\n";
        let d = diff(old, new, Context::WholeFileWithHeaders);
        let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        // 3 lines, header, 3 + paired + 3 lines of hunk... one hunk of the whole file here.
        assert_eq!(
            rows(&layout)
                .iter()
                .filter(|r| matches!(r, InlineRow::Header(_)))
                .count(),
            1
        );
        assert_eq!(layout.row_count(), 14 + 1);
        assert_eq!(layout.row(4), Some(InlineRow::Changed { old: 3, new: 3 }));
    }

    #[test]
    fn a_megabyte_line_changed_is_two_plain_rows() {
        let big = "x".repeat(1 << 20);
        let old = format!("a\n{big}\nz\n");
        let new = format!("a\n{big}y\nz\n");
        let d = diff(&old, &new, Context::Lines(3));
        let start = std::time::Instant::now();
        let layout = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
        assert_eq!(layout.row(2), Some(InlineRow::Removed { old: 1 }));
        assert_eq!(layout.row(3), Some(InlineRow::Added { new: 1 }));
    }
}
