//! What the File view asks of Git: the text of the file, and the blame run. The view talks to a
//! [`FileSource`], one per open screen. The real one ([`real_file_source`]) runs Git on threads of
//! its own and sends [`FileMessage`]s over a channel that a foreground task of the view drains; a
//! test puts a hand in its place and sends the messages itself, in any shape. Nothing here
//! touches GPUI.
//!
//! # Runs and stopping
//!
//! The view starts two kinds of Git work. The text of the file is read by one worker thread with
//! one long-lived `git cat-file --batch` (as the screen's own sides worker does), so that moving
//! down the list of commits does not start a process for each commit; only the newest request is
//! answered. A blame run is one `git blame --incremental` on a thread of its own, at most one at
//! a time: starting a run stops the one before. [`FileSource::stop_blame`] kills the run's `git`
//! and nothing else; [`FileSource::stop`] kills everything, and the source does it itself when it
//! is dropped. A stop that comes before the thread has started `git` is remembered: the kill runs
//! at once when `git` starts (see [`Stop`]).
//!
//! Every message carries the number of the request or run it answers, so that the view ignores
//! what a stopped or replaced one sent before it ended.

use super::index::Indexed;
use crate::history::source::Stop;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa_core::blame::{
    blame_file_at, blame_file_on_disk, BlameBatch, BlameFile, BlameOptions, BlameRun, BlameSource,
    FileText,
};
use gitmedussa_core::{Error, Git, ObjectCancel, ObjectId, ObjectReader, Repository, Result};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};

/// What a source sends to the view.
#[derive(Debug)]
pub enum FileMessage {
    /// The answer to the text request with this number.
    Text {
        /// The number of the request.
        job: u64,
        /// What the file turned out to be, or why it could not be read.
        result: Result<FileContent>,
    },
    /// New rows of the blame of the run with this number.
    Blame {
        /// The number of the run.
        run: u64,
        /// The rows that are new since the batch before.
        batch: BlameBatch,
    },
    /// The run with this number ended.
    BlameEnded {
        /// The number of the run.
        run: u64,
        /// How it ended; [`Error::Cancelled`] after a stop.
        result: Result<()>,
    },
}

/// The channel a source sends on.
pub type FileSender = UnboundedSender<FileMessage>;

/// The file as the view shows it: text with its lines indexed, or the reason there is none.
#[derive(Debug)]
pub enum FileContent {
    /// Text within the limits.
    Text(Loaded),
    /// Anything else; never [`BlameFile::Text`].
    Other(BlameFile),
}

/// A text with its lines indexed (off the main thread, by the worker that read it).
#[derive(Debug)]
pub struct Loaded {
    /// The bytes and the number of lines the blame will cover.
    pub text: FileText,
    /// Where the lines start, and how wide the widest is.
    pub indexed: Indexed,
}

/// Which file a text request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The file at this commit.
    Commit(ObjectId),
    /// The file on disk.
    WorkTree,
}

/// A request for the text of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextJob {
    /// A number the answer carries back.
    pub job: u64,
    /// Which file.
    pub wanted: Wanted,
    /// The path, bytes as Git has them.
    pub path: Vec<u8>,
    /// "Load anyway": the limits of the diff view are lifted (not the hard ones).
    pub force: bool,
}

/// A request for a blame run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlameJob {
    /// A number the messages of the run carry.
    pub run: u64,
    /// What to blame.
    pub source: BlameSource,
    /// The path, bytes as Git has them.
    pub path: Vec<u8>,
    /// The two switches.
    pub options: BlameOptions,
}

/// What one open File view asks of Git. All calls return at once.
pub trait FileSource {
    /// Asks for the text of a file; an older request that is not answered yet is dropped.
    fn load(&mut self, job: TextJob, out: FileSender);
    /// Starts a blame run, after stopping the one that runs.
    fn start_blame(&mut self, job: BlameJob, out: FileSender);
    /// Stops the blame run, if one runs: its `git` is killed.
    fn stop_blame(&mut self);
    /// The File side is left: the reader of the text and its `git` are let go. The next
    /// [`FileSource::load`] starts them again. A blame run is not touched.
    fn release_text(&mut self);
    /// Stops everything started: every `git` child is killed.
    fn stop(&mut self);
}

/// How a view's source is made for the repository at a folder.
pub type StartFileView = Rc<dyn Fn(&Path) -> Box<dyn FileSource>>;

/// The source of the application: the installed `git`.
pub fn real_file_source() -> StartFileView {
    Rc::new(|folder| Box::new(RealFileSource::new(folder, None)))
}

/// The source with `git` given by path (tests use a stand-in).
pub fn file_source_with_git(git: PathBuf) -> StartFileView {
    Rc::new(move |folder| Box::new(RealFileSource::new(folder, Some(git.clone()))))
}

struct RealFileSource {
    folder: PathBuf,
    git: Option<PathBuf>,
    /// True once [`FileSource::stop`] was called: nothing starts after it.
    stopped: bool,
    /// The kill of the blame run in flight.
    blame: Option<Stop>,
    texts: Option<TextWorker>,
}

impl RealFileSource {
    fn new(folder: &Path, git: Option<PathBuf>) -> RealFileSource {
        RealFileSource {
            folder: folder.to_path_buf(),
            git,
            stopped: false,
            blame: None,
            texts: None,
        }
    }
}

fn open(folder: &Path, git: Option<&Path>) -> Result<Repository> {
    Git::start(git)?.open(folder)
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    // A thread that cannot be made leaves the view waiting; the error is the thread's own.
    let _ = std::thread::Builder::new().name(name.into()).spawn(work);
}

impl FileSource for RealFileSource {
    fn load(&mut self, job: TextJob, out: FileSender) {
        if self.stopped {
            return;
        }
        let worker = self
            .texts
            .get_or_insert_with(|| TextWorker::start(self.folder.clone(), self.git.clone()));
        worker.ask(job, out);
    }

    fn start_blame(&mut self, job: BlameJob, out: FileSender) {
        if self.stopped {
            return;
        }
        self.stop_blame();
        let stop = Stop::new();
        self.blame = Some(stop.clone());
        let (folder, git) = (self.folder.clone(), self.git.clone());
        spawn("file-view-blame", move || {
            let run = job.run;
            let result = (|| {
                let repo = open(&folder, git.as_deref())?;
                if stop.is_stopped() {
                    return Err(Error::cancelled("git blame"));
                }
                let blame = BlameRun::start(&repo, job.source, &job.path, job.options)?;
                let canceller = blame.canceller();
                let for_stop = canceller.clone();
                // A stop that came while `git` was starting kills it now.
                stop.register(move || for_stop.cancel());
                blame.read(|batch| {
                    // A view that is gone (its receiver dropped) ends the run too.
                    if stop.is_stopped()
                        || out
                            .unbounded_send(FileMessage::Blame { run, batch })
                            .is_err()
                    {
                        canceller.cancel();
                    }
                })
            })();
            let _ = out.unbounded_send(FileMessage::BlameEnded { run, result });
        });
    }

    fn stop_blame(&mut self) {
        if let Some(run) = self.blame.take() {
            run.stop();
        }
    }

    fn release_text(&mut self) {
        // Dropping the worker ends its thread and its `cat-file`; a blame run is not touched.
        self.texts = None;
    }

    fn stop(&mut self) {
        self.stopped = true;
        self.stop_blame();
        // Dropping the worker ends its thread and its `cat-file`.
        self.texts = None;
    }
}

impl Drop for RealFileSource {
    fn drop(&mut self) {
        FileSource::stop(self);
    }
}

/// What the file turned out to be, with its lines indexed.
fn content_of(file: BlameFile) -> FileContent {
    match file {
        BlameFile::Text(text) => match Indexed::build(&text.data) {
            Some(indexed) => {
                debug_assert_eq!(indexed.lines(), text.lines);
                FileContent::Text(Loaded { text, indexed })
            }
            // Past what a line table can address: the size limits come first, so this is only a
            // guard.
            None => FileContent::Other(BlameFile::TooLarge {
                size: text.data.len() as u64,
                lines: Some(u64::from(text.lines)),
                forcible: false,
            }),
        },
        other => FileContent::Other(other),
    }
}

/// The thread that reads the text of the files, with one `cat-file` kept for the view.
struct TextWorker {
    jobs: mpsc::Sender<(TextJob, FileSender)>,
    latest: Arc<AtomicU64>,
    /// The reader's canceller, once the thread has made the reader.
    cancel: Arc<Mutex<Option<ObjectCancel>>>,
}

impl TextWorker {
    fn start(folder: PathBuf, git: Option<PathBuf>) -> TextWorker {
        let (jobs, inbox) = mpsc::channel::<(TextJob, FileSender)>();
        let latest = Arc::new(AtomicU64::new(0));
        let cancel: Arc<Mutex<Option<ObjectCancel>>> = Arc::default();
        let (seen, hook) = (Arc::clone(&latest), Arc::clone(&cancel));
        spawn("file-view-text", move || {
            let mut made: Option<(Repository, ObjectReader)> = None;
            while let Ok((mut job, mut out)) = inbox.recv() {
                while let Ok(newer) = inbox.try_recv() {
                    (job, out) = newer;
                }
                if job.job != seen.load(Ordering::SeqCst) {
                    continue;
                }
                let result = (|| {
                    if made.is_none() {
                        let repo = open(&folder, git.as_deref())?;
                        let reader = ObjectReader::new(&repo);
                        *hook.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some(reader.canceller());
                        // A stop that came while the reader was made saw no canceller to use.
                        if seen.load(Ordering::SeqCst) == u64::MAX {
                            reader.canceller().cancel();
                        }
                        made = Some((repo, reader));
                    }
                    let (repo, reader) = made.as_mut().expect("the reader was made");
                    let file = match job.wanted {
                        Wanted::Commit(commit) => {
                            blame_file_at(reader, commit, &job.path, job.force)?
                        }
                        Wanted::WorkTree => blame_file_on_disk(repo, &job.path, job.force)?,
                    };
                    Ok(content_of(file))
                })();
                if job.job != seen.load(Ordering::SeqCst) {
                    continue; // a newer file was asked for while this one was read
                }
                if out
                    .unbounded_send(FileMessage::Text {
                        job: job.job,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        TextWorker {
            jobs,
            latest,
            cancel,
        }
    }

    fn ask(&self, job: TextJob, out: FileSender) {
        self.latest.store(job.job, Ordering::SeqCst);
        // Only a read that has stalled is cut short: killing a read that is going well would
        // start a new `cat-file` for every selection. The worker drops the answer of a request
        // that is no longer the latest, so a slow old read is never shown.
        if let Some(cancel) = &*self.cancel.lock().unwrap_or_else(PoisonError::into_inner) {
            cancel.cancel_if_stalled(gitmedussa_core::details::STALLED_READ_AFTER);
        }
        let _ = self.jobs.send((job, out));
    }
}

impl Drop for TextWorker {
    fn drop(&mut self) {
        // The thread ends when the jobs channel closes (this struct's field drops after this); a
        // read in flight is cut short.
        self.latest.store(u64::MAX, Ordering::SeqCst);
        if let Some(cancel) = &*self.cancel.lock().unwrap_or_else(PoisonError::into_inner) {
            cancel.cancel();
        }
    }
}
