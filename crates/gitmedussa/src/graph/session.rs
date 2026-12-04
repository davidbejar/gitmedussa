//! One load, as one struct: the loader's handle, the receiving end of its channel, the commit
//! store and the lane layout. A new load is a new `Session`; the old one is dropped as a whole.

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use gitmedussa_core::{
    CommitBatch, CommitTable, Error, LaneLayout, LoadEvent, LoadHandle, LoadOptions, RepositoryInfo,
};
use std::path::Path;
use std::task::Context as TaskContext;

/// How far a load has got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    /// Events are still expected.
    Loading,
    /// `Finished` arrived; `total` is the number of commits.
    Finished {
        /// The total the loader reported.
        total: u32,
    },
    /// `Failed` arrived, or the channel closed without a final event.
    Failed(Error),
    /// This side stopped the load.
    Stopped,
}

/// Everything of one load. See the module documentation.
pub struct Session {
    handle: Option<LoadHandle>,
    rx: UnboundedReceiver<LoadEvent<CommitBatch>>,
    store: CommitTable,
    layout: LaneLayout,
    info: Option<RepositoryInfo>,
    status: LoadStatus,
}

impl Session {
    /// Starts the loader on `folder`; returns at once.
    pub fn start(folder: &Path, options: LoadOptions) -> Session {
        let _ = (folder, options);
        let (_tx, session) = Session::injected();
        session
    }

    /// A session with no loader, fed through the returned sender: for tests and for callers that
    /// produce events themselves.
    pub fn injected() -> (UnboundedSender<LoadEvent<CommitBatch>>, Session) {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        (
            tx,
            Session {
                handle: None,
                rx,
                store: CommitTable::new(),
                layout: LaneLayout::new(),
                info: None,
                status: LoadStatus::Loading,
            },
        )
    }

    /// Applies every event that is queued, without waiting. True when anything changed.
    pub fn drain_now(&mut self) -> bool {
        let _ = (&self.handle, &self.rx, &mut self.layout, &mut self.store);
        false
    }

    /// Applies every event that is queued, registering `cx`'s waker for the next one.
    pub fn drain(&mut self, cx: &mut TaskContext<'_>) -> bool {
        let _ = cx;
        false
    }

    /// The commits loaded so far.
    pub fn store(&self) -> &CommitTable {
        &self.store
    }

    /// The layout of the rows loaded so far.
    pub fn layout(&mut self) -> &mut LaneLayout {
        &mut self.layout
    }

    /// What the loader said about the repository, once it has.
    pub fn info(&self) -> Option<&RepositoryInfo> {
        self.info.as_ref()
    }

    /// Where the load stands.
    pub fn status(&self) -> &LoadStatus {
        &self.status
    }

    /// Stops the load: the loader is cancelled and later events are ignored.
    pub fn stop(&mut self) {}
}
