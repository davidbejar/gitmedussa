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
//! 2. The stashes become more starts of the log (see "Stashes" below). In a repository of the
//!    files format they are read from the reflog file of `refs/stash` (a few `stat`s and one
//!    read, no `git` run for the stashes, before the history or beside it). A file that cannot
//!    be read plainly (a link, a pipe, a folder, too large, a link on the way) means no stashes
//!    in this load, and no run in its place. A line Git cannot read is skipped as Git skips it.
//! 3. `git log` is started as a typed run of the Git engine, so it reads the repository that
//!    was opened and no other, whatever that repository's config says, and so it can never start
//!    an external diff or textconv program (the history prints no patches, but its run starts
//!    with `--no-ext-diff --no-textconv --submodule=short` like every patch-printing run).
//!    When the common dir holds an entry named `reftable`, it starts with `--stdin` and waits:
//!    the loader thread then runs `git rev-parse --show-ref-format`, and only on the answer
//!    `reftable` (which has no reflog file) Git's own stash list, `git log -g refs/stash`, and
//!    writes the ids to the log's stdin. Any other answer reads the reflog file as in 2.
//! 4. On a second thread, in parallel with the log, `git for-each-ref` lists the refs (and, only
//!    when HEAD is on no branch, `git rev-parse --verify --quiet HEAD` finds the detached head),
//!    also typed runs. The result is sent as `RefsKnown` when it is ready.
//! 5. The history is read from the `git log` stream and sent in batches: the first as soon as it
//!    is parsed, the rest every few thousand commits.
//! 6. `Finished { total, stashes_unresolved }` goes out after the refs have been sent.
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
//! line (`--stdin`, after `--ignore-missing` so that one id whose object is gone costs only
//! itself), never put on the command line, so any number of stashes works. The option comes
//! after `--branches --remotes --tags`, which Git has read by then: a ref that names a missing
//! object fails the load with or without stashes, as it did before; an unborn `HEAD` is skipped
//! by it instead of refused. A stash made on a commit no branch reaches still has its row and
//! its base.
//!
//! In a reftable repository the log waits for its starts as long as Git's list takes, past
//! `stash_wait`, so that the stashes are right when first shown: the bound is the silence
//! watchdog of the load's origin and the stopping of the load. A list that fails or is stopped
//! closes the stdin, and the load goes on with no stash rows; it is not unresolved, since it
//! would only fail again.
//!
//! `Finished::stashes_unresolved` is true when a stash had the shape and the refs that would say
//! whether it is one were late, failed (as an unresolvable entry) or the log had to be run again
//! without the stashes: nothing was hidden or rewritten for it, so the rows are the plain history
//! and not what an ordinary load of the same repository gives. It is set once, at the end, and is
//! false in every ordinary load, a repository without stashes included. While it is false the
//! rows (their order, their parents) and the final list of stashes are a function of the
//! repository alone: no decision depends on the timing of the threads, on the size of a batch or
//! on the order in which the refs and the log finish, because a decision that needs the refs
//! waits for them, and refs that come too late turn the flag on instead.
//!
//! The one rule is in `stashes.rs`: everything a load without stashes shows is shown by the load
//! with them, as the same rows in the same order with the same parents. A commit that a ref or
//! `HEAD` names, or that a row has as a parent, is never hidden and no row of it changes. So:
//!
//! - A start whose own commit is such a commit is an ordinary row with all its parents.
//! - Any other start with two or three parents is a stash when the record of its second parent
//!   has only the first parent as its parent, and the record of its third, if there is one, has
//!   no parent. A stash is one row with the commit it was made on as its only parent. The records
//!   of its helper commits are not rows, unless a ref names one or a row other than the stash
//!   has it as a parent.
//! - That is decided once the refs are known, which the first rows after a stash can wait for,
//!   at most `LoadOptions::stash_wait` in all. Refs that come after it, fail, or hold an entry
//!   that is no commit (a tag of a tag, as Git 2.31 lists it) mean that nothing is hidden or
//!   rewritten in this load, and no entry is a stash; that is final for the load.
//! - The records from a stash commit on are held back until its helpers' records have come
//!   (right after it, as the log is in date order and a parent comes after its child), at most
//!   1,024 of them: a stash whose helpers are not there by then is no stash.
//! - A start that is no stash is an ordinary row with all its parents, whatever names it: a
//!   planted or damaged record line can show history no ref reaches, and a parent of it that is
//!   missing is an open line, which the layout draws to the last row. The only commits a load
//!   leaves out are the helpers of accepted stashes and the rows a restart does not send twice.
//! - A log run that dies after rows were sent while it was started from the stashes (Git dying
//!   on a missing parent in the middle of a walk) is followed by a run without the starts, which
//!   sends the rest and not the rows that were sent; the load then says its stashes are
//!   unresolved.
//!
//! `StashesKnown` is sent after the batch that holds the rows of the stashes it lists, and sent
//! again, longer, after a later batch if more stashes proved to be stashes. It lists only the
//! stashes that have a row; their numbers and messages are the reflog's (Git's list in a
//! reftable repository), their dates and commits the log's own. If the log cannot be run with
//! the stash commits (a stash whose base is gone), or fails before any row was read, it is run
//! again without them: the load still ends, and no stash is announced.
//!
//! # Stopping
//!
//! [`LoadHandle::cancel`], dropping the handle, or the sink returning `false` stops the load: every
//! `git` run is killed, the thread ends, and no further event is sent (a stopped load has no
//! final event: nobody is listening). Every other end is exactly one `Finished` or `Failed`, and
//! every failure is a `Failed`, never a panic.

mod control;
pub(crate) mod fields;
pub(crate) mod record;
pub(crate) mod refs;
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
use stashes::{
    listing_entries, may_be_reftable, reflog_entries, says_reftable, Entry, Facts, Ids,
    StashFilter, LISTING_CAP,
};

use crate::commit::RowIndex;
use crate::error::Error;
use crate::event::{LoadEvent, RepositoryInfo};
use crate::git::{find_git, Git, GitStream, LaterStarts, Repository, Run, RunOrigin};
use crate::refs::{GitRef, RefKind};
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
    /// In a repository with stashes: how long in all the log reader waits for the refs (where
    /// they point) before it goes on without them. Past this nothing is hidden or rewritten and
    /// no entry is a stash, for the rest of the load.
    pub stash_wait: Duration,
    /// Who started the load: a refresh's load is stopped by itself when Git does not answer,
    /// the user's asks the user (see [`RunOrigin`]).
    pub origin: RunOrigin,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            git: None,
            first_batch: 64,
            batch: 4096,
            stash_wait: STASH_WAIT,
            origin: RunOrigin::User,
        }
    }
}

/// How much of Git's output is read at a time.
const READ_BLOCK: usize = 256 * 1024;

/// After the first batch, a batch that is not full is sent when Git's output so far has been
/// parsed and this long has passed since the last one.
const PARTIAL_BATCH_AFTER: Duration = Duration::from_millis(30);

/// The most commits in a batch of a load that is only compared with the rows shown (a refresh's
/// history check). Smaller batches keep the loader's buffers small: such a load reads the whole
/// history and keeps none of it, and the allocator keeps the pages of big buffers for a long time.
/// Measured on 100,000 commits: the same time, and about a third of the memory kept afterwards.
pub const COMPARE_BATCH: usize = 512;

/// A load in progress. Dropping it cancels the load.
#[derive(Debug)]
pub struct LoadHandle {
    control: Arc<Control>,
    /// The batch size the load was started with, for [`LoadHandle::set_compare_batches`].
    full_batch: usize,
    thread: Option<JoinHandle<()>>,
}

impl LoadHandle {
    /// The most commits in a batch after the first, as of now. Public for tests.
    #[doc(hidden)]
    pub fn batch_limit(&self) -> usize {
        self.control.batch()
    }

    /// Cuts the batches after the first to [`COMPARE_BATCH`] (never above the size the load was
    /// started with) when `on`, and back to that size when not. Takes effect for the batches not
    /// yet started; the rows and their order do not depend on it.
    pub fn set_compare_batches(&self, on: bool) {
        let size = if on {
            COMPARE_BATCH.min(self.full_batch)
        } else {
            self.full_batch
        };
        self.control.set_batch(size);
    }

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
    let options_batch = options.batch;
    let control = Control::new(options_batch);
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
        full_batch: options_batch,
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
        Ok(Some(Loaded {
            total,
            stashes_unresolved,
        })) => LoadEvent::Finished {
            total,
            stashes_unresolved,
        },
        Ok(None) => return, // stopped: nobody is listening
        Err(error) => LoadEvent::Failed(error),
    };
    job.sink.send(last);
}

/// How a load ended well.
struct Loaded {
    total: RowIndex,
    stashes_unresolved: bool,
}

/// The `git` a load with `options` runs.
fn git_of(options: &LoadOptions) -> Result<Git, Error> {
    Ok(Git::at(find_git(options.git.as_deref())?)?.with_origin(options.origin))
}

/// The whole load. `Some` when it finished, `None` when it was stopped.
fn load(job: &Job) -> Result<Option<Loaded>, Error> {
    let git = git_of(&job.options)?;
    let repo = git.open(&job.folder)?;
    let info = RepositoryInfo {
        work_tree: repo.work_tree().map(Path::to_path_buf),
        git_dir: repo.git_dir().to_path_buf(),
        common_dir: repo.common_dir().to_path_buf(),
        is_bare: repo.is_bare(),
        commit_graph: repo.commit_graph(),
        opened_inside_work_tree: repo.readable_work_tree().is_some(),
    };
    if !job.sink.send_opened(info) {
        return Ok(None);
    }
    // The log first, so its start is not behind the other threads'. Its extra starts are the
    // stashes: read from the reflog file before it starts, with no run; or, when the common dir
    // may be in the reftable format (which has no such file), asked of Git after it started,
    // while it waits for them (see `asked_filter`).
    //
    // The wait for the refs counts from the start of the load; where the log waits for Git's
    // list, from the end of the list, since no row is read before.
    let (log, starts, facts) = if may_be_reftable(repo.common_dir()) {
        let (log, later) = repo.stream_waiting_for_starts(true)?;
        (log, Starts::Asked(later), Facts::waiting_later())
    } else {
        let facts = Facts::new(job.options.stash_wait);
        let filter = StashFilter::new(reflog_entries(repo.common_dir()));
        let log = repo.stream(Run::History {
            with_head: true,
            starts: filter.starts(),
        })?;
        (log, Starts::Read(Box::new(filter)), facts)
    };
    // Whether the log reader may need to know where the refs point: not known yet when Git is
    // asked for the stashes.
    let with_stashes = match &starts {
        Starts::Read(filter) => !filter.is_empty(),
        Starts::Asked(_) => true,
    };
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
        let filter = match starts {
            Starts::Read(filter) => Some(*filter),
            Starts::Asked(later) => {
                let filter = asked_filter(job, &repo, later);
                facts.start_wait(job.options.stash_wait);
                filter
            }
        };
        // No filter: the load was stopped while Git was asked; `log` is dropped below.
        let (history, unresolved) = match filter {
            Some(filter) => {
                let mut stashes = Stashes::new(filter, &facts);
                let history = read_history(job, &repo, log, &mut stashes);
                (history, stashes.unresolved())
            }
            None => (Ok(None), false),
        };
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
            // A failing ref listing halts the log, so it is the better explanation.
            (_, Err(refs_error)) => Err(refs_error),
            (history, Ok(())) => history.map(|done| {
                done.map(|total| Loaded {
                    total,
                    stashes_unresolved: unresolved,
                })
            }),
        }
    })
}

/// Where the starts of the log come from.
enum Starts {
    /// The reflog file, read before the log started.
    Read(Box<StashFilter>),
    /// Git, asked after the log started; the log waits for them.
    Asked(LaterStarts),
}

/// The stashes of a repository whose common dir holds an entry named `reftable`, sent to the
/// history run that waits for them: Git says which format it is (`Run::RefFormat`, a failure is
/// the files format), then lists the stashes in the reftable format (`Run::Stashes`), and the
/// reflog file is read in the files format. The history waits for them as long as the runs take:
/// the bound is the silence watchdog of the load's origin and the stopping of the load, not the
/// stash wait. A list that fails, is stopped by the watchdog, is cut at [`LISTING_CAP`] or has
/// another shape means no stashes, decided for good: the history goes on without them, and the
/// load is not unresolved (it would only fail again). `None` when the load was stopped.
fn asked_filter(job: &Job, repo: &Repository, later: LaterStarts) -> Option<StashFilter> {
    let reftable = match run_to_end(job, repo, Run::RefFormat, None) {
        Ok(out) => says_reftable(&out),
        Err(RunEnd::Halted) => return None,
        Err(RunEnd::Failed(_)) => false,
    };
    let entries = if reftable {
        match run_to_end(job, repo, Run::Stashes, Some(LISTING_CAP)) {
            Ok(out) => listing_entries(&out).unwrap_or_default(),
            Err(RunEnd::Halted) => return None,
            Err(RunEnd::Failed(_)) => Vec::new(),
        }
    } else {
        // A planted name in a repository of the files format: its file, read as always, never
        // handed to Git.
        reflog_entries(repo.common_dir())
    };
    let filter = StashFilter::new(entries);
    match later.send(filter.starts()) {
        Ok(()) => Some(filter),
        // The ids could not be handed over: the stdin is closed, and the history has none.
        Err(_) => Some(StashFilter::default()),
    }
}

/// The default [`LoadOptions::stash_wait`]. On a 100,000-commit repository with 1,500 refs and
/// stashes the refs are known 40 ms before the first rows (the wait is zero);
/// on a machine loaded to a load average of 50 the waits seen were 2 to 45 ms. This leaves five
/// times the longest of them, and caps what a slow ref listing can add to the first rows.
const STASH_WAIT: Duration = Duration::from_millis(250);

/// The stashes of one load as the log reader holds them: the checks of the stream, what the refs
/// listing found out, and how much of it has been announced.
struct Stashes<'a> {
    filter: StashFilter,
    facts: &'a Facts,
    announced: usize,
    /// A decision was refused for want of usable refs, or the stashes were given up with the
    /// run that failed: see `LoadEvent::Finished`.
    unresolved: bool,
}

impl<'a> Stashes<'a> {
    fn new(filter: StashFilter, facts: &'a Facts) -> Stashes<'a> {
        Stashes {
            filter,
            facts,
            announced: 0,
            unresolved: false,
        }
    }

    /// The run is started again from scratch: the checks begin anew. With `keep_starts` false the
    /// stashes are given up (no stash commit is a start any more).
    /// The run died after rows were sent: the stashes are given up, the ones that were accepted
    /// stay (their rows are sent), and nothing is checked any more.
    fn give_up(&mut self) {
        self.unresolved = true;
        self.filter = self.filter.given_up();
    }

    fn restart(&mut self, keep_starts: bool) {
        self.unresolved |= self.filter.unresolved() || !keep_starts;
        self.filter = if keep_starts {
            self.filter.restarted()
        } else {
            StashFilter::default()
        };
    }

    /// Whether the load left the stashes unresolved (see `LoadEvent::Finished`).
    fn unresolved(&self) -> bool {
        self.unresolved || self.filter.unresolved()
    }

    /// Announces the stashes that have proved to be stashes, when there are more than before.
    /// False when the load was stopped. Called after a batch has gone out, so a stash is never
    /// announced before its row, and never in a run that is then repeated (a run is repeated only
    /// when no row went out).
    fn announce(&mut self, job: &Job) -> bool {
        let count = self.filter.accepted_len();
        if count == self.announced {
            return true;
        }
        self.announced = count;
        job.sink
            .send(LoadEvent::StashesKnown(self.filter.stashes()))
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
    // With stash starts a run may die after rows were sent: the ones sent are known, so that the
    // run that goes on without the starts sends the rest and no row twice.
    if !stashes.filter.is_empty() {
        progress.seen = Some(Ids::default());
    }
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
            // The run that goes on after a walk from the stashes died has no starts to make Git
            // skip an unborn `HEAD`, so it has the same retry (its output is none: Git refuses
            // `HEAD` before it prints a row, and the rows already sent are skipped anyway).
            LogEnd::Failed(Error::GitFailed { ref stderr, .. })
                if with_head
                    && (progress.total == 0 || progress.skipping)
                    && stderr.contains("HEAD") =>
            {
                with_head = false;
                if !progress.skipping {
                    stashes.restart(true);
                }
            }
            // A stash commit Git cannot walk (its base is gone) costs the stashes' rows, not
            // the history: the log is started again without them.
            LogEnd::Failed(_) if !stashes.filter.is_empty() && progress.total == 0 => {
                stashes.restart(false);
                progress.seen = None;
            }
            // The same after rows were sent (Git dying in the middle of a walk that began at the
            // stashes, as a missing parent makes it do): the history goes on without the starts
            // and skips what was sent. Every commit of the plain history is reachable without
            // the starts and comes below its children in either run, so a row not yet sent has
            // none of the sent rows as a parent.
            LogEnd::Failed(_) if !stashes.filter.is_empty() => {
                stashes.give_up();
                progress.skipping = true;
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
    /// The ids of the commits that were given to the builder, when a run may be followed by another
    /// that goes on where it died.
    seen: Option<Ids>,
    /// The run is the second one: commits already seen are not given again.
    skipping: bool,
}

impl Progress {
    fn new() -> Progress {
        Progress {
            builder: CommitBatchBuilder::new(),
            total: 0,
            first_sent: false,
            last_sent: Instant::now(),
            seen: None,
            skipping: false,
        }
    }

    /// Adds one commit of the log, unless a run before this one gave it already.
    fn push(&mut self, commit: &record::RawCommit<'_>) {
        if let Some(seen) = &mut self.seen {
            let first = seen.insert(commit.id);
            if self.skipping && !first {
                return;
            }
        }
        self.builder.push_raw(commit);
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
            progress.push(&commit);
        } else {
            let stop = || job.control.is_cancelled() || job.control.is_halted();
            stashes
                .filter
                .feed(&commit, stashes.facts, &stop, &mut |c| progress.push(c));
        }
        let limit = if progress.first_sent {
            job.control.batch()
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
        stashes
            .filter
            .finish(stashes.facts, &stop, &mut |c| progress.push(c));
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

/// Runs `run` to the end and returns its output, stoppable from outside. With a `cap`, output
/// longer than it is a failure, and Git is killed rather than read further.
fn run_to_end(
    job: &Job,
    repo: &Repository,
    run: Run<'_>,
    cap: Option<u64>,
) -> Result<Vec<u8>, RunEnd> {
    let mut stream = repo.stream(run).map_err(RunEnd::Failed)?;
    let run = job.control.register(stream.canceller());
    let read = read_capped(&mut stream, cap);
    job.control.release(run);
    if job.control.is_halted() {
        return Err(RunEnd::Halted);
    }
    match read {
        Err(e) => Err(RunEnd::Failed(Error::git_io(stream.label(), &e))),
        // Dropping the stream kills Git, which may be blocked on a full pipe.
        Ok(None) => Err(RunEnd::Failed(Error::malformed_output(
            stream.label(),
            "more output than gitMedussa reads",
        ))),
        Ok(Some(out)) => {
            stream.finish().map_err(RunEnd::Failed)?;
            Ok(out)
        }
    }
}

/// All of `stream`'s output, or `None` when it is longer than `cap`.
fn read_capped(stream: &mut GitStream, cap: Option<u64>) -> io::Result<Option<Vec<u8>>> {
    let mut out = Vec::new();
    match cap {
        None => {
            io::Read::read_to_end(stream, &mut out)?;
        }
        Some(cap) => {
            io::Read::read_to_end(&mut io::Read::take(&mut *stream, cap + 1), &mut out)?;
            if out.len() as u64 > cap {
                return Ok(None);
            }
        }
    }
    Ok(Some(out))
}

/// The stash record as a load reads it to find its starts: `(id, n)` for each entry of
/// `stash@{n}`, for the refresh's catch-up. From the reflog file with no Git run; where the
/// common dir holds an entry named `reftable`, the same two runs as the load's (`asked_filter`)
/// in `repo`'s origin. As in the load, a format run that fails is the files format, and a list
/// that fails, is cut at [`LISTING_CAP`] or has another shape is no stashes, so that a failure
/// that repeats does not make every refresh compare the history again. A run that the silence
/// watchdog stopped is the error ([`Error::GitStopped`]): the refresh ends as stopped and reads
/// nothing more until the next change.
pub(crate) fn stash_record(repo: &Repository) -> Result<Vec<(crate::oid::ObjectId, usize)>, Error> {
    let common_dir = repo.common_dir();
    let reftable = may_be_reftable(common_dir)
        && match repo.run(Run::RefFormat) {
            Ok(out) => says_reftable(&out),
            Err(stopped @ Error::GitStopped { .. }) => return Err(stopped),
            Err(_) => false,
        };
    let entries = if reftable {
        git_listing(repo)?.unwrap_or_default()
    } else {
        reflog_entries(common_dir)
    };
    Ok(entries
        .into_iter()
        .map(|entry| (entry.id, entry.number))
        .collect())
}

/// Git's stash list read to its end: `None` when it fails, is over [`LISTING_CAP`] or has
/// another shape; the error when the silence watchdog stopped it.
fn git_listing(repo: &Repository) -> Result<Option<Vec<Entry>>, Error> {
    let Ok(mut stream) = repo.stream(Run::Stashes) else {
        return Ok(None);
    };
    // Over the cap or unreadable: dropping the stream kills Git, which may be blocked on a full
    // pipe. A run the watchdog killed reads to its end and says so when it is finished.
    let Ok(Some(out)) = read_capped(&mut stream, Some(LISTING_CAP)) else {
        return Ok(None);
    };
    match stream.finish() {
        Ok(()) => Ok(listing_entries(&out)),
        Err(stopped @ Error::GitStopped { .. }) => Err(stopped),
        Err(_) => Ok(None),
    }
}

/// The refs thread: lists the refs and sends them, and tells `facts` (when the log reader needs
/// them) where they point. An error stops the log too.
fn list_refs(job: &Job, repo: &Repository, facts: Option<&Facts>) -> Result<(), Error> {
    let fail = |error: Error| {
        job.control.halt();
        Err(error)
    };
    let output = match run_to_end(job, repo, Run::Refs, None) {
        Ok(output) => output,
        Err(RunEnd::Halted) => return Ok(()),
        Err(RunEnd::Failed(e)) => return fail(e),
    };
    let parsed = match parse_for_each_ref(&output) {
        Ok(parsed) => parsed,
        Err(e) => return fail(e),
    };
    let (complete, parsed_tips) = (parsed.complete, parsed.tips);
    let mut refs: Vec<GitRef> = parsed.refs;
    if !parsed.head_on_branch {
        match run_to_end(job, repo, Run::Head, None) {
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
    let tips = facts.map(|_| {
        let mut tips = parsed_tips;
        tips.extend(
            refs.iter()
                .filter(|r| r.kind == RefKind::Head)
                .map(|r| r.target),
        );
        tips
    });
    job.sink.send_refs(refs);
    if let (Some(facts), Some(tips)) = (facts, tips) {
        facts.publish_refs(tips, complete);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_runs_git_with_the_origin_it_was_given() {
        for origin in [RunOrigin::User, RunOrigin::Refresh] {
            let options = LoadOptions {
                origin,
                ..LoadOptions::default()
            };
            assert_eq!(git_of(&options).expect("git").origin(), origin);
        }
    }
}
