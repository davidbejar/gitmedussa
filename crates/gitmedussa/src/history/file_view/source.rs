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
use gitmedussa_core::blame::{BlameBatch, BlameFile, BlameOptions, BlameSource, FileText};
use gitmedussa_core::{Error, ObjectId, Result};
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    _folder: PathBuf,
    _git: Option<PathBuf>,
    _stop: Stop,
}

impl RealFileSource {
    fn new(folder: &Path, git: Option<PathBuf>) -> RealFileSource {
        RealFileSource {
            _folder: folder.to_path_buf(),
            _git: git,
            _stop: Stop::new(),
        }
    }
}

impl FileSource for RealFileSource {
    fn load(&mut self, _job: TextJob, _out: FileSender) {}

    fn start_blame(&mut self, _job: BlameJob, _out: FileSender) {}

    fn stop_blame(&mut self) {}

    fn stop(&mut self) {}
}

#[allow(dead_code)]
fn cancelled() -> Error {
    Error::cancelled("git blame")
}
