//! The commit loader: starts `git log` on a background thread and sends compact batches.
//!
//! [`start_load`] returns at once with a [`LoadHandle`]. The thread it starts finds and checks
//! `git`, opens the repository, then streams the history and sends [`LoadEvent`]s to the sink
//! callback the caller gave. It needs no window and no application: it can be started at the very
//! top of the program.
//!
//! # What runs, and in what order
//!
//! 1. `git --version` is checked and the repository is opened (one `git rev-parse`); then
//!    `Opened` is sent. Nothing else runs on the folder before both have passed: an unchecked
//!    `git` never runs there, and a folder Git refuses is never read.
//! 2. The stash commits are read from the reflog file of `refs/stash` (one `stat`, and no `git`
//!    run, for a repository without stashes); they become more starts of the log (see "Stashes"
//!    below). Only where that file cannot say (the newer ref storage, a file that is no plain
//!    file, too large or not in the usual shape) does one typed run list the stashes first.
//! 3. `git log` is started as a typed run of the Git engine, so it reads the repository that
//!    was opened and no other, whatever that repository's config says, and so it can never start
//!    an external diff or textconv program (the history prints no patches, but its run starts
//!    with `--no-ext-diff --no-textconv --submodule=short` like every patch-printing run).
//! 4. On a second thread, in parallel with the log, `git for-each-ref` lists the refs (and, only
//!    when HEAD is on no branch, `git rev-parse --verify --quiet HEAD` finds the detached head),
//!    also typed runs. The result is sent as `RefsKnown` when it is ready. With stashes, a third
//!    thread runs the stash listing (messages, dates, numbers) beside the log.
//! 5. The history is read from the `git log` stream and sent in batches: the first as soon as it
//!    is parsed, the rest every few thousand commits.
//! 6. `Finished { total }` goes out after the refs have been sent.
//!
//! # The log
//!
//! ```text
//! git log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z
//!         --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags HEAD --
//! ```
//!
//! With `GIT_FLUSH=0`. Six NUL-terminated fields per commit: id, parent ids, author date (seconds
//! and offset), author name, author email, subject. No field can hold a NUL, so the record
//! boundaries are certain whatever a commit contains. `--date-order` puts parents below their
//! children. `--all` is not used: it would add `refs/stash` and `refs/notes`. `HEAD` is there so a
//! detached head shows; when it is unborn (an empty repository, or `checkout --orphan`) Git
//! refuses it (the error names `HEAD`) and the run is repeated once without it.
//!
//! # Stashes
//!
//! The log is started from the stash commits too: their ids are written to its stdin, one per
//! line (`--stdin`), never put on the command line, so any number of stashes works. A stash made
//! on a commit no branch reaches still has its row and its base.
//!
//! Which of them is a stash is decided from the log's own records, as they come (see
//! `stashes.rs`). A start with two or three parents is a stash when the record of its second
//! parent (the index commit) has only the first parent as its parent, and the record of its
//! third (the untracked files), if there is one, has no parent; and when the stash listing has
//! it. A stash is one row with the commit it was made on as its only parent. The records of its
//! helper commits are not rows, unless a ref points at one (`HEAD` included) or a row has one as
//! a parent: nothing a user can see in the history is hidden, and no row's parent is missing.
//! Anything else in the reflog, a merge for example, is no stash: it is a row with its own
//! parents.
//!
//! The records from a stash commit on are held back until its helpers' records have come (right
//! after it, as the log is in date order and a parent comes after its child), at most 1,024 of
//! them: a stash whose helpers are not there by then is no stash. A helper is dropped only once
//! the refs are known, so the first rows of a repository with stashes can wait for the ref
//! listing and the stash listing, in all at most `LoadOptions::stash_wait`; past it nothing is
//! dropped and no entry is a stash. A repository without stashes pays nothing for any of this.
//!
//! `StashesKnown` is sent after the batch that holds the rows of the stashes it lists, and sent
//! again, longer, after a later batch if more stashes proved to be stashes. It lists only the
//! stashes that have a row. If the log cannot be run with the stash commits, or fails before any
//! row was read, it is run again without them: the load still ends, and no stash is announced.
//! A listing that fails costs the stashes, never the history.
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
mod stashes;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use control::{Control, Sink};
use fields::FieldReader;
pub(crate) use record::RawCommit;
use record::{RecordError, RecordReader};
use refs::{parse_for_each_ref, parse_head};
use stashes::{reflog_starts, Facts, Reflog, StashFilter};

use crate::commit::RowIndex;
use crate::error::Error;
use crate::event::{LoadEvent, RepositoryInfo};
use crate::git::{find_git, Git, GitStream, Repository, Run};
use crate::oid::ObjectId;
use crate::refs::GitRef;
use crate::stash::{parse_list, Stash};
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
    /// In a repository with stashes: how long in all the log reader waits for what other threads
    /// find out (where the refs point, which entries the stash listing has) before it goes on
    /// without it. Past this a commit is kept as it is, so nothing is ever hidden on a guess; a
    /// stash that was not confirmed then has no stash row.
    pub stash_wait: Duration,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            git: None,
            first_batch: 64,
            batch: 4096,
            stash_wait: STASH_WAIT,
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

/// The whole load. `Some(total)` when it finished, `None` when it was stopped.
fn load(job: &Job) -> Result<Option<RowIndex>, Error> {
    let git = Git::at(find_git(job.options.git.as_deref())?)?;
    let repo = git.open(&job.folder)?;
    let info = RepositoryInfo {
        work_tree: repo.work_tree().map(Path::to_path_buf),
        git_dir: repo.git_dir().to_path_buf(),
        is_bare: repo.is_bare(),
        commit_graph: repo.commit_graph(),
    };
    if !job.sink.send_opened(info) {
        return Ok(None);
    }
    // The commits the stashes are, as the log's extra starts. Read from a file: no run, and no
    // wait, unless the file cannot say (see `reflog_starts`).
    let (starts, early) = match reflog_starts(repo.common_dir()) {
        Reflog::Absent => (Vec::new(), None),
        Reflog::Starts(starts) => (starts, None),
        Reflog::Unreadable => match read_stashes(job, &repo) {
            Ok(listed) => (listed.iter().map(|s| s.id).collect(), Some(Ok(listed))),
            Err(RunEnd::Halted) => return Ok(None),
            // A listing that fails costs the stashes, never the history.
            Err(RunEnd::Failed(_)) => (Vec::new(), Some(Err(()))),
        },
    };
    let facts = Facts::new(job.options.stash_wait);
    let list_beside = !starts.is_empty() && early.is_none();
    match early {
        Some(Ok(listed)) => facts.publish_listing(listed),
        Some(Err(())) => facts.listing_unknown(),
        None if starts.is_empty() => facts.listing_unknown(),
        None => {}
    }
    let mut stashes = Stashes::new(starts, &facts);
    // The log first, so its start is not behind the other threads'.
    let log = repo.stream(Run::History {
        with_head: true,
        starts: stashes.filter.starts(),
    })?;
    let with_stashes = !stashes.filter.is_empty();
    std::thread::scope(|scope| {
        let refs = match std::thread::Builder::new()
            .name("gitmedussa-refs".into())
            .spawn_scoped(scope, || {
                let needed = with_stashes.then_some(&facts);
                let listed = list_refs(job, &repo, needed);
                // Whatever happened, nobody keeps waiting for the refs.
                facts.refs_unknown();
                listed
            }) {
            Ok(refs) => refs,
            Err(e) => {
                job.control.halt(); // `log` is dropped below: Git is killed
                return Err(Error::git_io("git for-each-ref", &e));
            }
        };
        // The listing beside the log: a thread that cannot be started, or a run that fails, costs
        // the stashes (nothing is taken for one that the listing did not confirm).
        let listing = list_beside
            .then(|| {
                std::thread::Builder::new()
                    .name("gitmedussa-stashes".into())
                    .spawn_scoped(scope, || match read_stashes(job, &repo) {
                        Ok(listed) => facts.publish_listing(listed),
                        Err(_) => facts.listing_unknown(),
                    })
                    .ok()
            })
            .flatten();
        if list_beside && listing.is_none() {
            facts.listing_unknown();
        }
        let history = read_history(job, &repo, log, &mut stashes);
        if !matches!(history, Ok(Some(_))) {
            job.control.halt(); // the refs run is no longer wanted
        }
        if let Some(listing) = listing {
            let _ = listing.join();
        }
        let refs = refs.join().unwrap_or_else(|_| {
            Err(Error::malformed_output(
                "git for-each-ref",
                "the refs thread failed",
            ))
        });
        match (history, refs) {
            // A failing ref listing halts the log, so it is the better explanation.
            (_, Err(refs_error)) => Err(refs_error),
            (history, Ok(())) => history,
        }
    })
}

/// The default [`LoadOptions::stash_wait`]. On a 100,000-commit repository with 1,500 refs and
/// stashes the refs and the listing are known 40 ms before the first rows (the wait is zero);
/// on a machine loaded to a load average of 50 the waits seen were 2 to 45 ms. This leaves five
/// times the longest of them, and caps what a slow ref listing can add to the first rows.
const STASH_WAIT: Duration = Duration::from_millis(250);

/// The stashes of one load as the log reader holds them: the checks of the stream, what the
/// other threads found out, and how much of it has been announced.
struct Stashes<'a> {
    filter: StashFilter,
    facts: &'a Facts,
    announced: usize,
}

impl<'a> Stashes<'a> {
    fn new(starts: Vec<ObjectId>, facts: &'a Facts) -> Stashes<'a> {
        Stashes {
            filter: StashFilter::new(&starts),
            facts,
            announced: 0,
        }
    }

    /// The run is started again from scratch: the checks begin anew. With `keep_starts` false the
    /// stashes are given up (no stash commit is a start any more).
    fn restart(&mut self, keep_starts: bool) {
        self.filter = if keep_starts {
            StashFilter::new(self.filter.starts())
        } else {
            StashFilter::default()
        };
    }

    /// Announces the stashes that have proved to be stashes, when there are more than before.
    /// False when the load was stopped. Called after a batch has gone out, so a stash is never
    /// announced before its row, and never in a run that is then repeated (a run is repeated only
    /// when no row went out).
    fn announce(&mut self, job: &Job) -> bool {
        let count = self.filter.accepted().len();
        if count == self.announced {
            return true;
        }
        self.announced = count;
        job.sink.send(LoadEvent::StashesKnown(
            self.facts.accepted_list(self.filter.accepted()),
        ))
    }
}

/// Reads the log from `first` (a run with `HEAD`), and once more without `HEAD` if Git refused an
/// unborn one.
fn read_history(
    job: &Job,
    repo: &Repository,
    first: GitStream,
    stashes: &mut Stashes<'_>,
) -> Result<Option<RowIndex>, Error> {
    let mut progress = Progress::new();
    let mut next = Some(first);
    let mut with_head = true;
    loop {
        let stream = match next.take() {
            Some(stream) => stream,
            None => repo.stream(Run::History {
                with_head,
                starts: stashes.filter.starts(),
            })?,
        };
        match read_log(job, stream, &mut progress, stashes) {
            LogEnd::Done => {
                return RowIndex::try_from(progress.total).map(Some).map_err(|_| {
                    Error::malformed_output("git log", "more than 4 billion commits")
                });
            }
            LogEnd::Stopped => return Ok(None),
            // Git refuses `HEAD` when it is unborn; try again without it. Any other failure
            // is reported as it is.
            LogEnd::Failed(Error::GitFailed { ref stderr, .. })
                if with_head && progress.total == 0 && stderr.contains("HEAD") =>
            {
                with_head = false;
                stashes.restart(true);
            }
            // A stash commit Git cannot walk (its base is gone) costs the stashes' rows, not
            // the history: the log is started again without them.
            LogEnd::Failed(_) if !stashes.filter.is_empty() && progress.total == 0 => {
                stashes.restart(false);
            }
            LogEnd::Failed(error) => return Err(error),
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

fn read_log(
    job: &Job,
    stream: GitStream,
    progress: &mut Progress,
    stashes: &mut Stashes<'_>,
) -> LogEnd {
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
        if stashes.filter.is_empty() {
            progress.builder.push_raw(&commit);
        } else {
            let stop = || job.control.is_cancelled() || job.control.is_halted();
            let builder = &mut progress.builder;
            stashes
                .filter
                .feed(&commit, stashes.facts, &stop, &mut |c| builder.push_raw(c));
        }
        let limit = if progress.first_sent {
            job.options.batch
        } else {
            job.options.first_batch
        };
        let output_parsed = fields.is_drained()
            && (!progress.first_sent || progress.last_sent.elapsed() >= PARTIAL_BATCH_AFTER);
        if (progress.builder.len() >= limit.max(1) || output_parsed)
            && !(progress.send(job) && stashes.announce(job))
        {
            break Ok(());
        }
    };
    if !job.control.is_cancelled() && !stashes.filter.is_empty() {
        // What was held for a stash that did not come to a verdict is let out as it is.
        let stop = || job.control.is_cancelled() || job.control.is_halted();
        let builder = &mut progress.builder;
        stashes
            .filter
            .finish(stashes.facts, &stop, &mut |c| builder.push_raw(c));
    }
    job.control.release(run);
    let stream = fields.into_inner();
    if job.control.is_cancelled() {
        return LogEnd::Stopped; // dropping the stream kills and reaps Git
    }
    // Rows already parsed are good whatever came after them.
    if !(progress.send(job) && stashes.announce(job)) {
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

/// Runs `run` to the end and returns its output, stoppable from outside.
fn run_to_end(job: &Job, repo: &Repository, run: Run<'_>) -> Result<Vec<u8>, RunEnd> {
    let mut stream = repo.stream(run).map_err(RunEnd::Failed)?;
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

/// The stashes the listing run names, newest first.
fn read_stashes(job: &Job, repo: &Repository) -> Result<Vec<Stash>, RunEnd> {
    let out = run_to_end(job, repo, Run::Stashes)?;
    parse_list(&out).map_err(RunEnd::Failed)
}

/// The refs thread: lists the refs and sends them, and tells `facts` (when the log reader needs
/// them) where they point. An error stops the log too.
fn list_refs(job: &Job, repo: &Repository, facts: Option<&Facts>) -> Result<(), Error> {
    let fail = |error: Error| {
        job.control.halt();
        Err(error)
    };
    let output = match run_to_end(job, repo, Run::Refs) {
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
        match run_to_end(job, repo, Run::Head) {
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
    let targets: Vec<ObjectId> = if facts.is_some() {
        refs.iter().map(|r| r.target).collect()
    } else {
        Vec::new()
    };
    job.sink.send_refs(refs);
    if let Some(facts) = facts {
        facts.publish_refs(targets);
    }
    Ok(())
}
