//! The details worker: one background thread per open repository that answers "what is in this
//! commit" for the commit details panel.
//!
//! # What it does
//!
//! [`DetailsWorker::request`] asks for the details of one commit. The worker answers with up to
//! three replies, each in a [`DetailsEvent`] tagged with the request's [`Generation`]:
//!
//! 1. [`DetailsReply::Commit`]: the commit object, parsed ([`CommitObject`]): the whole message
//!    and the committer, which the commit store does not hold. Read through the long-lived
//!    `git cat-file` ([`ObjectReader`]): well under a millisecond once it runs.
//! 2. [`DetailsReply::Files`]: the changed files (phase one of [`ChangedFilesRun`]), line counts
//!    still pending, with the index of the tree view already built ([`FileListing`]).
//! 3. [`DetailsReply::FilesFinal`]: the same files with their line counts; or
//!    [`DetailsReply::CountsFailed`] when the counts will not come, or
//!    [`DetailsReply::FilesFailed`] when there is no list at all.
//!
//! A merge commit is compared with its first parent and a root commit with the empty tree: the
//! caller passes `first_parent`, the worker never looks at the commit's other parents.
//!
//! # Comparing two commits
//!
//! [`DetailsWorker::request_compare`] asks for one diff from the tree of one commit to the tree
//! of another ([`CompareRequest`]: the oldest and the newest, in the order the caller decided):
//! the same `git diff-tree` runs as a commit's list, with the two ids. It takes the same slot as
//! a commit's details, so either supersedes the other. Its replies:
//!
//! 1. [`DetailsReply::Ends`]: both ends' summary lines ([`CompareEnd`]: id, author, subject and
//!    third parent, which for a stash is the commit of its untracked files), each read through
//!    the reader, or why it could not be.
//! 2. When the two trees are the same commit tree id, [`DetailsReply::NoDifferences`] at once,
//!    without a run. Otherwise the list as for a commit ([`DetailsReply::Files`], then
//!    [`DetailsReply::FilesFinal`] or a failure); an empty list is answered
//!    [`DetailsReply::NoDifferences`] instead.
//!
//! Complete answers are kept in the same cache, under a key that tells a comparison from a
//! commit's details.
//!
//! # Supersession: the generation rule
//!
//! Every request gets the next generation number. A newer request **supersedes** the current
//! one:
//!
//! - an older request that has not started is dropped (the slot holds one request, the newest);
//! - the running changed-files run is cancelled through its [`ChangesCancel`], which kills the
//!   `git diff-tree` processes; the cancellation is swallowed ([`Error::Cancelled`] is never
//!   delivered);
//! - the commit read in flight is cancelled through its [`ObjectCancel`], which kills the
//!   `cat-file` process; the next read starts a fresh one (14 to 46 ms). A healthy commit read
//!   takes well under a millisecond, so a request rarely lands on one, and a `cat-file` that hangs
//!   no longer holds the worker. A read that finishes anyway is not sent when a newer request has
//!   come by then. A reply that still slips out in the instant between the check and the send is
//!   stale, and the receiver drops it by its generation.
//!
//! The object is read and sent **before** the two `git diff-tree` processes are started, so a key
//! held down through commits starts a run only for the commit it rests on, not for every commit
//! it passes.
//!
//! Whoever holds the generation (the panel) accepts only the latest. [`DetailsWorker::supersede`]
//! cancels without a new request (nothing is selected any more).
//!
//! # Threads and shutdown
//!
//! - **Lazy.** No thread, no `git` process and no repository handle exist until the first
//!   request: opening a repository costs nothing here. The thread opens the repository itself
//!   (`open` is called on it), so the caller needs no `Repository` on the UI thread.
//! - **One thread owns each [`ObjectReader`]** (it is `Send`, not `Sync`) and makes every
//!   request on it: the details thread its own, the file thread (below) another. The only things
//!   other threads touch are the cancel handles and the mutex of the inbox.
//! - **The sink.** Replies go to a closure, like the commit loader's events; the application
//!   puts them on a channel that a foreground task drains. The worker never touches the UI. A
//!   sink that returns `false` (the receiver is gone) ends the worker.
//! - **A panic** (a bug) inside a job ends that job only: it answers nothing, the reader and the
//!   repository handle are dropped, and the thread goes on to the next request. Release builds
//!   abort on a panic (`panic = "abort"`), so this matters for debug builds and tests.
//! - **Closing.** Dropping the [`DetailsWorker`] only sets a flag, cancels what runs and wakes
//!   the thread: it never waits. The thread then drops its reader (which closes its `cat-file`
//!   processes and may take up to 200 ms) and, last, the sink: a receiver whose channel
//!   disconnects knows that the thread and its processes are gone.
//!
//! # Recent results
//!
//! The worker keeps the last few finished answers (see [`CACHE_MAX_ENTRIES`] and
//! [`CACHE_MAX_BYTES`]) so that going back and forth between a few commits, or stepping
//! down and up with the keys, answers at once without running `git` again: one cached answer
//! is the commit and the final list, delivered as two replies. Only complete, successful answers
//! are kept; a commit's answer never changes, so the cache never needs invalidating. It lives
//! on the worker thread and goes with it.
//!
//! # File contents: the diff view
//!
//! A worker made with [`DetailsWorker::with_file_sink`] also loads file contents for the diff
//! view. Its replies go to the second sink as [`FileEvent`]s, tagged with the generation of the
//! **file slot**, which is separate from the commit's:
//!
//! - [`DetailsWorker::request_file`] asks for the diff of one changed file ([`FileRequest`],
//!   most simply [`FileRequest::new`] from a [`ChangedFile`](crate::ChangedFile)). It is answered
//!   by exactly one [`FileReply::Diff`] with a [`DiffOutcome`], unless superseded first. It
//!   supersedes the previous file request only: the commit's details (a counts run still going,
//!   for one) are not touched.
//! - [`DetailsWorker::request_md5`] asks for the MD5 of a blob of the current file; answered by
//!   one [`FileReply::Md5`] under the current file generation, streamed (one 64 KiB chunk in
//!   memory). Up to four wait; they go with their file request.
//! - [`DetailsWorker::release_file`]: the diff is closed (see there).
//! - A new commit selection ([`DetailsWorker::request`], [`DetailsWorker::supersede`])
//!   supersedes the file slot as well.
//! - A file reply found superseded is **never sent**: the generation is checked under the inbox
//!   lock just before the sink is called (outside the lock). A newer request made between the
//!   check and the call, or already in the receiver's channel, leaves a reply one generation old:
//!   the receiver compares generations as for details. [`Error::Cancelled`] is never delivered.
//!
//! **Order of work, cheapest first.** A submodule entry, and the same blob on both sides, are
//! answered without `git`. The absent side of an added or deleted file is empty and never read
//! (the all-zero id is never asked for). Then the sizes, from the object headers
//! (`cat-file --batch-check`): a final binary count ([`LineCounts::Binary`](crate::LineCounts))
//! answers [`DiffOutcome::Binary`] at once, forced or not; over the byte limit
//! ([`SizeLimit`](crate::SizeLimit), 5 MiB both sides) answers [`DiffOutcome::TooLarge`] unless
//! forced; a side over [`MAX_SIDE_BYTES`](crate::diff::MAX_SIDE_BYTES) is too large even when
//! forced. Then the contents: with pending counts the first 8,000 bytes decide binary
//! ([`is_binary`](crate::diff::is_binary)) before the rest is read; then the line limit (20,000
//! lines both sides) unless forced, and [`MAX_FORCED_LINES`] (500,000)
//! even when forced; then the diff is computed.
//!
//! **Three threads, all lazy.**
//!
//! - `commit-details` (above) owns the first [`ObjectReader`] and reads only commits.
//! - `file-content`, started by the first file request, owns a **second** [`ObjectReader`]: its
//!   own `cat-file --batch-check` and `cat-file --batch`, started on first use and closed by
//!   [`DetailsWorker::release_file`]. A large or hung blob read, or an MD5 stream, therefore
//!   never holds up commit details. Measured (release, Apple Silicon Mac): the details of a
//!   commit not in the cache arrive in 0.15 ms with or without a 50 MB MD5 stream in flight; the
//!   two extra processes hold about 11.5 MiB resident while a diff is open, nothing after
//!   release. A newer request of either kind cancels a large read (over the drain limit) or an
//!   MD5 stream in flight on this reader at once, and a small one once it has been in flight for
//!   [`STALLED_READ_AFTER`] (killing the process; the next read restarts it in 14 to 46 ms): a
//!   healthy small read, about 0.1 ms, is left to finish.
//! - `file-diff-compute`, started by the first diff to compute, runs
//!   [`FileDiff::compute`](crate::FileDiff::compute) and owns no reader. One compute runs at a
//!   time and **one waits** (a newer request takes the waiting one out, and the file thread frees
//!   it, never the caller's thread), so quick clicks cannot stack computations that each hold two
//!   files. If the compute thread cannot start or has ended, a diff is answered
//!   [`DiffOutcome::Failed`] and nothing is held. A compute cannot be interrupted:
//!   its result, if stale, is dropped (and freed) when it arrives. [`FileDiff`](crate::FileDiff)
//!   holds no text, so the two contents travel inside the reply ([`TextDiff`]) and the worker
//!   keeps nothing of a file once it is answered: no cache of contents or diffs.
//!
//! **Closing.** Dropping the worker never waits: the file thread ends after its current read
//! (cancelled) and closes its processes; the compute thread ends when its running compute
//! returns. That bound is the compute itself, at most the largest a forced request may ask for:
//! 1.17 s for the hardest input measured at 249,999 lines a side (see
//! [`MAX_FORCED_LINES`]). The file sink is dropped by the last of the two threads.
//!
//! **Sinks.** Each sink is called on a worker thread, with no lock of the inbox held: it may call
//! back into the worker. It should only hand the event on (a channel send): the thread waits for
//! it.

mod file;

/// The steps of a file diff, shared with the working-tree diff (`crate::work_tree`).
pub(crate) use file::{
    compute, decide_from_lines, decide_from_sizes, diff_blobs, read_side, ComputeJob, Side,
};
pub use file::{
    DiffOutcome, FileEvent, FileReply, FileRequest, TextDiff, UnchangedReason, MAX_FORCED_LINES,
    MODE_SUBMODULE,
};

use std::collections::VecDeque;
use std::io::Read;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::changes::{ChangedFilesRun, ChangesCancel};
use crate::commit_object::{CommitObject, Signature, MAX_COMMIT_READ};
use crate::error::{Error, Result};
use crate::file_list::FileListing;
use crate::git::Repository;
use crate::git::{CancelTicket, ObjectCancel, ObjectKind, ObjectReader, DRAIN_LIMIT};
use crate::oid::ObjectId;

/// Tells replies of different requests apart. It grows with every request; a reply whose
/// generation is not the latest one the UI asked for is stale and is dropped.
pub type Generation = u64;

/// "Details of this commit".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsRequest {
    /// The commit.
    pub commit: ObjectId,
    /// Its first parent, which the changed files are compared with; `None` for a root commit
    /// (compared with the empty tree).
    pub first_parent: Option<ObjectId>,
}

/// "What changed from `oldest` to `newest`": one diff of the two commits' trees, whatever their
/// history (a merge, a root commit, a stash commit, or two commits with no common history). The
/// changes `oldest` itself made are not in it. Which commit is the oldest is the caller's choice;
/// the worker compares in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompareRequest {
    /// The commit compared from.
    pub oldest: ObjectId,
    /// The commit compared to.
    pub newest: ObjectId,
}

/// One end of a comparison, as its summary line shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompareEnd {
    /// The commit.
    pub id: ObjectId,
    /// Its author: the name and the date.
    pub author: Option<Signature>,
    /// The first paragraph of its message on one line (what `git log --format=%s` prints).
    pub subject: String,
    /// Its third parent. For a stash commit: the commit of the untracked files it saved, which a
    /// comparison does not include (it compares the stash commit's tree: the tracked files).
    pub third_parent: Option<ObjectId>,
}

impl CompareEnd {
    /// The summary line of the commit `id`, read as `commit`.
    fn of(id: ObjectId, commit: CommitObject) -> CompareEnd {
        CompareEnd {
            id,
            third_parent: commit.parents.get(2).copied(),
            author: commit.author,
            subject: commit.subject,
        }
    }

    fn heap_bytes(&self) -> usize {
        self.subject.capacity()
            + self
                .author
                .as_ref()
                .map_or(0, |a| a.name.capacity() + a.email.capacity())
    }
}

/// The two ends of a comparison, each read, or why it could not be.
#[derive(Clone, Debug)]
pub struct CompareEnds {
    /// The commit compared from.
    pub oldest: Result<CompareEnd>,
    /// The commit compared to.
    pub newest: Result<CompareEnd>,
}

/// One part of the answer to a request.
#[derive(Debug)]
pub enum DetailsReply {
    /// The commit object, parsed, or why it could not be read.
    Commit(Result<CommitObject>),
    /// The two ends of a comparison ([`DetailsWorker::request_compare`]): the first reply to it,
    /// where a request for one commit gets [`DetailsReply::Commit`].
    Ends(Box<CompareEnds>),
    /// A comparison found nothing changed between the two trees: the last reply to it, which
    /// comes instead of [`DetailsReply::Files`] and [`DetailsReply::FilesFinal`].
    NoDifferences,
    /// The changed files, line counts still pending.
    Files(FileListing),
    /// The changed files with their line counts: replaces [`DetailsReply::Files`].
    FilesFinal(FileListing),
    /// The changed files could not be listed.
    FilesFailed(Error),
    /// The list was delivered, the line counts will not come.
    CountsFailed(Error),
}

/// A reply and the request it answers.
#[derive(Debug)]
pub struct DetailsEvent {
    /// The generation of the request.
    pub generation: Generation,
    /// The reply.
    pub reply: DetailsReply,
}

/// How many finished answers the worker keeps for going back to a commit.
pub const CACHE_MAX_ENTRIES: usize = 8;

/// The most heap bytes the kept answers may hold together (their paths, file records, line
/// counts, tree index and message text). An answer larger than half of it is not kept.
pub const CACHE_MAX_BYTES: usize = 2 * 1024 * 1024;

/// How long a process must have been answering a read before a newer request cancels it as
/// stalled.
///
/// The clock starts when the request is handed to a running process, so starting `cat-file` (14
/// to 46 ms on macOS, `spikes/git-cost`; more on Windows) never counts. A healthy commit or small
/// blob read then takes about 0.1 ms. Cancelling it only makes the next read restart the process:
/// with 200 selections and no gap between them, the commit reply took 20.6 ms (median) instead of
/// 0.23 ms. The value is far above a healthy answer and leaves room for the first answer of a
/// fresh process, which reads the pack indexes, on a large repository and a slow Windows machine
/// (neither measured). A read that hangs is passed by the first request made at least this
/// long after its process took it; one made earlier leaves it to the next request.
pub const STALLED_READ_AFTER: Duration = Duration::from_millis(100);

/// The most MD5 requests waiting at a time (a binary file view asks for two); more are refused.
pub const MD5_QUEUE_MAX: usize = 4;

/// The words for a request cancelled while the repository was being opened.
const OPEN_COMMAND: &str = "git rev-parse";

/// What the details thread can be asked to do.
#[derive(Clone, Copy, Debug)]
enum Job {
    /// The details of a commit.
    Details(DetailsRequest),
    /// The changed files between two commits.
    Compare(CompareRequest),
}

/// What the file thread can be asked to do.
#[derive(Clone, Debug)]
enum FileJob {
    /// The diff of a file.
    Diff(FileRequest),
    /// The MD5 of a blob.
    Md5(ObjectId),
}

/// Where a request is handed from the UI thread to the worker thread.
struct Inbox {
    /// The last generation given out, to any request.
    counter: Generation,
    /// The generation of the latest request.
    latest: Generation,
    /// The latest request, if the worker has not taken it yet.
    pending: Option<(Generation, Job)>,
    /// The generation of the latest file request.
    file_latest: Generation,
    /// The latest file request, if not taken yet.
    file_pending: Option<(Generation, FileRequest)>,
    /// MD5 requests of the current file, oldest first.
    md5_queue: VecDeque<(Generation, ObjectId)>,
    /// A file request is current (not superseded by a commit selection): MD5 requests are taken.
    file_open: bool,
    /// Stops the read in flight on the file thread's reader.
    file_cancel: Option<ObjectCancel>,
    /// The diff was closed: the file thread drops its reader (closes its processes).
    close_file_reader: bool,
    /// The loaded file waiting for the compute thread: at most one (the newest); a newer one
    /// replaces it and its contents are freed.
    compute_pending: Option<(Generation, file::ComputeJob)>,
    /// A loaded file taken out of the compute slot by a supersede, for the file thread to free:
    /// the caller (the UI thread) never frees file contents, and never under this lock.
    discard: Option<file::ComputeJob>,
    /// The compute thread has ended (its sink refused, or shutdown).
    compute_ended: bool,
    /// The handle is gone: the thread ends.
    shutdown: bool,
    /// Stops the changed-files run in progress.
    run_cancel: Option<ChangesCancel>,
    /// Stops an object read in progress: on shutdown, and when a newer request comes while the
    /// read is stalled.
    object_cancel: Option<ObjectCancel>,
    /// Whether the read in flight on the file reader, if any, is large.
    file_read: Option<bool>,
}

impl Inbox {
    /// The next generation.
    fn next_generation(&mut self) -> Generation {
        self.counter += 1;
        self.counter
    }

    /// The next job of the file thread: a file first, then an MD5.
    fn take_file_job(&mut self) -> Option<(Generation, FileJob)> {
        if let Some((generation, request)) = self.file_pending.take() {
            return Some((generation, FileJob::Diff(request)));
        }
        let (generation, blob) = self.md5_queue.pop_front()?;
        Some((generation, FileJob::Md5(blob)))
    }

    /// Makes `generation` the file slot's: whatever the file thread was asked before is dropped,
    /// and the read in flight on its reader is cancelled if it is large or stalled (under the
    /// lock, so it can only be an older one, as for [`Inbox::cancel_stalled_object_read`]).
    fn supersede_file(&mut self, generation: Generation) {
        self.file_latest = generation;
        self.file_pending = None;
        self.md5_queue.clear();
        if let Some((_, job)) = self.compute_pending.take() {
            // The file thread frees what it put here before it loads another file, so the
            // place is empty (see `serve_files`).
            debug_assert!(self.discard.is_none());
            self.discard = Some(job);
        }
        self.file_open = false;
        if self.file_read == Some(true) {
            self.cancel_file_read();
        } else if let Some(cancel) = &self.file_cancel {
            cancel.cancel_if_stalled(STALLED_READ_AFTER);
        }
    }

    /// Stops the read in flight on the file reader, whatever it is.
    fn cancel_file_read(&self) {
        if let Some(cancel) = &self.file_cancel {
            cancel.cancel();
        }
    }

    /// Stops the commit read in flight if it is stalled: answered by its process for
    /// [`STALLED_READ_AFTER`] or longer ([`ObjectCancel::cancel_if_stalled`]; a process still
    /// starting is not stalled). A healthy read (well under a millisecond) is left to finish:
    /// killing it would make the next read restart `cat-file`. Called under the lock by whoever
    /// makes a newer generation: the worker takes the newer job only after the lock is released,
    /// so the read this can hit is always an older one.
    fn cancel_stalled_object_read(&self) {
        if let Some(cancel) = &self.object_cancel {
            cancel.cancel_if_stalled(STALLED_READ_AFTER);
        }
    }
}

struct Shared {
    /// Test hooks around the compute step.
    #[cfg(test)]
    hooks: TestHooks,
    inbox: Mutex<Inbox>,
    /// Wakes the details thread.
    wake: Condvar,
    /// Wakes the file thread.
    file_wake: Condvar,
    /// Wakes the compute thread.
    compute_wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// True while `generation` is the latest request and the worker has not been shut down.
    fn is_current(&self, generation: Generation) -> bool {
        let inbox = self.lock();
        inbox.latest == generation && !inbox.shutdown
    }

    /// The same for the file slot.
    fn is_file_current(&self, generation: Generation) -> bool {
        let inbox = self.lock();
        inbox.file_latest == generation && !inbox.shutdown
    }

    /// A commit read of `generation` is about to start: `None` if the request is no longer
    /// current. Else the reader's cancel ticket, taken under the same lock: a cancel made after
    /// this check makes the read refused instead of being lost.
    fn begin_object_read(&self, generation: Generation) -> Option<CancelTicket> {
        let inbox = self.lock();
        let current = inbox.latest == generation && !inbox.shutdown;
        current
            .then(|| inbox.object_cancel.as_ref().map(ObjectCancel::ticket))
            .flatten()
    }

    /// A read of `size` bytes (0 for a header) on the file reader is about to start for the file
    /// request `generation`: false if it is no longer current. A read over [`DRAIN_LIMIT`] is
    /// large: a newer request cancels it at once, a smaller one only once it is stalled. The
    /// cancel ticket as for [`Shared::begin_object_read`].
    fn begin_file_read(&self, generation: Generation, size: u64) -> Option<CancelTicket> {
        let mut inbox = self.lock();
        let current = inbox.file_latest == generation && !inbox.shutdown;
        let ticket = current
            .then(|| inbox.file_cancel.as_ref().map(ObjectCancel::ticket))
            .flatten();
        inbox.file_read = ticket.map(|_| size > DRAIN_LIMIT);
        ticket
    }

    /// The file reader is idle.
    fn end_file_read(&self) {
        self.lock().file_read = None;
    }

    /// Sends a file reply if its generation is current. False if the sink refused.
    ///
    /// The check is made under the inbox lock, the sink is called after it is released, so a sink
    /// may call back into the worker. A newer request or a drop can come between the two: the
    /// event is then one generation old, and the receiver drops it by its generation, as it does
    /// for every event. A result the check shows stale is never sent.
    fn send_file(&self, sink: &SharedFileSink, generation: Generation, reply: FileReply) -> bool {
        if !self.is_file_current(generation) {
            return true;
        }
        let mut sink = sink.lock().unwrap_or_else(|e| e.into_inner());
        sink(FileEvent { generation, reply })
    }
}

/// Opens the repository once, for whichever thread needs it first.
struct RepoSource {
    open: Mutex<Opener>,
    repo: Mutex<Option<Repository>>,
}

impl RepoSource {
    /// The repository, opened by this call if no call opened it yet (a failed open is tried again
    /// by the next call).
    fn get(&self) -> Result<Repository> {
        let mut repo = self.repo.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(repo) = &*repo {
            return Ok(repo.clone());
        }
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        let opened = (open)()?;
        *repo = Some(opened.clone());
        Ok(opened)
    }
}

type Opener = Box<dyn FnMut() -> Result<Repository> + Send>;
type Sink = Box<dyn FnMut(DetailsEvent) -> bool + Send>;
type FileSink = Box<dyn FnMut(FileEvent) -> bool + Send>;
/// The file sink, shared by the threads that send file replies.
type SharedFileSink = Arc<Mutex<FileSink>>;

/// What the details thread is started with, until it is started.
struct Launch {
    source: Arc<RepoSource>,
    sink: Sink,
}

/// What the file thread is started with, until it is started.
struct FileLaunch {
    source: Arc<RepoSource>,
    sink: SharedFileSink,
}

/// The handle of the details worker. See the module documentation.
pub struct DetailsWorker {
    shared: Arc<Shared>,
    launch: Mutex<Option<Launch>>,
    file_launch: Mutex<Option<FileLaunch>>,
}

impl DetailsWorker {
    /// A worker that opens its repository with `open` on its own thread (called again by the next
    /// request if it failed) and sends every reply to `sink`, which returns `false` when nobody
    /// listens any more. Starts nothing: the thread starts with the first request.
    pub fn new(
        open: impl FnMut() -> Result<Repository> + Send + 'static,
        sink: impl FnMut(DetailsEvent) -> bool + Send + 'static,
    ) -> DetailsWorker {
        DetailsWorker::with_file_sink(open, sink, |_event| true)
    }

    /// Like [`DetailsWorker::new`], with the replies about file contents
    /// ([`DetailsWorker::request_file`], [`DetailsWorker::request_md5`]) sent to `file_sink`.
    pub fn with_file_sink(
        open: impl FnMut() -> Result<Repository> + Send + 'static,
        sink: impl FnMut(DetailsEvent) -> bool + Send + 'static,
        file_sink: impl FnMut(FileEvent) -> bool + Send + 'static,
    ) -> DetailsWorker {
        let source = Arc::new(RepoSource {
            open: Mutex::new(Box::new(open)),
            repo: Mutex::new(None),
        });
        let file_sink: FileSink = Box::new(file_sink);
        DetailsWorker {
            shared: Arc::new(Shared {
                inbox: Mutex::new(Inbox {
                    counter: 0,
                    latest: 0,
                    pending: None,
                    file_latest: 0,
                    file_pending: None,
                    md5_queue: VecDeque::new(),
                    file_open: false,
                    file_cancel: None,
                    close_file_reader: false,
                    compute_pending: None,
                    discard: None,
                    compute_ended: false,
                    shutdown: false,
                    run_cancel: None,
                    object_cancel: None,
                    file_read: None,
                }),
                wake: Condvar::new(),
                file_wake: Condvar::new(),
                compute_wake: Condvar::new(),
                #[cfg(test)]
                hooks: TestHooks::default(),
            }),
            launch: Mutex::new(Some(Launch {
                source: Arc::clone(&source),
                sink: Box::new(sink),
            })),
            file_launch: Mutex::new(Some(FileLaunch {
                source,
                sink: Arc::new(Mutex::new(file_sink)),
            })),
        }
    }

    /// Asks for the details of a commit; returns its generation. Supersedes the request before
    /// (see the module documentation). Returns at once.
    pub fn request(&self, request: DetailsRequest) -> Generation {
        self.enqueue(Job::Details(request))
    }

    /// Puts `job` in the slot in place of the request before, which it supersedes.
    fn enqueue(&self, job: Job) -> Generation {
        let (generation, cancel) = {
            let mut inbox = self.shared.lock();
            let generation = inbox.next_generation();
            inbox.latest = generation;
            inbox.pending = Some((generation, job));
            inbox.cancel_stalled_object_read();
            inbox.supersede_file(generation);
            (generation, inbox.run_cancel.take())
        };
        self.start_thread();
        self.shared.wake.notify_one();
        self.shared.file_wake.notify_one();
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
        generation
    }

    /// Asks for the comparison of two commits; returns its generation. It is answered by
    /// [`DetailsReply::Ends`], then the changed files as for a commit ([`DetailsReply::Files`]
    /// and [`DetailsReply::FilesFinal`], or a failure), or [`DetailsReply::NoDifferences`] when
    /// the two trees are the same. It takes the place of the request before, of either kind,
    /// exactly as [`DetailsWorker::request`] does. Returns at once.
    pub fn request_compare(&self, request: CompareRequest) -> Generation {
        self.enqueue(Job::Compare(request))
    }

    /// Supersedes the current request without making a new one (nothing is selected any more):
    /// the work in progress is stopped and none of it is delivered. Returns the new generation.
    pub fn supersede(&self) -> Generation {
        let (generation, cancel) = {
            let mut inbox = self.shared.lock();
            inbox.latest = inbox.next_generation();
            inbox.pending = None;
            inbox.cancel_stalled_object_read();
            let generation = inbox.latest;
            inbox.supersede_file(generation);
            (inbox.latest, inbox.run_cancel.take())
        };
        self.shared.file_wake.notify_one();
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
        generation
    }

    /// Asks for the diff of one changed file; returns its generation. The answer is one
    /// [`FileReply::Diff`]. Supersedes the file request before, not the commit's details.
    /// Returns at once.
    pub fn request_file(&self, request: FileRequest) -> Generation {
        let generation = {
            let mut inbox = self.shared.lock();
            let generation = inbox.next_generation();
            inbox.supersede_file(generation);
            inbox.file_pending = Some((generation, request));
            inbox.file_open = true;
            generation
        };
        self.start_file_thread();
        self.shared.file_wake.notify_one();
        generation
    }

    /// Asks for the MD5 of a blob of the current file; the answer is one [`FileReply::Md5`]
    /// tagged with the generation returned, which is the current file request's. `None`, and
    /// nothing is done, when no file request is current (none yet, or closed by a commit
    /// selection or [`DetailsWorker::release_file`]) or [`MD5_QUEUE_MAX`] are already waiting.
    /// Returns at once.
    pub fn request_md5(&self, blob: ObjectId) -> Option<Generation> {
        let generation = {
            let mut inbox = self.shared.lock();
            if !inbox.file_open || inbox.md5_queue.len() >= MD5_QUEUE_MAX {
                return None;
            }
            let generation = inbox.file_latest;
            inbox.md5_queue.push_back((generation, blob));
            generation
        };
        self.shared.file_wake.notify_one();
        Some(generation)
    }

    /// The diff is closed: supersedes the file slot (nothing of it is delivered any more), cancels
    /// the read in flight on the file reader, drops a loaded file waiting for the compute thread,
    /// and closes the file reader's `cat-file` processes (on the file thread; up to 200 ms there,
    /// never here). A compute already running finishes on its own thread and its result is
    /// dropped. The next [`DetailsWorker::request_file`] starts the processes again. Returns the
    /// new file generation, at once.
    pub fn release_file(&self) -> Generation {
        let generation = {
            let mut inbox = self.shared.lock();
            let generation = inbox.next_generation();
            inbox.supersede_file(generation);
            inbox.cancel_file_read();
            inbox.close_file_reader = true;
            generation
        };
        self.shared.file_wake.notify_one();
        generation
    }

    /// The generation of the latest file request (0 before the first).
    pub fn file_generation(&self) -> Generation {
        self.shared.lock().file_latest
    }

    /// The generation of the latest request (0 before the first).
    pub fn generation(&self) -> Generation {
        self.shared.lock().latest
    }

    /// True once the thread has been started (by the first request).
    pub fn is_started(&self) -> bool {
        self.launch
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none()
    }

    fn start_thread(&self) {
        let mut launch = self.launch.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Launch { source, sink }) = launch.take() else {
            return;
        };
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("commit-details".into())
            .spawn(move || serve(shared, source, sink));
        if let Err(error) = spawned {
            // The closures went with the failed spawn; nothing can be reported through them.
            // The panel shows nothing for this request, which is the quiet failure.
            let _ = error;
        }
    }

    fn start_file_thread(&self) {
        let mut launch = self.file_launch.lock().unwrap_or_else(|e| e.into_inner());
        let Some(FileLaunch { source, sink }) = launch.take() else {
            return;
        };
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("file-content".into())
            .spawn(move || file::serve_files(shared, source, sink));
        // A failed spawn is quiet, as for the details thread.
        let _ = spawned;
    }
}

impl Drop for DetailsWorker {
    /// Tells the thread to end and stops what it is doing. Never waits.
    fn drop(&mut self) {
        let (run, object, file_read) = {
            let mut inbox = self.shared.lock();
            inbox.shutdown = true;
            inbox.pending = None;
            inbox.file_pending = None;
            inbox.md5_queue.clear();
            if let Some((_, job)) = inbox.compute_pending.take() {
                inbox.discard = Some(job); // freed by the file thread as it ends
            }
            (
                inbox.run_cancel.take(),
                inbox.object_cancel.take(),
                inbox.file_cancel.take(),
            )
        };
        self.shared.wake.notify_all();
        self.shared.file_wake.notify_all();
        self.shared.compute_wake.notify_all();
        if let Some(file_read) = file_read {
            file_read.cancel();
        }
        if let Some(run) = run {
            run.cancel();
        }
        if let Some(object) = object {
            object.cancel();
        }
    }
}

/// The thread: waits for requests and serves them until it is shut down or the sink refuses.
fn serve(shared: Arc<Shared>, source: Arc<RepoSource>, sink: Sink) {
    let mut worker = Worker {
        shared,
        source,
        repo: None,
        reader: None,
        sink,
        alive: true,
        cache: Cache::default(),
    };
    while worker.alive {
        let next = {
            let mut inbox = worker.shared.lock();
            loop {
                if inbox.shutdown {
                    break None;
                }
                if let Some(next) = inbox.pending.take() {
                    break Some(next);
                }
                inbox = worker
                    .shared
                    .wake
                    .wait(inbox)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        let Some((generation, job)) = next else {
            break;
        };
        let ran = panic::catch_unwind(AssertUnwindSafe(|| worker.run(generation, job)));
        if ran.is_err() {
            // A bug ended the job half way: nothing of it is trusted. The reader and the
            // repository are dropped (the next request opens them afresh) and the thread goes on
            // serving, so later requests are answered. (Release builds abort on a panic.)
            worker.reset_after_panic();
        }
    }
    // The reader goes first (its `git` processes are closed and, if need be, killed), the sink
    // last: a receiver that sees the channel close knows that nothing of this worker runs.
    let Worker { reader, sink, .. } = worker;
    drop(reader);
    drop(sink);
}

struct Worker {
    shared: Arc<Shared>,
    source: Arc<RepoSource>,
    repo: Option<Repository>,
    reader: Option<ObjectReader>,
    sink: Sink,
    /// False once the sink refused an event.
    alive: bool,
    cache: Cache,
}

impl Worker {
    /// The job was current when taken: the slot holds only the latest request, and it is taken
    /// under the lock. Each step of `details` checks again.
    fn run(&mut self, generation: Generation, job: Job) {
        match job {
            Job::Details(request) => self.details(generation, request),
            Job::Compare(request) => self.compare(generation, request),
        }
    }

    fn send(&mut self, generation: Generation, reply: DetailsReply) {
        if !(self.sink)(DetailsEvent { generation, reply }) {
            self.alive = false;
        }
    }

    /// Opens the repository, once it opens, and starts the reader.
    fn repository(&mut self) -> Result<Repository> {
        if let Some(repo) = &self.repo {
            return Ok(repo.clone());
        }
        let repo = self.source.get()?;
        let reader = ObjectReader::new(&repo);
        // A drop during `open` found no canceller to call: the check before the read
        // (`begin_object_read`) sees the shutdown instead.
        self.shared.lock().object_cancel = Some(reader.canceller());
        self.reader = Some(reader);
        self.repo = Some(repo.clone());
        Ok(repo)
    }

    /// Forgets everything a panicking job may have left half done.
    fn reset_after_panic(&mut self) {
        {
            let mut inbox = self.shared.lock();
            inbox.object_cancel = None;
            if let Some(run) = inbox.run_cancel.take() {
                run.cancel();
            }
        }
        self.reader = None;
        self.repo = None;
    }

    fn details(&mut self, generation: Generation, request: DetailsRequest) {
        if let Some(Answer::Commit(commit, listing)) = self.cache.get(&Key::Details(request)) {
            self.send(generation, DetailsReply::Commit(Ok(commit)));
            if self.shared.is_current(generation) {
                self.send(generation, DetailsReply::FilesFinal(listing));
            }
            return;
        }
        let repo = match self.repository() {
            Ok(repo) => repo,
            Err(error) => {
                self.fail_both(generation, error);
                return;
            }
        };

        // 1. The commit object, before any `git diff-tree` is started.
        let Some(commit) = self.read_object(generation, request.commit) else {
            return;
        };
        let commit_for_cache = commit.as_ref().ok().cloned();
        self.send(generation, DetailsReply::Commit(commit));
        if !self.alive {
            return;
        }

        // 2. The changed files.
        let listed = self.files(
            generation,
            &repo,
            request.commit,
            request.first_parent,
            false,
        );
        if let (Some(Some(listing)), Some(commit)) = (listed, commit_for_cache) {
            self.cache
                .put(Key::Details(request), Answer::Commit(commit, listing));
        }
    }

    /// The comparison of two commits: both ends, then one list from the oldest's tree to the
    /// newest's, or no differences.
    fn compare(&mut self, generation: Generation, request: CompareRequest) {
        let key = Key::Compare(request);
        if let Some(Answer::Compare(ends, listing)) = self.cache.get(&key) {
            self.send(generation, DetailsReply::Ends(Box::new(ends)));
            if self.shared.is_current(generation) {
                let last = listing.map_or(DetailsReply::NoDifferences, DetailsReply::FilesFinal);
                self.send(generation, last);
            }
            return;
        }
        let repo = match self.repository() {
            Ok(repo) => repo,
            Err(error) => {
                if matches!(error, Error::Cancelled { .. }) || !self.shared.is_current(generation) {
                    return;
                }
                let ends = CompareEnds {
                    oldest: Err(error.clone()),
                    newest: Err(error.clone()),
                };
                self.send(generation, DetailsReply::Ends(Box::new(ends)));
                self.send(generation, DetailsReply::FilesFailed(error));
                return;
            }
        };

        // 1. Both ends, one read after the other, each checked for a newer request.
        let Some(oldest) = self.read_object(generation, request.oldest) else {
            return;
        };
        let Some(newest) = self.read_object(generation, request.newest) else {
            return;
        };
        let same_tree = match (&oldest, &newest) {
            (Ok(a), Ok(b)) => a.tree.is_some() && a.tree == b.tree,
            _ => false,
        };
        let ends = CompareEnds {
            oldest: oldest.map(|commit| CompareEnd::of(request.oldest, commit)),
            newest: newest.map(|commit| CompareEnd::of(request.newest, commit)),
        };
        let complete = ends.oldest.is_ok() && ends.newest.is_ok();
        self.send(generation, DetailsReply::Ends(Box::new(ends.clone())));
        if !self.alive {
            return;
        }

        // 2. The changed files: none to look for when the trees are the same.
        let listed = if same_tree {
            if !self.shared.is_current(generation) {
                return;
            }
            self.send(generation, DetailsReply::NoDifferences);
            Some(None)
        } else {
            self.files(
                generation,
                &repo,
                request.newest,
                Some(request.oldest),
                true,
            )
        };
        if let (Some(listing), true) = (listed, complete) {
            self.cache.put(key, Answer::Compare(ends, listing));
        }
    }

    /// Reads the commit `id` for the request `generation`: `None` when the request is no longer
    /// current or the read was cancelled (nothing is to be sent). A newer request (or a drop)
    /// that came before is seen here; one that comes during the read cancels it if it stalls.
    fn read_object(
        &mut self,
        generation: Generation,
        id: ObjectId,
    ) -> Option<Result<CommitObject>> {
        let ticket = self.shared.begin_object_read(generation)?;
        #[cfg(test)]
        self.shared.hooks.after_begin_object_read();
        let reader = self.reader.as_mut()?;
        reader.set_ticket(ticket);
        let commit = read_commit(reader, id);
        if matches!(commit, Err(Error::Cancelled { .. })) || !self.shared.is_current(generation) {
            return None;
        }
        Some(commit)
    }

    /// Lists the files changed from `from` (the empty tree when `None`) to `to`, sending the list
    /// and then its counts. A comparison (`comparison`) sends [`DetailsReply::NoDifferences`]
    /// for an empty list instead. Returns the final answer, `None` (an empty list of a
    /// comparison) included, when it was sent complete; `None` when it was not (a failure, a
    /// cancel, a newer request).
    fn files(
        &mut self,
        generation: Generation,
        repo: &Repository,
        to: ObjectId,
        from: Option<ObjectId>,
        comparison: bool,
    ) -> Option<Option<FileListing>> {
        let run = match ChangedFilesRun::start(repo, to, from) {
            Ok(run) => run,
            Err(error) => {
                if self.shared.is_current(generation) {
                    self.send(generation, DetailsReply::FilesFailed(error));
                }
                return None;
            }
        };
        {
            // Registered under the lock that `request` takes: either the request came before
            // (and this run is not started) or it will find the canceller.
            let mut inbox = self.shared.lock();
            if inbox.latest != generation || inbox.shutdown {
                return None; // dropping `run` kills its processes
            }
            inbox.run_cancel = Some(run.canceller());
        }
        let mut listed: Option<FileListing> = None;
        let result = {
            let (shared, sink, alive) = (&self.shared, &mut self.sink, &mut self.alive);
            run.collect_with(|files| {
                if comparison && files.is_empty() {
                    return; // answered when the run ends
                }
                if shared.is_current(generation) {
                    let listing = FileListing::new(files);
                    if !sink(DetailsEvent {
                        generation,
                        reply: DetailsReply::Files(listing.clone()),
                    }) {
                        *alive = false;
                    }
                    listed = Some(listing);
                }
            })
        };
        self.shared.lock().run_cancel = None;
        if !self.shared.is_current(generation) {
            return None;
        }
        match result {
            Ok(files) if comparison && files.is_empty() => {
                self.send(generation, DetailsReply::NoDifferences);
                Some(None)
            }
            Ok(files) => {
                let listing = match &listed {
                    Some(first) => first.with_files(files),
                    None => FileListing::new(files),
                };
                self.send(generation, DetailsReply::FilesFinal(listing.clone()));
                Some(Some(listing))
            }
            // A cancel is the user moving on: nothing to show.
            Err(Error::Cancelled { .. }) => None,
            Err(error) if listed.is_some() => {
                self.send(generation, DetailsReply::CountsFailed(error));
                None
            }
            Err(error) => {
                self.send(generation, DetailsReply::FilesFailed(error));
                None
            }
        }
    }

    /// Both parts failed for the same reason (the repository did not open).
    fn fail_both(&mut self, generation: Generation, error: Error) {
        if matches!(error, Error::Cancelled { .. }) || !self.shared.is_current(generation) {
            return;
        }
        self.send(generation, DetailsReply::Commit(Err(error.clone())));
        self.send(generation, DetailsReply::FilesFailed(error));
    }
}

/// Reads and parses a commit object, at most [`MAX_COMMIT_READ`] bytes of it.
pub(crate) fn read_commit(reader: &mut ObjectReader, id: ObjectId) -> Result<CommitObject> {
    const COMMAND: &str = "git cat-file --batch";
    let Some(mut stream) = reader.open(id)? else {
        return Err(Error::malformed_output(
            COMMAND,
            format!("the repository has no object {}", id.short_hex(7)),
        ));
    };
    if stream.kind() != ObjectKind::Commit {
        return Err(Error::malformed_output(
            COMMAND,
            format!("{} is a {}, not a commit", id.short_hex(7), stream.kind()),
        ));
    }
    let size = stream.size();
    let wanted = size.min(MAX_COMMIT_READ);
    let mut data = Vec::with_capacity(wanted as usize);
    (&mut stream)
        .take(wanted)
        .read_to_end(&mut data)
        .map_err(
            |e| match e.get_ref().and_then(|i| i.downcast_ref::<Error>()) {
                Some(error) => error.clone(),
                None => Error::git_io(COMMAND, &e),
            },
        )?;
    Ok(CommitObject::parse(&data, size > wanted))
}

/// What a kept answer answers: a commit's details and a comparison are never taken for each
/// other, even when they list the same files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Details(DetailsRequest),
    Compare(CompareRequest),
}

/// A kept answer.
#[derive(Clone, Debug)]
enum Answer {
    /// The commit and its final list.
    Commit(CommitObject, FileListing),
    /// Both ends, read, and the final list (`None`: no differences).
    Compare(CompareEnds, Option<FileListing>),
}

impl Answer {
    fn heap_bytes(&self) -> usize {
        match self {
            Answer::Commit(commit, listing) => commit.heap_bytes() + listing.heap_bytes(),
            Answer::Compare(ends, listing) => {
                let end = |end: &Result<CompareEnd>| end.as_ref().map_or(0, CompareEnd::heap_bytes);
                end(&ends.oldest)
                    + end(&ends.newest)
                    + listing.as_ref().map_or(0, FileListing::heap_bytes)
            }
        }
    }
}

/// One kept answer.
struct Entry {
    key: Key,
    answer: Answer,
    bytes: usize,
}

/// The last few finished answers, newest first, bounded by count and by bytes.
#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    bytes: usize,
}

impl Cache {
    fn get(&mut self, key: &Key) -> Option<Answer> {
        let at = self.entries.iter().position(|e| e.key == *key)?;
        let entry = self.entries.remove(at)?;
        let answer = entry.answer.clone();
        self.entries.push_front(entry);
        Some(answer)
    }

    fn put(&mut self, key: Key, answer: Answer) {
        let bytes = answer.heap_bytes();
        if bytes > CACHE_MAX_BYTES / 2 {
            return;
        }
        if let Some(at) = self.entries.iter().position(|e| e.key == key) {
            if let Some(old) = self.entries.remove(at) {
                self.bytes -= old.bytes;
            }
        }
        self.entries.push_front(Entry { key, answer, bytes });
        self.bytes += bytes;
        while self.entries.len() > CACHE_MAX_ENTRIES || self.bytes > CACHE_MAX_BYTES {
            match self.entries.pop_back() {
                Some(old) => self.bytes -= old.bytes,
                None => break,
            }
        }
    }
}

/// Hooks for the tests of the compute step: which threads computed, how many computes started,
/// and a gate that holds a compute until it opens.
#[cfg(test)]
#[derive(Default)]
struct TestHooks {
    state: Mutex<HookState>,
    gate: Condvar,
    /// The threads that freed loaded files, in order.
    freed_on: Arc<Mutex<Vec<String>>>,
}

#[cfg(test)]
#[derive(Default)]
struct HookState {
    threads: Vec<String>,
    closed: bool,
    /// Holds the file thread right after a read passed its generation check.
    read_gate_closed: bool,
    /// File reads that passed their generation check.
    reads_begun: usize,
    /// Starting the compute thread fails.
    compute_spawn_fails: bool,
    /// The next compute panics.
    panic_compute: bool,
    /// The next file read panics.
    panic_read: bool,
    /// Holds the details thread right after a commit read passed its generation check.
    object_gate_closed: bool,
    /// Commit reads that passed their generation check.
    object_reads_begun: usize,
    /// Holds the file thread when it hands a loaded file to the compute thread.
    handoff_gate_closed: bool,
    /// Loaded files that reached the hand-off.
    handoffs: usize,
}

/// Records, when dropped, the name of the thread that dropped it (tests only).
#[cfg(test)]
#[derive(Debug)]
struct DropProbe(Arc<Mutex<Vec<String>>>);

#[cfg(test)]
impl Drop for DropProbe {
    fn drop(&mut self) {
        let name = std::thread::current().name().unwrap_or("").to_string();
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(name);
    }
}

#[cfg(test)]
impl TestHooks {
    fn lock(&self) -> MutexGuard<'_, HookState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Called by the compute step before it computes: records the thread, waits at the gate.
    fn before_compute(&self) {
        let mut state = self.lock();
        let name = std::thread::current().name().unwrap_or("").to_string();
        state.threads.push(name);
        while state.closed {
            state = self.gate.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        let panics = std::mem::take(&mut state.panic_compute);
        drop(state);
        assert!(!panics, "a compute panics (test hook)");
    }

    /// Called by the file thread when it hands a loaded file on, before its check.
    fn at_handoff(&self) {
        let mut state = self.lock();
        state.handoffs += 1;
        while state.handoff_gate_closed {
            state = self.gate.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn handoffs(&self) -> usize {
        self.lock().handoffs
    }

    fn close_handoff_gate(&self) {
        self.lock().handoff_gate_closed = true;
    }

    fn open_handoff_gate(&self) {
        self.lock().handoff_gate_closed = false;
        self.gate.notify_all();
    }

    fn panic_next_compute(&self) {
        self.lock().panic_compute = true;
    }

    fn panic_next_read(&self) {
        self.lock().panic_read = true;
    }

    /// Called by the file thread after a read passed its generation check, before the request.
    fn after_begin_read(&self) {
        let mut state = self.lock();
        state.reads_begun += 1;
        while state.read_gate_closed {
            state = self.gate.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        let panics = std::mem::take(&mut state.panic_read);
        drop(state);
        assert!(!panics, "a file read panics (test hook)");
    }

    /// A probe for a loaded file.
    fn probe(&self) -> DropProbe {
        DropProbe(Arc::clone(&self.freed_on))
    }

    fn freed_on(&self) -> Vec<String> {
        self.freed_on
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn compute_spawn_fails(&self) -> bool {
        self.lock().compute_spawn_fails
    }

    fn fail_compute_spawn(&self) {
        self.lock().compute_spawn_fails = true;
    }

    /// Called by the details thread after a commit read passed its generation check.
    fn after_begin_object_read(&self) {
        let mut state = self.lock();
        state.object_reads_begun += 1;
        while state.object_gate_closed {
            state = self.gate.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn object_reads_begun(&self) -> usize {
        self.lock().object_reads_begun
    }

    fn close_object_gate(&self) {
        self.lock().object_gate_closed = true;
    }

    fn open_object_gate(&self) {
        self.lock().object_gate_closed = false;
        self.gate.notify_all();
    }

    fn reads_begun(&self) -> usize {
        self.lock().reads_begun
    }

    fn close_read_gate(&self) {
        self.lock().read_gate_closed = true;
    }

    fn open_read_gate(&self) {
        self.lock().read_gate_closed = false;
        self.gate.notify_all();
    }

    fn compute_threads(&self) -> Vec<String> {
        self.lock().threads.clone()
    }

    fn computes(&self) -> usize {
        self.lock().threads.len()
    }

    fn close_gate(&self) {
        self.lock().closed = true;
    }

    fn open_gate(&self) {
        self.lock().closed = false;
        self.gate.notify_all();
    }
}

#[cfg(test)]
mod compute_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn request(n: u8) -> Key {
        Key::Details(DetailsRequest {
            commit: ObjectId::from_bytes([n; 20]),
            first_parent: None,
        })
    }

    fn subject(answer: Option<Answer>) -> String {
        match answer {
            Some(Answer::Commit(commit, _)) => commit.subject,
            other => panic!("{other:?}"),
        }
    }

    fn commit_of(text: &str) -> CommitObject {
        CommitObject {
            subject: text.to_string(),
            ..CommitObject::default()
        }
    }

    #[test]
    fn the_cache_returns_what_was_put_and_nothing_for_another_request() {
        let mut cache = Cache::default();
        cache.put(
            request(1),
            Answer::Commit(commit_of("one"), FileListing::default()),
        );
        assert_eq!(subject(cache.get(&request(1))), "one");
        assert!(cache.get(&request(2)).is_none());
    }

    #[test]
    fn the_cache_keeps_at_most_a_fixed_number_of_answers_and_drops_the_oldest() {
        let mut cache = Cache::default();
        for n in 0..(CACHE_MAX_ENTRIES as u8 + 3) {
            cache.put(
                request(n),
                Answer::Commit(commit_of("x"), FileListing::default()),
            );
        }
        assert_eq!(cache.entries.len(), CACHE_MAX_ENTRIES);
        assert!(cache.get(&request(0)).is_none());
        assert!(cache.get(&request(CACHE_MAX_ENTRIES as u8 + 2)).is_some());
    }

    #[test]
    fn using_an_answer_makes_it_the_newest() {
        let mut cache = Cache::default();
        for n in 0..CACHE_MAX_ENTRIES as u8 {
            cache.put(
                request(n),
                Answer::Commit(commit_of("x"), FileListing::default()),
            );
        }
        assert!(cache.get(&request(0)).is_some()); // the oldest, used again
        cache.put(
            request(100),
            Answer::Commit(commit_of("x"), FileListing::default()),
        );
        assert!(
            cache.get(&request(0)).is_some(),
            "it was used last, so it stays"
        );
        assert!(cache.get(&request(1)).is_none(), "the next oldest went");
    }

    #[test]
    fn the_cache_is_bounded_by_bytes_not_only_by_count() {
        let mut cache = Cache::default();
        let text = "m".repeat(CACHE_MAX_BYTES / 3);
        for n in 0..5 {
            cache.put(
                request(n),
                Answer::Commit(commit_of(&text), FileListing::default()),
            );
        }
        assert!(cache.bytes <= CACHE_MAX_BYTES, "{} bytes", cache.bytes);
        assert!(cache.entries.len() <= 3);
        assert_eq!(
            cache.bytes,
            cache.entries.iter().map(|e| e.bytes).sum::<usize>()
        );
    }

    #[test]
    fn an_answer_larger_than_half_the_budget_is_not_kept() {
        let mut cache = Cache::default();
        let text = "m".repeat(CACHE_MAX_BYTES / 2 + 1);
        cache.put(
            request(1),
            Answer::Commit(commit_of(&text), FileListing::default()),
        );
        assert!(cache.entries.is_empty());
        assert_eq!(cache.bytes, 0);
    }

    #[test]
    fn putting_the_same_request_again_replaces_it_without_double_counting() {
        let mut cache = Cache::default();
        cache.put(
            request(1),
            Answer::Commit(commit_of("first"), FileListing::default()),
        );
        let one = cache.bytes;
        cache.put(
            request(1),
            Answer::Commit(commit_of("second"), FileListing::default()),
        );
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes, one + "second".len() - "first".len());
        assert_eq!(subject(cache.get(&request(1))), "second");
    }
}
