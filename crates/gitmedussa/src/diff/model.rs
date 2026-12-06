//! What the pipeline hands to the diff view: one [`DiffDocument`] for one file, in whichever state
//! it is in. Plain data: the view runs no `git`, reads no file and computes no diff.

use gitmedussa_core::diff::{
    Context, DiffError, DiffOptions, DiffStats, Exceeded, FileDiff, Md5Digest, SizeLimit,
};
use gitmedussa_core::ObjectId;
use gpui::SharedString;
use std::sync::Arc;

/// One side of a file's change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The file before the change.
    Old,
    /// The file after the change.
    New,
}

/// What happened to the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeStatus {
    /// A new file.
    Added,
    /// Changed content.
    Modified,
    /// A removed file.
    Deleted,
    /// Moved to another path.
    Renamed,
    /// Copied from another path.
    Copied,
    /// Became a file of another type (a file and a symbolic link, for example).
    TypeChanged,
}

impl ChangeStatus {
    /// The word for the status pill and the tooltip.
    pub fn label(self) -> &'static str {
        match self {
            ChangeStatus::Added => "Added",
            ChangeStatus::Modified => "Modified",
            ChangeStatus::Deleted => "Deleted",
            ChangeStatus::Renamed => "Renamed",
            ChangeStatus::Copied => "Copied",
            ChangeStatus::TypeChanged => "Type changed",
        }
    }
}

/// Where a diff comes from: what decides whether the write controls (Stage, Discard, the hunk and
/// line controls) are shown. There is nothing to stage or discard in a commit that is already made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffSource {
    /// A change that is already committed: no write controls.
    #[default]
    Committed,
    /// Uncommitted changes in the working tree or the index: the write controls are shown.
    Uncommitted,
}

/// The facts of the header: which file, and what happened to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffHeader {
    /// The path of the file (the new path of a rename), relative to the repository.
    pub path: SharedString,
    /// Where a renamed or copied file came from.
    pub old_path: Option<SharedString>,
    /// What happened to the file.
    pub status: ChangeStatus,
    /// Lines added and removed; `None` when they are not known or mean nothing (a binary file,
    /// while loading).
    pub stats: Option<DiffStats>,
    /// Whether the change is committed or not; the write controls show only for uncommitted ones.
    pub source: DiffSource,
}

impl DiffHeader {
    /// A header with no old path and no line counts.
    pub fn new(path: impl Into<SharedString>, status: ChangeStatus) -> DiffHeader {
        DiffHeader {
            path: path.into(),
            old_path: None,
            status,
            stats: None,
            source: DiffSource::Committed,
        }
    }

    /// The same header for a change that is not committed yet.
    pub fn uncommitted(mut self) -> DiffHeader {
        self.source = DiffSource::Uncommitted;
        self
    }

    /// Whether the write controls are shown with this header.
    pub fn has_write_controls(&self) -> bool {
        self.source == DiffSource::Uncommitted
    }

    /// The same header with the path the file came from.
    pub fn with_old_path(mut self, old_path: impl Into<SharedString>) -> DiffHeader {
        self.old_path = Some(old_path.into());
        self
    }

    /// The same header with line counts.
    pub fn with_stats(mut self, stats: DiffStats) -> DiffHeader {
        self.stats = Some(stats);
        self
    }
}

/// A line diff with the text it is a diff of. The two buffers are shared (cloning is cheap), and
/// no text is copied into the view: rows are ranges of these buffers.
///
/// The buffers are `Arc<Vec<u8>>` and not `Arc<[u8]>` because `Arc<[u8]>::from(vec)` copies the
/// bytes, and the file contents arrive from the object reader as a `Vec<u8>`. A side that does not
/// exist (an added or a deleted file) is an empty buffer.
#[derive(Clone, Debug)]
pub struct TextDiff {
    old: Arc<Vec<u8>>,
    new: Arc<Vec<u8>>,
    diff: Arc<FileDiff>,
    options: DiffOptions,
}

impl TextDiff {
    /// `diff` must have been computed from exactly `old` and `new` (a foreign buffer shows blank
    /// rows, never a panic), with `options`.
    pub fn new(
        old: Arc<Vec<u8>>,
        new: Arc<Vec<u8>>,
        diff: Arc<FileDiff>,
        options: DiffOptions,
    ) -> TextDiff {
        TextDiff {
            old,
            new,
            diff,
            options,
        }
    }

    /// Diffs `old` against `new` with `options` and keeps both. For the pipeline (which would do
    /// it on a background thread) and for tests; `old` and `new` are `None` for a side that does
    /// not exist.
    pub fn compute(
        old: Option<Vec<u8>>,
        new: Option<Vec<u8>>,
        options: DiffOptions,
    ) -> Result<TextDiff, DiffError> {
        let diff = FileDiff::compute(old.as_deref(), new.as_deref(), options)?;
        Ok(TextDiff::new(
            Arc::new(old.unwrap_or_default()),
            Arc::new(new.unwrap_or_default()),
            Arc::new(diff),
            options,
        ))
    }

    /// The old file's bytes.
    pub fn old(&self) -> &[u8] {
        &self.old
    }

    /// The new file's bytes.
    pub fn new_bytes(&self) -> &[u8] {
        &self.new
    }

    /// The line diff.
    pub fn diff(&self) -> &FileDiff {
        &self.diff
    }

    /// The options the diff was computed with.
    pub fn options(&self) -> DiffOptions {
        self.options
    }

    /// The same text with another amount of context: no new diff is computed, only the row
    /// table ([`FileDiff::set_context`], a few microseconds) and a copy of the line tables.
    /// Layouts built on the old context are stale: build them again.
    pub fn with_context(&self, context: Context) -> TextDiff {
        let mut diff = (*self.diff).clone();
        diff.set_context(context);
        TextDiff {
            old: Arc::clone(&self.old),
            new: Arc::clone(&self.new),
            diff: Arc::new(diff),
            options: DiffOptions {
                context,
                ..self.options
            },
        }
    }

    /// The old file's buffer, shared.
    pub fn old_shared(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.old)
    }

    /// The new file's buffer, shared.
    pub fn new_shared(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.new)
    }

    /// The line diff, shared.
    pub fn diff_shared(&self) -> Arc<FileDiff> {
        Arc::clone(&self.diff)
    }
}

/// The MD5 of one side of a binary file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Md5State {
    /// Not asked for yet: the view shows a "Compute MD5" button.
    NotComputed,
    /// Being computed.
    Computing,
    /// Done.
    Digest(Md5Digest),
    /// It could not be computed; the text says why.
    Failed(SharedString),
}

/// One existing side of a binary file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinarySide {
    /// Its size in bytes.
    pub size: u64,
    /// The Git id of its blob, when it has one (a file in the work tree that is not staged has
    /// none yet).
    pub blob: Option<ObjectId>,
    /// Its MD5, once asked for.
    pub md5: Md5State,
}

/// A binary file: sizes and ids, no content. A side that does not exist is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryDiff {
    /// Before the change.
    pub old: Option<BinarySide>,
    /// After the change.
    pub new: Option<BinarySide>,
}

impl BinaryDiff {
    /// The side `side`, if it exists.
    pub fn side(&self, side: Side) -> Option<&BinarySide> {
        match side {
            Side::Old => self.old.as_ref(),
            Side::New => self.new.as_ref(),
        }
    }

    /// Sets the MD5 state of `side`; false when that side does not exist.
    pub fn set_md5(&mut self, side: Side, state: Md5State) -> bool {
        let slot = match side {
            Side::Old => self.old.as_mut(),
            Side::New => self.new.as_mut(),
        };
        match slot {
            Some(side) => {
                side.md5 = state;
                true
            }
            None => false,
        }
    }
}

/// A file too large to diff without the user's say: nothing was read of it beyond what these
/// numbers needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooLargeDiff {
    /// Size of the old side, if it exists and is known.
    pub old_size: Option<u64>,
    /// Size of the new side, if it exists and is known.
    pub new_size: Option<u64>,
    /// Lines of the old side, when they were counted.
    pub old_lines: Option<u64>,
    /// Lines of the new side, when they were counted.
    pub new_lines: Option<u64>,
    /// The limit that was applied.
    pub limit: SizeLimit,
    /// Which limit was passed.
    pub exceeded: Exceeded,
    /// Lines of both sides together, when they were counted and the sides were not (the
    /// pipeline counts the two files as one).
    pub lines: Option<u64>,
    /// Whether "Load anyway" can help: `false` when the file is beyond what can be compared even
    /// when asked, and the panel has no button then.
    pub forcible: bool,
}

/// A change of a submodule: the commit it points at, before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmoduleDiff {
    /// The commit before; `None` for a submodule that was added.
    pub old: Option<ObjectId>,
    /// The commit after; `None` for a submodule that was removed.
    pub new: Option<ObjectId>,
}

/// Why a file has a change but no content difference to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnchangedReason {
    /// Only the file mode changed (for example the executable bit): the modes as Git writes them,
    /// such as `100644`.
    ModeChanged {
        /// The mode before.
        old: SharedString,
        /// The mode after.
        new: SharedString,
    },
    /// A pure rename: same content at another path.
    Renamed,
    /// The same content on both sides, and nothing else to say about it.
    Same,
    /// The contents differ only in whitespace, and whitespace is ignored. `mode` is the mode
    /// change (before, after) when there is one too.
    Whitespace {
        /// The modes before and after, as Git writes them, when they differ.
        mode: Option<(SharedString, SharedString)>,
    },
}

impl UnchangedReason {
    /// Whether the reason depends on the "ignore whitespace" choice (the switch must stay
    /// reachable).
    pub fn is_whitespace(&self) -> bool {
        matches!(self, UnchangedReason::Whitespace { .. })
    }
}

/// What the view shows below the header.
#[derive(Clone, Debug)]
pub enum DiffBody {
    /// The pipeline is working on it.
    Loading,
    /// A line diff.
    Text(TextDiff),
    /// A binary file.
    Binary(BinaryDiff),
    /// Too large to load unasked.
    TooLarge(TooLargeDiff),
    /// A submodule's commit changed.
    Submodule(SubmoduleDiff),
    /// A change with no content to show.
    Unchanged(UnchangedReason),
    /// It could not be produced; the text says why.
    Error(SharedString),
    /// The file's contents are not in the repository (a shallow or partial clone): said quietly.
    Missing,
    /// There is no diff to show for a reason that is not an error, said quietly: a working file
    /// that needs a program the repository names (a filter or a custom encoding), for example.
    /// The text says why.
    Unavailable(SharedString),
}

/// The diff of one file, in the state it is in. The pipeline builds one and sets it on the view.
#[derive(Clone, Debug)]
pub struct DiffDocument {
    /// The file and what happened to it.
    pub header: DiffHeader,
    /// What there is to show.
    pub body: DiffBody,
}

impl DiffDocument {
    /// A document from its two parts.
    pub fn new(header: DiffHeader, body: DiffBody) -> DiffDocument {
        DiffDocument { header, body }
    }

    /// A document that says the diff is being prepared.
    pub fn loading(header: DiffHeader) -> DiffDocument {
        DiffDocument::new(header, DiffBody::Loading)
    }

    /// A text diff; the header's line counts are the diff's when it has none.
    pub fn text(mut header: DiffHeader, text: TextDiff) -> DiffDocument {
        if header.stats.is_none() {
            header.stats = Some(text.diff().stats());
        }
        DiffDocument::new(header, DiffBody::Text(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_diff(old: &str, new: &str) -> TextDiff {
        let options = DiffOptions {
            context: Context::Lines(3),
            ignore_whitespace: false,
        };
        let diff = FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), options).unwrap();
        TextDiff::new(
            Arc::new(old.as_bytes().to_vec()),
            Arc::new(new.as_bytes().to_vec()),
            Arc::new(diff),
            options,
        )
    }

    #[test]
    fn another_context_is_a_new_row_table_over_the_same_text() {
        let old: String = (1..=40).map(|i| format!("line {i}\n")).collect();
        let new = old.replace("line 20\n", "twenty\n");
        let text = text_diff(&old, &new);
        let whole = text.with_context(Context::WholeFileWithHeaders);
        assert_eq!(whole.options().context, Context::WholeFileWithHeaders);
        assert_eq!(text.options().context, Context::Lines(3));
        assert!(whole.diff().unified_row_count() > text.diff().unified_row_count());
        assert_eq!(whole.diff().unified_row_count(), 40 + 1 + 1 + 1 - 1);
        // The text is shared, not copied.
        assert!(Arc::ptr_eq(&text.old_shared(), &whole.old_shared()));
        assert!(Arc::ptr_eq(&text.new_shared(), &whole.new_shared()));
        // And back.
        let back = whole.with_context(Context::Lines(3));
        assert_eq!(
            back.diff().unified_row_count(),
            text.diff().unified_row_count()
        );
    }

    #[test]
    fn a_text_document_takes_its_line_counts_from_the_diff() {
        let doc = DiffDocument::text(
            DiffHeader::new("a.txt", ChangeStatus::Modified),
            text_diff("a\nb\n", "a\nc\nd\n"),
        );
        assert_eq!(
            doc.header.stats,
            Some(DiffStats {
                added: 2,
                removed: 1
            })
        );
    }

    #[test]
    fn a_header_keeps_the_line_counts_it_was_given() {
        let header = DiffHeader::new("a.txt", ChangeStatus::Modified).with_stats(DiffStats {
            added: 9,
            removed: 9,
        });
        let doc = DiffDocument::text(header, text_diff("a\n", "b\n"));
        assert_eq!(
            doc.header.stats,
            Some(DiffStats {
                added: 9,
                removed: 9
            })
        );
    }

    #[test]
    fn the_md5_of_a_side_that_exists_can_be_set_and_of_one_that_does_not_cannot() {
        let mut binary = BinaryDiff {
            old: None,
            new: Some(BinarySide {
                size: 10,
                blob: None,
                md5: Md5State::NotComputed,
            }),
        };
        assert!(!binary.set_md5(Side::Old, Md5State::Computing));
        assert!(binary.set_md5(Side::New, Md5State::Computing));
        assert_eq!(binary.side(Side::New).unwrap().md5, Md5State::Computing);
        assert!(binary.side(Side::Old).is_none());
    }

    #[test]
    fn statuses_have_words() {
        assert_eq!(ChangeStatus::Renamed.label(), "Renamed");
        assert_eq!(ChangeStatus::TypeChanged.label(), "Type changed");
    }
}
