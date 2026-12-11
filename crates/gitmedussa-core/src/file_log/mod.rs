//! The history of one file: the commits that changed it, read from two short `git log` runs.
//!
//! This is the data side of the file history screen. It has no user interface and no thread of
//! its own: like [`ChangedFilesRun`](crate::ChangedFilesRun), a run is started on any thread and
//! read to its end on the thread that calls [`FileLogRun::collect_with`], which a worker owns.
//!
//! # Two runs
//!
//! **The earlier history** ([`FileLogRun::start`], a [`FileLogRequest`]): the commits that
//! changed the file from `start` back in time, following renames.
//!
//! ```text
//! git --literal-pathspecs log --no-ext-diff --no-textconv --submodule=short --root
//!     --diff-merges=first-parent -z --date=raw --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s
//!     --name-status --no-relative --ignore-submodules=none --follow -M50% -l1000
//!     --end-of-options <start> -- <path>
//! ```
//!
//! **The later commits** ([`FileLogRun::start_later`], a [`LaterCommitsRequest`]): the commits
//! that changed the file after `start`, up to the checked-out commit `head`, newest first. The
//! same options, with `--no-renames` in place of `--follow -M50% -l1000`, and
//! `<start>..<head>` as the revision.
//!
//! Both are typed runs of the Git engine (`git/run.rs`), pinned in its table. The path is bytes
//! from the repository's own data and is treated as hostile: it comes after `--`, it is taken
//! literally (`--literal-pathspecs`: no pattern, no pathspec magic), and an empty path, one with
//! a NUL, and on Windows one that is not UTF-8 or holds a backslash are refused before a process
//! starts. The revision is an [`ObjectId`] (40 hex digits by construction) behind
//! `--end-of-options`. There is no `GIT_FLUSH=0`: entries are few and far between, so Git
//! flushes after each commit and each arrives as it is found.
//!
//! # What an entry is
//!
//! Each commit comes with what it did to the file, against its first parent: a [`FileLogStatus`]
//! of added, modified, deleted, renamed or type-changed; the path the file has at that commit
//! (for a deletion, the path it removed); and for a rename, the path it had before
//! ([`FileLogEntry::renamed_from`]). Older entries of a followed history carry the older name.
//!
//! - **Merges.** A merge is compared with its first parent only, as the changed files of a
//!   commit are (`--diff-merges=first-parent`). It is listed once when that comparison shows the
//!   file changed, and not when it does not. So an ordinary merge of a branch that changed the
//!   file is a row next to the branch's own commit (tested). Without that option `--follow` lists no merge at
//!   all, because it prints nothing for a commit without a diff.
//! - **The walk.** It is Git's own default history simplification (the author's reading of
//!   Git's documentation, not tested here): when a merge is the same as one parent in the file,
//!   only that parent's side is followed, so a side branch whose change a merge then overrode may
//!   not show. `--follow` follows one name at a time, so a file that
//!   was renamed differently on two branches is followed down one of them.
//! - **The starting commit.** The list starts at the newest commit at or before `start` that
//!   changed the file. When `start` itself changed it (the usual case: the user came from a
//!   changed file of that commit) it is the first entry. When it is a merge that took the file
//!   unchanged from its first parent, it is not listed, and the first entry is an older commit.
//! - **A copy** keeps its source: it is reported as an added file, with no old path.
//! - **An unknown path** is an empty result, not an error: no batch is sent and the count is 0.
//!
//! # The later commits, and why they stop at a rename
//!
//! Git follows a name back in time, never forward. The later run asks for the commits that
//! changed the file under the name it had at `start`. If a later commit renamed the file, that
//! commit is listed as a deletion of the old name, and the commits after it, which use the new
//! name, are not found. This is a limit of the run, written down and tested; the consumer sees
//! it as a last (oldest of the later) entry whose status is [`FileLogStatus::Deleted`].
//!
//! Whether `start` is part of the checked-out branch is asked of Git with one short
//! `git merge-base --is-ancestor <start> <head>` (a typed run), before the log is started:
//! exit code 0 is yes, 1 is no, anything else is an error. [`FileLogRun::start_later`] returns
//! `None` for no, and no log run is started: without the check, `<start>..<head>` of a start that
//! is not an ancestor would list unrelated commits, and walk the whole history to do it. The
//! application's own commit store holds parents but no map from an id to its row, so asking Git,
//! which has the commit-graph file, costs less than walking the store. `head` is an id the
//! caller gives (the commit `HEAD` named when the screen opened), not the word `HEAD`, so the
//! answer and the list agree whatever happens to `HEAD` meanwhile. The check waits for a process:
//! call `start_later` on a worker thread.
//!
//! # Batches and stopping
//!
//! Entries arrive in [`FileLogBatch`]es, newest first, in the pattern of the history load: an
//! entry is sent as soon as Git's output so far has been parsed (so the first one arrives with
//! Git's first flush), and a batch never holds more than [`FILE_LOG_BATCH`] entries. A batch is
//! never empty. `git log --follow` walks the whole history of the repository (about 0.8 s for
//! 41,000 commits, with its first byte after about 20 ms), so the last entry may come long
//! after the first.
//!
//! The run stops when [`FileLogCancel::cancel`] is called, when the sink returns `false`, or when
//! the [`FileLogRun`] is dropped: `git` is killed, and [`FileLogRun::collect_with`] returns
//! [`Error::Cancelled`]. A `git` that fails (an unknown start, a damaged repository) is
//! [`Error::GitFailed`] after the entries that came before it were delivered.

mod batch;
mod parse;

pub use batch::{FileLogBatch, FileLogEntry, FileLogStatus};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::git::{GitCancel, GitStream, Repository, Run};
use crate::oid::ObjectId;
use parse::{ParseError, Parser};

/// The most entries in one batch.
pub const FILE_LOG_BATCH: usize = 512;

/// Size of one read from `git`.
const READ_BLOCK: usize = 64 * 1024;

/// The earlier history of a file: from `start` back in time, following renames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLogRequest {
    /// The commit the history starts from.
    pub start: ObjectId,
    /// The path of the file at `start`: bytes relative to the top of the work tree,
    /// `/`-separated, as a changed file of that commit has it.
    pub path: Vec<u8>,
}

/// The later history of a file: the commits after `start` up to `head`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaterCommitsRequest {
    /// The commit the history started from; it is not in the answer.
    pub start: ObjectId,
    /// The checked-out commit.
    pub head: ObjectId,
    /// The path of the file at `start`.
    pub path: Vec<u8>,
}

/// Stops a [`FileLogRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone, Debug)]
pub struct FileLogCancel {
    cancelled: Arc<AtomicBool>,
    git: GitCancel,
}

impl FileLogCancel {
    /// Kills `git`; [`FileLogRun::collect_with`] then returns [`Error::Cancelled`]. Returns at
    /// once. After the run has ended it changes nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.git.cancel();
    }
}

/// A started file-log run (see the module documentation). Dropping it kills `git`.
#[derive(Debug)]
pub struct FileLogRun {
    stream: GitStream,
    path: Vec<u8>,
    cancel: FileLogCancel,
    batch: usize,
}

impl FileLogRun {
    /// Starts the earlier history of `request`. Returns at once; the run is read by
    /// [`FileLogRun::collect_with`]. Fails for a path the engine refuses (empty, with a NUL, on
    /// Windows not UTF-8 or with a backslash) and when `git` cannot be started.
    pub fn start(repo: &Repository, request: &FileLogRequest) -> Result<FileLogRun> {
        let stream = repo.stream(Run::FileLog {
            start: request.start,
            path: &request.path,
        })?;
        Ok(FileLogRun::new(stream, &request.path))
    }

    /// Starts the later commits of `request`, or returns `None` when `request.start` is not
    /// `request.head` or one of its ancestors (no later commits are meaningful then, and no log
    /// is started). It waits for one short `git merge-base` run: call it on a worker thread.
    pub fn start_later(
        repo: &Repository,
        request: &LaterCommitsRequest,
    ) -> Result<Option<FileLogRun>> {
        Run::check_log_path(&request.path)?;
        if !is_ancestor(repo, request.start, request.head)? {
            return Ok(None);
        }
        let stream = repo.stream(Run::LaterCommits {
            start: request.start,
            head: request.head,
            path: &request.path,
        })?;
        Ok(Some(FileLogRun::new(stream, &request.path)))
    }

    fn new(stream: GitStream, path: &[u8]) -> FileLogRun {
        let cancel = FileLogCancel {
            cancelled: Arc::new(AtomicBool::new(false)),
            git: stream.canceller(),
        };
        FileLogRun {
            stream,
            path: path.to_vec(),
            cancel,
            batch: FILE_LOG_BATCH,
        }
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> FileLogCancel {
        self.cancel.clone()
    }

    /// The most entries in a batch, for tests that need several batches from a short history.
    #[doc(hidden)]
    pub fn with_batch_size(mut self, size: usize) -> FileLogRun {
        self.batch = size.max(1);
        self
    }

    /// Reads the run to its end on the calling thread, handing each batch to `sink`, and returns
    /// the number of entries delivered. `sink` returns `false` to stop the run (the result is
    /// then [`Error::Cancelled`]). Errors: [`Error::Cancelled`] after a stop;
    /// [`Error::GitFailed`] when `git` fails, with its stderr excerpt, after the entries that
    /// came before were delivered; [`Error::MalformedOutput`] when the output cannot be read.
    pub fn collect_with(self, mut sink: impl FnMut(FileLogBatch) -> bool) -> Result<usize> {
        let FileLogRun {
            stream,
            path,
            cancel,
            batch: limit,
        } = self;
        let label = stream.label().to_string();
        let mut parser = Parser::new(stream, READ_BLOCK, &path);
        let mut batch = FileLogBatch::default();
        let mut delivered = 0usize;
        // Hands the batch on; false when the run is to stop.
        let mut send = |batch: &mut FileLogBatch, delivered: &mut usize| -> bool {
            if batch.is_empty() {
                return true;
            }
            if cancel.cancelled.load(Ordering::SeqCst) {
                return false;
            }
            *delivered += batch.len();
            if sink(std::mem::take(batch)) {
                true
            } else {
                cancel.cancel();
                false
            }
        };
        let ended = loop {
            if cancel.cancelled.load(Ordering::SeqCst) {
                break Ok(false);
            }
            match parser.next_entry(&mut batch) {
                Ok(true) => {}
                Ok(false) => break Ok(true),
                Err(e) => break Err(e),
            }
            if (batch.len() >= limit || parser.is_drained()) && !send(&mut batch, &mut delivered) {
                break Ok(false);
            }
        };
        let stream = parser.into_inner();
        if cancel.cancelled.load(Ordering::SeqCst) || matches!(ended, Ok(false)) {
            return Err(Error::cancelled(label)); // dropping the stream kills and reaps Git
        }
        // Entries already parsed are good whatever came after them.
        if !send(&mut batch, &mut delivered) {
            return Err(Error::cancelled(label));
        }
        match ended {
            Err(ParseError::Fatal(e)) => Err(e),
            // Git's own failure says why the output stopped.
            Err(ParseError::Truncated) => match stream.finish() {
                Err(e) => Err(e),
                Ok(()) => Err(Error::malformed_output(
                    label,
                    "the output ended inside a record",
                )),
            },
            _ => {
                stream.finish()?;
                Ok(delivered)
            }
        }
    }
}

/// Whether `ancestor` is `descendant` or one of its ancestors, asked of Git.
fn is_ancestor(repo: &Repository, ancestor: ObjectId, descendant: ObjectId) -> Result<bool> {
    let stream = repo.stream(Run::IsAncestor {
        ancestor,
        descendant,
    })?;
    let label = stream.label().to_string();
    let (status, stderr) = stream.finish_with_stderr()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        code => {
            let text = String::from_utf8_lossy(&stderr);
            let excerpt: String = text.trim().chars().take(300).collect();
            Err(Error::git_failed(label, code, &excerpt))
        }
    }
}
