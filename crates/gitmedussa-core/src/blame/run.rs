//! The started blame run: reading it, and stopping it.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::error::Result;
use crate::git::{GitCancel, GitStream, Repository};
use crate::oid::ObjectId;

use super::{BlameBatch, BlameModel, IncrementalParser};

/// What to blame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlameSource {
    /// The file as it is in this commit.
    Commit(ObjectId),
    /// The file on disk against `HEAD` (see the module documentation).
    WorkTree,
}

/// The two switches of the blame view, both off by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlameOptions {
    /// "Detect moved lines": `-M`.
    pub moved: bool,
    /// "Detect copied lines": `-C`.
    pub copied: bool,
}

/// Stops a [`BlameRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone, Debug)]
pub struct BlameCancel {
    cancelled: Arc<AtomicBool>,
    git: GitCancel,
}

impl BlameCancel {
    /// Kills `git` and everything it started. [`BlameRun::read`] then returns
    /// [`Error::Cancelled`](crate::Error). Returns at once; after the run has ended it changes
    /// nothing.
    pub fn cancel(&self) {
        unimplemented!()
    }
}

/// A started `git blame --incremental` run. Dropping it kills `git`.
#[derive(Debug)]
pub struct BlameRun {
    stream: GitStream,
    parser: IncrementalParser,
    cancel: BlameCancel,
}

impl std::fmt::Debug for IncrementalParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("IncrementalParser")
    }
}

impl BlameRun {
    /// Starts blaming the file `path` (as Git names it, relative to the top of the work tree,
    /// bytes as they are, `/` between parts). Blocks for a moment (a work tree's start reads the
    /// config): call it off the UI thread.
    ///
    /// Errors: a path that is not one file name, or a repository whose work tree may not be
    /// read for [`BlameSource::WorkTree`] (`GitIo`, `InvalidInput`), Git that cannot be run.
    /// Git's own refusals (a path that is not in the commit, an unborn `HEAD`) come out of
    /// [`BlameRun::read`] as [`Error::GitFailed`](crate::Error) with Git's message.
    pub fn start(
        repo: &Repository,
        source: BlameSource,
        path: &[u8],
        options: BlameOptions,
    ) -> Result<BlameRun> {
        let _ = (repo, source, path, options);
        unimplemented!()
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> BlameCancel {
        self.cancel.clone()
    }

    /// Reads the run to its end on the calling thread. `on_batch` gets each batch as soon as the
    /// bytes that complete it have arrived (one per read of up to 64 KiB, and none that is
    /// empty). Errors: [`Error::Cancelled`](crate::Error) after [`BlameCancel::cancel`];
    /// `GitFailed` when Git fails (with its stderr excerpt); `MalformedOutput` when the output
    /// cannot be read. A cancel wins over a failure, a failing Git over unreadable output.
    pub fn read(self, on_batch: impl FnMut(BlameBatch)) -> Result<()> {
        let _ = on_batch;
        unimplemented!()
    }

    /// [`BlameRun::read`] into `model`, which the batches are applied to as they arrive. After a
    /// run that ended well the model must be complete: lines left unattributed mean the file is
    /// not the one that was blamed (it changed on disk), reported as `MalformedOutput`.
    pub fn read_into(self, model: &mut BlameModel) -> Result<()> {
        let _ = model;
        unimplemented!()
    }
}
