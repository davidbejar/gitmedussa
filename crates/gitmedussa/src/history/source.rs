//! Where the screen's rows and diff sides come from: what the screen asks of Git, and how a run is
//! stopped.
//!
//! The screen talks to a [`HistorySource`], one per open screen. The real one
//! ([`real_source`]) runs Git on threads of its own and sends [`Message`]s over a channel that a
//! foreground task of the screen drains; a test puts a hand in its place and sends the messages
//! itself, in any shape. Nothing here touches GPUI.
//!
//! # Runs and stopping
//!
//! The screen starts at most three kinds of Git work: the earlier history (one `git log`), the
//! later commits (one `git merge-base`, then one `git log`, more for a file that moved) and the
//! reads of the trees of the selected row (one long-lived `git cat-file` per screen). Every one
//! of them is stopped by [`HistorySource::stop`], which the screen calls when it closes and which
//! the source calls itself when it is dropped, so a closed tab, a closed window and a replaced
//! page all end the processes. Stopping kills the `git` children and returns at once.
//!
//! A [`Stop`] is how a worker thread learns it must end and how the processes it started are
//! killed. The processes of a run are known only to the worker (`start_later` waits for a
//! `merge-base` before it has a log to name), so a worker registers each kill as it starts the
//! process: a kill registered after the stop was called runs at once.

use super::chunk::Chunk;
use super::sides::{reader_objects, request_for, sides_of, Sides};
use futures::channel::mpsc::UnboundedSender;
use gitmedussa_core::details::STALLED_READ_AFTER;
use gitmedussa_core::{
    Error, FileLogCancel, FileLogRequest, FileLogRun, FileLogStatus, Git, LaterCommitsRequest,
    ObjectCancel, ObjectId, ObjectReader, Repository, Result,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::Duration;

/// What a source sends to the screen.
#[derive(Debug)]
pub enum Message {
    /// Rows of the earlier history, newest first.
    Rows(Chunk),
    /// The earlier history ended.
    Ended(Result<()>),
    /// Rows of the later commits, newest first.
    LaterRows(Chunk),
    /// The later commits ended; a run that was not meaningful (the start is not on the
    /// checked-out branch) ends without rows.
    LaterEnded(Result<()>),
    /// The sides of the row asked for with this job number.
    Sides {
        /// The number the screen gave the job.
        job: u64,
        /// The sides, or why they could not be read.
        result: Result<Sides>,
    },
}

/// The channel a source sends on.
pub type Sender = UnboundedSender<Message>;

/// What the screen wants the sides of.
#[derive(Clone, Debug)]
pub struct SidesJob {
    /// A number the answer carries back; the screen takes only the latest.
    pub job: u64,
    /// The commit of the row.
    pub commit: ObjectId,
    /// Its first parent.
    pub parent: Option<ObjectId>,
    /// What the commit did to the file.
    pub status: FileLogStatus,
    /// The path at the commit.
    pub path: Vec<u8>,
    /// For a rename or a copy, the path before.
    pub old_path: Option<Vec<u8>>,
}

impl SidesJob {
    /// The request for the diff view's worker once the sides are known.
    pub fn request(&self, sides: Sides, ignore_whitespace: bool) -> gitmedussa_core::FileRequest {
        request_for(
            self.commit,
            &self.path,
            self.status,
            sides,
            ignore_whitespace,
        )
    }
}

/// What one open screen asks of Git. All calls return at once.
pub trait HistorySource {
    /// Starts the earlier history; its rows and its end arrive as messages.
    fn start_log(&mut self, request: FileLogRequest, out: Sender);
    /// Starts the later commits.
    fn start_later(&mut self, request: LaterCommitsRequest, out: Sender);
    /// Asks for the sides of a row; an older job that is not answered yet is dropped.
    fn start_sides(&mut self, job: SidesJob, out: Sender);
    /// Stops everything started: every `git` child is killed. The source can be used again (a
    /// new run starts afresh) but the screen does not.
    fn stop(&mut self);
}

/// How a screen's source is made for the repository at a folder.
pub type StartHistory = Rc<dyn Fn(&Path) -> Box<dyn HistorySource>>;

/// The source of the application: the installed `git`.
pub fn real_source() -> StartHistory {
    Rc::new(|folder| Box::new(RealSource::new(folder, None, STALLED_READ_AFTER)))
}

/// The source with `git` given by path (tests use a stand-in).
pub fn source_with_git(git: PathBuf) -> StartHistory {
    source_with_git_and_stall(git, STALLED_READ_AFTER)
}

/// Like [`source_with_git`], with the time after which a read of the sides counts as stalled
/// (tests only: the application uses [`gitmedussa_core::details::STALLED_READ_AFTER`]).
#[doc(hidden)]
pub fn source_with_git_and_stall(git: PathBuf, stalled_after: Duration) -> StartHistory {
    Rc::new(move |folder| Box::new(RealSource::new(folder, Some(git.clone()), stalled_after)))
}

/// Ends worker threads and kills their processes.
#[derive(Clone, Default)]
pub struct Stop {
    inner: Arc<StopInner>,
}

#[derive(Default)]
struct StopInner {
    stopped: AtomicBool,
    kills: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
}

impl Stop {
    /// A stop that has not been called.
    pub fn new() -> Stop {
        Stop::default()
    }

    /// Whether [`Stop::stop`] was called.
    pub fn is_stopped(&self) -> bool {
        self.inner.stopped.load(Ordering::SeqCst)
    }

    /// Ends the work: every registered kill runs now. Returns at once.
    pub fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        let kills = self
            .inner
            .kills
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for kill in kills.iter() {
            kill();
        }
    }

    /// Adds a way to kill a process that was just started. When the stop was called already, it
    /// runs at once.
    pub fn register(&self, kill: impl Fn() + Send + Sync + 'static) {
        let mut kills = self
            .inner
            .kills
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        kills.push(Box::new(kill));
        if self.is_stopped() {
            if let Some(kill) = kills.last() {
                kill();
            }
        }
    }
}

struct RealSource {
    folder: PathBuf,
    git: Option<PathBuf>,
    stop: Stop,
    sides: Option<SidesWorker>,
    stalled_after: Duration,
}

impl RealSource {
    fn new(folder: &Path, git: Option<PathBuf>, stalled_after: Duration) -> RealSource {
        RealSource {
            folder: folder.to_path_buf(),
            git,
            stop: Stop::new(),
            sides: None,
            stalled_after,
        }
    }
}

fn open(folder: &Path, git: Option<&Path>) -> Result<Repository> {
    Git::start(git)?.open(folder)
}

impl HistorySource for RealSource {
    fn start_log(&mut self, request: FileLogRequest, out: Sender) {
        let (folder, git, stop) = (self.folder.clone(), self.git.clone(), self.stop.clone());
        spawn("file-history-log", move || {
            let result = (|| {
                let repo = open(&folder, git.as_deref())?;
                if stop.is_stopped() {
                    return Err(Error::cancelled("git log"));
                }
                let run = FileLogRun::start(&repo, &request)?;
                let canceller = run.canceller();
                stop.register(move || canceller.cancel());
                run.collect_with(|batch| {
                    !stop.is_stopped()
                        && out
                            .unbounded_send(Message::Rows(Chunk::from_batch(&batch)))
                            .is_ok()
                })
                .map(|_| ())
            })();
            let _ = out.unbounded_send(Message::Ended(result));
        });
    }

    fn start_later(&mut self, request: LaterCommitsRequest, out: Sender) {
        let (folder, git, stop) = (self.folder.clone(), self.git.clone(), self.stop.clone());
        spawn("file-history-later", move || {
            let result = (|| {
                let repo = open(&folder, git.as_deref())?;
                if stop.is_stopped() {
                    return Err(Error::cancelled("git log"));
                }
                // Waits for one `git merge-base`: this is why it is on a thread. The cancel is
                // registered before the wait, so a stop kills that `git` too.
                let cancel = FileLogCancel::new();
                let for_stop = cancel.clone();
                stop.register(move || for_stop.cancel());
                let Some(run) = FileLogRun::start_later_with(&repo, &request, &cancel)? else {
                    return Ok(());
                };
                run.collect_with(|batch| {
                    !stop.is_stopped()
                        && out
                            .unbounded_send(Message::LaterRows(Chunk::from_batch(&batch)))
                            .is_ok()
                })
                .map(|_| ())
            })();
            let _ = out.unbounded_send(Message::LaterEnded(result));
        });
    }

    fn start_sides(&mut self, job: SidesJob, out: Sender) {
        let worker = self.sides.get_or_insert_with(|| {
            SidesWorker::start(
                self.folder.clone(),
                self.git.clone(),
                self.stalled_after,
                out.clone(),
            )
        });
        worker.ask(job);
    }

    fn stop(&mut self) {
        self.stop.stop();
        // Dropping the worker ends its thread and its `cat-file`.
        self.sides = None;
    }
}

impl Drop for RealSource {
    fn drop(&mut self) {
        HistorySource::stop(self);
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    // A thread that cannot be made leaves the screen loading; the error is the thread's own.
    let _ = std::thread::Builder::new().name(name.into()).spawn(work);
}

/// The thread that reads the trees of the selected row, with one `cat-file` kept for the screen.
struct SidesWorker {
    jobs: mpsc::Sender<SidesJob>,
    latest: Arc<AtomicU64>,
    /// The reader's canceller, once the thread has made the reader.
    cancel: Arc<Mutex<Option<ObjectCancel>>>,
    /// How long a read may take before the next selection cuts it short.
    stalled_after: Duration,
}

impl SidesWorker {
    fn start(
        folder: PathBuf,
        git: Option<PathBuf>,
        stalled_after: Duration,
        out: Sender,
    ) -> SidesWorker {
        let (jobs, inbox) = mpsc::channel::<SidesJob>();
        let latest = Arc::new(AtomicU64::new(0));
        let cancel: Arc<Mutex<Option<ObjectCancel>>> = Arc::default();
        let (seen, hook) = (Arc::clone(&latest), Arc::clone(&cancel));
        spawn("file-history-sides", move || {
            let mut reader: Option<ObjectReader> = None;
            while let Ok(mut job) = inbox.recv() {
                while let Ok(newer) = inbox.try_recv() {
                    job = newer;
                }
                if job.job != seen.load(Ordering::SeqCst) {
                    continue;
                }
                let result = (|| {
                    if reader.is_none() {
                        let made = ObjectReader::new(&open(&folder, git.as_deref())?);
                        *hook.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some(made.canceller());
                        reader = Some(made);
                    }
                    let reader = reader.as_mut().expect("the reader was made");
                    sides_of(
                        &mut reader_objects(reader),
                        job.commit,
                        job.parent,
                        job.status,
                        &job.path,
                        job.old_path.as_deref(),
                    )
                })();
                if job.job != seen.load(Ordering::SeqCst) {
                    continue; // a newer row was asked for while this one was read
                }
                if out
                    .unbounded_send(Message::Sides {
                        job: job.job,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        SidesWorker {
            jobs,
            latest,
            cancel,
            stalled_after,
        }
    }

    fn ask(&self, job: SidesJob) {
        self.latest.store(job.job, Ordering::SeqCst);
        // Only a read that has stalled is cut short, as the details worker does: killing a read
        // that is going well would start a new `cat-file` for every selection. The worker drops
        // the answer of a job that is no longer the latest, so a slow old read is never shown.
        if let Some(cancel) = &*self.cancel.lock().unwrap_or_else(PoisonError::into_inner) {
            cancel.cancel_if_stalled(self.stalled_after);
        }
        let _ = self.jobs.send(job);
    }
}

impl Drop for SidesWorker {
    fn drop(&mut self) {
        // The thread ends when the jobs channel closes (this struct's field drops after this);
        // a read in flight is cut short.
        self.latest.store(u64::MAX, Ordering::SeqCst);
        if let Some(cancel) = &*self.cancel.lock().unwrap_or_else(PoisonError::into_inner) {
            cancel.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_kill_registered_after_the_stop_runs_at_once() {
        let stop = Stop::new();
        let killed = Arc::new(AtomicUsize::new(0));
        let before = Arc::clone(&killed);
        stop.register(move || {
            before.fetch_add(1, Ordering::SeqCst);
        });
        assert!(!stop.is_stopped());
        assert_eq!(killed.load(Ordering::SeqCst), 0);
        stop.stop();
        assert_eq!(killed.load(Ordering::SeqCst), 1);
        let after = Arc::clone(&killed);
        stop.register(move || {
            after.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(killed.load(Ordering::SeqCst), 2);
        assert!(stop.is_stopped());
    }
}
