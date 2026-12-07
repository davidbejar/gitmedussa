//! The automatic refresh of the open repository: its watcher, and what each change reads.

use gitmedussa_core::{CannotWatch, WatchRoots, WatchSignal, Watcher};
use std::path::PathBuf;
use std::sync::Arc;

/// What the window asks of a running watcher. [`Watcher`] is the one the application uses;
/// tests put a hand in its place.
pub trait WatchPort: Send {
    /// [`Watcher::still_valid`].
    fn still_valid(&self) -> bool;
    /// [`Watcher::events_heard`].
    fn events_heard(&self) -> u64;
    /// [`Watcher::set_ignored_dirs`].
    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>);
}

impl WatchPort for Watcher {
    fn still_valid(&self) -> bool {
        Watcher::still_valid(self)
    }

    fn events_heard(&self) -> u64 {
        Watcher::events_heard(self)
    }

    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>) {
        Watcher::set_ignored_dirs(self, dirs)
    }
}

/// Where a watcher sends its signals.
pub type WatchSink = Box<dyn Fn(WatchSignal) + Send>;

/// How a watcher is started on a repository's folders. Called on the loader's thread, when the
/// load has opened the repository and before it reads the history.
pub type StartWatch =
    Arc<dyn Fn(&WatchRoots, WatchSink) -> Result<Box<dyn WatchPort>, CannotWatch> + Send + Sync>;

/// The watcher of the installed operating system.
pub fn real_watch() -> StartWatch {
    Arc::new(|roots, sink| {
        Watcher::start(roots, move |signal| sink(signal))
            .map(|watcher| Box::new(watcher) as Box<dyn WatchPort>)
    })
}

/// Why a refresh was asked for by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshReason {
    /// The user asked for it (the Refresh command).
    Manual,
}
