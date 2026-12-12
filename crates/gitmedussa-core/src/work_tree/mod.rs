//! The uncommitted state of a repository, read without running any program the repository
//! names and without writing to it.
//!
//! - [`read_status`]: staged, unstaged and untracked entries, exact counts, conflicts, and the
//!   operation in progress, from one `git status` run, a typed run of the Git engine that
//!   switches every filter off.
//! - [`work_tree_diff`]: the diff of one file of that status (staged, unstaged or untracked), in
//!   the same model as a commit's file diff ([`DiffOutcome`](crate::DiffOutcome)). Git does not
//!   print it: gitMedussa reads the index blob through the [`ObjectReader`](crate::ObjectReader)
//!   and the file from disk itself, and converts line endings as Git would.
//! - [`untracked_files`]: the files inside one untracked folder, on demand, with a limit.
//! - [`ignored_folders`]: the folders Git ignores as a whole, for the file watcher.
//!
//! # What runs
//!
//! Only `git status`, `git ls-files` (both through the working-tree builder, which switches every
//! filter off and stays out of submodules), `git config` (to list filter drivers, `core.autocrlf`
//! and `core.ignoreCase`, and in rare cases to ask Git for `core.ignoreCase` alone), `git
//! check-attr` (to read attributes) and the object reader. None of them starts a program named by
//! the repository, and all of them run with `GIT_OPTIONAL_LOCKS=0`, so the index is never written
//! back.
//!
//! # Files with a filter
//!
//! A file whose `filter` attribute names a driver with a clean or process command (Git LFS, for
//! example) cannot be compared exactly without that program. Such a file is listed when Git can
//! tell without the filter that it changed (its size, mode or type changed, it was deleted, or
//! the index holds the empty blob and the file is not empty), and is left out when only the
//! content could tell ([`WorkTreeStatus::filtered_unknown`] counts
//! those). Its diff is [`WorkTreeDiff::UsesFilter`].

pub(crate) mod attrs;
mod diff;
pub(crate) mod disk;
mod eol;
mod folder;
mod ignored;
mod operation;
mod status;

pub(crate) use diff::uses_encoding;
pub use diff::{work_tree_diff, WorkTreeDiff, WorkTreeFileRequest, WorkTreeSide};
pub use folder::{untracked_files, UntrackedFolder};
pub use ignored::{ignored_folders, IgnoredFolders, MAX_IGNORED_FOLDERS};
pub use operation::Operation;
pub use status::{
    read_status, Conflict, StatusChange, StatusCounts, StatusEntry, UntrackedEntry, WorkTreeStatus,
};
