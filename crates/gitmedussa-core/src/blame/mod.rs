//! Blame: who last changed each line of a file, from `git blame --incremental`.
//!
//! This is the data side only. Pieces, in the order a view uses them:
//!
//! 1. [`blame_file_at`] (a file at a commit) or [`blame_file_on_disk`] (the file on disk) gives
//!    the text to show, or the reason there is none: binary, too large (with "Load anyway"), a
//!    folder, a submodule, not there. The text carries its number of lines, [`FileText::lines`],
//!    which is what the blame will cover. The rules are the diff view's (see below).
//! 2. [`BlameModel::new`] with that number, then [`BlameRun::start`]: a typed `git blame
//!    --incremental` run. [`BlameRun::read`] reads it on the calling thread (call it off the
//!    UI thread) and hands over [`BlameBatch`]es as the bytes arrive; the view applies each to
//!    the model with [`BlameModel::apply`] and reads the model while it fills.
//! 3. Stopping: [`BlameRun::canceller`] gives a [`BlameCancel`] that kills `git` and everything
//!    it started from any thread; the read then returns [`Error::Cancelled`](crate::Error).
//!    Dropping the run before or after a read kills `git` too.
//!
//! # The run
//!
//! ```text
//! git -c blame.showRoot=false blame --incremental --no-textconv --diff-algorithm=myers
//!     --indent-heuristic --no-ignore-revs-file [-M] [-C] <commit> -- <path>
//! git --literal-pathspecs ... the same without <commit>        (the file on disk)
//! ```
//!
//! The options are fixed by the engine (`git/run.rs`): the user's `blame.*` and `diff.*`
//! settings that change which commit a line is blamed on do not apply, and no `textconv`
//! program runs. `-M` is "detect moved lines" (within the file), `-C` is "detect copied lines"
//! (from other files changed in the same commit); both are off unless asked. Git's `-C`
//! includes the work of `-M`, so with only copied lines asked for, moves are found as well.
//! A file is followed across renames by Git itself; each entry carries the name the file had in
//! the blamed commit.
//!
//! # The file on disk
//!
//! [`BlameSource::WorkTree`] blames the file as it is on disk against `HEAD`: lines that are in
//! no commit (changed in the work tree or staged, as the index is not read) are
//! [`Attribution::NotCommitted`]. It needs a work tree that gitMedussa may read
//! ([`Repository::readable_work_tree`](crate::Repository)) and runs with every filter driver
//! switched off, so a file that a filter converts is refused by [`blame_file_on_disk`] as the
//! diff refuses it. The file may change between reading its text and the blame; the model then
//! refuses an entry that does not fit, or [`BlameRun::read_into`] reports lines left
//! unattributed.
//!
//! # What is not the same as the graph
//!
//! Git applies the `.mailmap` of the repository to blame's names, whatever `log.mailmap` says,
//! and the engine cannot switch it off for blame. The gutter can show a mailmapped name where
//! the graph shows the recorded one.
//!
//! # The diff view's rules for the text
//!
//! "Too large" is the diff's: more than 5 MiB or 20,000 lines unless forced, and past 1 GiB or
//! 500,000 lines never. A file is binary when a NUL byte is in its first 8,000 bytes, as Git
//! has it, not when it has any NUL byte anywhere. Lines are counted as the diff counts them: a
//! line ends after `\n`, a `\r` before it belongs to the end, a last line without an end counts,
//! an empty file has none; Git blame counts the same way.

mod file;
mod model;
mod parser;
mod run;

pub use file::{blame_file_at, blame_file_on_disk, path_at, BlameFile, FileText, PathAt};
pub use model::{BlameModel, BlamedCommit, GutterRun, LineBlame, PreviousFile};
pub use parser::{
    unquote, Attribution, Author, BlameBatch, CommitInfo, Entry, IncrementalParser, Origin,
    Previous, MAX_AUTHOR_BYTES, MAX_LINE_BYTES, MAX_SUMMARY_BYTES,
};
pub use run::{BlameCancel, BlameOptions, BlameRun, BlameSource};
