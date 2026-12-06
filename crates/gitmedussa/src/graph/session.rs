//! One load, as one struct: the loader's handle, the receiving end of its channel, the commit
//! store and the lane layout. A new load is a new `Session`; the old one is dropped as a whole.

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures::StreamExt;
use gitmedussa_core::{
    start_load, CommitBatch, CommitRows, CommitStore, CommitTable, Error, GitRef, GraphLayout,
    LaneLayout, LoadEvent, LoadHandle, LoadOptions, RefKind, RepositoryInfo, Stash,
};
use std::path::Path;
use std::task::{Context as TaskContext, Poll, Waker};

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

/// What the repository is on, from its refs: the checked-out branch, or for a detached HEAD
/// "HEAD detached at" and the short id. `None` when neither is among the refs.
fn head_text(refs: &[GitRef]) -> Option<String> {
    refs.iter().find_map(|r| match r.kind {
        RefKind::LocalBranch if r.is_checked_out => Some(r.name.clone()),
        RefKind::Head => Some(format!(
            "HEAD detached at {}",
            r.target.short_hex(7).as_str()
        )),
        _ => None,
    })
}

/// The label of a stash row: `stash@{n}`, on the stash commit.
fn stash_ref(stash: &Stash) -> GitRef {
    GitRef {
        kind: RefKind::Stash,
        name: format!("stash@{{{}}}", stash.index),
        target: stash.id,
        is_checked_out: false,
    }
}

/// Everything of one load. See the module documentation.
pub struct Session {
    handle: Option<LoadHandle>,
    rx: UnboundedReceiver<LoadEvent<CommitBatch>>,
    store: CommitTable,
    layout: LaneLayout,
    info: Option<RepositoryInfo>,
    head: Option<String>,
    status: LoadStatus,
    refs_version: u32,
    /// The stashes announced, newest first. Each is a row of the store, marked by a label of kind
    /// [`RefKind::Stash`] that is merged into every set of refs.
    stashes: Vec<Stash>,
    stashes_version: u32,
    /// `RefsKnown` has arrived.
    refs_known: bool,
}

impl Session {
    /// Starts the loader on `folder`; returns at once. Safe to call before any window or GPUI
    /// application exists. Each call makes a fresh channel: the sink hands events to it and
    /// returns `false` when the receiving end is gone, which stops the load.
    pub fn start(folder: &Path, options: LoadOptions) -> Session {
        let (tx, mut session) = Session::injected();
        match start_load(folder, options, move |event| {
            tx.unbounded_send(event).is_ok()
        }) {
            Ok(handle) => session.handle = Some(handle),
            Err(error) => session.status = LoadStatus::Failed(Error::git_io("git log", &error)),
        }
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
                head: None,
                status: LoadStatus::Loading,
                refs_version: 0,
                stashes: Vec::new(),
                stashes_version: 0,
                refs_known: false,
            },
        )
    }

    /// Applies every event that is queued, without waiting. True when anything changed.
    pub fn drain_now(&mut self) -> bool {
        self.drain(&mut TaskContext::from_waker(Waker::noop()))
    }

    /// Applies every event that is queued, registering `cx`'s waker for the next one. True when
    /// anything changed: the caller notifies once for the whole drain, not once per event.
    pub fn drain(&mut self, cx: &mut TaskContext<'_>) -> bool {
        let mut changed = false;
        while self.is_open() {
            match self.rx.poll_next_unpin(cx) {
                Poll::Ready(Some(event)) => changed |= self.apply(event),
                Poll::Ready(None) => {
                    self.status = LoadStatus::Failed(Error::GitIo {
                        command: "git log".to_string(),
                        detail: "the loader ended without saying it had finished".to_string(),
                    });
                    changed = true;
                }
                Poll::Pending => break,
            }
        }
        changed
    }

    /// True while events can still change the session: no final event yet, not stopped.
    pub fn is_open(&self) -> bool {
        self.status == LoadStatus::Loading
    }

    fn apply(&mut self, event: LoadEvent<CommitBatch>) -> bool {
        match event {
            LoadEvent::Opened(info) => self.info = Some(info),
            LoadEvent::Commits(batch) => {
                let rows = self.store.append(batch);
                if rows.is_empty() {
                    return false;
                }
                for row in rows {
                    if let Some(commit) = self.store.commit(row) {
                        let pushed = self.layout.push_commit(commit.id, commit.parents);
                        debug_assert_eq!(pushed, row, "the layout and the store agree on the row");
                    }
                }
            }
            LoadEvent::RefsKnown(mut refs) => {
                self.head = head_text(&refs);
                refs.retain(|r| r.kind != RefKind::Stash);
                refs.extend(self.stashes.iter().map(stash_ref));
                self.store.set_refs(refs);
                self.refs_version += 1;
                self.refs_known = true;
            }
            LoadEvent::StashesKnown(stashes) => {
                self.stashes = stashes;
                self.stashes_version += 1;
                let mut refs: Vec<GitRef> = self
                    .store
                    .refs()
                    .iter()
                    .filter(|r| r.kind != RefKind::Stash)
                    .cloned()
                    .collect();
                refs.extend(self.stashes.iter().map(stash_ref));
                self.store.set_refs(refs);
                // Before the refs, nothing is drawn from them yet: their own event counts.
                if self.refs_known {
                    self.refs_version += 1;
                }
            }
            LoadEvent::Finished { total } => self.status = LoadStatus::Finished { total },
            LoadEvent::Failed(error) => self.status = LoadStatus::Failed(error),
        }
        true
    }

    /// The commits loaded so far.
    pub fn store(&self) -> &CommitTable {
        &self.store
    }

    /// The refs the loader reported, as the store holds them. Empty before `RefsKnown`.
    pub fn refs(&self) -> &[GitRef] {
        self.store.refs()
    }

    /// The layout of the rows loaded so far (filling a window needs `&mut`).
    pub fn layout(&mut self) -> &mut LaneLayout {
        &mut self.layout
    }

    /// The widest row of the layout so far, in lanes.
    pub fn max_width(&self) -> u32 {
        self.layout.max_width()
    }

    /// The store and the layout together, for reading both at once.
    pub fn parts(&mut self) -> (&CommitTable, &mut LaneLayout) {
        (&self.store, &mut self.layout)
    }

    /// What the loader said about the repository, once it has.
    pub fn info(&self) -> Option<&RepositoryInfo> {
        self.info.as_ref()
    }

    /// The stashes the loader announced, newest first.
    pub fn stashes(&self) -> &[gitmedussa_core::Stash] {
        &self.stashes
    }

    /// How many times the stash list was set so far.
    pub fn stashes_version(&self) -> u32 {
        self.stashes_version
    }

    /// How many times refs were set so far: when it changes, labels drawn before are stale.
    pub fn refs_version(&self) -> u32 {
        self.refs_version
    }

    /// What the toolbar and status bar say the repository is on: the checked-out branch, or
    /// "HEAD detached at" and the short id for a detached HEAD. `None` while no refs are known,
    /// or when HEAD is on a branch with no commit yet.
    pub fn head_label(&self) -> Option<&str> {
        self.head.as_deref()
    }

    /// Where the load stands.
    pub fn status(&self) -> &LoadStatus {
        &self.status
    }

    /// Stops the load: the loader is cancelled, the channel closed, later events are ignored. The
    /// status becomes `Stopped` unless the load had already ended.
    pub fn stop(&mut self) {
        if let Some(handle) = &self.handle {
            handle.cancel();
        }
        self.rx.close();
        if self.status == LoadStatus::Loading {
            self.status = LoadStatus::Stopped;
        }
    }
}
