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
//! git --literal-pathspecs -c core.precomposeUnicode=false -c diff.renameLimit=1000 log
//!     --no-ext-diff --no-textconv --submodule=short --root
//!     --diff-merges=first-parent -z --date=raw --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s
//!     --name-status --no-relative --ignore-submodules=none --follow -M50% -l1000
//!     --end-of-options <start> -- <path>
//! ```
//!
//! **The later commits** ([`FileLogRun::start_later`], a [`LaterCommitsRequest`]): the commits
//! that changed the file after `start`, up to the checked-out commit `head`, newest first. The
//! same options, with `--no-renames --no-follow` in place of `--follow -M50% -l1000` (and no
//! `diff.renameLimit` option), and `<start>..<head>` as the revision. A file that was moved after `start` is followed by more
//! runs of this kind, see "The later commits, and a file that moved".
//!
//! Both are typed runs of the Git engine (`git/run.rs`), pinned in its table. Each also carries
//! two global options that fix what the path means: `-c core.precomposeUnicode=false` (Git on a
//! Mac rewrites a path it is given to its composed Unicode form, so the decomposed name of one
//! file would name another) and, for the earlier history, `-c diff.renameLimit=1000` (the limit
//! `--follow` reads: `-l1000` does not reach it, and a repository that sets it low loses a rename
//! among several others). The path is bytes from the repository's own data and is treated as
//! hostile: it comes after `--`, it is taken literally (`--literal-pathspecs`: no pattern, no
//! pathspec magic), and a path that is not one file name is refused before a process starts: the
//! blame runs' rule (empty, a NUL, an empty part, `.` or `..`, and on Windows a backslash or a
//! colon), and on Windows one that is not UTF-8. The revision is an [`ObjectId`] (40 hex
//! digits by construction) behind `--end-of-options`. There is no `GIT_FLUSH=0`: entries are few
//! and far between, so Git flushes after each commit and each arrives as it is found.
//!
//! # What an entry is
//!
//! Each commit comes with what it did to the file, against its first parent: a [`FileLogStatus`]
//! of added, modified, deleted, renamed, copied or type-changed; the path the file has at that
//! commit (for a deletion, the path it removed); and for a rename, the path it had before
//! ([`FileLogEntry::renamed_from`]), for a copy the path it was copied from
//! ([`FileLogEntry::copied_from`]). Older entries of a followed history carry the older name.
//!
//! - **Merges** (a working choice of the author). A merge is compared with its first parent only,
//!   as the changed files of a commit are (`--diff-merges=first-parent`). It is an entry when that
//!   comparison shows the file changed, and not when it does not (Git prints such a merge for a
//!   plain path log, with no status record; it is dropped). So an ordinary merge of a branch that
//!   changed the file is a row next to the branch's own commit (tested). Without the option
//!   `--follow` lists no merge at all, because it prints nothing for a commit without a diff.
//!   Neither run simplifies history: with `--diff-merges=first-parent` a side branch whose change
//!   a merge then overrode (`-s ours`) is listed in both (tested; a plain path log without the
//!   option would omit it in the later run).
//! - **The walk.** `--follow` does no history simplification (checked against Git 2.54): it lists
//!   every commit that changed the file, on every branch, and follows one name at a time. A file
//!   that was renamed differently on two branches is followed down the name the walk has when it
//!   reaches each commit; a rename made on a side branch while the main line edited the old name
//!   shows, in the middle of the history, as a deletion of the old name (the side branch's
//!   commits that follow carry the other name, which the walk does not know). A limit of Git's
//!   `--follow`, not worked around.
//! - **The starting commit.** The list starts at the newest commit at or before `start` that
//!   changed the file. When `start` itself changed it (the usual case: the user came from a
//!   changed file of that commit) it is the first entry. When it is a merge that took the file
//!   unchanged from its first parent, it is not listed, and the first entry is an older commit:
//!   a screen must not take the first entry for the start commit. For the same reason the later
//!   commits begin after `start`, not after the first entry.
//! - **A copy.** `--follow` detects copies as well as renames. A copy is an entry of status
//!   [`FileLogStatus::Copied`] with its source in [`FileLogEntry::copied_from`], and the entries
//!   after it (older) are the source's, under the source's name.
//! - **An unknown path** is an empty result, not an error: no batch is sent and the count is 0.
//!
//! # The later commits, and a file that moved
//!
//! Git follows a name back in time, never forward, so the plain later run (`<start>..<head>` for
//! the name the file had at `start`) shows a move as a deletion of the old name, and finds nothing
//! under the new name. This module follows the move (a working choice of the author): when the
//! newest entry of a later run is a deletion, it asks for the changed files of that commit (the
//! same run as the details panel's, `-M50% -l1000`) and looks for a rename of this very file. If
//! there is one, the later commits of the new name since that commit are read next (they are newer
//! than it), then that commit, as an entry of status [`FileLogStatus::Renamed`] with the new name
//! and the old one in [`FileLogEntry::renamed_from`], then the rest of the first run, so the rows
//! stay newest first and each has the name of its time. This repeats for the new name, at most 32
//! times; a move beyond that stays a deletion. If the commit has no rename of the file, it is a
//! real deletion and stays one. A commit that two of these runs both found (the same move made on
//! two branches that were then merged) is listed once. A name the system cannot ask about (on
//! Windows, with a backslash or a colon, or not UTF-8) is not followed: the commit stays a deletion and the
//! run goes on. The limits: only the newest entry is looked at, so a file that was
//! moved and then given its old name again by a later commit is not followed; a rename that the
//! commit's changed files do not show (more than their list holds, or made on a side branch the
//! later run does not reach) stays a deletion; and each move costs one more `git` run, so a
//! history with many moves takes that many. A move made by a merge commit is followed (its changed
//! files are against its first parent), and the side branch's own commit of the same move, which
//! the first run also lists, stays beside it as a deletion of the old name.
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
//! call `start_later` on a worker thread. A `start` that is `head` is a finished run with no entry
//! (not `None`), and no `git` run is made for it, so its ids are not even looked up. When the
//! repository has no commit yet (`HEAD` unborn) there is no head to give: the caller skips the
//! later run.
//!
//! # Batches and stopping
//!
//! Entries arrive in [`FileLogBatch`]es, newest first. A run reads Git's output on a small thread
//! of its own, so that the caller can wait for output with a time limit. The first batch is sent as
//! soon as its first entry is parsed and what Git has written so far is used up. After that, when
//! the parsed output is used up, a batch goes if the last one was sent at least 30 ms ago (the
//! pause of the history load's partial batches); if not, the entries wait for the rest of the
//! pause for more output, and go when none comes. A full batch ([`FILE_LOG_BATCH`] entries) goes
//! at once. So a burst is not cut into a batch for every few entries, and an entry never waits
//! for more than the pause for Git, however long Git then stays quiet. A batch is never empty.
//! `git log --follow` walks the whole history of the repository (about 0.6 s for 100,000
//! commits, with its first byte after about 20 ms), so the last entry may come long after the
//! first.
//!
//! Known limits, not worked around: a path that was a folder at an older commit lists several
//! records for that commit, and the one about the file is taken, but an entry may be handed out
//! before the others of its commit are read; and the memory of a batch is bounded by the 512
//! entries it holds, each with a parent list of up to the parent cap of the history load.
//!
//! The run stops when [`FileLogCancel::cancel`] is called, when the sink returns `false`, or when
//! the [`FileLogRun`] is dropped: every `git` run it started is killed, and
//! [`FileLogRun::collect_with`] returns [`Error::Cancelled`]. A `git` that fails (an unknown
//! start, a damaged repository) is [`Error::GitFailed`] after the entries that came before it
//! were delivered.

mod batch;
mod parse;
mod pump;

pub use batch::{FileLogBatch, FileLogEntry, FileLogStatus};

use std::collections::HashSet;
use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::changes::{ChangeStatus, ChangedFilesRun};
use crate::error::{Error, Result};
use crate::git::{GitStream, Repository, Run};
use crate::oid::ObjectId;
use parse::{Next, ParseError, Parser};
use pump::{Pump, Waited};

/// The most entries in one batch.
pub const FILE_LOG_BATCH: usize = 512;

/// After the first batch, a partial batch is sent when this long has passed since the last one:
/// the same pause as the history load's partial batches.
const BATCH_PAUSE: Duration = Duration::from_millis(30);

/// The most renames of a file after the start that the later run follows one after the other.
const MAX_MOVES: usize = 32;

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

/// Stops one `git` run.
type Kill = Box<dyn Fn() + Send + Sync>;

/// Stops a [`FileLogRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone)]
pub struct FileLogCancel {
    cancelled: Arc<AtomicBool>,
    /// Ways to kill each `git` run the run started (a later run may start several).
    kills: Arc<Mutex<Vec<Kill>>>,
}

impl fmt::Debug for FileLogCancel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileLogCancel")
            .field("cancelled", &self.cancelled.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

impl Default for FileLogCancel {
    fn default() -> Self {
        FileLogCancel::new()
    }
}

impl FileLogCancel {
    /// A cancel that no run belongs to yet. Give it to [`FileLogRun::start_later_with`], which
    /// registers the `git` runs it starts, so that [`FileLogCancel::cancel`] also stops the
    /// ancestor check that `start_later` waits for.
    pub fn new() -> FileLogCancel {
        FileLogCancel {
            cancelled: Arc::new(AtomicBool::new(false)),
            kills: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Kills `git`; [`FileLogRun::collect_with`] then returns [`Error::Cancelled`]. Returns at
    /// once. After the run has ended it changes nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        for kill in self
            .kills
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            kill();
        }
    }

    /// Adds a run to stop; stops it at once when the cancel has been called already.
    fn register(&self, kill: impl Fn() + Send + Sync + 'static) {
        let mut kills = self.kills.lock().unwrap_or_else(PoisonError::into_inner);
        kills.push(Box::new(kill));
        if self.cancelled.load(Ordering::SeqCst) {
            if let Some(kill) = kills.last() {
                kill();
            }
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// A started file-log run (see the module documentation). Dropping it kills `git`.
#[derive(Debug)]
pub struct FileLogRun {
    repo: Repository,
    /// The log run; none for a later run whose start is its head (nothing to ask Git).
    stream: Option<GitStream>,
    path: Vec<u8>,
    /// For a later run: the commit it reads up to, which is also what follows a move.
    head: Option<ObjectId>,
    cancel: FileLogCancel,
    batch: usize,
}

impl FileLogRun {
    /// Starts the earlier history of `request`. Returns at once; the run is read by
    /// [`FileLogRun::collect_with`]. Fails for a path the engine refuses (empty, with a NUL, on
    /// Windows not UTF-8, or with a backslash or a colon) and when `git` cannot be started.
    pub fn start(repo: &Repository, request: &FileLogRequest) -> Result<FileLogRun> {
        let stream = repo.stream(Run::FileLog {
            start: request.start,
            path: &request.path,
        })?;
        Ok(FileLogRun::new(repo, Some(stream), &request.path, None))
    }

    /// Starts the later commits of `request`, or returns `None` when `request.start` is not
    /// `request.head` or one of its ancestors (no later commits are meaningful then, and no log
    /// is started). When `start` is `head` the answer is a finished run with no entry, and no
    /// `git` run is made at all (so the ids are not even looked up). Otherwise it waits for one
    /// short `git merge-base` run: call it on a worker thread.
    pub fn start_later(
        repo: &Repository,
        request: &LaterCommitsRequest,
    ) -> Result<Option<FileLogRun>> {
        FileLogRun::start_later_with(repo, request, &FileLogCancel::new())
    }

    /// [`FileLogRun::start_later`] with a cancel made by the caller (`FileLogCancel::new`). The
    /// ancestor check's `git` is registered with it before it is waited for, so a
    /// [`FileLogCancel::cancel`] from another thread ends the wait at once with
    /// [`Error::Cancelled`] and kills that `git`; the run that is returned is stopped by the same
    /// cancel (and by [`FileLogRun::canceller`], which gives a clone of it). A cancel is one-shot
    /// and belongs to one run: once cancelled it stays cancelled, so make a new one for the next.
    pub fn start_later_with(
        repo: &Repository,
        request: &LaterCommitsRequest,
        cancel: &FileLogCancel,
    ) -> Result<Option<FileLogRun>> {
        Run::check_log_path(&request.path)?;
        if cancel.is_cancelled() {
            return Err(Error::cancelled("git merge-base"));
        }
        if request.start == request.head {
            return Ok(Some(FileLogRun::with_cancel(
                repo,
                None,
                &request.path,
                Some(request.head),
                cancel.clone(),
            )));
        }
        if !is_ancestor(repo, request.start, request.head, cancel)? {
            return Ok(None);
        }
        let stream = repo.stream(Run::LaterCommits {
            start: request.start,
            head: request.head,
            path: &request.path,
        })?;
        Ok(Some(FileLogRun::with_cancel(
            repo,
            Some(stream),
            &request.path,
            Some(request.head),
            cancel.clone(),
        )))
    }

    fn new(
        repo: &Repository,
        stream: Option<GitStream>,
        path: &[u8],
        head: Option<ObjectId>,
    ) -> FileLogRun {
        FileLogRun::with_cancel(repo, stream, path, head, FileLogCancel::new())
    }

    fn with_cancel(
        repo: &Repository,
        stream: Option<GitStream>,
        path: &[u8],
        head: Option<ObjectId>,
        cancel: FileLogCancel,
    ) -> FileLogRun {
        if let Some(stream) = &stream {
            let git = stream.canceller();
            cancel.register(move || git.cancel());
        }
        FileLogRun {
            repo: repo.clone(),
            stream,
            path: path.to_vec(),
            head,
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
    pub fn collect_with(self, sink: impl FnMut(FileLogBatch) -> bool) -> Result<usize> {
        let FileLogRun {
            repo,
            stream,
            path,
            head,
            cancel,
            batch: limit,
        } = self;
        let Some(stream) = stream else {
            return Ok(0);
        };
        let mut out = Output {
            sink,
            batch: FileLogBatch::default(),
            delivered: 0,
            limit,
            last_sent: None,
            cancel: &cancel,
            seen: HashSet::new(),
        };
        let reading = Reading {
            repo: &repo,
            head,
            cancel: &cancel,
        };
        let result = reading.segment(stream, &path, MAX_MOVES, &mut out);
        match result {
            Err(e @ Error::Cancelled { .. }) => Err(e),
            // Entries already parsed are good whatever came after them.
            other => {
                if !out.send() {
                    return Err(Error::cancelled("git log"));
                }
                other.map(|()| out.delivered)
            }
        }
    }
}

/// Where the entries go: a batch that grows until it is sent on.
struct Output<'a, F> {
    sink: F,
    batch: FileLogBatch,
    delivered: usize,
    limit: usize,
    /// When the last batch was sent; none before the first.
    last_sent: Option<Instant>,
    cancel: &'a FileLogCancel,
    /// For a later run: the commits handed to the batch so far, so that a commit that two of its
    /// runs both found (the same move made on two branches) is listed once.
    seen: HashSet<ObjectId>,
}

impl<F: FnMut(FileLogBatch) -> bool> Output<'_, F> {
    /// Hands the batch on; false when the run is to stop.
    fn send(&mut self) -> bool {
        if self.batch.is_empty() {
            return true;
        }
        if self.cancel.is_cancelled() {
            return false;
        }
        self.delivered += self.batch.len();
        self.last_sent = Some(Instant::now());
        if (self.sink)(std::mem::take(&mut self.batch)) {
            true
        } else {
            self.cancel.cancel();
            false
        }
    }

    /// Called when reading on would wait for Git. The first batch is sent at once. A later one is
    /// sent when the last went at least [`BATCH_PAUSE`] ago; before that the entries wait for
    /// output for the rest of the pause, and are sent if none comes. So an entry waits at most
    /// the pause for Git, however long Git then stays quiet, and a burst of entries is still one
    /// batch. False when the run is to stop.
    fn settle<R: Read + Send + 'static>(&mut self, source: &mut Pump<R>) -> bool {
        if self.batch.is_empty() {
            return true;
        }
        let rest = self
            .last_sent
            .and_then(|sent| BATCH_PAUSE.checked_sub(sent.elapsed()));
        match rest {
            None => self.send(),
            Some(rest) => match source.wait(rest) {
                Waited::Ready => true,
                Waited::Timeout => self.send(),
            },
        }
    }

    /// Keeps the entry just added to the batch, unless it was handed over before: then it is
    /// taken out again.
    fn keep_last(&mut self) {
        let Some(last) = self.batch.len().checked_sub(1) else {
            return;
        };
        let id = self.batch.get(last).map(|e| e.id());
        if let Some(id) = id {
            if !self.seen.insert(id) {
                self.batch.pop();
            }
        }
    }
}

/// What the reading of the runs of one request shares.
struct Reading<'a> {
    repo: &'a Repository,
    /// Set for a later run, which follows a file that moved after the start.
    head: Option<ObjectId>,
    cancel: &'a FileLogCancel,
}

impl Reading<'_> {
    /// Reads one log run into `out`. For a later run, when the first entry (the newest) is a
    /// deletion that was really a move, the later commits of the new name are read first (they
    /// are newer), then the commit as a rename, then the rest of this run. `moves` is how many
    /// more of those are allowed.
    fn segment<F: FnMut(FileLogBatch) -> bool>(
        &self,
        stream: GitStream,
        path: &[u8],
        moves: usize,
        out: &mut Output<'_, F>,
    ) -> Result<()> {
        let label = stream.label().to_string();
        let git = stream.canceller();
        let pump = Pump::start(stream).map_err(|e| Error::git_io(&label, &e))?;
        let mut parser = Parser::new(pump, READ_BLOCK, path);
        let mut first = self.head.is_some() && moves > 0;
        let ended = loop {
            if self.cancel.is_cancelled() {
                break Ok(false);
            }
            let step = if first {
                first = false;
                self.first_entry(&mut parser, moves, out)
            } else {
                let step = parser.step(&mut out.batch);
                if self.head.is_some() && matches!(step, Ok(Next::Entry)) {
                    out.keep_last();
                }
                step
            };
            match step {
                Ok(Next::Entry) => {
                    let again = if out.batch.len() >= out.limit {
                        out.send()
                    } else if parser.is_drained() {
                        out.settle(parser.source_mut())
                    } else {
                        true
                    };
                    if !again {
                        break Ok(false);
                    }
                }
                Ok(Next::Wait) => {
                    if !out.settle(parser.source_mut()) {
                        break Ok(false);
                    }
                }
                Ok(Next::End) => break Ok(true),
                Err(e) => break Err(e),
            }
        };
        let pump = parser.into_inner();
        let stopped = self.cancel.is_cancelled() || matches!(ended, Ok(false));
        if stopped || matches!(ended, Err(ParseError::Fatal(_))) {
            git.cancel(); // the thread may be inside a read: end it
        }
        let stream = pump.finish().map_err(|e| Error::git_io(&label, &e))?;
        if stopped {
            return Err(Error::cancelled(label)); // dropping the stream reaps Git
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
            _ => stream.finish(),
        }
    }

    /// Reads the newest entry of a later run into `out`, with what a move of the file asks for.
    fn first_entry<F: FnMut(FileLogBatch) -> bool>(
        &self,
        parser: &mut Parser<Pump<GitStream>>,
        moves: usize,
        out: &mut Output<'_, F>,
    ) -> std::result::Result<Next, ParseError> {
        let mut one = FileLogBatch::default();
        if !parser.next_entry(&mut one)? {
            return Ok(Next::End);
        }
        let entry = one.get(0).expect("an entry was added");
        if !out.seen.insert(entry.id()) {
            return Ok(Next::Entry); // an earlier run found it
        }
        let fatal = ParseError::Fatal;
        let moved = self
            .moved_to(entry)
            .map_err(fatal)?
            .filter(|path| can_follow_to(path, cfg!(windows)));
        match moved {
            Some(new_path) => {
                let head = self.head.expect("a later run has a head");
                let stream = self
                    .repo
                    .stream(Run::LaterCommits {
                        start: entry.id(),
                        head,
                        path: &new_path,
                    })
                    .map_err(fatal)?;
                let git = stream.canceller();
                self.cancel.register(move || git.cancel());
                self.segment(stream, &new_path, moves - 1, out)
                    .map_err(fatal)?;
                out.batch
                    .push_changed(entry, FileLogStatus::Renamed, &new_path, entry.path());
            }
            None => out.batch.push_entry(entry),
        }
        Ok(Next::Entry)
    }

    /// Where the file went, when `entry` (a deletion of the file) moved it: the changed files of
    /// the commit say so, as they do for anyone looking at it.
    fn moved_to(&self, entry: FileLogEntry<'_>) -> Result<Option<Vec<u8>>> {
        if entry.status() != FileLogStatus::Deleted {
            return Ok(None);
        }
        let run = ChangedFilesRun::start(self.repo, entry.id(), entry.parents().first().copied())?;
        let kill = run.canceller();
        self.cancel.register(move || kill.cancel());
        let files = run.collect()?;
        let moved = files
            .iter()
            .find(|f| f.status() == ChangeStatus::Renamed && f.old_path() == Some(entry.path()))
            .map(|f| f.path().to_vec());
        Ok(moved)
    }
}

/// Whether `ancestor` is `descendant` or one of its ancestors, asked of Git.
/// The run is registered with `cancel` before it is waited for, so a cancel from another thread
/// kills it and ends the wait with [`Error::Cancelled`].
fn is_ancestor(
    repo: &Repository,
    ancestor: ObjectId,
    descendant: ObjectId,
    cancel: &FileLogCancel,
) -> Result<bool> {
    let stream = repo.stream(Run::IsAncestor {
        ancestor,
        descendant,
    })?;
    let label = stream.label().to_string();
    let git = stream.canceller();
    cancel.register(move || git.cancel());
    let finished = stream.finish_with_stderr();
    if cancel.is_cancelled() {
        return Err(Error::cancelled(label));
    }
    let (status, stderr) = finished?;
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

/// Whether the later run may follow a move into `path`: a name the engine would refuse to ask
/// about (on Windows, with a backslash or not UTF-8) leaves the commit as a deletion.
fn can_follow_to(path: &[u8], windows: bool) -> bool {
    Run::check_log_path_for(path, windows).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_into_a_name_the_engine_refuses_is_not_followed() {
        assert!(can_follow_to(b"dir/file", true));
        assert!(can_follow_to(b"dir\\file", false));
        assert!(!can_follow_to(b"dir\\file", true), "a backslash on Windows");
        assert!(!can_follow_to(b"caf\xe9", true), "not UTF-8 on Windows");
        assert!(!can_follow_to(b"", false));
        assert!(!can_follow_to(b"a\0b", false));
    }
}
