//! The history of one file: the commits that changed it, read from `git log`.
//!
//! STUB for the red commit.

mod batch;

pub use batch::{FileLogBatch, FileLogEntry};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::git::Repository;
use crate::oid::ObjectId;

/// The earlier history of a file: from `start` back in time, following renames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLogRequest {
    /// The commit the history starts from (the file has the name `path` there).
    pub start: ObjectId,
    /// The path of the file at `start`, bytes relative to the top of the work tree.
    pub path: Vec<u8>,
}

/// The later history of a file: the commits after `start` up to `head`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaterCommitsRequest {
    /// The commit the history started from.
    pub start: ObjectId,
    /// The checked-out commit.
    pub head: ObjectId,
    /// The path of the file at `start`.
    pub path: Vec<u8>,
}

/// Stops a [`FileLogRun`] from any thread.
#[derive(Clone, Debug, Default)]
pub struct FileLogCancel {
    cancelled: Arc<AtomicBool>,
}

impl FileLogCancel {
    /// Stops the run.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

/// A started run.
#[derive(Debug)]
pub struct FileLogRun {
    cancel: FileLogCancel,
}

impl FileLogRun {
    /// Starts the earlier history.
    pub fn start(_repo: &Repository, _request: &FileLogRequest) -> Result<FileLogRun> {
        Err(Error::malformed_output("git log", "not built"))
    }

    /// Starts the later history; `None` when `start` is not part of `head`.
    pub fn start_later(
        _repo: &Repository,
        _request: &LaterCommitsRequest,
    ) -> Result<Option<FileLogRun>> {
        Err(Error::malformed_output("git log", "not built"))
    }

    /// A handle that stops the run.
    pub fn canceller(&self) -> FileLogCancel {
        self.cancel.clone()
    }

    /// Batches of entries of at most `size`.
    #[doc(hidden)]
    pub fn with_batch_size(self, _size: usize) -> FileLogRun {
        self
    }

    /// Reads the run to its end.
    pub fn collect_with(self, _sink: impl FnMut(FileLogBatch) -> bool) -> Result<usize> {
        Err(Error::malformed_output("git log", "not built"))
    }
}
