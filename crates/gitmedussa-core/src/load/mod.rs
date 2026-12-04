//! The commit loader: starts `git log` on a background thread and sends compact batches.
//!
//! [`start_load`] returns at once with a [`LoadHandle`]. The thread it starts finds and checks
//! `git`, opens the repository, then streams the history and sends [`LoadEvent`]s to the sink
//! callback the caller gave. It needs no window and no application: it can be started at the very
//! top of the program.
//!
//! # What runs, and in what order
//!
//! 1. `git log` is started first, at once, in the folder given (it needs no answer from the
//!    next two steps), so its start-up overlaps theirs.
//! 2. On a second thread, `git for-each-ref` lists the refs (and, only when HEAD is on no
//!    branch, `git rev-parse --verify --quiet HEAD` finds the detached head). The result is sent
//!    as `RefsKnown` as soon as it is ready, after `Opened`.
//! 3. On the loader thread, `git --version` is checked and the repository is opened (one
//!    `git rev-parse`); then `Opened` is sent.
//! 4. The history is read from the `git log` stream and sent in batches: the first as soon as it
//!    is parsed, the rest every few thousand commits.
//! 5. `Finished { total }` goes out after the refs have been sent.
//!
//! # The log
//!
//! ```text
//! git log --date-order --date=raw -z --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s
//!         --branches --remotes --tags HEAD --
//! ```
//!
//! With `GIT_FLUSH=0`. Six NUL-terminated fields per commit: id, parent ids, author date (seconds
//! and offset), author name, author email, subject. No field can hold a NUL, so the record
//! boundaries are certain whatever a commit contains. `--date-order` puts parents below their
//! children. `--all` is not used: it would add `refs/stash` and `refs/notes`. `HEAD` is there so a
//! detached head shows; when it is unborn (an empty repository, or `checkout --orphan`) Git
//! refuses it (the error names `HEAD`) and the run is repeated once without it.
//!
//! # Stopping
//!
//! [`LoadHandle::cancel`], dropping the handle, or the sink returning `false` stops the load: every
//! `git` run is killed, the thread ends, and no further event is sent (a stopped load has no
//! final event: nobody is listening). Every other end is exactly one `Finished` or `Failed`, and
//! every failure is a `Failed`, never a panic.

mod control;
mod fields;
mod record;
mod refs;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use control::{Control, Sink};
use fields::FieldReader;
pub(crate) use record::RawCommit;
use record::{RecordError, RecordReader, LOG_FORMAT};
use refs::{parse_for_each_ref, parse_head, FOR_EACH_REF_ARGS};

use crate::commit::RowIndex;
use crate::error::Error;
use crate::event::{LoadEvent, RepositoryInfo};
use crate::git::{find_git, Git, GitCommand, GitStream};
use crate::refs::GitRef;
use crate::store::{CommitBatch, CommitBatchBuilder};

/// What to load and how to cut it into batches.
#[derive(Clone, Debug)]
pub struct LoadOptions {
    /// The `git` program to use instead of the one on `PATH`.
    pub git: Option<PathBuf>,
    /// The most commits in the first batch, which is also sent as soon as Git's output so far
    /// has been parsed, even if it holds fewer.
    pub first_batch: usize,
    /// The most commits in each later batch.
    pub batch: usize,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            git: None,
            first_batch: 64,
            batch: 4096,
        }
    }
}

/// How much of Git's output is read at a time.
const READ_BLOCK: usize = 256 * 1024;

/// After the first batch, a batch that is not full is sent when Git's output so far has been
/// parsed and this long has passed since the last one.
const PARTIAL_BATCH_AFTER: Duration = Duration::from_millis(30);

/// A load in progress. Dropping it cancels the load.
#[derive(Debug)]
pub struct LoadHandle {
    control: Arc<Control>,
    thread: Option<JoinHandle<()>>,
}

impl LoadHandle {
    /// Stops the load: `git` is killed and the thread ends promptly. No further event is sent,
    /// not even a final one. Calling it again, or after the load ended, does nothing.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    /// True when the loader thread has ended.
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for the loader thread to end (it ends by itself, or after [`LoadHandle::cancel`]).
    pub fn join(mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for LoadHandle {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

/// Starts loading the history of the repository around `folder` on a new thread, and returns at
/// once.
///
/// The thread calls `sink` with each [`LoadEvent`], in order: `Opened`, then batches and one
/// `RefsKnown` (in either order), then one `Finished` or `Failed`. `sink` runs on the loader
/// threads, so it should only hand the event over (send it on a channel and wake the view): it
/// returns `false` to stop the load. The error is only for a thread that could not be started.
///
/// Callable before any window or application exists.
pub fn start_load<F>(
    folder: impl Into<PathBuf>,
    options: LoadOptions,
    sink: F,
) -> io::Result<LoadHandle>
where
    F: FnMut(LoadEvent<CommitBatch>) -> bool + Send + 'static,
{
    let control = Control::new();
    let job = Job {
        folder: folder.into(),
        options,
        sink: Sink::new(Box::new(sink), Arc::clone(&control)),
        control: Arc::clone(&control),
    };
    let thread = std::thread::Builder::new()
        .name("gitmedussa-loader".into())
        .spawn(move || run(&job))?;
    Ok(LoadHandle {
        control,
        thread: Some(thread),
    })
}

/// Everything the loader's threads share.
struct Job {
    folder: PathBuf,
    options: LoadOptions,
    sink: Sink,
    control: Arc<Control>,
}

/// The loader thread: does the load and sends its last event.
fn run(job: &Job) {
    let last = match load(job) {
        Ok(Some(total)) => LoadEvent::Finished { total },
        Ok(None) => return, // stopped: nobody is listening
        Err(error) => LoadEvent::Failed(error),
    };
    job.sink.send(last);
}

/// Why the history could not be read: opening failed (the more exact error stands), or the log
/// did (a failing ref listing is the better explanation).
enum Failure {
    Open(Error),
    Log(Error),
}

/// The whole load. `Some(total)` when it finished, `None` when it was stopped.
fn load(job: &Job) -> Result<Option<RowIndex>, Error> {
    let program = find_git(job.options.git.as_deref())?;
    std::thread::scope(|scope| {
        let refs = std::thread::Builder::new()
            .name("gitmedussa-refs".into())
            .spawn_scoped(scope, || list_refs(job, &program))
            .map_err(|e| Error::git_io("git for-each-ref", &e))?;
        let history = read_history(job, &program);
        if !matches!(history, Ok(Some(_))) {
            job.control.halt(); // the refs run is no longer wanted
        }
        let refs = refs.join().unwrap_or_else(|_| {
            Err(Error::malformed_output(
                "git for-each-ref",
                "the refs thread failed",
            ))
        });
        match (history, refs) {
            (Err(Failure::Open(e)), _) => Err(e),
            (Err(Failure::Log(_)), Err(refs_error)) => Err(refs_error),
            (Err(Failure::Log(e)), Ok(())) => Err(e),
            (Ok(_), Err(refs_error)) => Err(refs_error),
            (Ok(done), Ok(())) => Ok(done),
        }
    })
}

/// A `git` run in the folder to open, outside `Repository` (which exists only after opening).
fn git_command(job: &Job, program: &Path) -> GitCommand {
    GitCommand::new(program).current_dir(&job.folder)
}

/// The arguments of `git log` (see the module documentation).
fn log_command(job: &Job, program: &Path, with_head: bool) -> GitCommand {
    let mut cmd = git_command(job, program)
        .env("GIT_FLUSH", "0")
        .args(["log", "--date-order", "--date=raw", "-z", LOG_FORMAT])
        .args(["--branches", "--remotes", "--tags"]);
    if with_head {
        cmd = cmd.arg("HEAD");
    }
    // The `--` says everything before it is a revision: a file called `HEAD` in the folder
    // cannot make Git ask which one is meant.
    cmd.arg("--")
}

/// Checks Git, opens the repository, sends `Opened`, then reads the log.
fn read_history(job: &Job, program: &Path) -> Result<Option<RowIndex>, Failure> {
    // Started before the checks, so Git's own start-up overlaps them. If it cannot even start,
    // the checks below find the reason.
    let mut early = log_command(job, program, true).stream().ok();
    let git = Git::at(program).map_err(Failure::Open)?;
    let repo = git.open(&job.folder).map_err(Failure::Open)?;
    let info = RepositoryInfo {
        work_tree: repo.work_tree().map(Path::to_path_buf),
        git_dir: repo.git_dir().to_path_buf(),
        is_bare: repo.is_bare(),
        commit_graph: repo.commit_graph(),
    };
    if !job.sink.send_opened(info) {
        return Ok(None);
    }
    let mut progress = Progress::new();
    let mut with_head = true;
    loop {
        let stream = match early.take() {
            Some(stream) => stream,
            None => log_command(job, program, with_head)
                .stream()
                .map_err(Failure::Log)?,
        };
        match read_log(job, stream, &mut progress) {
            LogEnd::Done => {
                let total = RowIndex::try_from(progress.total).map_err(|_| {
                    Failure::Log(Error::malformed_output(
                        "git log",
                        "more than 4 billion commits",
                    ))
                })?;
                return Ok(Some(total));
            }
            LogEnd::Stopped => return Ok(None),
            // Git refuses `HEAD` when it is unborn; try again without it. Any other failure
            // is reported as it is.
            LogEnd::Failed(Error::GitFailed { ref stderr, .. })
                if with_head && progress.total == 0 && stderr.contains("HEAD") =>
            {
                with_head = false;
            }
            LogEnd::Failed(error) => return Err(Failure::Log(error)),
        }
    }
}

/// The batch being built and what has been sent.
struct Progress {
    builder: CommitBatchBuilder,
    total: u64,
    first_sent: bool,
    last_sent: Instant,
}

impl Progress {
    fn new() -> Progress {
        Progress {
            builder: CommitBatchBuilder::new(),
            total: 0,
            first_sent: false,
            last_sent: Instant::now(),
        }
    }

    /// Sends what has been built. False when the load was stopped.
    fn send(&mut self, job: &Job) -> bool {
        if self.builder.is_empty() {
            return true;
        }
        let batch = self.builder.take_batch();
        self.total += batch.len() as u64;
        self.first_sent = true;
        self.last_sent = Instant::now();
        job.sink.send(LoadEvent::Commits(batch))
    }
}

/// How one run of `git log` ended.
enum LogEnd {
    /// Read to the end, and Git exited cleanly.
    Done,
    /// Cancelled, or the sink said stop, or the load is being halted for another reason.
    Stopped,
    Failed(Error),
}

fn read_log(job: &Job, stream: GitStream, progress: &mut Progress) -> LogEnd {
    let run = job.control.register(stream.canceller());
    let mut fields = FieldReader::new(stream, READ_BLOCK);
    let mut record = RecordReader::default();
    let ended = loop {
        if job.control.is_cancelled() {
            break Ok(());
        }
        match record.read(&mut fields) {
            Ok(true) => {}
            Ok(false) => break Ok(()),
            Err(e) => break Err(e),
        }
        let Some(commit) = record.commit() else {
            break Err(RecordError::Fatal(Error::malformed_output(
                "git log",
                "a record without commit data",
            )));
        };
        progress.builder.push_raw(&commit);
        let limit = if progress.first_sent {
            job.options.batch
        } else {
            job.options.first_batch
        };
        let output_parsed = fields.is_drained()
            && (!progress.first_sent || progress.last_sent.elapsed() >= PARTIAL_BATCH_AFTER);
        if (progress.builder.len() >= limit.max(1) || output_parsed) && !progress.send(job) {
            break Ok(());
        }
    };
    job.control.release(run);
    let stream = fields.into_inner();
    if job.control.is_cancelled() {
        return LogEnd::Stopped; // dropping the stream kills and reaps Git
    }
    // Rows already parsed are good whatever came after them.
    if !progress.send(job) {
        return LogEnd::Stopped;
    }
    let exit = |stream: GitStream| stream.finish().err();
    match ended {
        Err(RecordError::Fatal(e)) => LogEnd::Failed(e),
        Err(RecordError::Truncated) => match exit(stream) {
            // Git's own failure says why the output stopped.
            Some(_) if job.control.is_halted() => LogEnd::Stopped,
            Some(e) => LogEnd::Failed(e),
            None => LogEnd::Failed(Error::malformed_output(
                "git log",
                "the output ended inside a record",
            )),
        },
        Ok(()) => match exit(stream) {
            None => LogEnd::Done,
            Some(_) if job.control.is_halted() => LogEnd::Stopped,
            Some(e) => LogEnd::Failed(e),
        },
    }
}

/// How a run to the end ended, when it did not give output.
enum RunEnd {
    /// The load is being stopped; the run was killed.
    Halted,
    Failed(Error),
}

/// Runs `cmd` to the end and returns its output, stoppable from outside.
fn run_to_end(job: &Job, cmd: GitCommand) -> Result<Vec<u8>, RunEnd> {
    let mut stream = cmd.stream().map_err(RunEnd::Failed)?;
    let run = job.control.register(stream.canceller());
    let mut out = Vec::new();
    let read = io::Read::read_to_end(&mut stream, &mut out);
    job.control.release(run);
    if job.control.is_halted() {
        return Err(RunEnd::Halted);
    }
    if let Err(e) = read {
        return Err(RunEnd::Failed(Error::git_io(stream.label(), &e)));
    }
    stream.finish().map_err(RunEnd::Failed)?;
    Ok(out)
}

/// The refs thread: lists the refs and sends them. An error stops the log too.
fn list_refs(job: &Job, program: &Path) -> Result<(), Error> {
    let fail = |error: Error| {
        job.control.halt();
        Err(error)
    };
    let cmd = git_command(job, program).args(FOR_EACH_REF_ARGS);
    let output = match run_to_end(job, cmd) {
        Ok(output) => output,
        Err(RunEnd::Halted) => return Ok(()),
        Err(RunEnd::Failed(e)) => return fail(e),
    };
    let parsed = match parse_for_each_ref(&output) {
        Ok(parsed) => parsed,
        Err(e) => return fail(e),
    };
    let mut refs: Vec<GitRef> = parsed.refs;
    if !parsed.head_on_branch {
        let cmd = git_command(job, program).args(["rev-parse", "--verify", "--quiet", "HEAD"]);
        match run_to_end(job, cmd) {
            Ok(output) => match parse_head(&output) {
                Ok(head) => refs.extend(head),
                Err(e) => return fail(e),
            },
            Err(RunEnd::Halted) => return Ok(()),
            // An unborn HEAD: nothing to label.
            Err(RunEnd::Failed(Error::GitFailed { .. })) => {}
            Err(RunEnd::Failed(e)) => return fail(e),
        }
    }
    job.sink.send_refs(refs);
    Ok(())
}
