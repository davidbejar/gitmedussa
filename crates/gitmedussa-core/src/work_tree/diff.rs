//! The diff of one file of the work tree: staged, unstaged or untracked.

use crate::details::DiffOutcome;
use crate::git::{ObjectReader, Repository};
use crate::oid::ObjectId;

use super::status::StatusEntry;

/// Which list a file to diff comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkTreeSide {
    /// The index against `HEAD`: two blobs.
    Staged,
    /// The file on disk against the index (for a conflict, against "ours").
    Unstaged,
    /// A file Git does not track: all of it is added.
    Untracked,
}

/// "Diff this file of the work tree". Make it from a status entry with
/// [`WorkTreeFileRequest::staged`], [`WorkTreeFileRequest::unstaged`] or
/// [`WorkTreeFileRequest::untracked`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkTreeFileRequest {
    /// Which list the file is in.
    pub side: WorkTreeSide,
    /// The path, bytes as Git has them, relative to the top of the work tree.
    pub path: Box<[u8]>,
    /// The blob on the old side (`HEAD` for staged, the index or "ours" for unstaged); `None`
    /// when there is none.
    pub old_blob: Option<ObjectId>,
    /// The mode on the old side; 0 when there is none.
    pub old_mode: u32,
    /// The blob on the new side of a staged file; `None` otherwise (the new side of an unstaged
    /// or untracked file is the file on disk).
    pub new_blob: Option<ObjectId>,
    /// The mode on the new side; 0 when there is none (deleted).
    pub new_mode: u32,
    /// Compare lines ignoring whitespace (`git diff -w`).
    pub ignore_whitespace: bool,
    /// "Load anyway": skip the size and line limits.
    pub force: bool,
}

impl WorkTreeFileRequest {
    /// The staged diff of `entry` (from [`WorkTreeStatus::staged`](super::WorkTreeStatus::staged)).
    pub fn staged(entry: &StatusEntry<'_>) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Staged,
            path: entry.path().into(),
            old_blob: entry.old_blob(),
            old_mode: entry.old_mode(),
            new_blob: entry.new_blob(),
            new_mode: entry.new_mode(),
            ignore_whitespace: false,
            force: false,
        }
    }

    /// The unstaged diff of `entry` (from
    /// [`WorkTreeStatus::unstaged`](super::WorkTreeStatus::unstaged)).
    pub fn unstaged(entry: &StatusEntry<'_>) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Unstaged,
            path: entry.path().into(),
            old_blob: entry.old_blob(),
            old_mode: entry.old_mode(),
            new_blob: None,
            new_mode: entry.new_mode(),
            ignore_whitespace: false,
            force: false,
        }
    }

    /// An untracked file (not a folder: list a folder with
    /// [`untracked_files`](super::untracked_files)).
    pub fn untracked(path: &[u8]) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Untracked,
            path: path.into(),
            old_blob: None,
            old_mode: 0,
            new_blob: None,
            new_mode: 0o100644,
            ignore_whitespace: false,
            force: false,
        }
    }
}

/// What a working-tree diff ends with.
#[derive(Debug)]
pub enum WorkTreeDiff {
    /// A diff in the model of a commit's file diff, with the same limits and "too large" rule.
    Diff(DiffOutcome),
    /// The file's `filter` attribute names a filter driver with a clean or process program (Git
    /// LFS, for example): the file cannot be compared without running it, so it is not. The
    /// diff area says the diff is not available because the file uses a filter.
    UsesFilter,
    /// The file's `working-tree-encoding` attribute asks Git to convert it from another
    /// encoding; gitMedussa does not convert it, so it shows no diff.
    UsesEncoding,
    /// The repository has no work tree gitMedussa reads (see
    /// [`Repository::readable_work_tree`]).
    NoWorkTree,
}

/// The diff of one file of the work tree.
pub fn work_tree_diff(
    _repo: &Repository,
    _reader: &mut ObjectReader,
    _request: &WorkTreeFileRequest,
) -> WorkTreeDiff {
    WorkTreeDiff::NoWorkTree
}
