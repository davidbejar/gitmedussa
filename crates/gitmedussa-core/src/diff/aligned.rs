//! The aligned split layout: a paired removed and added line share one row.

use super::file::{FileDiff, Kind};
use super::pairing::{steps, LinePair, Step};

/// A row of the aligned split layout. Line indices are 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignedSplitRow {
    /// The header of the hunk with this index in [`FileDiff::hunks`].
    Header(usize),
    /// An unchanged line, on both sides.
    Context {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// A line of a change block without a partner: the removed line on the left and the added on
    /// the right; one side is `None` when the other has more lines. The two lines are not
    /// compared.
    Change {
        /// The removed line, as an index in the old file.
        old: Option<u32>,
        /// The added line, as an index in the new file.
        new: Option<u32>,
    },
    /// A removed line and its partner, side by side.
    Paired {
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
    /// Removed and added lines side by side, the i-th with the i-th.
    Zip,
    Paired,
}

/// A run of rows of one kind: 24 bytes.
#[derive(Clone, Copy, Debug)]
struct Run {
    part: Part,
    old: u32,
    new: u32,
    old_len: u32,
    new_len: u32,
    /// The row number of the first row.
    start: u32,
}

impl Run {
    fn rows(&self) -> u32 {
        match self.part {
            Part::Header => 1,
            Part::Context | Part::Paired => self.old_len,
            Part::Zip => self.old_len.max(self.new_len),
        }
    }
}

/// The rows of a diff in the aligned split layout: what the design mockup shows in split mode.
///
/// A removed line and the added line it is compared with ([`FileDiff::pair_block`]) are on **one
/// row** ([`AlignedSplitRow::Paired`]). Within a change block the rows go pair by pair: first the
/// unpaired removed and added lines before the pair, side by side from the top with the shorter
/// side padded ([`AlignedSplitRow::Change`]), then the pair's row; after the last pair, the
/// remaining unpaired lines the same way. A block without pairs (none similar, or over the caps)
/// has exactly the rows of [`FileDiff::split_row`]. Headers and context rows are as there too,
/// whatever the context mode of the diff, [`Context::WholeFileWithHeaders`](super::Context)
/// included. With pairs the row count can differ from [`FileDiff::split_row_count`] in either
/// direction (a pair offset from the diagonal needs padding rows around it).
///
/// # Which split accessor the view should use
///
/// This one, always. The rows then do not move when the word diff is switched on or off (the
/// layout needs the pairs either way, and only the marks are lazy), and a changed line is level
/// with the line it became, which is what makes the marks readable. [`FileDiff::split_row`]
/// remains the plain layout, without comparing lines: use it where pairing is not wanted.
///
/// # Cost
///
/// Like [`InlineLayout`](super::InlineLayout), building pairs every block of the file once (a bag
/// of words per line, no token comparison, no word diff), about 2 ms for 20,000 lines; build it
/// when the split layout is shown, off the UI thread if the diff is large, and again after
/// [`FileDiff::set_context`]. The type is `Send`. Rows are found by a binary search over runs,
/// then arithmetic.
#[derive(Clone, Debug)]
pub struct AlignedSplitLayout {
    runs: Vec<Run>,
    rows: u32,
}

impl AlignedSplitLayout {
    /// Builds the aligned split layout of `diff`, from the buffers that were diffed.
    pub fn new(diff: &FileDiff, old: &[u8], new: &[u8]) -> AlignedSplitLayout {
        let mut runs: Vec<Run> =
            Vec::with_capacity(diff.segments().len() + diff.change_blocks().len());
        let mut rows = 0u32;
        let mut push = |runs: &mut Vec<Run>, part, old, new, old_len, new_len| {
            let mut run = Run {
                part,
                old,
                new,
                old_len,
                new_len,
                start: rows,
            };
            if run.rows() == 0 {
                return;
            }
            // Consecutive pairs are one run, not one run each.
            if let Some(last) = runs.last_mut() {
                if part == Part::Paired
                    && last.part == Part::Paired
                    && last.old + last.old_len == old
                    && last.new + last.old_len == new
                {
                    last.old_len += old_len;
                    last.new_len += old_len;
                    rows += old_len;
                    return;
                }
            }
            run.start = rows;
            rows += run.rows();
            runs.push(run);
        };
        let mut block_index = 0;
        for seg in diff.segments() {
            match seg.kind {
                Kind::Header => push(&mut runs, Part::Header, seg.old, 0, 0, 0),
                Kind::Context => push(
                    &mut runs,
                    Part::Context,
                    seg.old,
                    seg.new,
                    seg.old_len,
                    seg.old_len,
                ),
                Kind::Change => {
                    let block = &diff.change_blocks()[block_index];
                    block_index += 1;
                    let pairs = diff.pair_block(old, new, block);
                    steps(block.removed(), block.added(), &pairs, |step| match step {
                        Step::Gap { old, new } => push(
                            &mut runs,
                            Part::Zip,
                            old.start,
                            new.start,
                            old.len() as u32,
                            new.len() as u32,
                        ),
                        Step::Pair(LinePair { old, new }) => {
                            push(&mut runs, Part::Paired, old, new, 1, 1)
                        }
                    });
                }
            }
        }
        runs.shrink_to_fit();
        AlignedSplitLayout { runs, rows }
    }

    /// The number of rows, hunk headers included.
    pub fn row_count(&self) -> u32 {
        self.rows
    }

    /// Row `row`, or `None` past the end.
    pub fn row(&self, row: u32) -> Option<AlignedSplitRow> {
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
            Part::Header => AlignedSplitRow::Header(run.old as usize),
            Part::Context => AlignedSplitRow::Context {
                old: run.old + offset,
                new: run.new + offset,
            },
            Part::Paired => AlignedSplitRow::Paired {
                old: run.old + offset,
                new: run.new + offset,
            },
            Part::Zip => AlignedSplitRow::Change {
                old: (offset < run.old_len).then(|| run.old + offset),
                new: (offset < run.new_len).then(|| run.new + offset),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{Context, DiffOptions, InlineLayout, SplitRow, WordDiff};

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

    fn rows(layout: &AlignedSplitLayout) -> Vec<AlignedSplitRow> {
        (0..layout.row_count())
            .map(|n| layout.row(n).unwrap())
            .collect()
    }

    /// `a\n` + lines + `z\n`, so that the lines are one block with a context line each side.
    fn block(lines: &[&str]) -> String {
        format!(
            "a\n{}z\n",
            lines.iter().map(|l| format!("{l}\n")).collect::<String>()
        )
    }

    fn change(old: Option<u32>, new: Option<u32>) -> AlignedSplitRow {
        AlignedSplitRow::Change { old, new }
    }

    fn paired(old: u32, new: u32) -> AlignedSplitRow {
        AlignedSplitRow::Paired { old, new }
    }

    /// The rows of the block between the first and the last context line (a hunk header and one
    /// context line each side are dropped).
    fn middle(removed: &[&str], added: &[&str]) -> Vec<AlignedSplitRow> {
        let (old, new) = (block(removed), block(added));
        let d = diff(&old, &new, Context::Lines(3));
        let layout = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
        let all = rows(&layout);
        all[2..all.len() - 1].to_vec()
    }

    #[test]
    fn the_design_mockups_blocks() {
        // Block 1: a line changed, and a second added line after the pair.
        assert_eq!(
            middle(
                &["import { RECONNECT_DELAY_MS } from './constants';"],
                &[
                    "import { nextDelay } from './backoff';",
                    "import type { BackoffOptions } from './backoff';",
                ],
            ),
            [paired(1, 1), change(None, Some(2))]
        );
        // Block 2: three added lines around the pair: the first before it, two after it.
        assert_eq!(
            middle(
                &["  constructor(private readonly url: string) {"],
                &[
                    "  constructor(",
                    "    private readonly url: string,",
                    "    private readonly backoff: BackoffOptions = { baseMs: 500, maxMs: 30_000 },",
                    "  ) {",
                ],
            ),
            [
                change(None, Some(1)),
                paired(1, 2),
                change(None, Some(3)),
                change(None, Some(4))
            ]
        );
        // Block 3: the comment is added before the pair, the last removed line has no partner.
        assert_eq!(
            middle(
                &[
                    "    const delay = RECONNECT_DELAY_MS * (this.retries + 1);",
                    "    this.retries += 1;",
                ],
                &[
                    "    // Full jitter keeps a fleet of clients from reconnecting in lockstep.",
                    "    const delay = nextDelay(this.retries++, this.backoff);",
                ],
            ),
            [change(None, Some(1)), paired(1, 2), change(Some(2), None)]
        );
    }

    #[test]
    fn unpaired_lines_before_a_pair_share_rows_and_the_shorter_side_is_padded() {
        // Two removed lines and one added line come before the pair.
        let rows = middle(
            &["alpha one", "beta two", "let total = a + b;"],
            &["gamma", "let sum = a + b;"],
        );
        assert_eq!(
            rows,
            [
                change(Some(1), Some(1)),
                change(Some(2), None),
                paired(3, 2)
            ]
        );
    }

    #[test]
    fn blocks_without_pairs_are_the_engines_split_rows() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nX\nY\nZ\nd\n";
        let d = diff(old, new, Context::Lines(3));
        let layout = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert_eq!(layout.row_count(), d.split_row_count());
        for n in 0..d.split_row_count() {
            assert_eq!(
                layout.row(n),
                Some(from_split(d.split_row(n).unwrap())),
                "row {n}"
            );
        }
        assert_eq!(layout.row(d.split_row_count()), None);
    }

    fn from_split(row: SplitRow) -> AlignedSplitRow {
        match row {
            SplitRow::Header(h) => AlignedSplitRow::Header(h),
            SplitRow::Context { old, new } => AlignedSplitRow::Context { old, new },
            SplitRow::Change { old, new } => AlignedSplitRow::Change { old, new },
        }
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

    fn text(rng: &mut Rng, lines: u32, words: &[&str]) -> String {
        (0..lines)
            .map(|_| {
                let n = 1 + rng.next() % 5;
                (0..n)
                    .map(|_| words[(rng.next() as usize) % words.len()])
                    .collect::<Vec<_>>()
                    .join(" ")
                    + "\n"
            })
            .collect()
    }

    const CONTEXTS: [Context; 4] = [
        Context::Lines(0),
        Context::Lines(3),
        Context::WholeFile,
        Context::WholeFileWithHeaders,
    ];

    #[test]
    fn when_nothing_pairs_the_rows_are_the_engines_split_rows_in_every_context() {
        // Every word is unique to its line: no two lines share a word, so nothing is paired.
        let mut rng = Rng(11);
        for case in 0..100 {
            // The side is in every word, so no word is on both sides.
            let unique = |rng: &mut Rng, side: char, lines: u32| -> String {
                (0..lines)
                    .map(|i| format!("{side}a{} {side}b{}\n", i * 7 + rng.next() % 3, i))
                    .collect()
            };
            let (n, m) = (rng.next() % 40, rng.next() % 40);
            let (old, new) = (unique(&mut rng, 'o', n), unique(&mut rng, 'n', m));
            for context in CONTEXTS {
                let d = diff(&old, &new, context);
                let layout = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
                assert_eq!(
                    layout.row_count(),
                    d.split_row_count(),
                    "case {case} {context:?}"
                );
                for n in 0..d.split_row_count() {
                    assert_eq!(
                        layout.row(n),
                        Some(from_split(d.split_row(n).unwrap())),
                        "case {case} {context:?} row {n}"
                    );
                }
            }
        }
    }

    /// Each side replayed from the rows: every line once, in order.
    fn check_covers(d: &FileDiff, layout: &AlignedSplitLayout, what: &str) {
        let (mut old_at, mut new_at) = (0u32, 0u32);
        let old_line = |i: u32, old_at: &mut u32| {
            assert_eq!(
                i, *old_at,
                "{what}: old lines in order, none twice or missed"
            );
            *old_at += 1;
        };
        for n in 0..layout.row_count() {
            match layout.row(n).unwrap() {
                AlignedSplitRow::Header(h) => {
                    let hunk = &d.hunks()[h];
                    assert!(hunk.old_range().start >= old_at, "{what}");
                    old_at = hunk.old_range().start;
                    new_at = hunk.new_range().start;
                }
                AlignedSplitRow::Context { old, new } | AlignedSplitRow::Paired { old, new } => {
                    old_line(old, &mut old_at);
                    assert_eq!(new, new_at, "{what} row {n}");
                    new_at += 1;
                }
                AlignedSplitRow::Change { old, new } => {
                    if let Some(old) = old {
                        old_line(old, &mut old_at);
                    }
                    if let Some(new) = new {
                        assert_eq!(new, new_at, "{what} row {n}");
                        new_at += 1;
                    }
                }
            }
        }
        assert_eq!(layout.row(layout.row_count()), None);
    }

    #[test]
    fn the_left_column_is_the_old_file_and_the_right_column_the_new_one() {
        let words = ["let", "a", "b", "c", "x", "y", "(", ")"];
        let mut rng = Rng(5);
        for case in 0..200 {
            let (n, m) = (rng.next() % 40, rng.next() % 40);
            let (old, new) = (text(&mut rng, n, &words), text(&mut rng, m, &words));
            for context in CONTEXTS {
                let d = diff(&old, &new, context);
                let layout = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
                check_covers(&d, &layout, &format!("case {case} {context:?}"));
                // The same pairs as the inline layout has.
                let inline = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
                let pairs = (0..layout.row_count())
                    .filter(|&n| matches!(layout.row(n), Some(AlignedSplitRow::Paired { .. })))
                    .count() as u32;
                let inline_pairs = (0..inline.row_count())
                    .filter(|&n| {
                        matches!(inline.row(n), Some(crate::diff::InlineRow::Changed { .. }))
                    })
                    .count() as u32;
                assert_eq!(pairs, inline_pairs, "case {case} {context:?}");
            }
        }
    }

    #[test]
    fn a_megabyte_line_changed_is_one_plain_row() {
        let big = "x".repeat(1 << 20);
        let old = format!("a\n{big}\nz\n");
        let new = format!("a\n{big}y\nz\n");
        let d = diff(&old, &new, Context::Lines(3));
        let start = std::time::Instant::now();
        let layout = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
        assert_eq!(layout.row(2), Some(change(Some(1), Some(1))));
    }

    #[test]
    fn layouts_built_before_set_context_keep_the_rows_of_the_old_context() {
        // Documented on `FileDiff::set_context`: a stale layout is not wrong, just for the old
        // context, and reading it never panics; it must be rebuilt.
        let old: String = (1..=30).map(|i| format!("line {i}\n")).collect();
        let new = old
            .replacen("line 3\n", "x\n", 1)
            .replacen("line 28\n", "y\n", 1);
        let mut d = diff(&old, &new, Context::Lines(3));
        let aligned = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
        let inline = InlineLayout::new(&d, old.as_bytes(), new.as_bytes());
        let before = (rows(&aligned), aligned.row_count(), inline.row_count());
        d.set_context(Context::WholeFileWithHeaders);
        assert_eq!(
            (rows(&aligned), aligned.row_count(), inline.row_count()),
            before
        );
        assert_eq!(aligned.row(aligned.row_count()), None);
        // A rebuilt layout has the rows of the new context.
        let fresh = AlignedSplitLayout::new(&d, old.as_bytes(), new.as_bytes());
        assert!(fresh.row_count() > aligned.row_count());
        // The headers of both contexts are the same here, but `Header(h)` indices are the
        // caller's to refresh: with fewer hunks after the call, an old index is out of range.
        d.set_context(Context::WholeFile);
        assert_eq!(d.hunks().len(), 1);
        assert!(d.hunks().get(1).is_none());
    }

    #[test]
    fn the_layout_types_can_move_to_another_thread() {
        fn send<T: Send + 'static>() {}
        send::<AlignedSplitLayout>();
        send::<InlineLayout>();
        send::<FileDiff>();
        send::<WordDiff>();
        send::<crate::diff::BlockPairs>();
    }
}
