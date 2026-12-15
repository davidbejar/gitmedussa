//! One load, as one struct: the loader's handle, the receiving end of its channel, the commit
//! store and the lane layout. A new load is a new `Session`; the old one is dropped as a whole.

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures::StreamExt;
use gitmedussa_core::refresh::{HistoryCheck, Step};
use gitmedussa_core::{
    start_load, CommitBatch, CommitRows, CommitStore, CommitTable, Error, GitRef, GraphLayout,
    HiddenRefs, LaneLayout, LoadEvent, LoadHandle, LoadOptions, ObjectId, RefKind, RepositoryInfo,
    ShownRows, Stash, VisibleRows,
};
use std::path::Path;
use std::sync::{Arc, Mutex};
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

/// Runs once, with what the loader found, when a load has opened its repository: on the loader's
/// thread before the history is read, or, for a session fed by hand, when `Opened` is applied.
pub type OpenedHook = Box<dyn FnOnce(&RepositoryInfo) + Send>;

/// Whether the repository was opened yet, and the hook waiting for it.
enum OpenedSlot {
    Waiting(Option<OpenedHook>),
    Opened(RepositoryInfo),
}

/// Takes the opening of the repository: the slot remembers it, and a waiting hook is returned to
/// be run (outside the lock).
fn take_opened(slot: &Mutex<OpenedSlot>, info: &RepositoryInfo) -> Option<OpenedHook> {
    let mut slot = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match std::mem::replace(&mut *slot, OpenedSlot::Opened(info.clone())) {
        OpenedSlot::Waiting(hook) => hook,
        opened @ OpenedSlot::Opened(_) => {
            *slot = opened;
            None
        }
    }
}

/// Where the comparison of a refresh's history load stands; see [`Session::drain_check`].
#[derive(Debug)]
pub enum Checked {
    /// The load goes on.
    Pending,
    /// The history is the same, row for row: only the labels and the stash list may be new.
    Labels {
        /// The refs the load listed.
        refs: Vec<GitRef>,
        /// The stashes the load announced last.
        stashes: Vec<Stash>,
    },
    /// The first batch differs: this session is now an ordinary load of the new graph, with that
    /// batch in it; it goes on with [`Session::drain`].
    Rebuild,
    /// It differs after rows were dropped: this load was stopped; a new one is needed.
    Restart,
    /// The load says nothing may be built from it; the view stays and the next refresh compares
    /// again.
    Retry,
    /// The load failed; the view stays.
    Failed(Error),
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

/// The rows shown while branches are hidden, and their own lane layout.
struct Shown {
    index: VisibleRows,
    layout: LaneLayout,
}

impl Shown {
    /// Lays out the shown rows `rows` (shown rows) of `store`.
    fn push(&mut self, store: &CommitTable, rows: std::ops::Range<gitmedussa_core::RowIndex>) {
        for row in rows {
            let commit = self
                .index
                .table_row(row)
                .and_then(|table_row| store.commit(table_row));
            if let Some(commit) = commit {
                let pushed = self.layout.push_commit(commit.id, commit.parents);
                debug_assert_eq!(pushed, row, "the layout and the index agree on the row");
            }
        }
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
    /// Set while this session is a refresh's comparison rather than a load that fills a store.
    check: Option<HistoryCheck>,
    /// The hook to run when the repository is opened; shared with the loader's sink.
    opened: Arc<Mutex<OpenedSlot>>,
    /// The watcher this load starts when it opens the repository, for the window to take.
    watch: Option<crate::refresh::WatchHandoff>,
    /// The load ended without deciding which commits are stash helpers.
    stashes_unresolved: bool,
    /// The stashes announced, newest first. Each is a row of the store, marked by a label of kind
    /// [`RefKind::Stash`] that is merged into every set of refs.
    stashes: Vec<Stash>,
    stashes_version: u32,
    /// `RefsKnown` has arrived.
    refs_known: bool,
    /// The branches hidden in this load's graph.
    hidden: HiddenRefs,
    hidden_version: u32,
    /// The rows shown and their layout, while branches are hidden and the refs are known.
    shown: Option<Shown>,
    shown_epoch: u32,
}

impl Session {
    /// Starts the loader on `folder`; returns at once. Safe to call before any window or GPUI
    /// application exists. Each call makes a fresh channel: the sink hands events to it and
    /// returns `false` when the receiving end is gone, which stops the load.
    pub fn start(folder: &Path, options: LoadOptions) -> Session {
        let (tx, mut session) = Session::injected();
        let slot = Arc::clone(&session.opened);
        match start_load(folder, options, move |event| {
            // On the loader's thread, before the history is read.
            if let LoadEvent::Opened(info) = &event {
                if let Some(hook) = take_opened(&slot, info) {
                    hook(info);
                }
            }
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
                check: None,
                opened: Arc::new(Mutex::new(OpenedSlot::Waiting(None))),
                watch: None,
                stashes_unresolved: false,
                stashes: Vec::new(),
                stashes_version: 0,
                refs_known: false,
                hidden: HiddenRefs::new(),
                hidden_version: 0,
                shown: None,
                shown_epoch: 0,
            },
        )
    }

    /// Runs `hook` when the load has opened the repository, or at once if it has.
    pub fn on_opened(&mut self, hook: OpenedHook) {
        let opened = {
            let mut slot = self
                .opened
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match &mut *slot {
                OpenedSlot::Waiting(waiting) => {
                    *waiting = Some(hook);
                    return;
                }
                OpenedSlot::Opened(info) => info.clone(),
            }
        };
        hook(&opened);
    }

    /// Starts a watcher with `start` when this load opens the repository, before it reads the
    /// history (see [`Session::on_opened`]). The window takes it with the session. Call it right
    /// after the start: a load that has opened its repository already starts the watcher at
    /// once.
    pub fn watch_with(&mut self, start: crate::refresh::StartWatch) {
        let handoff = crate::refresh::WatchHandoff::new(start);
        self.on_opened(handoff.hook());
        self.watch = Some(handoff);
    }

    /// True when the load ended without deciding which commits are stash helpers: its rows may
    /// differ from another load of the same repository, so a refresh compares again.
    pub fn stashes_unresolved(&self) -> bool {
        self.stashes_unresolved
    }

    /// The watcher this load was asked to start, for the window to keep.
    pub(crate) fn take_watch(&mut self) -> Option<crate::refresh::WatchHandoff> {
        self.watch.take()
    }

    /// Makes this session the comparison of a refresh: its batches are compared with the rows
    /// shown and dropped, until it says how the view must change.
    pub fn begin_check(&mut self) {
        self.check = Some(HistoryCheck::new());
        // It reads the whole history and keeps none of it: small buffers, see `COMPARE_BATCH`.
        self.set_compare_batches(true);
    }

    fn set_compare_batches(&self, on: bool) {
        if let Some(handle) = &self.handle {
            handle.set_compare_batches(on);
        }
    }

    /// The most commits in a batch this session's loader builds after the first, as of now; none
    /// for a session fed by hand.
    #[cfg(test)]
    pub(crate) fn batch_limit(&self) -> Option<usize> {
        self.handle.as_ref().map(LoadHandle::batch_limit)
    }

    /// [`Session::drain_check`] without waiting.
    pub fn drain_check_now(&mut self, shown: &CommitTable) -> Checked {
        self.drain_check(shown, &mut TaskContext::from_waker(Waker::noop()))
    }

    /// Takes every queued event of a comparison (see [`Session::begin_check`]), comparing it with
    /// `shown`, and registers `cx`'s waker for the next. Keeps no compared row. Once it has said
    /// anything but [`Checked::Pending`], the comparison is over.
    pub fn drain_check(&mut self, shown: &CommitTable, cx: &mut TaskContext<'_>) -> Checked {
        while let Some(check) = self.check.as_mut() {
            let event = match self.rx.poll_next_unpin(cx) {
                Poll::Ready(Some(event)) => event,
                Poll::Ready(None) => {
                    self.check = None;
                    let error = Error::GitIo {
                        command: "git log".to_string(),
                        detail: "the loader ended without saying it had finished".to_string(),
                    };
                    self.status = LoadStatus::Failed(error.clone());
                    return Checked::Failed(error);
                }
                Poll::Pending => return Checked::Pending,
            };
            if let LoadEvent::Opened(info) = &event {
                // A session fed by hand runs its hook here; a loader's sink has already.
                if let Some(hook) = take_opened(&self.opened, info) {
                    hook(info);
                }
                self.info = Some(info.clone());
            }
            match check.feed(shown, event) {
                Step::Continue => {}
                Step::Same { refs, stashes } => {
                    self.check = None;
                    self.status = LoadStatus::Finished {
                        total: shown.row_count(),
                    };
                    return Checked::Labels { refs, stashes };
                }
                Step::Rebuild {
                    first,
                    refs,
                    stashes,
                } => {
                    self.check = None;
                    if let Some(stashes) = stashes {
                        self.apply(LoadEvent::StashesKnown(stashes));
                    }
                    if let Some(refs) = refs {
                        self.apply(LoadEvent::RefsKnown(refs));
                    }
                    // It fills the new graph from here on: full batches again.
                    self.set_compare_batches(false);
                    self.apply(LoadEvent::Commits(first));
                    return Checked::Rebuild;
                }
                Step::Restart => {
                    self.check = None;
                    self.stop();
                    return Checked::Restart;
                }
                Step::Retry => {
                    self.check = None;
                    self.stop();
                    return Checked::Retry;
                }
                Step::Failed(error) => {
                    self.check = None;
                    self.status = LoadStatus::Failed(error.clone());
                    return Checked::Failed(error);
                }
            }
        }
        Checked::Pending
    }

    /// Puts `stashes` in place of the stash list this session had: their labels change with
    /// them, the rows do not.
    pub fn set_stashes(&mut self, stashes: Vec<Stash>) {
        self.apply(LoadEvent::StashesKnown(stashes));
    }

    /// Puts `refs` on the rows of this session in place of the refs it had: the labels change,
    /// the rows do not.
    pub fn set_refs(&mut self, refs: Vec<GitRef>) {
        self.apply(LoadEvent::RefsKnown(refs));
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
            LoadEvent::Opened(info) => {
                // A session fed by hand runs its hook here; a loader's sink has already.
                if let Some(hook) = take_opened(&self.opened, &info) {
                    hook(&info);
                }
                self.info = Some(info);
            }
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
                if let Some(shown) = self.shown.as_mut() {
                    let added = shown.index.extend(&self.store);
                    shown.push(&self.store, added);
                }
            }
            LoadEvent::RefsKnown(mut refs) => {
                self.head = head_text(&refs);
                refs.extend(self.stashes.iter().map(stash_ref));
                self.store.set_refs(refs);
                self.refs_version += 1;
                self.refs_known = true;
                self.refs_changed();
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
                    self.refs_changed();
                }
            }
            LoadEvent::Finished {
                total,
                stashes_unresolved,
            } => {
                self.status = LoadStatus::Finished { total };
                self.stashes_unresolved = stashes_unresolved;
            }
            LoadEvent::Failed(error) => self.status = LoadStatus::Failed(error),
        }
        true
    }

    /// The commits loaded so far, all of them: the hidden ones too. The graph draws
    /// [`Session::rows`].
    pub fn store(&self) -> &CommitTable {
        &self.store
    }

    /// The rows the graph shows: the store's own, or, while branches are hidden, the shown ones.
    /// Rows of the graph (the selection, the scroll position, the search marks) are these rows.
    pub fn rows(&self) -> ShownRows<'_> {
        ShownRows::new(&self.store, self.shown.as_ref().map(|shown| &shown.index))
    }

    /// The branches hidden.
    pub fn hidden(&self) -> &HiddenRefs {
        &self.hidden
    }

    /// Hides the branches of `hidden`, and only those. Branches not among the refs (once they are
    /// known) are dropped from it. True when the hidden set changed.
    pub fn set_hidden(&mut self, mut hidden: HiddenRefs) -> bool {
        if self.refs_known {
            hidden.retain_listed(self.store.refs());
        }
        if hidden == self.hidden {
            return false;
        }
        self.hidden = hidden;
        self.hidden_version += 1;
        self.reindex();
        true
    }

    /// The refs changed: the hidden branches that are gone drop out, and the shown rows are
    /// worked out again.
    fn refs_changed(&mut self) {
        if self.hidden.retain_listed(self.store.refs()) {
            self.hidden_version += 1;
        }
        self.reindex();
    }

    /// Works out the shown rows again from the store, its refs and the hidden set: none (the
    /// store's own rows) when nothing is hidden or the refs are not known yet.
    ///
    /// When the new index shows the same rows as the one before (new refs that only move labels,
    /// a branch hidden that other branches keep whole), the index takes the new labels and keeps its identity
    /// and its layout, and the shown rows have not changed ([`Session::shown_epoch`] stays).
    fn reindex(&mut self) {
        let had = self.shown.is_some();
        let index = (self.refs_known && !self.hidden.is_empty())
            .then(|| VisibleRows::build(&self.store, &self.hidden));
        let index = match (self.shown.as_mut(), index) {
            (Some(shown), Some(index)) if shown.index.shows_same_rows(&index) => {
                shown.index.adopt(index);
                return;
            }
            (_, index) => index,
        };
        self.shown = index.map(|index| {
            let mut shown = Shown {
                index,
                layout: LaneLayout::new(),
            };
            shown.push(&self.store, 0..shown.index.len());
            shown
        });
        if had || self.shown.is_some() {
            self.shown_epoch += 1;
        }
    }

    /// True once the refs of the load are known. Until then hidden branches hide nothing: which
    /// rows are shown is not known yet.
    pub fn refs_known(&self) -> bool {
        self.refs_known
    }

    /// True when the commit `id` is loaded and shown.
    pub fn is_commit_visible(&self, id: &ObjectId) -> bool {
        self.store
            .row_of_commit(id)
            .is_some_and(|row| self.shown.as_ref().is_none_or(|s| s.index.contains(row)))
    }

    /// True when the commit `id` is loaded and hidden (only hidden branches reach it).
    pub fn is_commit_hidden(&self, id: &ObjectId) -> bool {
        let Some(shown) = self.shown.as_ref() else {
            return false;
        };
        self.store
            .row_of_commit(id)
            .is_some_and(|row| !shown.index.contains(row))
    }

    /// A number that changes whenever the shown rows are worked out again (branches hidden or
    /// shown, refs that move while branches are hidden): rows of the graph from before mean other
    /// commits now. Rows appended by the load do not change it.
    pub fn shown_epoch(&self) -> u32 {
        self.shown_epoch
    }

    /// A number that changes whenever the hidden set changes, also when a deleted branch drops
    /// out of it.
    pub fn hidden_version(&self) -> u32 {
        self.hidden_version
    }

    /// The refs the loader reported, as the store holds them. Empty before `RefsKnown`.
    pub fn refs(&self) -> &[GitRef] {
        self.store.refs()
    }

    /// The layout of the rows shown (filling a window needs `&mut`): of every row loaded so far,
    /// or, while branches are hidden, of the shown rows alone, so that no lane is left empty
    /// where a hidden branch was.
    pub fn layout(&mut self) -> &mut LaneLayout {
        match self.shown.as_mut() {
            Some(shown) => &mut shown.layout,
            None => &mut self.layout,
        }
    }

    /// The widest row of the layout shown so far, in lanes.
    pub fn max_width(&self) -> u32 {
        match self.shown.as_ref() {
            Some(shown) => shown.layout.max_width(),
            None => self.layout.max_width(),
        }
    }

    /// The rows shown and their layout together, for reading both at once.
    pub fn parts(&mut self) -> (ShownRows<'_>, &mut LaneLayout) {
        match self.shown.as_mut() {
            Some(shown) => (
                ShownRows::new(&self.store, Some(&shown.index)),
                &mut shown.layout,
            ),
            None => (ShownRows::from(&self.store), &mut self.layout),
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::{CommitBatchBuilder, CommitView, ObjectId, COMPARE_BATCH};

    /// A session fed by hand that also has a loader's handle, for a repository that is not there:
    /// the loader ends by itself and its events go nowhere.
    fn session_with_a_handle() -> (UnboundedSender<LoadEvent<CommitBatch>>, Session) {
        let (tx, mut session) = Session::injected();
        let handle = start_load(
            std::env::temp_dir().join("gitmedussa-no-such-repository"),
            LoadOptions::default(),
            |_| true,
        )
        .expect("start thread");
        session.handle = Some(handle);
        (tx, session)
    }

    fn one_commit() -> CommitBatch {
        let mut builder = CommitBatchBuilder::new();
        builder.push(CommitView {
            id: ObjectId::from_bytes([7; 20]),
            parents: &[],
            author_name: "Ada",
            author_email: "ada@example.org",
            author_time: 1_700_000_000,
            author_utc_offset_minutes: 0,
            subject: "A commit",
        });
        builder.take_batch()
    }

    #[test]
    fn a_comparison_cuts_its_loaders_batches_small() {
        let (_tx, mut session) = session_with_a_handle();
        let full = session.batch_limit().expect("a loader");
        assert!(full > COMPARE_BATCH);
        session.begin_check();
        assert_eq!(session.batch_limit(), Some(COMPARE_BATCH));
    }

    #[test]
    fn a_comparison_that_becomes_the_new_graph_gets_its_full_batches_back() {
        let (tx, mut session) = session_with_a_handle();
        let full = session.batch_limit().expect("a loader");
        session.begin_check();
        // The first batch differs from the (empty) rows shown: this load fills the new graph.
        tx.unbounded_send(LoadEvent::Commits(one_commit())).unwrap();
        let checked = session.drain_check_now(&CommitTable::new());
        assert!(matches!(checked, Checked::Rebuild));
        assert_eq!(session.batch_limit(), Some(full));
    }

    #[test]
    fn a_session_fed_by_hand_has_no_batch_limit() {
        let (_tx, mut session) = Session::injected();
        session.begin_check();
        assert_eq!(session.batch_limit(), None);
    }
}
