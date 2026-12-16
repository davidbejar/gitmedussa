//! The automatic refresh in the main window: the watcher of the open repository, what each kind
//! of change reads, one refresh at a time, the window's visibility and activation, errors, and the
//! entry point of the manual refresh. Everything is injected: the watcher is a hand that the test
//! signals through, each history load is a session fed by the test, and the status read is a
//! counting port. No real file, no real Git, no real time.

mod common;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_refresh, DetailsPort, GraphView, MainView, Refresh, RefreshReason,
    Selection, Session, StartState, StartWatch, StartWorkTree, StartWorker, WatchPort, WatchSink,
    WorkTreePort, STOPPED_RETRY_AFTER, UNWATCHED_CATCH_UP_QUIET,
};
use gitmedussa_core::{
    CannotWatch, Changes, CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent,
    ObjectId, Result, RunOrigin, UntrackedFolder, WatchRoots, WatchSignal, WorkTreeDiff,
    WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowVisibility};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// The watchers the window started: their roots, their sinks, and what each says.
#[derive(Default)]
struct Watches {
    started: Mutex<Vec<(WatchRoots, WatchSink)>>,
    valid: AtomicBool,
    heard: AtomicU64,
    dropped: AtomicUsize,
    refuse: AtomicBool,
    /// The classes heard and not signalled yet.
    pending: Mutex<Changes>,
}

struct Hand(Arc<Watches>);

impl WatchPort for Hand {
    fn still_valid(&self) -> bool {
        self.0.valid.load(Ordering::SeqCst)
    }

    fn events_heard(&self) -> u64 {
        self.0.heard.load(Ordering::SeqCst)
    }

    fn set_ignored_dirs(&self, _dirs: Vec<PathBuf>) {}

    fn take_pending(&self) -> Changes {
        std::mem::replace(&mut *self.0.pending.lock().unwrap(), Changes::NONE)
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

/// The status port: counts the reads, and can fail them. It also answers the refs-only read
/// with `refs` (the first load's refs unless changed), fails it when `refs` is `None`, and
/// says Git was stopped when `refs_stop` is set.
struct Status {
    reads: AtomicUsize,
    stops: AtomicBool,
    /// The next this many status reads say Git was stopped.
    stop_next: AtomicUsize,
    refs: Mutex<Option<Vec<GitRef>>>,
    refs_reads: AtomicUsize,
    refs_stop: AtomicBool,
    /// The stash record the catch-up reads (none by default, as in the first load).
    record: Mutex<Vec<(ObjectId, usize)>>,
    /// The reads of the stash record fail.
    record_fails: AtomicBool,
    /// The reads of the stash record say Git was stopped (a silent listing, reftable).
    record_stop: AtomicBool,
    /// The status the next reads find (`None`: no work tree state).
    status: Mutex<Option<WorkTreeStatus>>,
    /// Each status read (`"status"`) and refs read (`"refs"`), with its origin.
    origins: Mutex<Vec<(&'static str, RunOrigin)>>,
    /// The origin of each read of the stash record.
    record_origins: Mutex<Vec<RunOrigin>>,
}

impl Default for Status {
    fn default() -> Status {
        Status {
            reads: AtomicUsize::new(0),
            stops: AtomicBool::new(false),
            stop_next: AtomicUsize::new(0),
            refs: Mutex::new(Some(main_at(0))),
            refs_reads: AtomicUsize::new(0),
            refs_stop: AtomicBool::new(false),
            record: Mutex::new(Vec::new()),
            record_fails: AtomicBool::new(false),
            record_stop: AtomicBool::new(false),
            status: Mutex::new(None),
            origins: Mutex::new(Vec::new()),
            record_origins: Mutex::new(Vec::new()),
        }
    }
}

impl WorkTreePort for Status {
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.origins.lock().unwrap().push(("status", origin));
        let next = self.stop_next.load(Ordering::SeqCst);
        if next > 0 {
            self.stop_next.store(next - 1, Ordering::SeqCst);
            return Err(Error::git_stopped("git status", RunOrigin::User));
        }
        if self.stops.load(Ordering::SeqCst) {
            return Err(Error::git_stopped("git status", RunOrigin::Refresh));
        }
        Ok(self.status.lock().unwrap().clone())
    }

    fn untracked_files(
        &self,
        _: &[u8],
        _: usize,
        _origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }

    fn diff(&self, _: &WorkTreeFileRequest, _origin: gitmedussa_core::RunOrigin) -> WorkTreeDiff {
        WorkTreeDiff::UsesFilter
    }

    fn read_stash_record(&self, origin: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        self.record_origins.lock().unwrap().push(origin);
        if self.record_stop.load(Ordering::SeqCst) {
            return Err(Error::git_stopped("git log", origin));
        }
        if self.record_fails.load(Ordering::SeqCst) {
            return Err(Error::GitNotFound);
        }
        Ok(self.record.lock().unwrap().clone())
    }

    fn read_refs(&self, origin: RunOrigin) -> Result<Vec<GitRef>> {
        self.refs_reads.fetch_add(1, Ordering::SeqCst);
        self.origins.lock().unwrap().push(("refs", origin));
        if self.refs_stop.load(Ordering::SeqCst) {
            return Err(Error::git_stopped("git for-each-ref", RunOrigin::Refresh));
        }
        self.refs.lock().unwrap().clone().ok_or(Error::GitNotFound)
    }
}

/// The left panel's Git work: the remote names, read again with their origins.
#[derive(Default)]
struct Remotes {
    reread: Mutex<Vec<RunOrigin>>,
    /// The origin of each ahead and behind step the panel started.
    tracked: Mutex<Vec<RunOrigin>>,
    /// The names the next re-reads find (`origin` alone when none are set).
    names: Mutex<Option<Vec<String>>>,
}

impl gitmedussa::PanelBackend for Remotes {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn remotes(&self, _folder: &Path, origin: RunOrigin) -> Option<Vec<String>> {
        self.reread.lock().unwrap().push(origin);
        let names = self.names.lock().unwrap().clone();
        Some(names.unwrap_or_else(|| vec!["origin".to_string()]))
    }

    fn start_tracking(
        &self,
        _: &Path,
        _: Option<String>,
        _: gitmedussa_core::panel::TrackingPolicy,
        _: gitmedussa::TrackingSink,
    ) -> Option<Box<dyn std::any::Any>> {
        None
    }

    fn start_tracking_as(
        &self,
        _: &Path,
        _: Option<String>,
        _: gitmedussa_core::panel::TrackingPolicy,
        origin: RunOrigin,
        _: gitmedussa::TrackingSink,
    ) -> Option<Box<dyn std::any::Any>> {
        self.tracked.lock().unwrap().push(origin);
        None
    }
}

struct Rig<'a> {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    watches: Arc<Watches>,
    status: Arc<Status>,
    /// The sender of the first load, then of each load a refresh started.
    loads: Rc<RefCell<Vec<Tx>>>,
    /// The origin of each load a refresh started.
    load_origins: Rc<RefCell<Vec<RunOrigin>>>,
    remotes: Arc<Remotes>,
}

fn chain(first: u32, total: u32, refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut b = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, first, total - first, total)),
        LoadEvent::RefsKnown(refs),
        LoadEvent::Finished {
            total: total - first,
            stashes_unresolved: false,
        },
    ]
}

/// [`chain`] in batches of `cut` rows.
fn cut_chain(first: u32, total: u32, cut: u32, refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut b = CommitBatchBuilder::new();
    let mut events = vec![LoadEvent::Opened(info(true, CommitGraph::Single))];
    let mut at = first;
    while at < total {
        let n = cut.min(total - at);
        events.push(LoadEvent::Commits(chain_batch(&mut b, at, n, total)));
        at += n;
    }
    events.push(LoadEvent::RefsKnown(refs));
    events.push(LoadEvent::Finished {
        total: total - first,
        stashes_unresolved: false,
    });
    events
}

fn main_at(k: u32) -> Vec<GitRef> {
    vec![branch("main", k, true)]
}

/// A details worker that takes each request and never answers: the panel shows what the graph
/// knows of the commit.
struct Silent(AtomicU64);

impl DetailsPort for Silent {
    fn request(&self, _: gitmedussa_core::DetailsRequest) -> gitmedussa_core::Generation {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn supersede(&self) -> gitmedussa_core::Generation {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn request_compare(&self, _: gitmedussa_core::CompareRequest) -> gitmedussa_core::Generation {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn request_file(&self, _: gitmedussa_core::FileRequest) -> gitmedussa_core::Generation {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn request_md5(&self, _: ObjectId) -> Option<gitmedussa_core::Generation> {
        None
    }

    fn release_file(&self) -> gitmedussa_core::Generation {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }
}

fn silent_details() -> StartWorker {
    Rc::new(|_: &Path, _, _| Box::new(Silent(AtomicU64::new(0))) as Box<dyn DetailsPort>)
}

/// A window on a repository whose first load is the chain `0..100`, given all at once unless
/// `held` (then only `Opened` is sent).
fn open(cx: &mut TestAppContext, held: bool) -> Rig<'_> {
    open_with(cx, held, std::env::temp_dir(), false)
}

/// [`open`] on `folder`; the watcher refuses to start from the first load on when `refuse`.
fn open_with(cx: &mut TestAppContext, held: bool, folder: PathBuf, refuse: bool) -> Rig<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_main_keys);
    let (tx, session) = Session::injected();
    let mut events = chain(0, 100, main_at(0));
    if held {
        events.truncate(1);
    }
    let first = tx.clone();
    let loads: Rc<RefCell<Vec<Tx>>> = Rc::new(RefCell::new(vec![tx]));
    let made = Rc::clone(&loads);
    let load_origins = Rc::new(RefCell::new(Vec::new()));
    let origins = Rc::clone(&load_origins);
    let watches = Arc::new(Watches {
        valid: AtomicBool::new(true),
        refuse: AtomicBool::new(refuse),
        ..Watches::default()
    });
    let w = Arc::clone(&watches);
    let start_watch: StartWatch = Arc::new(move |roots: &WatchRoots, sink: WatchSink| {
        if w.refuse.load(Ordering::SeqCst) {
            return Err(CannotWatch::Unsupported);
        }
        w.started.lock().unwrap().push((roots.clone(), sink));
        Ok(Box::new(Hand(Arc::clone(&w))) as Box<dyn WatchPort>)
    });
    let status = Arc::new(Status::default());
    let s = Arc::clone(&status);
    let start_work_tree: StartWorkTree = Rc::new(move |_| s.clone() as Arc<dyn WorkTreePort>);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            // By default a folder that exists: a failed refresh then says so, not that it is gone.
            StartState::Repository(folder),
            Some(session),
            Rc::new(move |_: &Path, origin| {
                let (tx, session) = Session::injected();
                made.borrow_mut().push(tx);
                origins.borrow_mut().push(origin);
                session
            }),
            Some(silent_details()),
            Some(start_work_tree),
            start_watch,
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let remotes = Arc::new(Remotes::default());
    let backend = Arc::clone(&remotes);
    main.update(cx, |m, cx| m.set_panel_backend(backend, cx));
    // The test platform's window is never active by itself. As at launch, it becomes active
    // while the first load runs (Windows refreshes only an active window).
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    for e in events {
        first.unbounded_send(e).unwrap();
    }
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    Rig {
        main,
        graph,
        cx,
        watches,
        status,
        loads,
        load_origins,
        remotes,
    }
}

impl Rig<'_> {
    fn signal(&mut self, changes: Changes) {
        self.send(WatchSignal::Changed(changes));
    }

    fn send(&mut self, signal: WatchSignal) {
        {
            let started = self.watches.started.lock().unwrap();
            let (_, sink) = started.last().expect("a watcher was started");
            sink(signal);
        }
        self.cx.run_until_parked();
    }

    fn starts(&self) -> usize {
        self.watches.started.lock().unwrap().len()
    }

    fn reads(&self) -> usize {
        self.status.reads.load(Ordering::SeqCst)
    }

    fn refs_reads(&self) -> usize {
        self.status.refs_reads.load(Ordering::SeqCst)
    }

    /// The loads started by refreshes.
    fn history_loads(&self) -> usize {
        self.loads.borrow().len() - 1
    }

    /// Feeds the last load `events`.
    fn feed(&mut self, events: Vec<LoadEvent<CommitBatch>>) {
        {
            let loads = self.loads.borrow();
            let tx = loads.last().unwrap();
            for e in events {
                tx.unbounded_send(e).unwrap();
            }
        }
        self.cx.run_until_parked();
    }

    /// The status bar note, which must also be the text that is drawn.
    fn note(&mut self) -> Option<String> {
        let note = self
            .main
            .read_with(self.cx, |m, _| m.status_note().map(str::to_string));
        assert_eq!(
            self.drawn_note().map(str::to_string),
            note,
            "the drawn note is the status note"
        );
        note
    }

    /// The note the last frame drew in the status bar, among the notes of the refresh. The
    /// status bar names its note text in a debug selector, which is how a test reads it.
    fn drawn_note(&mut self) -> Option<&'static str> {
        const KNOWN: [&str; 6] = [
            "Automatic refresh is off for this repository. Use Refresh.",
            "Refreshing\u{2026}",
            "Git did not answer. Refresh stopped.",
            "Refresh failed. What is shown may be out of date.",
            "This repository is no longer there.",
            "This stash is not in the rows loaded.",
        ];
        let drawn: Vec<&'static str> = KNOWN
            .into_iter()
            .filter(|text| {
                let selector: &'static str =
                    Box::leak(format!("status-note-text:{text}").into_boxed_str());
                self.cx.debug_bounds(selector).is_some()
            })
            .collect();
        // The incomplete history is drawn as its own button, not as a note text.
        let incomplete = self
            .cx
            .debug_bounds("status-incomplete")
            .is_some()
            .then_some("History is incomplete.");
        let drawn: Vec<&'static str> = drawn.into_iter().chain(incomplete).collect();
        assert!(drawn.len() <= 1, "two notes are drawn: {drawn:?}");
        drawn.first().copied()
    }

    fn off(&mut self) -> bool {
        self.main
            .read_with(self.cx, |m, _| m.automatic_refresh_off())
    }

    fn visibility(&mut self, visibility: WindowVisibility) {
        let window = self.cx.update(|window, _| window.window_handle());
        self.cx
            .simulate_window_visibility_change(window, visibility);
        self.cx.run_until_parked();
    }

    /// The origins of the status and refs reads and of the history loads since the last call.
    fn origins(&mut self) -> (Vec<(&'static str, RunOrigin)>, Vec<RunOrigin>) {
        (
            std::mem::take(&mut *self.status.origins.lock().unwrap()),
            std::mem::take(&mut *self.load_origins.borrow_mut()),
        )
    }

    /// The Refresh action: what the View menu item and the keys send.
    fn press_refresh(&mut self) {
        self.cx.dispatch_action(Refresh);
        self.cx.run_until_parked();
    }

    /// The `i`th key of the Refresh action on this platform.
    fn type_refresh_key(&mut self, i: usize) {
        let key = gitmedussa::refresh_keys(cfg!(target_os = "macos"))[i];
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    /// A click on the toolbar's Refresh button.
    fn click_refresh_button(&mut self) {
        let at = self
            .cx
            .debug_bounds("toolbar-refresh")
            .expect("the button is drawn")
            .center();
        self.cx.simulate_click(at, gpui::Modifiers::none());
        self.cx.run_until_parked();
    }

    fn refresh_now(&mut self) {
        self.main
            .update(self.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
        self.cx.run_until_parked();
    }

    /// Moves the test clock on and lets what falls due run.
    fn advance(&mut self, by: Duration) {
        self.cx.executor().advance_clock(by);
        self.cx.run_until_parked();
    }

    fn reactivate(&mut self) {
        self.cx.deactivate_window();
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.activate_window());
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn the_watcher_starts_when_the_first_load_opens_the_repository(cx: &mut TestAppContext) {
    let rig = open(cx, true);
    assert_eq!(rig.starts(), 1, "at `Opened`, before any commit");
    let roots = rig.watches.started.lock().unwrap()[0].0.clone();
    assert_eq!(roots.work_tree, Some(PathBuf::from("/work/repo")));
    assert_eq!(roots.git_dir, PathBuf::from("/work/repo/.git"));
}

#[gpui::test]
fn a_change_of_working_files_reads_the_status_and_not_the_history(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let reads = rig.reads();
    rig.signal(Changes::WORK_FILES | Changes::INDEX);
    assert_eq!(rig.reads(), reads + 1);
    assert_eq!(rig.history_loads(), 0);
}

#[gpui::test]
fn a_change_of_refs_compares_the_history_and_moves_the_labels(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let reads = rig.reads();
    rig.signal(Changes::REFS);
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(rig.reads(), reads + 1);
    rig.feed(chain(
        0,
        100,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    let refs = rig.graph.read_with(rig.cx, |g, _| g.refs().len());
    assert_eq!(refs, 2);
}

#[gpui::test]
fn nothing_moved_changes_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let version = rig.graph.read_with(rig.cx, |g, _| g.refs_version());
    rig.signal(Changes::RESCAN);
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(
        rig.graph.read_with(rig.cx, |g, _| g.refs_version()),
        version
    );
    assert_eq!(rig.history_loads(), 1);
}

#[gpui::test]
fn signals_during_a_refresh_make_one_more_refresh_after_it(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let reads = rig.reads();
    rig.signal(Changes::REFS);
    rig.signal(Changes::WORK_FILES);
    rig.signal(Changes::INDEX);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1, "nothing more while the first runs");
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.reads(), reads + 2, "one more, for all three");
    assert_eq!(rig.history_loads(), 1, "it reads no history");
}

#[gpui::test]
fn nothing_is_refreshed_while_the_first_load_runs(cx: &mut TestAppContext) {
    let mut rig = open(cx, true);
    rig.signal(Changes::REFS);
    assert_eq!(rig.history_loads(), 0);
    let mut events = chain(0, 100, main_at(0));
    events.remove(0);
    rig.feed(events);
    assert_eq!(
        rig.history_loads(),
        1,
        "the signal waited for the first load"
    );
}

#[gpui::test]
fn a_hidden_window_holds_the_signals_and_refreshes_once_when_seen(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.visibility(WindowVisibility::Hidden);
    let reads = rig.reads();
    rig.signal(Changes::REFS);
    rig.signal(Changes::WORK_FILES);
    assert_eq!((rig.reads(), rig.history_loads()), (reads, 0));
    rig.visibility(WindowVisibility::Visible);
    assert_eq!((rig.reads(), rig.history_loads()), (reads + 1, 1));
}

#[gpui::test]
fn each_activation_refreshes_once_but_the_one_at_launch_does_not(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let reads = rig.reads();
    assert_eq!(rig.history_loads(), 0, "no refresh after the launch");
    rig.reactivate();
    // A catch-up with a trusted watch and nothing heard reads the status and the refs: one
    // run each (the fake counts the port's reads), and no history.
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(rig.reads(), reads + 1);
    assert_eq!(rig.history_loads(), 0, "the refs did not move");
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 2, "once per return");
    assert_eq!(rig.reads(), reads + 2);
}

#[gpui::test(iterations = 16)]
fn a_return_that_finds_other_refs_compares_the_history_and_reads_everything(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    let reads = rig.reads();
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(
        rig.reads(),
        reads + 1,
        "a watch that missed refs may have missed files"
    );
    assert_eq!(
        rig.starts(),
        2,
        "the watch missed a change: it starts again"
    );
    rig.feed(chain(0, 100, main_at(1)));
    let refs = rig.graph.read_with(rig.cx, |g, _| g.refs().to_vec());
    assert_eq!(refs, main_at(1), "main moved to commit 1");
}

#[gpui::test]
fn a_first_load_that_left_its_stashes_unresolved_is_compared_at_the_next_signal(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, true);
    let mut events = chain(0, 100, main_at(0));
    events.remove(0);
    if let Some(LoadEvent::Finished {
        stashes_unresolved, ..
    }) = events.last_mut()
    {
        *stashes_unresolved = true;
    }
    rig.feed(events);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.history_loads(), 1, "the history is owed");
}

#[gpui::test(iterations = 20)]
fn a_status_read_beside_the_refs_read_waits_for_it(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // The window leaves in the way this platform's rule holds signals for.
    let macos = cfg!(target_os = "macos");
    if macos {
        rig.visibility(WindowVisibility::Hidden);
    } else {
        rig.cx.deactivate_window();
        rig.cx.run_until_parked();
    }
    rig.signal(Changes::WORK_FILES);
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    // It comes back: one catch-up reads the status and the refs at once.
    if macos {
        rig.visibility(WindowVisibility::Visible);
    } else {
        rig.cx.update(|window, _| window.activate_window());
        rig.cx.run_until_parked();
    }
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(
        rig.history_loads(),
        1,
        "the refs moved: the history is compared"
    );
    rig.feed(chain(0, 100, main_at(1)));
    let reads = rig.reads();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.reads(), reads + 1, "the next signal still refreshes");
}

#[gpui::test]
fn a_selected_commit_that_is_gone_says_so_in_the_details_of_heads_commit(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let g = rig.graph.clone();
    // Commit 5, not `HEAD`'s.
    rig.cx
        .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(5, window, cx)));
    rig.cx.run_until_parked();
    // Commits 0 to 5 are gone; `HEAD` is commit 6, on the top row.
    rig.signal(Changes::REFS);
    rig.feed(chain(6, 100, main_at(6)));
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    assert_eq!(
        rig.graph.read_with(rig.cx, |g, _| g.selection()),
        Some(Selection::Commit(0))
    );
    let (shown, note) = rig.main.read_with(rig.cx, |m, cx| {
        let panel = m.details().unwrap().read(cx);
        (
            panel.shown().map(|shown| shown.summary.id),
            panel.note().map(str::to_string),
        )
    });
    assert_eq!(shown, Some(oid(6)), "the details show HEAD's commit");
    assert_eq!(note.as_deref(), Some("This commit no longer exists."));
    assert!(
        rig.cx.debug_bounds("details-note").is_some(),
        "the note is drawn"
    );
}

#[gpui::test]
fn a_change_heard_before_a_return_but_not_yet_signalled_is_no_deaf_watch(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // The watcher heard a change after the last refresh; its signal is still being gathered.
    rig.watches.heard.fetch_add(1, Ordering::SeqCst);
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(
        rig.starts(),
        1,
        "the watch heard it: it is not started again"
    );
}

#[gpui::test]
fn a_return_that_finds_another_stash_record_compares_the_history_and_restarts_a_deaf_watch(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    *rig.status.record.lock().unwrap() = vec![(oid(500), 0)];
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        1,
        "a stash was made: the history is compared"
    );
    assert_eq!(rig.starts(), 2, "the watch missed it: it starts again");
}

// Which of the two reads of a return is handled first depends on the scheduler's seed: the
// outcome must not, so the seeds 0 to 15 are all run (seed 5 handles the refs first).
#[gpui::test(iterations = 16)]
fn a_catch_up_that_git_stopped_keeps_the_record_at_rest_it_did_not_compare(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    // A stash made outside, which the watch did not hear; the return's status read is stopped.
    *rig.status.record.lock().unwrap() = vec![(oid(500), 0)];
    rig.status.stop_next.store(1, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.history_loads(), 0, "stopped: nothing compared");
    // A change on disk ends the stop; the next return compares the record it did not compare.
    rig.signal(Changes::WORK_FILES);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        1,
        "the stash found by the stopped return is compared"
    );
}

#[gpui::test]
fn a_return_that_finds_another_status_restarts_a_deaf_watch(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    *rig.status.status.lock().unwrap() = Some(untracked_status());
    rig.reactivate();
    assert_eq!(rig.history_loads(), 0, "the refs did not move");
    assert_eq!(rig.starts(), 2, "the watch missed a file: it starts again");
    rig.reactivate();
    assert_eq!(rig.starts(), 2, "nothing more changed");
}

#[gpui::test]
fn a_status_change_heard_before_a_return_but_not_yet_signalled_is_no_deaf_watch(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    // The watcher heard a file after the last refresh; its signal is still being gathered.
    rig.watches.heard.fetch_add(1, Ordering::SeqCst);
    *rig.status.status.lock().unwrap() = Some(untracked_status());
    rig.reactivate();
    assert_eq!(
        rig.starts(),
        1,
        "the watch heard it: it is not started again"
    );
}

#[gpui::test]
fn the_rest_after_a_refresh_is_the_count_at_its_end(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // A refresh whose watch heard its change.
    rig.watches.heard.fetch_add(3, Ordering::SeqCst);
    rig.signal(Changes::REFS);
    rig.feed(chain(0, 100, main_at(0)));
    // Then the refs move and the watch hears nothing more: it is deaf.
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    assert_eq!(
        rig.starts(),
        2,
        "nothing heard since the end of the last refresh"
    );
}

/// A real status with one untracked file, read once from a temporary repository.
fn untracked_status() -> WorkTreeStatus {
    // Each call its own folder: tests run at once.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("gitmedussa-status-{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ok = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    let repo = gitmedussa_core::Git::start(None)
        .unwrap()
        .open(&dir)
        .unwrap();
    let status = gitmedussa_core::read_status(&repo).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    status
}

fn a_stash(id: u32, index: usize, message: &str) -> gitmedussa_core::Stash {
    gitmedussa_core::Stash {
        id: oid(id),
        index,
        message: message.as_bytes().to_vec().into(),
        time: 0,
        branch: None,
        base: oid(id + 1),
        index_commit: oid(900 + id),
        untracked_commit: None,
    }
}

/// The chain `0..100` with `stashes` announced after its batch.
fn chain_with(stashes: Vec<gitmedussa_core::Stash>) -> Vec<LoadEvent<CommitBatch>> {
    let mut events = chain(0, 100, main_at(0));
    events.insert(2, LoadEvent::StashesKnown(stashes));
    events
}

/// A window whose first load showed two stashes.
fn open_with_stashes(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = open(cx, true);
    let mut first = chain_with(vec![a_stash(5, 0, "a"), a_stash(7, 1, "b")]);
    first.remove(0);
    rig.feed(first);
    rig
}

#[gpui::test]
fn the_details_of_a_selected_stash_follow_its_new_number_and_message(cx: &mut TestAppContext) {
    let mut rig = open_with_stashes(cx);
    let g = rig.graph.clone();
    rig.cx.update(|window, cx| {
        g.update(cx, |g, cx| g.select_commit_id(&oid(7), window, cx));
    });
    rig.cx.run_until_parked();
    let shown = |rig: &mut Rig<'_>| {
        rig.main.read_with(rig.cx, |m, cx| {
            m.stash_panel()
                .unwrap()
                .read(cx)
                .shown_stash()
                .map(|s| (s.index, s.message.to_vec()))
        })
    };
    assert_eq!(shown(&mut rig), Some((1, b"b".to_vec())));
    rig.signal(Changes::STASH);
    rig.feed(chain_with(vec![a_stash(5, 1, "a"), a_stash(7, 0, "b2")]));
    assert_eq!(shown(&mut rig), Some((0, b"b2".to_vec())));
}

#[gpui::test]
fn nothing_moved_with_a_stash_shown_changes_nothing(cx: &mut TestAppContext) {
    let mut rig = open_with_stashes(cx);
    let events = Rc::new(std::cell::Cell::new(0usize));
    let counted = Rc::clone(&events);
    let graph = rig.graph.clone();
    let _counting = rig.cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, _: &gitmedussa::GraphEvent, _| {
            counted.set(counted.get() + 1)
        })
    });
    let before = rig
        .graph
        .read_with(rig.cx, |g, _| (g.refs_version(), g.stashes_epoch()));
    rig.signal(Changes::REFS);
    rig.feed(chain_with(vec![a_stash(5, 0, "a"), a_stash(7, 1, "b")]));
    let after = rig
        .graph
        .read_with(rig.cx, |g, _| (g.refs_version(), g.stashes_epoch()));
    assert_eq!(
        after, before,
        "the labels and the panel's stashes are not set again"
    );
    assert_eq!(events.get(), 0, "no graph event");
}

#[gpui::test]
fn renumbered_or_renamed_stashes_with_the_same_rows_are_shown(cx: &mut TestAppContext) {
    let mut rig = open_with_stashes(cx);
    let epoch = rig.graph.read_with(rig.cx, |g, _| g.stashes_epoch());
    rig.signal(Changes::STASH);
    rig.feed(chain_with(vec![a_stash(5, 1, "a"), a_stash(7, 0, "b2")]));
    let (shown, labels, now) = rig.graph.read_with(rig.cx, |g, _| {
        let shown: Vec<(usize, Vec<u8>)> = g
            .stashes()
            .iter()
            .map(|s| (s.index, s.message.to_vec()))
            .collect();
        let mut labels: Vec<String> = g
            .refs()
            .iter()
            .filter(|r| r.kind == gitmedussa_core::RefKind::Stash)
            .map(|r| format!("{} {}", r.name, r.target.to_hex()))
            .collect();
        labels.sort();
        (shown, labels, g.stashes_epoch())
    });
    assert_eq!(shown, vec![(1, b"a".to_vec()), (0, b"b2".to_vec())]);
    assert_eq!(
        labels,
        vec![
            format!("stash@{{0}} {}", oid(7).to_hex()),
            format!("stash@{{1}} {}", oid(5).to_hex())
        ]
    );
    assert!(now > epoch, "the panel takes the new list");
}

#[gpui::test]
fn a_record_entry_the_load_does_not_take_for_a_stash_is_no_change_on_later_returns(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    // The record names commit 3, an ordinary row: the load lists no stash for it. It came while
    // the watch heard nothing, so the first return compares (and finds a deaf watch).
    *rig.status.record.lock().unwrap() = vec![(oid(3), 0)];
    rig.reactivate();
    assert_eq!(rig.history_loads(), 1);
    rig.feed(chain(0, 100, main_at(0)));
    let starts = rig.starts();
    for _ in 0..3 {
        rig.reactivate();
    }
    assert_eq!(
        rig.history_loads(),
        1,
        "the record did not change again: no history load"
    );
    assert_eq!(rig.starts(), starts, "and no restart of the watch");
}

#[gpui::test]
fn without_a_record_at_rest_a_return_compares_the_record_with_the_stashes_shown(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, true);
    // The read of the record at the end of the first load fails: there is no record at rest.
    rig.status.record_fails.store(true, Ordering::SeqCst);
    let mut rest = chain(0, 100, main_at(0));
    rest.remove(0);
    rig.feed(rest);
    rig.status.record_fails.store(false, Ordering::SeqCst);
    // A stash the graph does not show.
    *rig.status.record.lock().unwrap() = vec![(oid(5), 0)];
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        1,
        "the record differs from the stashes shown"
    );
}

#[gpui::test]
fn a_change_heard_and_not_yet_signalled_is_no_deaf_watch_and_is_not_lost(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let starts = rig.starts();
    // A commit was made just before the rest: heard, still in the debounce.
    *rig.watches.pending.lock().unwrap() = Changes::REFS | Changes::WORK_FILES;
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        1,
        "the refs moved: the history is compared"
    );
    let reads = rig.reads();
    rig.feed(chain(0, 100, main_at(1)));
    assert_eq!(rig.starts(), starts, "the watch heard it: no restart");
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads + 1, 2),
        "the classes heard run in the refresh after"
    );
}

#[gpui::test]
fn a_change_of_refs_reads_the_remote_names_again_and_a_work_file_does_not(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::WORK_FILES);
    assert!(rig.remotes.reread.lock().unwrap().is_empty());
    rig.signal(Changes::REFS);
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(*rig.remotes.reread.lock().unwrap(), [RunOrigin::Refresh]);
}

#[gpui::test]
fn a_return_that_finds_the_refs_moved_reads_the_remote_names_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.reactivate();
    assert!(
        rig.remotes.reread.lock().unwrap().is_empty(),
        "nothing moved"
    );
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    assert_eq!(*rig.remotes.reread.lock().unwrap(), [RunOrigin::Refresh]);
}

#[gpui::test]
fn a_refs_read_that_fails_compares_the_history(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    *rig.status.refs.lock().unwrap() = None;
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(rig.history_loads(), 1);
}

#[gpui::test]
fn a_refs_read_that_git_stopped_ends_the_refresh_as_stopped(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.status.refs_stop.store(true, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(rig.history_loads(), 0, "no history load after a stop");
    rig.status.refs_stop.store(false, Ordering::SeqCst);
    let reads = rig.reads();
    rig.reactivate();
    assert_eq!(
        (rig.refs_reads(), rig.reads(), rig.history_loads()),
        (1, reads, 0),
        "a return does not try again"
    );
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1, "the next change does");
}

/// A catch-up whose stash record Git stopped (a silent listing in a reftable repository) ends
/// as stopped, as when its refs read is: no history load, no watcher started again, and nothing
/// more read until the next change. (The stopped note comes from the watchdog's own event,
/// which `tests/stash_record_port_silence.rs` shows the listing's stop sends.)
#[gpui::test]
fn a_catch_up_whose_record_read_git_stopped_ends_the_refresh_as_stopped(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let starts = rig.starts();
    rig.status.record_stop.store(true, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 1);
    assert_eq!(rig.history_loads(), 0, "no history load after a stop");
    assert_eq!(rig.starts(), starts, "the watcher is not started again");
    rig.status.record_stop.store(false, Ordering::SeqCst);
    let reads = rig.reads();
    rig.reactivate();
    assert_eq!(
        (rig.refs_reads(), rig.reads(), rig.history_loads()),
        (1, reads, 0),
        "a return does not try again"
    );
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1, "the next change does");
}

#[gpui::test]
fn a_status_read_the_refresh_did_not_start_is_not_taken_for_its_own(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // The user's read runs when the refresh starts, and Git is stopped in it; the refresh's own
    // read, queued after it, goes well.
    rig.status.stop_next.store(1, Ordering::SeqCst);
    rig.main.update(rig.cx, |m, cx| {
        m.uncommitted().unwrap().update(cx, |p, cx| p.refresh(cx));
        m.refresh_now(RefreshReason::Manual, cx);
    });
    rig.cx.run_until_parked();
    rig.feed(chain(0, 100, main_at(0)));
    let refs_reads = rig.refs_reads();
    rig.reactivate();
    assert_eq!(
        rig.refs_reads(),
        refs_reads + 1,
        "the refresh was not stopped: a return catches up"
    );
}

// The seeds 0 to 15 are run: in some the refs read is handled before the stopped status read.
#[gpui::test(iterations = 16)]
fn a_status_read_that_git_stopped_in_a_return_loads_no_history(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.status.stops.store(true, Ordering::SeqCst);
    // Refs that moved would load the history; the stopped status read ends the refresh first.
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    let remote_reads = rig.remotes.reread.lock().unwrap().len();
    rig.reactivate();
    assert_eq!(rig.history_loads(), 0, "no history load after a stop");
    assert_eq!(
        rig.remotes.reread.lock().unwrap().len(),
        remote_reads,
        "no read of the remote names after a stop"
    );
    rig.status.stops.store(false, Ordering::SeqCst);
    let refs_reads = rig.refs_reads();
    rig.reactivate();
    assert_eq!(rig.refs_reads(), refs_reads, "a return does not try again");
}

#[gpui::test]
fn a_lost_watch_turns_the_automatic_refresh_off_and_watches_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert!(rig.off());
    assert_eq!(rig.history_loads(), 1, "one refresh of everything");
    // The refresh's load opens the repository again: a new watcher starts there.
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.starts(), 2);
    assert!(!rig.off());
}

#[gpui::test]
fn a_watch_that_cannot_start_leaves_the_automatic_refresh_off(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let mut rig = open_refused(cx);
    assert!(rig.off());
    let loads = rig.history_loads();
    // The refresh of the lost watch just ended: a return after the quiet period.
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "every return compares everything"
    );
    rig.feed(chain(0, 100, main_at(0)));
    assert!(
        rig.off(),
        "each history load tries again, and it is refused again"
    );
}

/// [`open`] with a watcher that refuses to start.
fn open_refused(cx: &mut TestAppContext) -> Rig<'_> {
    // The refusal must be set before the first load opens: hold it, refuse, then let it go.
    let rig = open(cx, true);
    rig.watches.refuse.store(true, Ordering::SeqCst);
    let mut rig = rig;
    // The first watcher started already (at `Opened`); losing it with a refused restart leaves
    // the window without one.
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    let mut events = chain(0, 100, main_at(0));
    events.remove(0);
    rig.feed(events);
    rig.feed(chain(0, 100, main_at(0)));
    rig
}

#[gpui::test]
fn a_watch_no_longer_valid_on_activation_is_started_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(rig.watches.dropped.load(Ordering::SeqCst), 1);
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(
        rig.starts(),
        2,
        "started again where the load opened the repository"
    );
}

#[gpui::test]
fn a_failed_history_keeps_the_view_with_a_note_until_the_next_refresh(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    })]);
    assert_eq!(rig.graph.read_with(rig.cx, |g, _| g.row_count()), 100);
    assert!(rig.note().is_some());
    rig.signal(Changes::WORK_FILES);
    assert_eq!(
        rig.note(),
        None,
        "a refresh that starts takes the note away"
    );
}

/// `events` with the end saying the load left its stashes unresolved.
fn unresolved(mut events: Vec<LoadEvent<CommitBatch>>) -> Vec<LoadEvent<CommitBatch>> {
    if let Some(LoadEvent::Finished {
        stashes_unresolved, ..
    }) = events.last_mut()
    {
        *stashes_unresolved = true;
    }
    events
}

/// A refresh rebuilds from the first batch that differs; its load then ends unresolved. What it
/// gave is shown (the accepted working choice), and the comparison is owed.
fn rebuilt_from_an_unresolved_load(rig: &mut Rig<'_>) {
    rig.signal(Changes::REFS);
    rig.feed(unresolved(chain(1, 100, main_at(1))));
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(
        rig.graph.read_with(rig.cx, |g, _| g.row_count()),
        99,
        "what it gave"
    );
}

#[gpui::test]
fn a_signal_heard_during_an_unresolved_rebuild_compares_in_the_refresh_right_after_it(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    // The rows differ from the first batch: a rebuild. A change is heard while it loads.
    let mut events = unresolved(chain(1, 100, main_at(1)));
    let end = events.split_off(2);
    rig.feed(events);
    rig.signal(Changes::WORK_FILES);
    rig.feed(end);
    assert_eq!(
        rig.history_loads(),
        2,
        "the refresh right after the unresolved rebuild compares again"
    );
}

#[gpui::test]
fn a_comparison_whose_load_ends_unresolved_is_compared_again_at_the_next_signal(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    // The same rows to the end, but the stashes unresolved: nothing is taken from it.
    rig.feed(unresolved(chain(0, 100, main_at(0))));
    assert_eq!(rig.history_loads(), 1);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(
        rig.history_loads(),
        2,
        "the next signal, whatever its class, compares again"
    );
}

#[gpui::test]
fn a_rebuild_from_an_unresolved_load_is_compared_again_at_the_next_signal(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rebuilt_from_an_unresolved_load(&mut rig);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(
        rig.history_loads(),
        2,
        "the next signal, whatever its class"
    );
    rig.feed(chain(1, 100, main_at(1)));
    rig.signal(Changes::WORK_FILES);
    assert_eq!(
        rig.history_loads(),
        2,
        "paid: a file change reads no history"
    );
}

#[gpui::test]
fn a_rebuild_from_an_unresolved_load_is_compared_again_at_the_next_return(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rebuilt_from_an_unresolved_load(&mut rig);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        2,
        "the next return compares, not only the refs"
    );
}

#[gpui::test]
fn a_rebuild_that_fails_part_way_says_so_moves_nothing_and_owes_a_full_refresh(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    let g = rig.graph.clone();
    rig.cx
        .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(90, window, cx)));
    rig.signal(Changes::REFS);
    // Commit 0 is gone: a rebuild; its load fails before it reaches the selected commit.
    let mut events = cut_chain(1, 120, 20, main_at(1));
    events.truncate(3); // Opened and two batches of 20
    events.push(LoadEvent::RefsKnown(main_at(1)));
    events.push(LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    }));
    rig.feed(events);
    assert_eq!(
        rig.note().as_deref(),
        Some("Refresh failed. What is shown may be out of date.")
    );
    assert_eq!(rig.graph.read_with(rig.cx, |g, _| g.selection()), None);
    let loads = rig.history_loads();
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.history_loads(), loads + 1, "the next signal compares");
}

#[gpui::test]
fn a_selected_commit_that_is_gone_says_so(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let g = rig.graph.clone();
    rig.cx
        .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(0, window, cx)));
    rig.signal(Changes::REFS);
    rig.feed(chain(1, 100, main_at(1)));
    assert_eq!(
        rig.graph.read_with(rig.cx, |g, _| g.selection()),
        Some(Selection::Commit(0))
    );
    let details_note = |rig: &mut Rig<'_>| {
        rig.main.read_with(rig.cx, |m, cx| {
            m.details().unwrap().read(cx).note().map(str::to_string)
        })
    };
    // In the details panel, beside HEAD's commit; not in the status bar.
    assert_eq!(
        details_note(&mut rig).as_deref(),
        Some("This commit no longer exists.")
    );
    assert_eq!(rig.note(), None);
    // It stays through a refresh that changes nothing, until the user selects something.
    rig.signal(Changes::REFS);
    rig.feed(chain(1, 100, main_at(1)));
    assert_eq!(
        details_note(&mut rig).as_deref(),
        Some("This commit no longer exists.")
    );
    rig.cx
        .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(5, window, cx)));
    rig.cx.run_until_parked();
    assert_eq!(details_note(&mut rig), None);
}

#[gpui::test]
fn a_deep_difference_loads_the_history_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    // The first 64 rows are the same; the difference (row 99 has a parent now) is past them.
    rig.feed(cut_chain(0, 300, 64, main_at(0)));
    assert_eq!(rig.history_loads(), 2, "the comparison, then a new load");
    rig.feed(chain(0, 300, main_at(0)));
    assert_eq!(rig.graph.read_with(rig.cx, |g, _| g.row_count()), 300);
}

use RunOrigin::{Refresh as Auto, User};

#[gpui::test]
fn the_reads_of_a_signalled_refresh_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.signal(Changes::REFS);
    assert_eq!(rig.origins(), (vec![("status", Auto)], vec![Auto]));
}

#[gpui::test]
fn the_reads_of_a_window_return_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.reactivate();
    let (mut reads, loads) = rig.origins();
    reads.sort_by_key(|(what, _)| *what);
    assert_eq!(
        (reads, loads),
        (vec![("refs", Auto), ("status", Auto)], vec![])
    );
    // Refs that moved: the history is loaded too.
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    let (reads, loads) = rig.origins();
    assert!(reads.iter().all(|(_, origin)| *origin == Auto), "{reads:?}");
    assert_eq!(loads, vec![Auto]);
}

/// The stash record is read in the background: after a load as the record at rest, by nobody's
/// request, and with the refs by a catch-up, in the refresh's origin. In a reftable repository
/// Git lists the stashes, and a silent listing of a refresh is stopped by itself, never asked
/// about.
#[gpui::test]
fn the_reads_of_the_stash_record_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let at_rest = std::mem::take(&mut *rig.status.record_origins.lock().unwrap());
    assert!(!at_rest.is_empty());
    assert!(at_rest.iter().all(|o| *o == Auto), "{at_rest:?}");
    rig.reactivate();
    let caught_up = std::mem::take(&mut *rig.status.record_origins.lock().unwrap());
    assert!(!caught_up.is_empty());
    assert!(caught_up.iter().all(|o| *o == Auto), "{caught_up:?}");
}

#[gpui::test]
fn the_reads_of_a_manual_refresh_are_the_users_also_after_a_running_one(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.refresh_now();
    assert_eq!(rig.origins(), (vec![("status", User)], vec![User]));
    rig.feed(chain(0, 100, main_at(0)));
    // Asked while a signalled refresh runs: it runs after it, still the user's.
    rig.signal(Changes::REFS);
    rig.origins();
    rig.refresh_now();
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.origins(), (vec![("status", User)], vec![User]));
}

#[gpui::test]
fn the_new_load_after_a_late_difference_keeps_the_refreshs_origin(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    rig.origins();
    // The first 64 rows are the same; the difference (row 99 has a parent now) is past them.
    rig.feed(cut_chain(0, 300, 64, main_at(0)));
    assert_eq!(rig.history_loads(), 2, "the comparison, then a new load");
    assert_eq!(rig.origins().1, vec![Auto]);
}

#[gpui::test]
fn a_manual_refresh_reads_everything_even_when_hidden(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.visibility(WindowVisibility::Hidden);
    let reads = rig.reads();
    rig.main
        .update(rig.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
    rig.cx.run_until_parked();
    assert_eq!((rig.reads(), rig.history_loads()), (reads + 1, 1));
}

// The manual Refresh control (menu, keys, toolbar button) and the note "automatic refresh is
// off". The rules the control must keep are the ones of the manual refresh.

const OFF_NOTE: &str = "Automatic refresh is off for this repository. Use Refresh.";
const REFRESHING: &str = "Refreshing\u{2026}";

#[gpui::test]
fn the_refresh_action_reads_everything_as_the_users_command(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.press_refresh();
    assert_eq!(rig.origins(), (vec![("status", User)], vec![User]));
}

#[gpui::test]
fn the_keys_of_refresh_refresh(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let keys = gitmedussa::refresh_keys(cfg!(target_os = "macos")).len();
    assert!(keys >= 1);
    for n in 1..=keys {
        rig.origins();
        let loads = rig.history_loads();
        rig.type_refresh_key(n - 1);
        assert_eq!(rig.history_loads(), loads + 1, "key {n} refreshes");
        assert_eq!(rig.origins().1, vec![User]);
        rig.feed(chain(0, 100, main_at(0)));
    }
}

#[gpui::test]
fn the_keys_of_refresh_do_nothing_while_the_finder_is_open(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.cx.simulate_keystrokes("secondary-p");
    let loads = rig.history_loads();
    rig.type_refresh_key(0);
    assert_eq!(rig.history_loads(), loads);
}

#[gpui::test]
fn the_finders_refresh_entry_refreshes_as_the_users_command(cx: &mut TestAppContext) {
    // The finder's query box needs the text input's keys (Enter), which the rig does not bind.
    cx.update(gitmedussa::bind_text_input_keys);
    let mut rig = open(cx, false);
    rig.origins();
    rig.cx.simulate_keystrokes("secondary-p");
    rig.cx.simulate_input("refresh");
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert_eq!(rig.origins(), (vec![("status", User)], vec![User]));
}

#[gpui::test]
fn the_toolbar_button_refreshes_as_the_users_command(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.click_refresh_button();
    assert_eq!(rig.origins(), (vec![("status", User)], vec![User]));
}

#[gpui::test]
fn the_refresh_action_is_available_and_the_button_reacts_to_the_pointer(cx: &mut TestAppContext) {
    let rig = open(cx, false);
    assert!(rig
        .cx
        .update(|window, cx| window.is_action_available(&Refresh, cx)));
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .map(|quad| (quad.bounds, quad.background.as_solid()))
                .collect::<Vec<_>>()
        })
    };
    rig.cx.simulate_mouse_move(
        gpui::point(gpui::px(1.), gpui::px(1.)),
        None,
        gpui::Modifiers::none(),
    );
    rig.cx.run_until_parked();
    let resting = painted(rig.cx);
    let at = rig.cx.debug_bounds("toolbar-refresh").unwrap().center();
    rig.cx
        .simulate_mouse_move(at, None, gpui::Modifiers::none());
    rig.cx.run_until_parked();
    assert_ne!(painted(rig.cx), resting, "a working button has a hover");
}

#[gpui::test]
fn the_refresh_control_works_in_a_hidden_window(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.visibility(WindowVisibility::Hidden);
    let reads = rig.reads();
    rig.press_refresh();
    assert_eq!((rig.reads(), rig.history_loads()), (reads + 1, 1));
}

#[gpui::test]
fn the_refresh_control_works_in_a_window_that_is_visible_but_not_active(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.press_refresh();
    assert_eq!((rig.reads(), rig.history_loads()), (reads + 1, loads + 1));
    assert_eq!(rig.origins().1, vec![User]);
}

#[gpui::test]
fn the_refresh_control_works_in_a_minimised_window(cx: &mut TestAppContext) {
    // A minimised window is neither visible nor active: the one state that never refreshes by
    // itself (decision item 3), on both systems.
    let mut rig = open(cx, false);
    rig.cx.deactivate_window();
    rig.visibility(WindowVisibility::Hidden);
    rig.signal(Changes::WORK_FILES);
    let (reads, loads) = (rig.reads(), rig.history_loads());
    assert_eq!(
        (reads, loads),
        (1, 0),
        "a signal is held while it is minimised"
    );
    rig.press_refresh();
    assert_eq!((rig.reads(), rig.history_loads()), (reads + 1, 1));
    rig.origins();
    rig.feed(chain(0, 100, main_at(0)));
    rig.click_refresh_button();
    assert_eq!(rig.history_loads(), 2, "the button works in the same state");
}

#[gpui::test]
fn the_refresh_control_is_not_skipped_by_the_quiet_period(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    let loads = rig.history_loads();
    rig.reactivate();
    assert_eq!(rig.history_loads(), loads, "the return was skipped");
    rig.press_refresh();
    assert_eq!(rig.history_loads(), loads + 1);
}

#[gpui::test]
fn the_refresh_control_replaces_the_pending_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.advance(STOPPED_RETRY_AFTER / 2);
    rig.press_refresh();
    rig.feed(chain(0, 100, main_at(0)));
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!((rig.reads(), rig.history_loads()), (reads, loads));
}

#[gpui::test]
fn the_refresh_control_runs_when_the_repository_was_reported_gone(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("control"), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
    let loads = rig.history_loads();
    rig.press_refresh();
    assert_eq!(rig.history_loads(), loads + 1);
}

#[gpui::test]
fn a_second_request_while_a_refresh_runs_runs_once_after_it(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.press_refresh();
    assert_eq!(rig.history_loads(), 1);
    rig.press_refresh();
    rig.click_refresh_button();
    assert_eq!(rig.history_loads(), 1, "no second refresh beside the first");
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(
        rig.history_loads(),
        2,
        "one more after it, for both requests"
    );
    rig.origins();
    rig.feed(chain(0, 100, main_at(0)));
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), 2);
}

#[gpui::test]
fn a_request_during_the_first_load_waits_and_runs_once_as_the_users_when_it_has_ended(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, true);
    rig.origins();
    let reads = rig.reads();
    rig.press_refresh();
    assert_eq!((rig.reads(), rig.history_loads()), (reads, 0));
    let mut events = chain(0, 100, main_at(0));
    events.remove(0);
    rig.feed(events);
    // The status read of the first load, and the one of the request, are the user's.
    let (status, loads) = rig.origins();
    assert!(
        status.iter().all(|(_, origin)| *origin == User),
        "{status:?}"
    );
    assert_eq!(loads, vec![User]);
    assert_eq!(rig.history_loads(), 1);
    rig.feed(chain(0, 100, main_at(0)));
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), 1, "once");
}

#[gpui::test]
fn a_repository_that_cannot_be_watched_says_so_in_the_status_bar(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE));
    assert!(rig.cx.debug_bounds("status-note").is_some(), "it is drawn");
}

#[gpui::test]
fn a_watched_repository_says_nothing_about_automatic_refresh(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    assert_eq!(rig.note(), None);
    assert!(rig.cx.debug_bounds("status-note").is_none());
}

#[gpui::test]
fn the_note_waits_until_the_first_load_has_ended(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, true, std::env::temp_dir(), true);
    assert!(rig.off());
    assert_eq!(rig.note(), None, "no watcher has been tried yet");
    let mut events = chain(0, 100, main_at(0));
    events.remove(0);
    rig.feed(events);
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE));
    assert!(rig.cx.debug_bounds("status-note").is_some());
}

#[gpui::test]
fn the_note_is_not_shown_over_the_error_of_a_first_load_that_failed(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, true, std::env::temp_dir(), true);
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    })]);
    assert!(rig.off());
    assert_eq!(rig.note(), None);
    assert!(rig.cx.debug_bounds("status-note").is_none());
}

#[gpui::test]
fn the_note_shows_again_when_the_rows_loaded_are_shown(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, true, std::env::temp_dir(), true);
    // Some rows arrive, then the load fails.
    let mut events = chain(0, 100, main_at(0));
    events.truncate(2);
    events.remove(0);
    events.push(LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    }));
    rig.feed(events);
    assert_eq!(rig.note(), None, "the error page shows");
    let at = rig
        .cx
        .debug_bounds("show-rows-loaded")
        .expect("the page offers the rows")
        .center();
    rig.cx.simulate_click(at, gpui::Modifiers::none());
    rig.cx.run_until_parked();
    // One note at a time: the incomplete history hides the off note.
    assert_eq!(rig.note().as_deref(), Some("History is incomplete."));
}

#[gpui::test]
fn the_note_stays_while_the_watch_stays_off(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.press_refresh();
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "while it refreshes");
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE));
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.reactivate();
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE));
}

#[gpui::test]
fn the_note_goes_when_a_watch_starts_working_again(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.watches.refuse.store(false, Ordering::SeqCst);
    rig.press_refresh();
    rig.feed(chain(0, 100, main_at(0)));
    assert!(!rig.off());
    assert_eq!(rig.note(), None);
    assert!(
        rig.cx.debug_bounds("status-note").is_none(),
        "and not drawn"
    );
}

#[gpui::test]
fn a_lost_watch_shows_the_note_until_the_new_watch_runs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    // The catch-up of the lost watch runs: it says so, not that automatic refresh is off.
    assert_eq!(rig.note().as_deref(), Some(REFRESHING));
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn the_note_does_not_hide_a_failed_refresh(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.press_refresh();
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    })]);
    assert_eq!(
        rig.note().as_deref(),
        Some("Refresh failed. What is shown may be out of date.")
    );
    rig.press_refresh();
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "it comes back");
}

#[gpui::test]
fn the_note_does_not_hide_a_stopped_refresh(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.main.update(rig.cx, |m, cx| {
        m.apply_silence(
            gitmedussa_core::SilenceEvent::RefreshStopped {
                command: "git status".into(),
            },
            cx,
        )
    });
    assert_eq!(
        rig.note().as_deref(),
        Some("Git did not answer. Refresh stopped.")
    );
    rig.main.update(rig.cx, |m, cx| m.clear_status_note(cx));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE));
}

#[gpui::test]
fn the_note_does_not_hide_a_repository_that_is_gone(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("order"), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert!(rig.off(), "the watch was dropped");
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
}

#[gpui::test]
fn closing_the_repository_takes_the_note_away(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn git_stopped_in_a_refresh_starts_nothing_by_itself(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.status.stops.store(true, Ordering::SeqCst);
    rig.signal(Changes::WORK_FILES);
    let reads = rig.reads();
    rig.reactivate();
    assert_eq!(rig.reads(), reads, "the activation does not retry");
    rig.status.stops.store(false, Ordering::SeqCst);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1, "the next change does");
}

#[gpui::test]
fn closing_the_repository_drops_its_watcher(cx: &mut TestAppContext) {
    let rig = open(cx, false);
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.watches.dropped.load(Ordering::SeqCst), 1);
}

// The page of a repository tab (package 5 of iteration 4): a page in the background keeps watching
// but holds its refreshes; a page can be made without starting anything and started later.

#[gpui::test]
fn a_page_in_the_background_holds_the_signals_and_refreshes_once_when_shown(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    let id = rig.main.read_with(rig.cx, |m, _| m.active_page()).unwrap();
    rig.main.update(rig.cx, |m, cx| m.deactivate_page(id, cx));
    rig.cx.run_until_parked();
    let (reads, refs_reads) = (rig.reads(), rig.refs_reads());
    rig.signal(Changes::REFS);
    rig.signal(Changes::WORK_FILES);
    assert_eq!((rig.reads(), rig.history_loads()), (reads, 0), "held");
    assert_eq!(rig.refs_reads(), refs_reads);
    assert_eq!(
        rig.watches.dropped.load(Ordering::SeqCst),
        0,
        "still watched"
    );
    rig.main.update(rig.cx, |m, cx| m.activate_page(id, cx));
    rig.cx.run_until_parked();
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads + 1, 1),
        "one refresh"
    );
}

#[gpui::test]
fn a_page_shown_again_with_nothing_seen_refreshes_nothing(cx: &mut TestAppContext) {
    let rig = open(cx, false);
    let id = rig.main.read_with(rig.cx, |m, _| m.active_page()).unwrap();
    let (reads, refs_reads) = (rig.reads(), rig.refs_reads());
    rig.main.update(rig.cx, |m, cx| m.deactivate_page(id, cx));
    rig.cx.run_until_parked();
    rig.main.update(rig.cx, |m, cx| m.activate_page(id, cx));
    rig.cx.run_until_parked();
    assert_eq!((rig.reads(), rig.refs_reads()), (reads, refs_reads));
    assert_eq!(rig.history_loads(), 0);
}

#[gpui::test]
fn a_page_made_for_a_folder_starts_nothing_until_it_is_started(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let loads = rig.loads.borrow().len();
    assert_eq!(rig.starts(), 1);
    let ports = Arc::strong_count(&rig.status);
    let id = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(PathBuf::from("/work/other"), cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.loads.borrow().len(), loads, "no load");
    assert_eq!(rig.starts(), 1, "no watcher");
    assert_eq!(Arc::strong_count(&rig.status), ports, "no work tree port");
    // The first page stays the one shown; the new one waits in its tab, started by nobody.
    let main = rig.main.clone();
    rig.cx
        .update(|window, cx| main.update(cx, |m, cx| m.select_page(id, window, cx)));
    rig.cx.run_until_parked();
    rig.main.read_with(rig.cx, |m, _| {
        assert_eq!(m.active_page(), Some(id));
        assert_eq!(m.repository_path(), Some(Path::new("/work/other")));
    });
    assert_eq!(rig.loads.borrow().len(), loads + 1, "the load starts");
    assert!(
        Arc::strong_count(&rig.status) > ports,
        "and the work tree's port"
    );
    assert!(rig.main.read_with(rig.cx, |m, _| m.graph().is_some()));
    rig.feed(vec![LoadEvent::Opened(info(true, CommitGraph::Single))]);
    assert_eq!(rig.starts(), 2, "and the watcher with it");
    rig.cx
        .update(|window, cx| main.update(cx, |m, cx| m.select_page(id, window, cx)));
    rig.cx.run_until_parked();
    assert_eq!(rig.loads.borrow().len(), loads + 1, "a page starts once");
}

/// A signal of the watcher of a repository whose tab went to the background refreshes nothing:
/// the repository shown does not refresh for it, and the tab holds it for when it is shown.
#[gpui::test]
fn a_signal_of_the_watcher_of_a_background_repository_refreshes_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.main.update(rig.cx, |m, cx| {
        m.open_repository(PathBuf::from("/work/other"), cx)
    });
    rig.cx.run_until_parked();
    rig.feed(as_repo(chain(0, 100, main_at(0)), "other"));
    assert_eq!(rig.starts(), 2, "the second repository is watched");
    let (reads, refs_reads, loads) = (rig.reads(), rig.refs_reads(), rig.loads.borrow().len());
    {
        let started = rig.watches.started.lock().unwrap();
        let (_, old_sink) = started.first().expect("the first watcher");
        old_sink(WatchSignal::Changed(Changes::REFS | Changes::WORK_FILES));
    }
    rig.cx.run_until_parked();
    assert_eq!((rig.reads(), rig.refs_reads()), (reads, refs_reads));
    assert_eq!(rig.loads.borrow().len(), loads);
    // The new repository's own watcher still refreshes it.
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1);
    // The tab of the first repository held what its watcher heard: shown again, it refreshes.
    let (reads, refs_reads, loads) = (rig.reads(), rig.refs_reads(), rig.loads.borrow().len());
    let main = rig.main.clone();
    let first = main.read_with(rig.cx, |m, _| m.tabs()[0].id);
    rig.cx
        .update(|window, cx| main.update(cx, |m, cx| m.select_page(first, window, cx)));
    rig.cx.run_until_parked();
    assert_eq!(
        (rig.reads(), rig.loads.borrow().len()),
        (reads + 1, loads + 1),
        "the held refresh runs when its tab is shown: the status, and the history for the refs"
    );
    assert_eq!(
        rig.refs_reads(),
        refs_reads,
        "the refs come with the history"
    );
    // Closed, its watcher's signals reach nothing.
    let other = main.read_with(rig.cx, |m, _| m.tabs()[1].id);
    rig.cx
        .update(|window, cx| main.update(cx, |m, cx| m.select_page(other, window, cx)));
    main.update(rig.cx, |m, cx| m.close_tab(first, cx));
    rig.cx.run_until_parked();
    let (reads, refs_reads, loads) = (rig.reads(), rig.refs_reads(), rig.loads.borrow().len());
    {
        let started = rig.watches.started.lock().unwrap();
        let (_, old_sink) = started.first().expect("the first watcher");
        old_sink(WatchSignal::Changed(Changes::REFS | Changes::WORK_FILES));
    }
    rig.cx.run_until_parked();
    assert_eq!((rig.reads(), rig.refs_reads()), (reads, refs_reads));
    assert_eq!(rig.loads.borrow().len(), loads);
}

/// What runs for a repository stops when it is closed, even while its graph view and its panels
/// are still held somewhere: closing does not wait for the views to be dropped.
#[gpui::test]
fn closing_the_repository_stops_what_runs_for_it_while_its_views_are_held(cx: &mut TestAppContext) {
    // Held: the load is still running.
    let rig = open(cx, true);
    let graph = rig.graph.clone();
    let panels = rig.main.read_with(rig.cx, |m, _| {
        (m.left_panel().unwrap(), m.uncommitted().unwrap())
    });
    let load = rig.loads.borrow()[0].clone();
    assert!(!load.is_closed());
    assert!(
        Arc::strong_count(&rig.status) > 2,
        "the repository holds the port"
    );
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert!(load.is_closed(), "the load is stopped");
    assert_eq!(rig.watches.dropped.load(Ordering::SeqCst), 1, "the watcher");
    // The test and the window's way of making ports keep the work tree's port; nothing else.
    assert_eq!(Arc::strong_count(&rig.status), 2, "the work tree's port");
    drop((graph, panels));
}

/// Nothing keeps the graph view and the panels of a closed repository alive: each repository the
/// window opens makes new ones, so a handle left behind would keep one set per open.
#[gpui::test]
fn a_closed_repository_lets_go_of_its_graph_view_and_its_panels(cx: &mut TestAppContext) {
    let rig = open(cx, false);
    let held = rig.main.read_with(rig.cx, |m, _| {
        (
            m.graph().unwrap().downgrade(),
            m.left_panel().unwrap().downgrade(),
            m.details().unwrap().downgrade(),
            m.uncommitted().unwrap().downgrade(),
            m.stash_panel().unwrap().downgrade(),
        )
    });
    // The rig's own handle on the graph view goes first.
    let Rig {
        main, cx, graph, ..
    } = rig;
    drop(graph);
    main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert!(held.0.upgrade().is_none(), "the graph view");
    assert!(held.1.upgrade().is_none(), "the left panel");
    assert!(held.2.upgrade().is_none(), "the details panel");
    assert!(held.3.upgrade().is_none(), "the uncommitted panel");
    assert!(held.4.upgrade().is_none(), "the stash panel");
}

// The quiet period of a repository that cannot be watched (decision item 6).

/// The unwatched window, its refresh ended just now (the lost watch's refresh).
fn unwatched(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = open_refused(cx);
    assert!(rig.off());
    rig
}

#[gpui::test]
fn an_unwatched_return_within_the_quiet_period_refreshes_nothing(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    let (loads, reads) = (rig.history_loads(), rig.reads());
    rig.advance(UNWATCHED_CATCH_UP_QUIET - Duration::from_millis(1));
    rig.reactivate();
    assert_eq!((rig.history_loads(), rig.reads()), (loads, reads));
    rig.visibility(WindowVisibility::Hidden);
    rig.visibility(WindowVisibility::Visible);
    assert_eq!((rig.history_loads(), rig.reads()), (loads, reads));
}

#[gpui::test]
fn an_unwatched_return_after_the_quiet_period_catches_up(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    let loads = rig.history_loads();
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "every return compares everything"
    );
}

#[gpui::test]
fn the_quiet_period_counts_from_the_end_of_the_last_refresh_not_from_the_return(
    cx: &mut TestAppContext,
) {
    let mut rig = unwatched(cx);
    let loads = rig.history_loads();
    rig.advance(UNWATCHED_CATCH_UP_QUIET / 2);
    rig.reactivate();
    rig.advance(UNWATCHED_CATCH_UP_QUIET / 2);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "a skipped return starts no new period"
    );
}

#[gpui::test]
fn a_manual_refresh_is_never_skipped_and_the_refreshes_go_on_after_a_skip(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    let loads = rig.history_loads();
    rig.reactivate();
    assert_eq!(rig.history_loads(), loads, "the return was skipped");
    rig.refresh_now();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "the user's refresh runs at once"
    );
    rig.feed(chain(0, 100, main_at(0)));
    // The skip left the schedule free: a refresh after it starts, and so does another return
    // once the period is over.
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.reactivate();
    assert_eq!(rig.history_loads(), loads + 2);
}

#[gpui::test]
fn a_refresh_that_failed_does_not_start_the_quiet_period(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.refresh_now();
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    })]);
    let loads = rig.history_loads();
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "what is shown may be out of date"
    );
}

#[gpui::test]
fn the_first_load_does_not_start_the_quiet_period(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, std::env::temp_dir(), true);
    assert!(rig.off());
    assert_eq!(rig.history_loads(), 0);
    rig.reactivate();
    assert_eq!(rig.history_loads(), 1, "the first return catches up");
}

#[gpui::test]
fn a_watched_return_catches_up_every_time_whatever_the_period(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.reactivate();
    rig.reactivate();
    rig.reactivate();
    assert_eq!(rig.refs_reads(), 3, "the cheap catch-up on every return");
}

#[gpui::test]
fn a_watch_that_is_no_longer_valid_is_read_again_even_just_after_a_refresh(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.history_loads(), 0);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        1,
        "the quiet period is for repositories never watched"
    );
}

// The origin of the ahead and behind step (decision item 8).

impl Rig<'_> {
    /// The origins of the ahead and behind steps the panel started since the last call.
    fn tracked(&mut self) -> Vec<RunOrigin> {
        // The panel starts the step after a frame has been drawn.
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
        std::mem::take(&mut *self.remotes.tracked.lock().unwrap())
    }
}

#[gpui::test]
fn the_ahead_and_behind_counts_of_the_first_open_are_the_users(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    assert_eq!(rig.tracked(), vec![User]);
}

#[gpui::test]
fn the_ahead_and_behind_counts_of_a_signalled_refresh_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    rig.signal(Changes::REFS);
    rig.feed(chain(
        0,
        100,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    assert_eq!(rig.tracked(), vec![Auto]);
}

#[gpui::test]
fn the_ahead_and_behind_counts_of_a_window_return_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    *rig.status.refs.lock().unwrap() = Some(main_at(1));
    rig.reactivate();
    rig.feed(chain(0, 100, main_at(1)));
    assert_eq!(rig.tracked(), vec![Auto]);
}

#[gpui::test]
fn the_ahead_and_behind_counts_of_a_manual_refresh_are_the_users(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    rig.refresh_now();
    rig.feed(chain(
        0,
        100,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    assert_eq!(rig.tracked(), vec![User]);
}

#[gpui::test]
fn an_automatic_refresh_does_not_make_the_next_manual_one_automatic(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    rig.signal(Changes::REFS);
    rig.feed(chain(
        0,
        100,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    assert_eq!(rig.tracked(), vec![Auto]);
    // A manual refresh after an automatic one: the origin does not stay.
    rig.refresh_now();
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.tracked(), vec![User]);
}

// The one retry of an automatic refresh that Git's silence stopped (second "Git time-out" row).

const MS: Duration = Duration::from_millis(1);

impl Rig<'_> {
    /// An automatic refresh, started by a change of working files, that Git stops.
    fn stopped_by_silence(&mut self) {
        self.status.stops.store(true, Ordering::SeqCst);
        self.signal(Changes::WORK_FILES);
        self.status.stops.store(false, Ordering::SeqCst);
    }

    fn drain_origins(&mut self) {
        self.origins();
    }
}

#[gpui::test]
fn a_stopped_automatic_refresh_is_retried_once_after_the_pause(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.drain_origins();
    rig.advance(STOPPED_RETRY_AFTER - MS);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "not before the pause"
    );
    rig.advance(MS);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads + 1, loads + 1),
        "everything again"
    );
    let (read_origins, load_origins) = rig.origins();
    assert!(
        read_origins.iter().all(|(_, o)| *o == Auto),
        "{read_origins:?}"
    );
    assert_eq!(load_origins, vec![Auto]);
    rig.feed(chain(0, 100, main_at(0)));
    rig.advance(STOPPED_RETRY_AFTER * 3);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads + 1, loads + 1),
        "only once"
    );
}

#[gpui::test]
fn a_retry_that_is_stopped_too_leaves_the_rest_to_a_change_or_a_manual_refresh(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.status.stops.store(true, Ordering::SeqCst);
    rig.advance(STOPPED_RETRY_AFTER);
    rig.feed(chain(0, 100, main_at(0)));
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 4);
    rig.reactivate();
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "nothing more by itself"
    );
    rig.status.stops.store(false, Ordering::SeqCst);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.reads(), reads + 1, "the next change reads");
}

#[gpui::test]
fn a_manual_refresh_after_a_stopped_retry_reads_and_a_new_stop_is_retried_again(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.status.stops.store(true, Ordering::SeqCst);
    rig.advance(STOPPED_RETRY_AFTER);
    rig.feed(chain(0, 100, main_at(0)));
    rig.status.stops.store(false, Ordering::SeqCst);
    rig.refresh_now();
    rig.feed(chain(0, 100, main_at(0)));
    // The change after it is stopped, and gets its own retry.
    rig.stopped_by_silence();
    let reads = rig.reads();
    rig.advance(STOPPED_RETRY_AFTER);
    assert_eq!(rig.reads(), reads + 1);
}

#[gpui::test]
fn a_change_on_disk_replaces_the_pending_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.advance(STOPPED_RETRY_AFTER / 2);
    rig.signal(Changes::WORK_FILES);
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "no double refresh"
    );
}

#[gpui::test]
fn a_manual_refresh_replaces_the_pending_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.advance(STOPPED_RETRY_AFTER / 2);
    rig.refresh_now();
    rig.feed(chain(0, 100, main_at(0)));
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "no double refresh"
    );
}

#[gpui::test]
fn a_manual_refresh_that_is_stopped_is_not_retried(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.status.stop_next.store(1, Ordering::SeqCst);
    rig.refresh_now();
    rig.feed(chain(0, 100, main_at(0)));
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "the user stopped it"
    );
}

#[gpui::test]
fn a_catch_up_whose_refs_read_was_stopped_is_retried(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.status.refs_stop.store(true, Ordering::SeqCst);
    rig.reactivate();
    rig.status.refs_stop.store(false, Ordering::SeqCst);
    let loads = rig.history_loads();
    rig.advance(STOPPED_RETRY_AFTER);
    assert_eq!(rig.history_loads(), loads + 1);
}

#[gpui::test]
fn a_retry_that_falls_due_in_a_hidden_window_waits_for_it_and_runs_once(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    rig.visibility(WindowVisibility::Hidden);
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads, loads),
        "a hidden window never refreshes"
    );
    rig.visibility(WindowVisibility::Visible);
    assert_eq!(
        (rig.reads(), rig.history_loads()),
        (reads + 1, loads + 1),
        "once, when it is back"
    );
    rig.feed(chain(0, 100, main_at(0)));
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.reads(), reads + 1);
}

#[gpui::test]
fn closing_the_repository_cancels_the_pending_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    // Another repository takes the window: a timer that outlived the first one would refresh it.
    let other = PathBuf::from("/work/other");
    rig.main
        .update(rig.cx, |m, cx| m.open_repository(other, cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.loads.borrow().len(), 2, "the other repository loads");
    rig.main.update(rig.cx, |m, cx| {
        let first = m.tabs()[0].id;
        m.close_tab(first, cx);
    });
    rig.cx.run_until_parked();
    rig.feed(as_repo(chain(0, 100, main_at(0)), "other"));
    let (reads, refs, loads) = (rig.reads(), rig.refs_reads(), rig.loads.borrow().len());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.reads(), rig.refs_reads(), rig.loads.borrow().len()),
        (reads, refs, loads),
        "the old retry does not refresh the new repository"
    );
}

#[gpui::test]
fn dropping_the_window_cancels_the_pending_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.stopped_by_silence();
    let (reads, loads) = (rig.reads(), rig.history_loads());
    // The rig's own handles keep the view alive: let them go with the window.
    rig.cx.update(|window, _| window.remove_window());
    drop((rig.main, rig.graph));
    rig.cx.run_until_parked();
    rig.cx.executor().advance_clock(STOPPED_RETRY_AFTER * 2);
    rig.cx.run_until_parked();
    assert_eq!(rig.status.reads.load(Ordering::SeqCst), reads);
    assert_eq!(rig.loads.borrow().len() - 1, loads);
}

// A repository folder that was renamed or moved (decision item 18). The watcher's `still_valid`
// says the path no longer leads where the watch started; the folder is gone when it also does
// not exist at the path any more. A fake answers for the watcher, on every platform.

const GONE_NOTE: &str = "This repository is no longer there.";

/// A folder that does not exist (and is made when a test says so).
fn nowhere(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "gitmedussa-refresh-rules-{name}-{}",
        std::process::id()
    ))
}

#[gpui::test]
fn a_renamed_folder_shows_the_note_on_return_and_reads_nothing(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("renamed"), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    let (reads, refs, loads) = (rig.reads(), rig.refs_reads(), rig.history_loads());
    rig.reactivate();
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
    assert_eq!(
        (rig.reads(), rig.refs_reads(), rig.history_loads()),
        (reads, refs, loads),
        "no refresh runs"
    );
    assert_eq!(
        rig.watches.dropped.load(Ordering::SeqCst),
        1,
        "the watch is let go"
    );
}

#[gpui::test]
fn a_refresh_that_starts_checks_the_folder_again(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("at-start"), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    let reads = rig.reads();
    // A change signalled by the watcher that follows the folder to its new name.
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
    assert_eq!((rig.reads(), rig.history_loads()), (reads, 0));
}

#[gpui::test]
fn after_the_note_nothing_refreshes_by_itself_but_a_manual_refresh_runs(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("stays"), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    let (reads, loads) = (rig.reads(), rig.history_loads());
    rig.reactivate();
    rig.advance(UNWATCHED_CATCH_UP_QUIET * 2);
    rig.reactivate();
    assert_eq!((rig.reads(), rig.history_loads()), (reads, loads));
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE), "the note stays");
    rig.refresh_now();
    assert_eq!(rig.history_loads(), loads + 1, "the user's refresh runs");
}

#[gpui::test]
fn a_folder_that_is_there_again_is_read_again(cx: &mut TestAppContext) {
    let folder = nowhere("returns");
    let mut rig = open_with(cx, false, folder.clone(), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.history_loads(), 0);
    std::fs::create_dir_all(&folder).unwrap();
    rig.reactivate();
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(
        rig.history_loads(),
        1,
        "the folder is there: everything is read"
    );
}

#[gpui::test]
fn an_unwatched_repository_has_no_watcher_to_ask(cx: &mut TestAppContext) {
    // Today's behaviour is kept: the catch-up loads the history, and it is that load which fails.
    let mut rig = open_with(cx, false, nowhere("unwatched"), true);
    rig.reactivate();
    assert_eq!(rig.history_loads(), 1);
    assert_eq!(
        rig.note().as_deref(),
        Some(OFF_NOTE),
        "nothing says gone before a read fails"
    );
}

#[gpui::test]
fn the_counts_after_a_rebuild_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    // A commit made outside: the rows differ from the first, and the graph is rebuilt.
    rig.signal(Changes::REFS);
    rig.feed(chain(1, 100, main_at(1)));
    assert_eq!(rig.tracked(), vec![Auto]);
}

#[gpui::test]
fn the_counts_after_a_late_difference_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    rig.signal(Changes::REFS);
    rig.feed(cut_chain(0, 300, 64, main_at(0)));
    rig.feed(chain(
        0,
        300,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    assert_eq!(rig.tracked(), vec![Auto]);
}

#[gpui::test]
fn the_counts_after_a_manual_rebuild_are_the_users(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    rig.refresh_now();
    rig.feed(chain(1, 100, main_at(1)));
    assert_eq!(rig.tracked(), vec![User]);
}

#[gpui::test]
fn the_counts_after_a_change_of_remote_names_alone_are_the_refreshs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    *rig.remotes.names.lock().unwrap() = Some(vec!["origin".into(), "upstream".into()]);
    rig.signal(Changes::REFS);
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.tracked(), vec![Auto]);
}

#[gpui::test]
fn a_second_step_in_the_same_refresh_keeps_its_origin(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tracked();
    *rig.remotes.names.lock().unwrap() = Some(vec!["origin".into(), "upstream".into()]);
    rig.signal(Changes::REFS);
    rig.feed(chain(
        0,
        100,
        vec![branch("main", 0, true), branch("new", 7, false)],
    ));
    let origins = rig.tracked();
    assert!(!origins.is_empty());
    assert!(origins.iter().all(|o| *o == Auto), "{origins:?}");
}

#[gpui::test]
fn an_unwatched_return_compares_at_once_when_a_comparison_is_owed(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.refresh_now();
    // The load ended with its stashes unresolved: what it gave is shown, the comparison is owed.
    rig.feed(unresolved(chain(1, 100, main_at(1))));
    let loads = rig.history_loads();
    rig.reactivate();
    assert_eq!(
        rig.history_loads(),
        loads + 1,
        "the quiet period does not hold back a debt"
    );
}

// Two rules of the quiet period and of the folder check that a mutant of each once survived.

#[gpui::test]
fn a_rescan_held_while_hidden_is_not_skipped_by_the_quiet_period(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // A refresh ends now (the quiet period starts); the window goes; the watch is lost and
    // cannot start again; the window comes back well within the period.
    rig.signal(Changes::WORK_FILES);
    rig.visibility(WindowVisibility::Hidden);
    rig.watches.refuse.store(true, Ordering::SeqCst);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert!(rig.off());
    let loads = rig.history_loads();
    rig.advance(UNWATCHED_CATCH_UP_QUIET / 4);
    rig.visibility(WindowVisibility::Visible);
    assert_eq!(rig.history_loads(), loads + 1, "the held rescan is read");
}

#[gpui::test]
fn a_return_that_starts_nothing_still_checks_the_folder(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, nowhere("stopped-return"), false);
    // Git's silence stopped a refresh: a return starts nothing by itself.
    rig.stopped_by_silence();
    let reads = rig.reads();
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.reads(), reads, "the return started nothing");
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
}

const UNPLACED: &str = "This stash is not in the rows loaded.";

/// A window whose first load showed the stashes "a" and "b" (placed) and "lost", whose commit is
/// not among the rows. The STASHES section of the left panel is open.
fn open_with_unplaced_stash(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = open(cx, true);
    let mut first = chain_with(vec![a_stash(5, 0, "a"), a_stash(500, 1, "lost")]);
    first.remove(0);
    rig.feed(first);
    rig.click_panel_row("STASHES");
    rig
}

impl Rig<'_> {
    /// A click on the left panel row with this label.
    fn click_panel_row(&mut self, label: &str) {
        let panel = self.main.read_with(self.cx, |m, _| m.left_panel().unwrap());
        let ix = panel.read_with(self.cx, |p, _| {
            p.rows()
                .iter()
                .position(|r| r.label == label)
                .unwrap_or_else(|| panic!("no row {label}"))
        });
        let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
        let at = self
            .cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("row {label} is not drawn"))
            .center();
        self.cx.simulate_click(at, gpui::Modifiers::none());
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn a_click_on_a_stash_without_a_place_shows_a_note_and_one_with_a_place_does_not(
    cx: &mut TestAppContext,
) {
    let mut rig = open_with_unplaced_stash(cx);
    assert_eq!(rig.note(), None, "nothing is chosen yet");
    rig.click_panel_row("a");
    assert_eq!(rig.note(), None, "a stash with a row needs no note");
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
}

#[gpui::test]
fn the_stash_note_goes_when_the_selection_changes(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
    rig.click_panel_row("a");
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn the_stash_note_goes_when_the_stash_gets_a_place(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
    // A refresh finds the stash gone from the list.
    rig.signal(Changes::STASH);
    rig.feed(chain_with(vec![a_stash(5, 0, "a")]));
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn the_stash_note_gives_way_to_a_more_important_note_and_returns_after_it(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert!(rig.off());
    assert_eq!(rig.note().as_deref(), Some(gitmedussa::REFRESHING_NOTE));
    // The refresh after the lost watch carries the same stashes and starts a new watcher.
    rig.feed(chain_with(vec![
        a_stash(5, 0, "a"),
        a_stash(500, 1, "lost"),
    ]));
    assert!(!rig.off());
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
}

#[gpui::test]
fn the_stash_note_goes_when_a_later_load_puts_the_stash_among_the_rows(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
    // The refresh's history is longer: the commit of the stash (id 500) has a row now.
    rig.signal(Changes::STASH);
    let mut longer = chain(0, 600, main_at(0));
    longer.insert(
        2,
        LoadEvent::StashesKnown(vec![a_stash(5, 0, "a"), a_stash(500, 1, "lost")]),
    );
    rig.feed(longer);
    assert!(rig
        .graph
        .read_with(rig.cx, |g, _| !g.stash_is_unplaced(&oid(500))));
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn a_click_on_the_stash_already_selected_takes_the_stash_note_away(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("a");
    rig.click_panel_row("lost");
    assert_eq!(rig.note().as_deref(), Some(UNPLACED));
    // "a" is still selected in the graph, so this click changes no selection.
    rig.click_panel_row("a");
    assert_eq!(rig.note(), None);
}

// The two notes of a lost watch (decided 2026-12-10): "Refreshing\u{2026}" while the catch-up
// runs, the off note once it has ended and the watch is still lost, nothing when it is back.

/// A window whose watch is lost while the watcher refuses to start again; the catch-up runs.
fn lost_and_refused(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = open(cx, false);
    rig.watches.refuse.store(true, Ordering::SeqCst);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert!(rig.off());
    rig
}

#[gpui::test]
fn the_catch_up_of_a_lost_watch_says_refreshing_then_the_off_note_then_nothing(
    cx: &mut TestAppContext,
) {
    let mut rig = lost_and_refused(cx);
    assert_eq!(rig.note().as_deref(), Some(REFRESHING), "while it runs");
    assert!(rig.cx.debug_bounds("status-note").is_some(), "it is drawn");
    rig.feed(chain(0, 100, main_at(0)));
    assert!(rig.off(), "the watch is still lost");
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "once it has ended");
    // The watch works again; the next refresh starts it.
    rig.watches.refuse.store(false, Ordering::SeqCst);
    rig.press_refresh();
    assert_eq!(
        rig.note().as_deref(),
        Some(OFF_NOTE),
        "a manual refresh is not the catch-up"
    );
    rig.feed(chain(0, 100, main_at(0)));
    assert!(!rig.off());
    assert_eq!(rig.note(), None, "the watch is back");
}

#[gpui::test]
fn a_failed_catch_up_leaves_the_failure_note_and_then_the_off_note(cx: &mut TestAppContext) {
    let mut rig = lost_and_refused(cx);
    assert_eq!(rig.note().as_deref(), Some(REFRESHING));
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    })]);
    assert_eq!(
        rig.note().as_deref(),
        Some("Refresh failed. What is shown may be out of date.")
    );
    rig.press_refresh();
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "no Refreshing again");
}

#[gpui::test]
fn a_stopped_catch_up_ends_the_refreshing_note(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.watches.refuse.store(true, Ordering::SeqCst);
    rig.status.stops.store(true, Ordering::SeqCst);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    rig.status.stops.store(false, Ordering::SeqCst);
    assert_eq!(rig.note().as_deref(), Some(REFRESHING), "it still runs");
    rig.feed(chain(0, 100, main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "it has ended");
}

#[gpui::test]
fn a_more_important_note_hides_refreshing_and_it_returns_after_it(cx: &mut TestAppContext) {
    let mut rig = lost_and_refused(cx);
    rig.main.update(rig.cx, |m, cx| {
        m.apply_silence(
            gitmedussa_core::SilenceEvent::RefreshStopped {
                command: "git status".into(),
            },
            cx,
        )
    });
    assert_eq!(
        rig.note().as_deref(),
        Some("Git did not answer. Refresh stopped.")
    );
    rig.main.update(rig.cx, |m, cx| m.clear_status_note(cx));
    assert_eq!(rig.note().as_deref(), Some(REFRESHING), "the catch-up runs");
}

#[gpui::test]
fn refreshing_wins_over_the_stash_note(cx: &mut TestAppContext) {
    let mut rig = open_with_unplaced_stash(cx);
    rig.click_panel_row("lost");
    rig.watches.refuse.store(true, Ordering::SeqCst);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert_eq!(rig.note().as_deref(), Some(REFRESHING));
}

#[gpui::test]
fn the_refreshing_note_stays_until_the_catch_up_ends_when_the_watch_is_back_before(
    cx: &mut TestAppContext,
) {
    // Open point: the note stays until the catch-up ends, also when the watch is back before.
    let mut rig = open(cx, false);
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    assert_eq!(rig.note().as_deref(), Some(REFRESHING));
    // The refresh's load opens the repository again, which starts the new watcher; the load
    // has not ended.
    let opened = chain(0, 100, main_at(0)).into_iter().take(1).collect();
    rig.feed(opened);
    assert!(!rig.off(), "the watch is back");
    rig.feed(chain(0, 100, main_at(0)).into_iter().skip(1).collect());
    assert_eq!(rig.note(), None);
}

#[gpui::test]
fn ordinary_refreshes_do_not_say_refreshing(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.note(), None, "an automatic refresh");
    rig.press_refresh();
    assert_eq!(rig.note(), None, "a manual refresh");
}

#[gpui::test]
fn the_catch_up_of_a_return_to_an_unwatched_repository_says_the_off_note(cx: &mut TestAppContext) {
    let mut rig = unwatched(cx);
    rig.advance(UNWATCHED_CATCH_UP_QUIET);
    rig.reactivate();
    assert_eq!(rig.note().as_deref(), Some(OFF_NOTE), "no lost watch here");
}

#[gpui::test]
fn a_lost_watch_that_ran_nothing_for_a_missing_folder_leaves_no_refreshing_for_the_next_refresh(
    cx: &mut TestAppContext,
) {
    let folder = nowhere("lost-while-gone");
    let mut rig = open_with(cx, false, folder.clone(), false);
    rig.watches.valid.store(false, Ordering::SeqCst);
    rig.reactivate();
    assert_eq!(rig.note().as_deref(), Some(GONE_NOTE));
    // The watch is lost while the folder is gone: the catch-up it asks for is not run.
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    let loads = rig.history_loads();
    // The folder is back, and the user refreshes: an ordinary refresh, not that catch-up.
    std::fs::create_dir_all(&folder).unwrap();
    rig.press_refresh();
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(rig.history_loads(), loads + 1, "the refresh runs");
    assert_ne!(rig.note().as_deref(), Some(REFRESHING));
}

#[test]
fn the_unplaced_stash_note_reads_as_decided() {
    assert_eq!(
        gitmedussa::STASH_UNPLACED_NOTE,
        "This stash is not in the rows loaded."
    );
}
