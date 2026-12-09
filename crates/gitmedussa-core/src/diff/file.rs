//! The line diff of one file: hunks, rows, line numbers and counts. See [`FileDiff`].

use std::fmt;
use std::ops::Range;

use gix_imara_diff::{Algorithm, Diff, InternedInput};

use super::lines::{check_buffer_len, Line, LineIndex};
use super::tokens::Tokens;
use super::DiffError;

/// The default number of context lines around a change, as in Git.
pub const DEFAULT_CONTEXT_LINES: u32 = 3;

/// How much unchanged text is shown around the changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// This many unchanged lines before and after each change; changes closer than twice this
    /// number are in one hunk (as in Git).
    Lines(u32),
    /// The whole file as one hunk.
    WholeFile,
    /// Every line of the file, with the hunk headers of the default 3-line context
    /// ([`DEFAULT_CONTEXT_LINES`]) kept where those hunks begin and the gaps between them
    /// filled with context rows. The rows are, in order: the context lines before a hunk, its
    /// header, the hunk, and after the last hunk the rest of the file. This is the "Whole file"
    /// view of the design mockup; the view should use it. Unlike [`Context::WholeFile`] (the
    /// whole file as a single hunk with a single header) the headers still say where the changes
    /// are. A file without changes has no header and is all context.
    WholeFileWithHeaders,
}

/// Above this many lines, old and new together, [`FileDiff::compute`] uses the Myers algorithm
/// instead of histogram (see [`DiffAlgorithm`]). At or below it nothing changes.
pub const HISTOGRAM_MAX_LINES: u64 = 100_000;

/// The line diff algorithm a [`FileDiff`] was computed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffAlgorithm {
    /// Histogram (`git diff --histogram`): the default.
    Histogram,
    /// Myers with the crate's heuristics, used above [`HISTOGRAM_MAX_LINES`].
    Myers,
}

/// Options of a diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffOptions {
    /// Context around changes (default: 3 lines).
    pub context: Context,
    /// Ignore all whitespace when comparing lines (`git diff -w`); see the module documentation.
    pub ignore_whitespace: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        DiffOptions {
            context: Context::Lines(DEFAULT_CONTEXT_LINES),
            ignore_whitespace: false,
        }
    }
}

/// Whether a file was added, deleted or changed, from which sides were present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    /// There is no old side.
    Added,
    /// There is no new side.
    Deleted,
    /// Both sides are present (an empty file is present), or both are absent.
    Modified,
}

/// Lines added and removed: the summary numbers of a file diff. Lines that differ only in
/// whitespace are not counted when whitespace is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffStats {
    /// Lines of the new side that are not in the old.
    pub added: u32,
    /// Lines of the old side that are not in the new.
    pub removed: u32,
}

/// A maximal run of changed lines: `old` lines of the old file replaced by `new` lines of the new
/// file. Either range may be empty (a pure addition or removal), not both. Indices are 0-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeBlock {
    old: Range<u32>,
    new: Range<u32>,
}

impl ChangeBlock {
    /// The removed lines: indices into the old file.
    pub fn removed(&self) -> Range<u32> {
        self.old.clone()
    }

    /// The added lines: indices into the new file.
    pub fn added(&self) -> Range<u32> {
        self.new.clone()
    }
}

/// The ranges of a hunk header, `@@ -a,b +c,d @@`: `a` and `c` are 1-based line numbers; when
/// a count is 0 the number is that of the line before the (empty) range, as in Git (an added
/// file is `-0,0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HunkHeader {
    /// First line of the hunk in the old file (1-based), or the line before an empty range.
    pub old_start: u32,
    /// Lines of the hunk in the old file (context and removed).
    pub old_count: u32,
    /// First line of the hunk in the new file (1-based), or the line before an empty range.
    pub new_start: u32,
    /// Lines of the hunk in the new file (context and added).
    pub new_count: u32,
}

impl fmt::Display for HunkHeader {
    /// `@@ -a,b +c,d @@` with both counts always written (Git leaves out a count of 1).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "@@ -{},{} +{},{} @@",
            self.old_start, self.old_count, self.new_start, self.new_count
        )
    }
}

/// One hunk: a header, the lines it covers and the change blocks inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    header: HunkHeader,
    old: Range<u32>,
    new: Range<u32>,
    blocks: Range<u32>,
}

impl Hunk {
    /// The ranges for the `@@ -a,b +c,d @@` line.
    pub fn header(&self) -> HunkHeader {
        self.header
    }

    /// The lines of the old file the hunk covers, context included (0-based).
    pub fn old_range(&self) -> Range<u32> {
        self.old.clone()
    }

    /// The lines of the new file the hunk covers, context included (0-based).
    pub fn new_range(&self) -> Range<u32> {
        self.new.clone()
    }
}

/// A row of the unified layout. Line indices are 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnifiedRow {
    /// The header of the hunk with this index in [`FileDiff::hunks`].
    Header(usize),
    /// An unchanged line, with its index in both files (under ignore-whitespace the bytes may
    /// differ; show the new one).
    Context {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// A removed line of the old file.
    Removed {
        /// Index in the old file.
        old: u32,
    },
    /// An added line of the new file.
    Added {
        /// Index in the new file.
        new: u32,
    },
}

/// A row of the split layout. Line indices are 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRow {
    /// The header of the hunk with this index in [`FileDiff::hunks`].
    Header(usize),
    /// An unchanged line, on both sides.
    Context {
        /// Index in the old file.
        old: u32,
        /// Index in the new file.
        new: u32,
    },
    /// A line of a change block: the removed line on the left and the added on the right; one
    /// side is `None` when the block has more lines on the other.
    Change {
        /// The removed line, as an index in the old file.
        old: Option<u32>,
        /// The added line, as an index in the new file.
        new: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// `old` is the hunk index.
    Header,
    Context,
    Change,
}

/// A run of consecutive rows of one kind. 28 bytes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) kind: Kind,
    pub(super) old: u32,
    pub(super) new: u32,
    pub(super) old_len: u32,
    pub(super) new_len: u32,
    /// Row number of the first row in the unified layout, and in the split layout.
    unified: u32,
    split: u32,
}

/// The diff of one file.
///
/// # What it computes
///
/// [`FileDiff::compute`] compares the old and the new content of a file, as bytes, line by line,
/// with the **histogram** algorithm (what Git users know as `git diff --histogram`; Myers above
/// [`HISTOGRAM_MAX_LINES`], see below; the
/// implementation is the `gix-imara-diff` crate's, the copy of `imara-diff` that gitoxide
/// maintains) followed by its indentation heuristic for where an ambiguous change block sits (the
/// same idea as Git's `--indent-heuristic`). The output is close to, but not always byte-identical
/// with, what `git diff --histogram` prints on ambiguous input.
///
/// # Very large files: Myers
///
/// Histogram is quadratic on some inputs (measured: 22 s for 1,000,000 lines per side with a
/// change every 40 lines; about 50 ms at 50,000 lines per side in release on an Apple Silicon
/// Mac), and a running diff cannot be interrupted. Above [`HISTOGRAM_MAX_LINES`] lines, old and
/// new together, the crate's **Myers** algorithm with its heuristics is used instead (a few
/// milliseconds on the same inputs); [`FileDiff::algorithm`] says which ran. Myers may place an
/// ambiguous change differently from histogram; at or below the threshold nothing changes. The
/// threshold is an assumption recorded for the maintainer.
///
/// Myers does not bound every input: both sides drawn at random from 16 repeated lines (a long
/// edit script) take about 130 ms at 50,000 lines a side, 1.2 s at 250,000 and 9 s at 1,000,000,
/// and histogram falls back to the same Myers on that input. Such files are over the line limit
/// unless the user forces them, and the details worker computes on a thread of its own.
///
/// # What it keeps
///
/// The result holds **no text**: the byte offset of each line (4 bytes per line and side), the
/// change blocks, the hunks and a compact table of row ranges. The caller keeps the two buffers
/// and passes them to the accessors that return bytes ([`FileDiff::old_line`] and friends), which
/// return slices of those buffers. Nothing is copied; a buffer that is not the one diffed gives
/// `None`, not a panic.
///
/// # Rows
///
/// The view shows a diff as rows. [`FileDiff::unified_row`] and [`FileDiff::split_row`] give row
/// `n` of the whole diff, hunk headers included, in time proportional to the logarithm of the
/// number of segments (a hunk header, a run of context lines or a change block each is one
/// segment): a binary search, then arithmetic. No row is materialised; a view that lays out only
/// the visible rows calls them for those rows only, and [`FileDiff::unified_row_count`] and
/// [`FileDiff::split_row_count`] give the totals in constant time.
///
/// - **Unified**: a header row per hunk; a context line is one row; a change block is its removed
///   lines, then its added lines.
/// - **Split**: a header row per hunk; a context line is one row; a change block is
///   `max(removed, added)` rows, the i-th removed line next to the i-th added line, the shorter
///   side padded.
/// - **Inline** (a removed line and the added line it is compared with in one row) needs the
///   pairing of removed and added lines and so has its own row table: see [`super::InlineLayout`].
///   The word-level changes of a pair are [`FileDiff::word_diff`].
///
/// [`FileDiff::set_context`] changes between the context modes (Hunks, Whole file) without
/// comparing the files again.
///
/// # Lines, endings and bytes
///
/// A line's comparable text includes its terminator: `a\r\n` and `a\n` are different lines (a
/// change), and so are `a` and `a\n` (a missing newline at the end of file), as in Git. A
/// [`Line`] gives the text without the terminator and the [`LineEnding`](super::LineEnding), so a
/// CRLF file does not show stray `\r` and the view can print "No newline at end of file" after a
/// line whose ending is [`LineEnding::None`](super::LineEnding::None). Content is bytes; nothing
/// assumes UTF-8.
///
/// # Ignoring whitespace
///
/// With [`DiffOptions::ignore_whitespace`] two lines are equal when they are equal after removing
/// **all** whitespace bytes (space, tab, `\n` and `\r`; vertical tab and form feed are not
/// whitespace to Git), the semantics of `git diff -w`.
/// This is an assumption the maintainer can change (Git also has `-b`, which only collapses runs
/// of whitespace, and `--ignore-space-at-eol`). The lines shown are still the real ones: a
/// context row carries the index of the line in both files, and their bytes may differ.
#[derive(Clone, Debug)]
pub struct FileDiff {
    status: FileStatus,
    old: LineIndex,
    new: LineIndex,
    blocks: Vec<ChangeBlock>,
    hunks: Vec<Hunk>,
    segments: Vec<Segment>,
    unified_rows: u32,
    split_rows: u32,
    stats: DiffStats,
    ignore_whitespace: bool,
    algorithm: DiffAlgorithm,
}

/// The hunks and the row table of one layout of a diff.
struct Layout {
    hunks: Vec<Hunk>,
    segments: Vec<Segment>,
    unified_rows: u32,
    split_rows: u32,
}

impl FileDiff {
    /// Diffs `old` against `new`. A missing side (`None`) is a file that does not exist (added or
    /// deleted); it has no lines, like an empty file, but [`FileDiff::status`] tells them apart.
    ///
    /// The diff does not check the size limit (see [`super::SizeLimit`]); a side longer than
    /// [`super::MAX_SIDE_BYTES`] is an error.
    pub fn compute(
        old: Option<&[u8]>,
        new: Option<&[u8]>,
        options: DiffOptions,
    ) -> Result<FileDiff, DiffError> {
        let (old_data, new_data) = (old.unwrap_or_default(), new.unwrap_or_default());
        FileDiff::check_sides(old_data.len(), new_data.len())?;
        let old_index = LineIndex::new(old_data)?;
        let new_index = LineIndex::new(new_data)?;
        let lines = u64::from(old_index.line_count()) + u64::from(new_index.line_count());
        let algorithm = if lines > HISTOGRAM_MAX_LINES {
            DiffAlgorithm::Myers
        } else {
            DiffAlgorithm::Histogram
        };
        let blocks = if options.ignore_whitespace {
            change_blocks::<true>(algorithm, old_data, &old_index, new_data, &new_index)
        } else {
            change_blocks::<false>(algorithm, old_data, &old_index, new_data, &new_index)
        };
        let status = match (old, new) {
            (None, Some(_)) => FileStatus::Added,
            (Some(_), None) => FileStatus::Deleted,
            _ => FileStatus::Modified,
        };
        Ok(FileDiff::assemble(
            status, old_index, new_index, blocks, options, algorithm,
        ))
    }

    pub(super) fn check_sides(old_len: usize, new_len: usize) -> Result<(), DiffError> {
        check_buffer_len(old_len)?;
        check_buffer_len(new_len)
    }

    fn assemble(
        status: FileStatus,
        old: LineIndex,
        new: LineIndex,
        blocks: Vec<ChangeBlock>,
        options: DiffOptions,
        algorithm: DiffAlgorithm,
    ) -> FileDiff {
        let stats = DiffStats {
            removed: blocks.iter().map(|b| b.old.len() as u32).sum(),
            added: blocks.iter().map(|b| b.new.len() as u32).sum(),
        };
        let layout = layout(&blocks, old.line_count(), new.line_count(), options.context);
        FileDiff {
            status,
            old,
            new,
            blocks,
            hunks: layout.hunks,
            segments: layout.segments,
            unified_rows: layout.unified_rows,
            split_rows: layout.split_rows,
            stats,
            ignore_whitespace: options.ignore_whitespace,
            algorithm,
        }
    }

    /// Lays the diff out again with another [`Context`], from the change blocks it already has:
    /// the files are not compared again and the line tables are kept. The view uses this for
    /// its Hunks / Whole file toggle. The result is the same as a fresh [`FileDiff::compute`]
    /// with that context.
    ///
    /// # What this makes stale
    ///
    /// Everything built from the old layout: an [`InlineLayout`](super::InlineLayout) or an
    /// [`AlignedSplitLayout`](super::AlignedSplitLayout) built earlier, and any `Header(h)`
    /// index or hunk taken from [`FileDiff::hunks`] before the call (the number of hunks can
    /// change; an old index may be out of range or name another hunk). A stale layout is not
    /// wrong, just for the old context: it keeps returning the rows it had, never panics (it
    /// does not read the diff after it is built), and its `Header(h)` and line indices no longer
    /// match [`FileDiff::hunks`]. Build the layouts again after the call. The change blocks,
    /// [`BlockPairs`](super::BlockPairs) and [`WordDiff`](super::WordDiff)s do not depend on the
    /// context and stay valid.
    pub fn set_context(&mut self, context: Context) {
        let layout = layout(
            &self.blocks,
            self.old.line_count(),
            self.new.line_count(),
            context,
        );
        self.hunks = layout.hunks;
        self.segments = layout.segments;
        self.unified_rows = layout.unified_rows;
        self.split_rows = layout.split_rows;
    }

    /// The row table, for layouts built on top of this one.
    pub(super) fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The algorithm the change blocks were computed with.
    pub fn algorithm(&self) -> DiffAlgorithm {
        self.algorithm
    }

    /// Whether the diff compares lines ignoring whitespace ([`DiffOptions::ignore_whitespace`]).
    pub fn ignore_whitespace(&self) -> bool {
        self.ignore_whitespace
    }

    /// Added, deleted or modified.
    pub fn status(&self) -> FileStatus {
        self.status
    }

    /// Lines added and removed.
    pub fn stats(&self) -> DiffStats {
        self.stats
    }

    /// Whether no line differs under the options used (whitespace-only changes are not
    /// differences when whitespace is ignored). The bytes may still differ.
    pub fn is_unchanged(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The number of lines of the old file.
    pub fn old_line_count(&self) -> u32 {
        self.old.line_count()
    }

    /// The number of lines of the new file.
    pub fn new_line_count(&self) -> u32 {
        self.new.line_count()
    }

    /// Whether the last line of the old file has no terminator ("No newline at end of file").
    pub fn old_ends_without_newline(&self) -> bool {
        self.old.ends_without_newline()
    }

    /// Whether the last line of the new file has no terminator.
    pub fn new_ends_without_newline(&self) -> bool {
        self.new.ends_without_newline()
    }

    /// Line `index` (0-based) of the old file, from the buffer that was diffed.
    pub fn old_line<'a>(&self, old: &'a [u8], index: u32) -> Option<Line<'a>> {
        self.old.line(old, index)
    }

    /// Line `index` (0-based) of the new file, from the buffer that was diffed.
    pub fn new_line<'a>(&self, new: &'a [u8], index: u32) -> Option<Line<'a>> {
        self.new.line(new, index)
    }

    /// The lines of the old file in `range` (0-based), in order.
    pub fn old_lines<'a>(
        &'a self,
        old: &'a [u8],
        range: Range<u32>,
    ) -> impl Iterator<Item = Line<'a>> {
        self.old.lines(old, range)
    }

    /// The lines of the new file in `range` (0-based), in order.
    pub fn new_lines<'a>(
        &'a self,
        new: &'a [u8],
        range: Range<u32>,
    ) -> impl Iterator<Item = Line<'a>> {
        self.new.lines(new, range)
    }

    /// The bytes of the old lines in `range` with their terminators, as one slice: a lossless
    /// way to get lines whatever their encoding.
    pub fn old_raw<'a>(&self, old: &'a [u8], range: Range<u32>) -> Option<&'a [u8]> {
        self.old.raw_range(old, range)
    }

    /// The bytes of the new lines in `range` with their terminators, as one slice.
    pub fn new_raw<'a>(&self, new: &'a [u8], range: Range<u32>) -> Option<&'a [u8]> {
        self.new.raw_range(new, range)
    }

    /// Every change block of the file, in order. For each, [`ChangeBlock::removed`] and
    /// [`ChangeBlock::added`] with [`FileDiff::old_lines`] and [`FileDiff::new_lines`] give the
    /// removed and added lines as byte slices.
    pub fn change_blocks(&self) -> &[ChangeBlock] {
        &self.blocks
    }

    /// The hunks, in order. Empty when nothing changed (except whole-file mode of a non-empty
    /// file, which is always one hunk).
    pub fn hunks(&self) -> &[Hunk] {
        &self.hunks
    }

    /// The change blocks inside `hunk`, a hunk of this diff.
    pub fn hunk_blocks(&self, hunk: &Hunk) -> &[ChangeBlock] {
        &self.blocks[hunk.blocks.start as usize..hunk.blocks.end as usize]
    }

    /// The number of rows of the unified layout, hunk headers included.
    pub fn unified_row_count(&self) -> u32 {
        self.unified_rows
    }

    /// The number of rows of the split layout, hunk headers included.
    pub fn split_row_count(&self) -> u32 {
        self.split_rows
    }

    /// Row `row` of the unified layout (see the [`FileDiff`] documentation for the cost), or
    /// `None` past the end.
    pub fn unified_row(&self, row: u32) -> Option<UnifiedRow> {
        let (seg, offset) = self.locate(row, self.unified_rows, |s| s.unified)?;
        Some(match seg.kind {
            Kind::Header => UnifiedRow::Header(seg.old as usize),
            Kind::Context => UnifiedRow::Context {
                old: seg.old + offset,
                new: seg.new + offset,
            },
            Kind::Change if offset < seg.old_len => UnifiedRow::Removed {
                old: seg.old + offset,
            },
            Kind::Change => UnifiedRow::Added {
                new: seg.new + (offset - seg.old_len),
            },
        })
    }

    /// Row `row` of the split layout, or `None` past the end.
    pub fn split_row(&self, row: u32) -> Option<SplitRow> {
        let (seg, offset) = self.locate(row, self.split_rows, |s| s.split)?;
        Some(match seg.kind {
            Kind::Header => SplitRow::Header(seg.old as usize),
            Kind::Context => SplitRow::Context {
                old: seg.old + offset,
                new: seg.new + offset,
            },
            Kind::Change => SplitRow::Change {
                old: (offset < seg.old_len).then(|| seg.old + offset),
                new: (offset < seg.new_len).then(|| seg.new + offset),
            },
        })
    }

    fn locate(
        &self,
        row: u32,
        total: u32,
        start: impl Fn(&Segment) -> u32,
    ) -> Option<(&Segment, u32)> {
        if row >= total {
            return None;
        }
        let after = self.segments.partition_point(|s| start(s) <= row);
        let seg = self.segments.get(after.checked_sub(1)?)?;
        Some((seg, row - start(seg)))
    }
}

/// The context lines of a layout that has hunks around its changes.
fn hunk_context(context: Context) -> u32 {
    match context {
        Context::Lines(lines) => lines,
        Context::WholeFile | Context::WholeFileWithHeaders => DEFAULT_CONTEXT_LINES,
    }
}

/// Groups the change blocks into hunks and builds the table of row ranges for `context`.
fn layout(blocks: &[ChangeBlock], old_total: u32, new_total: u32, context: Context) -> Layout {
    // Group the blocks into hunks: Git starts a new hunk when more than twice the context
    // lies between two changes.
    let mut groups: Vec<Range<usize>> = Vec::new();
    match context {
        Context::WholeFile => {
            if old_total > 0 || new_total > 0 {
                groups.push(0..blocks.len());
            }
        }
        Context::Lines(_) | Context::WholeFileWithHeaders => {
            let lines = hunk_context(context);
            let mut start = 0;
            for i in 1..blocks.len() {
                let gap = blocks[i].old.start - blocks[i - 1].old.end;
                if u64::from(gap) > 2 * u64::from(lines) {
                    groups.push(start..i);
                    start = i;
                }
            }
            if !blocks.is_empty() {
                groups.push(start..blocks.len());
            }
        }
    }
    let cap = match context {
        Context::WholeFile => u32::MAX,
        _ => hunk_context(context),
    };
    let fill = context == Context::WholeFileWithHeaders;

    let mut hunks = Vec::with_capacity(groups.len());
    let (mut old_cursor, mut new_cursor) = (0u32, 0u32);
    let mut segments = Vec::with_capacity(blocks.len() * 2 + groups.len() * 2);
    let (mut unified, mut split) = (0u32, 0u32);
    let mut push = |segments: &mut Vec<Segment>, kind, old, new, old_len, new_len| {
        segments.push(Segment {
            kind,
            old,
            new,
            old_len,
            new_len,
            unified,
            split,
        });
        let (u, s) = match kind {
            Kind::Header => (1, 1),
            Kind::Context => (old_len, old_len),
            Kind::Change => (old_len + new_len, old_len.max(new_len)),
        };
        unified += u;
        split += s;
    };

    for (index, group) in groups.into_iter().enumerate() {
        let group_blocks = &blocks[group.clone()];
        let (before, after) = match (group_blocks.first(), group_blocks.last()) {
            (Some(first), Some(last)) => (
                first.old.start.min(cap),
                (old_total - last.old.end).min(cap),
            ),
            // Whole file, nothing changed: all context.
            _ => (0, old_total),
        };
        let (old_from, new_from) = match group_blocks.first() {
            Some(first) => (first.old.start - before, first.new.start - before),
            None => (0, 0),
        };
        let (old_to, new_to) = match group_blocks.last() {
            Some(last) => (last.old.end + after, last.new.end + after),
            None => (old_total, new_total),
        };
        let header = HunkHeader {
            old_start: if old_to == old_from {
                old_from
            } else {
                old_from + 1
            },
            old_count: old_to - old_from,
            new_start: if new_to == new_from {
                new_from
            } else {
                new_from + 1
            },
            new_count: new_to - new_from,
        };
        hunks.push(Hunk {
            header,
            old: old_from..old_to,
            new: new_from..new_to,
            blocks: group.start as u32..group.end as u32,
        });
        if fill && old_from > old_cursor {
            let len = old_from - old_cursor;
            push(
                &mut segments,
                Kind::Context,
                old_cursor,
                new_cursor,
                len,
                len,
            );
        }
        push(&mut segments, Kind::Header, index as u32, 0, 0, 0);
        let (mut old_at, mut new_at) = (old_from, new_from);
        for block in group_blocks {
            if block.old.start > old_at {
                let len = block.old.start - old_at;
                push(&mut segments, Kind::Context, old_at, new_at, len, len);
            }
            push(
                &mut segments,
                Kind::Change,
                block.old.start,
                block.new.start,
                block.old.len() as u32,
                block.new.len() as u32,
            );
            (old_at, new_at) = (block.old.end, block.new.end);
        }
        if old_to > old_at {
            let len = old_to - old_at;
            push(&mut segments, Kind::Context, old_at, new_at, len, len);
        }
        (old_cursor, new_cursor) = (old_to, new_to);
    }
    // `WholeFileWithHeaders`: the rest of the file after the last hunk, or all of a file
    // without changes.
    if fill && old_cursor < old_total {
        let len = old_total - old_cursor;
        push(
            &mut segments,
            Kind::Context,
            old_cursor,
            new_cursor,
            len,
            len,
        );
    }

    Layout {
        hunks,
        segments,
        unified_rows: unified,
        split_rows: split,
    }
}

/// Runs the line diff with `algorithm` and returns its change blocks.
fn change_blocks<const IGNORE_WS: bool>(
    algorithm: DiffAlgorithm,
    old: &[u8],
    old_index: &LineIndex,
    new: &[u8],
    new_index: &LineIndex,
) -> Vec<ChangeBlock> {
    let input = InternedInput::new(
        Tokens::<IGNORE_WS>::new(old, old_index.starts()),
        Tokens::<IGNORE_WS>::new(new, new_index.starts()),
    );
    let algorithm = match algorithm {
        DiffAlgorithm::Histogram => Algorithm::Histogram,
        DiffAlgorithm::Myers => Algorithm::Myers,
    };
    let mut diff = Diff::compute(algorithm, &input);
    diff.postprocess_lines(&input);
    diff.hunks()
        .map(|h| ChangeBlock {
            old: h.before,
            new: h.after,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    include!("file_tests.rs");
}
