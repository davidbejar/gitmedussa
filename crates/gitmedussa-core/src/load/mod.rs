//! The commit loader: starts `git log` on a background thread and sends compact batches.
//!
//! [`start_load`] returns at once with a [`LoadHandle`]. The thread it starts finds and checks
//! `git`, opens the repository, then streams the history and sends [`LoadEvent`]s to the sink
//! callback the caller gave.

mod fields;
mod record;
mod refs;

use std::io;
use std::path::PathBuf;

pub(crate) use record::RawCommit;

use crate::event::LoadEvent;
use crate::store::CommitBatch;

/// What to load and how to cut it into batches.
#[derive(Clone, Debug)]
pub struct LoadOptions {
    /// The `git` program to use instead of the one on `PATH`.
    pub git: Option<PathBuf>,
    /// The most commits in the first batch, which is sent as soon as it is parsed.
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

/// A load in progress. Dropping it cancels the load.
#[derive(Debug)]
pub struct LoadHandle {
    _todo: (),
}

impl LoadHandle {
    /// Stops the load: `git` is killed and the thread ends promptly. No further event is sent.
    pub fn cancel(&self) {
        todo!()
    }

    /// True when the loader thread has ended.
    pub fn is_finished(&self) -> bool {
        todo!()
    }

    /// Waits for the loader thread to end.
    pub fn join(self) {
        todo!()
    }
}

/// Starts loading the history of the repository around `folder` on a new thread.
pub fn start_load<F>(
    folder: impl Into<PathBuf>,
    options: LoadOptions,
    sink: F,
) -> io::Result<LoadHandle>
where
    F: FnMut(LoadEvent<CommitBatch>) -> bool + Send + 'static,
{
    let _ = (folder.into(), options, sink);
    Ok(LoadHandle { _todo: () })
}
