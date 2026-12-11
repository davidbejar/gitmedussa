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
//! [`BlameSource::WorkTree`] blames the file as it is on disk, as a change on top of `HEAD`:
//! lines that are in no commit (changed in the work tree, or staged: Git does read the index to
//! find the path and its mode, but blames the file on disk, so staged and unstaged lines are
//! both not committed) are [`Attribution::NotCommitted`]. It needs a work tree that gitMedussa
//! may read ([`Repository::readable_work_tree`](crate::Repository)).
//!
//! **During a merge** Git adds `MERGE_HEAD` as a parent of the file on disk. Lines that came
//! from the merged branch are then blamed on their commits, not "not committed yet", and in a
//! conflicted file the lines of both sides keep their commits while the conflict markers are
//! not committed. It is Git's behaviour and is not changed here (a test pins it). A file that is
//! new on the merged branch is not in `HEAD`, so [`blame_file_on_disk`] says
//! [`BlameFile::NotInHead`] for it although Git would blame it: the conservative answer.
//!
//! **What is checked before a run starts.** [`BlameRun::start`] with `WorkTree` and
//! [`blame_file_on_disk`] make the same checks, so a run cannot start for a path the disk check
//! refuses: the path must be a regular file, or a link, inside the work tree, with no link to
//! another folder on the way (`NotOnDisk`); no filter driver that converts on the way in (a
//! clean or a process filter: `UsesFilter`; a driver with only a smudge command does not count)
//! and no `working-tree-encoding` (`UsesEncoding`). The run itself has every filter driver
//! switched off. [`blame_file_on_disk`] also says [`BlameFile::NotInHead`] for a path that is
//! not a file of `HEAD` (untracked, new in the index only, or no commit yet), so the view has
//! one answer before any run starts. [`FileText::link`] is true for a symbolic link, whose text
//! is the path it points to. The file may change between reading its text and the blame; the
//! model then refuses an entry that does not fit, or [`BlameRun::read_into`] reports lines left
//! unattributed.
//!
//! # Paths
//!
//! A path is the name of one file in Git's form (`/` between the parts, bytes as they are). It
//! is refused when empty, with a NUL, with an empty, `.` or `..` part, and on Windows with a
//! backslash or a colon. On Windows, so a tree entry whose name holds a colon or a backslash
//! (possible in a repository made elsewhere) is answered `Absent` by [`path_at`].
//!
//! # Memory and cost
//!
//! The model is about 47 bytes per line for the 13,462-line file of the tests (see
//! [`BlameModel`]); the parser holds tables of the commits, authors, names and origins it has
//! seen until the run ends, which come on top while the run lasts. [`BlameModel::gutter_run`] is
//! a search among the runs, logarithmic in their number.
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
