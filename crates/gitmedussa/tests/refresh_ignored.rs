//! The folders Git ignores as a whole, handed to the watcher by the automatic refresh (decision
//! item 16): when they are read (after open, on the index, on an ignore-rule file, on a rescan,
//! on the window's catch-up and on a manual refresh, never on an ordinary file edit), with whose
//! origin, what a failed or stopped read leaves, the stale list, a watcher started again, and a
//! repository with no watcher. Everything is injected: the watcher is a hand that records the
//! lists it is given, each history load is a session fed by the test, and the work tree's reads
//! are a counting port. No real file, no real Git, no real time.

mod common;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_refresh, DetailsPort, GraphView, MainView, RefreshReason, Session,
    StartState, StartWatch, StartWorkTree, StartWorker, WatchPort, WatchSink, WorkTreePort,
    REFRESH_STOPPED_NOTE, STOPPED_RETRY_AFTER,
};
use gitmedussa_core::{
    CannotWatch, Changes, CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent,
    ObjectId, Result, RunOrigin, SilenceEvent, UntrackedFolder, WatchRoots, WatchSignal,
    WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use RunOrigin::{Refresh as Auto, User};

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// The watchers the window started, and every list each was given.
#[derive(Default)]
struct Watches {
    started: Mutex<Vec<WatchSink>>,
    heard: AtomicU64,
    refuse: AtomicBool,
    /// The classes heard and not signalled yet.
    pending: Mutex<Changes>,
    /// Each list given, with the number of the watcher (0 for the first) it was given to.
    lists: Mutex<Vec<(usize, Vec<PathBuf>)>>,
}

struct Hand {
    watches: Arc<Watches>,
    number: usize,
}

impl WatchPort for Hand {
    fn still_valid(&self) -> bool {
        true
    }

    fn events_heard(&self) -> u64 {
        self.watches.heard.load(Ordering::SeqCst)
    }

    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>) {
        self.watches.lists.lock().unwrap().push((self.number, dirs));
    }

    fn take_pending(&self) -> Changes {
        std::mem::replace(&mut *self.watches.pending.lock().unwrap(), Changes::NONE)
    }
}

/// What the next reads of the ignored folders answer.
#[derive(Clone)]
enum Answer {
    /// This list.
    List(Vec<PathBuf>),
    /// No work tree.
    NoWorkTree,
    /// This error.
    Fails(Error),
    /// The list `[n]`, where `n` counts the reads from 1: each read's list is its own.
    Numbered,
    /// A read that asks Git before the status read numbered [`Tree::hold_at`] + 1 ran (the
    /// older one) is held until a read after it (the newer one) has answered, as a slow Git
    /// would hold it; it answers `["older<s>"]` and the others `["newer<s>"]`, `s` counting the
    /// status reads when the read asked.
    Held,
    /// The list `["repo<k>"]`, where `k` counts the repositories opened from 1: each repository's
    /// list is its own.
    ByRepository,
    /// Git's watchdog stopped the read: it ends with `GitStopped` and the read's own origin,
    /// and a refresh's stop is reported to the window as the real watchdog does.
    Stopped,
}

/// The work tree's port: counts the reads and records their origins in order.
struct Tree {
    statuses: AtomicUsize,
    folder_reads: AtomicUsize,
    /// The next this many status reads say Git was stopped.
    stop_next: AtomicUsize,
    answer: Mutex<Answer>,
    refs: Mutex<Vec<GitRef>>,
    /// Each status (`"status"`), folders (`"ignored"`) and refs (`"refs"`) read, in order.
    origins: Mutex<Vec<(&'static str, RunOrigin)>>,
    /// The refs reads are stopped by Git's watchdog.
    stop_refs: AtomicBool,
    /// The stash record reads are stopped by Git's watchdog.
    stop_stash: AtomicBool,
    /// Where a stop of a refresh's run is reported, as the real watchdog reports it.
    silence: Mutex<Option<UnboundedSender<SilenceEvent>>>,
    /// See [`Answer::Held`].
    hold_at: AtomicUsize,
    /// A newer read answered: the held one may answer.
    released: AtomicBool,
    /// The reads held so far.
    held: AtomicUsize,
    /// Runs one task of the test's scheduler: a held read lets the others run meanwhile.
    tick: Mutex<Option<Arc<dyn Fn() -> bool + Send + Sync>>>,
    /// Called by a read that Git stopped before it answers: the time Git kept it.
    slow: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// The next status read answers once nothing else is left to run.
    status_last: AtomicBool,
}

impl Tree {
    /// The error of a run that Git's watchdog stopped, reported first as the watchdog does.
    fn stopped(&self, command: &str, origin: RunOrigin) -> Error {
        if origin == RunOrigin::Refresh {
            if let Some(silence) = &*self.silence.lock().unwrap() {
                let _ = silence.unbounded_send(SilenceEvent::RefreshStopped {
                    command: command.to_string(),
                });
            }
        }
        Error::git_stopped(command, origin)
    }
}

impl Default for Tree {
    fn default() -> Tree {
        Tree {
            statuses: AtomicUsize::new(0),
            folder_reads: AtomicUsize::new(0),
            stop_next: AtomicUsize::new(0),
            answer: Mutex::new(Answer::List(vec![PathBuf::from("target")])),
            refs: Mutex::new(main_at(0)),
            origins: Mutex::new(Vec::new()),
            stop_refs: AtomicBool::new(false),
            stop_stash: AtomicBool::new(false),
            silence: Mutex::new(None),
            hold_at: AtomicUsize::new(0),
            released: AtomicBool::new(false),
            held: AtomicUsize::new(0),
            tick: Mutex::new(None),
            slow: Mutex::new(None),
            status_last: AtomicBool::new(false),
        }
    }
}

impl WorkTreePort for Tree {
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        if self.status_last.swap(false, Ordering::SeqCst) {
            // Git answers this status read last: everything else runs first.
            let tick = self
                .tick
                .lock()
                .unwrap()
                .clone()
                .expect("a scheduler to run");
            while tick() {}
        }
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.origins.lock().unwrap().push(("status", origin));
        let next = self.stop_next.load(Ordering::SeqCst);
        if next > 0 {
            self.stop_next.store(next - 1, Ordering::SeqCst);
            return Err(self.stopped("git status", origin));
        }
        Ok(None)
    }

    fn untracked_files(&self, _: &[u8], _: usize, _: RunOrigin) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }

    fn diff(&self, _: &WorkTreeFileRequest, _: RunOrigin) -> WorkTreeDiff {
        WorkTreeDiff::UsesFilter
    }

    fn read_stash_record(&self, origin: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        if self.stop_stash.load(Ordering::SeqCst) {
            return Err(self.stopped("git reflog", origin));
        }
        Ok(Vec::new())
    }

    fn read_refs(&self, origin: RunOrigin) -> Result<Vec<GitRef>> {
        self.origins.lock().unwrap().push(("refs", origin));
        if self.stop_refs.load(Ordering::SeqCst) {
            return Err(self.stopped("git for-each-ref", origin));
        }
        Ok(self.refs.lock().unwrap().clone())
    }

    fn ignored_folders(&self, origin: RunOrigin) -> Result<Option<Vec<PathBuf>>> {
        let n = self.folder_reads.fetch_add(1, Ordering::SeqCst) + 1;
        self.origins.lock().unwrap().push(("ignored", origin));
        let answer = self.answer.lock().unwrap().clone();
        match answer {
            Answer::List(list) => Ok(Some(list)),
            Answer::NoWorkTree => Ok(None),
            Answer::Fails(error) => Err(error),
            Answer::Numbered => Ok(Some(vec![PathBuf::from(n.to_string())])),
            Answer::Held => {
                let _ = n;
                let s = self.statuses.load(Ordering::SeqCst);
                if s > self.hold_at.load(Ordering::SeqCst) {
                    self.released.store(true, Ordering::SeqCst);
                    return Ok(Some(vec![PathBuf::from(format!("newer{s}"))]));
                }
                self.held.fetch_add(1, Ordering::SeqCst);
                let tick = self
                    .tick
                    .lock()
                    .unwrap()
                    .clone()
                    .expect("a scheduler to run");
                let mut ticks = 0;
                while !self.released.load(Ordering::SeqCst) {
                    ticks += 1;
                    assert!(ticks < 100_000, "the held read was never released");
                    assert!(tick(), "nothing left to run while a read is held");
                }
                Ok(Some(vec![PathBuf::from(format!("older{s}"))]))
            }
            Answer::Stopped => {
                let slow = self.slow.lock().unwrap().clone();
                if let Some(slow) = slow {
                    slow();
                }
                Err(self.stopped("git status", origin))
            }
            Answer::ByRepository => unreachable!("answered by the repository's own port"),
        }
    }
}

/// The port of the `nth` repository opened: the shared [`Tree`], except that with
/// [`Answer::ByRepository`] its folder reads answer the repository's own list.
struct Opened {
    tree: Arc<Tree>,
    nth: usize,
}

impl WorkTreePort for Opened {
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.tree.read_status(origin)
    }

    fn untracked_files(&self, p: &[u8], n: usize, o: RunOrigin) -> Result<Option<UntrackedFolder>> {
        self.tree.untracked_files(p, n, o)
    }

    fn diff(&self, request: &WorkTreeFileRequest, origin: RunOrigin) -> WorkTreeDiff {
        self.tree.diff(request, origin)
    }

    fn read_stash_record(&self, origin: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        self.tree.read_stash_record(origin)
    }

    fn read_refs(&self, origin: RunOrigin) -> Result<Vec<GitRef>> {
        self.tree.read_refs(origin)
    }

    fn ignored_folders(&self, origin: RunOrigin) -> Result<Option<Vec<PathBuf>>> {
        if !matches!(*self.tree.answer.lock().unwrap(), Answer::ByRepository) {
            return self.tree.ignored_folders(origin);
        }
        self.tree.folder_reads.fetch_add(1, Ordering::SeqCst);
        self.tree.origins.lock().unwrap().push(("ignored", origin));
        Ok(Some(vec![PathBuf::from(format!("repo{}", self.nth))]))
    }
}

/// The left panel's Git work, answered at once.
struct Panel;

impl gitmedussa::PanelBackend for Panel {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn remotes(&self, _folder: &Path, _: RunOrigin) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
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
}

/// A details worker that never answers.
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

fn main_at(k: u32) -> Vec<GitRef> {
    vec![branch("main", k, true)]
}

fn chain(refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut b = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 100, 100)),
        LoadEvent::RefsKnown(refs),
        LoadEvent::Finished {
            total: 100,
            stashes_unresolved: false,
        },
    ]
}

fn list(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

struct Rig<'a> {
    main: Entity<MainView>,
    #[allow(dead_code)]
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    watches: Arc<Watches>,
    tree: Arc<Tree>,
    loads: Rc<RefCell<Vec<Tx>>>,
    /// The events the next history load starts with.
    next_load: Rc<RefCell<Vec<LoadEvent<CommitBatch>>>>,
}

/// A window on a repository whose first load is the chain `0..100`, after its first status
/// read. The watcher refuses to start when `refuse`.
fn open(cx: &mut TestAppContext, refuse: bool) -> Rig<'_> {
    open_with(cx, refuse, Answer::List(list(&["target"])))
}

/// [`open`], with the reads of the ignored folders answering `answer` from the first.
fn open_with(cx: &mut TestAppContext, refuse: bool, answer: Answer) -> Rig<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let first = tx.clone();
    let loads: Rc<RefCell<Vec<Tx>>> = Rc::new(RefCell::new(vec![tx]));
    let made = Rc::clone(&loads);
    let next_load = Rc::new(RefCell::new(Vec::new()));
    let next = Rc::clone(&next_load);
    let watches = Arc::new(Watches {
        refuse: AtomicBool::new(refuse),
        ..Watches::default()
    });
    let w = Arc::clone(&watches);
    let start_watch: StartWatch = Arc::new(move |_: &WatchRoots, sink: WatchSink| {
        if w.refuse.load(Ordering::SeqCst) {
            return Err(CannotWatch::Unsupported);
        }
        let mut started = w.started.lock().unwrap();
        started.push(sink);
        Ok(Box::new(Hand {
            watches: Arc::clone(&w),
            number: started.len() - 1,
        }) as Box<dyn WatchPort>)
    });
    let tree = Arc::new(Tree {
        answer: Mutex::new(answer),
        ..Tree::default()
    });
    let t = Arc::clone(&tree);
    let opened = std::cell::Cell::new(0);
    let start_work_tree: StartWorkTree = Rc::new(move |_| {
        opened.set(opened.get() + 1);
        Arc::new(Opened {
            tree: Arc::clone(&t),
            nth: opened.get(),
        }) as Arc<dyn WorkTreePort>
    });
    let details: StartWorker =
        Rc::new(|_: &Path, _, _| Box::new(Silent(AtomicU64::new(0))) as Box<dyn DetailsPort>);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            StartState::Repository(std::env::temp_dir()),
            Some(session),
            Rc::new(move |_: &Path, _| {
                let (tx, session) = Session::injected();
                for e in next.borrow_mut().drain(..) {
                    tx.unbounded_send(e).unwrap();
                }
                made.borrow_mut().push(tx);
                session
            }),
            Some(details),
            Some(start_work_tree),
            start_watch,
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    main.update(cx, |m, cx| m.set_panel_backend(Arc::new(Panel), cx));
    let (silence, events) = futures::channel::mpsc::unbounded();
    *tree.silence.lock().unwrap() = Some(silence);
    main.update(cx, |m, cx| m.watch_git_silence(events, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    for e in chain(main_at(0)) {
        first.unbounded_send(e).unwrap();
    }
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    Rig {
        main,
        graph,
        cx,
        watches,
        tree,
        loads,
        next_load,
    }
}

impl Rig<'_> {
    fn signal(&mut self, changes: Changes) {
        self.send(WatchSignal::Changed(changes));
    }

    fn send(&mut self, signal: WatchSignal) {
        self.send_unparked(signal);
        self.cx.run_until_parked();
    }

    /// Sends `signal` through the last watcher without letting anything run.
    fn send_unparked(&mut self, signal: WatchSignal) {
        let started = self.watches.started.lock().unwrap();
        let sink = started.last().expect("a watcher was started");
        sink(signal);
    }

    fn statuses(&self) -> usize {
        self.tree.statuses.load(Ordering::SeqCst)
    }

    fn folder_reads(&self) -> usize {
        self.tree.folder_reads.load(Ordering::SeqCst)
    }

    /// The reads since the last call, in order, with their origins.
    fn origins(&mut self) -> Vec<(&'static str, RunOrigin)> {
        std::mem::take(&mut *self.tree.origins.lock().unwrap())
    }

    /// Every list given to a watcher so far, with the watcher's number.
    fn lists(&self) -> Vec<(usize, Vec<PathBuf>)> {
        self.watches.lists.lock().unwrap().clone()
    }

    /// The last list given to watcher `number`.
    fn last_list(&self, number: usize) -> Option<Vec<PathBuf>> {
        self.lists()
            .into_iter()
            .rev()
            .find(|(n, _)| *n == number)
            .map(|(_, list)| list)
    }

    fn answer(&self, answer: Answer) {
        *self.tree.answer.lock().unwrap() = answer;
    }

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

    fn history_loads(&self) -> usize {
        self.loads.borrow().len() - 1
    }

    fn refresh_now(&mut self) {
        self.main
            .update(self.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
        self.cx.run_until_parked();
    }

    fn reactivate(&mut self) {
        self.cx.deactivate_window();
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.activate_window());
        self.cx.run_until_parked();
    }

    /// Moves the test clock on and lets what falls due run.
    fn advance(&mut self, by: std::time::Duration) {
        self.cx.executor().advance_clock(by);
        self.cx.run_until_parked();
    }

    /// The tasks queued: (foreground, background).
    fn pending(&self) -> (usize, usize) {
        let executor = self.cx.executor();
        let scheduler = executor.dispatcher().as_test().unwrap().scheduler();
        scheduler.pending_task_counts()
    }

    /// Moves the test clock on without running anything: what falls due runs at the next tick.
    fn clock_forward(&self, by: std::time::Duration) {
        let executor = self.cx.executor();
        let scheduler = executor.dispatcher().as_test().unwrap().scheduler();
        scheduler.clock().advance(by);
    }

    /// Runs one task at a time until `done` holds.
    fn tick_until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        while !done(self) {
            assert!(
                self.cx.executor().tick(),
                "nothing left to run before {what}"
            );
        }
    }

    fn note(&mut self) -> Option<String> {
        self.main
            .read_with(self.cx, |m, _| m.status_note().map(str::to_string))
    }
}

#[gpui::test]
fn the_first_open_reads_the_folders_once_as_the_user_after_the_status(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    assert_eq!(rig.origins(), vec![("status", User), ("ignored", User)]);
    assert_eq!(rig.lists(), vec![(0, list(&["target"]))]);
}

/// The rule of decision item 16, pinned by numbers: the reads of the work tree that each kind of
/// signal costs. A rescan and a change of refs also load the history (fed here).
#[gpui::test]
fn the_reads_each_kind_of_signal_costs(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let cases = [
        ("work files", Changes::WORK_FILES, 1, 0),
        (
            "ignore rules",
            Changes::WORK_FILES | Changes::IGNORE_RULES,
            1,
            1,
        ),
        ("index", Changes::INDEX, 1, 1),
        ("operation", Changes::OPERATION, 1, 0),
        ("refs", Changes::REFS, 1, 0),
        ("stash", Changes::STASH, 0, 0),
        ("rescan", Changes::RESCAN, 1, 1),
    ];
    for (what, changes, statuses, folders) in cases {
        let before = (rig.statuses(), rig.folder_reads());
        rig.signal(changes);
        if rig.history_loads() > 0 {
            rig.feed(chain(main_at(0)));
            rig.loads.borrow_mut().truncate(1);
        }
        assert_eq!(
            (rig.statuses() - before.0, rig.folder_reads() - before.1),
            (statuses, folders),
            "{what}"
        );
    }
    let before = (rig.statuses(), rig.folder_reads());
    rig.reactivate();
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (1, 1),
        "the window's catch-up"
    );
    let before = (rig.statuses(), rig.folder_reads());
    rig.refresh_now();
    rig.feed(chain(main_at(0)));
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (1, 1),
        "a manual refresh"
    );
}

#[gpui::test]
fn the_folders_of_an_automatic_refresh_are_read_after_its_status_as_the_refreshs(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.origins(), vec![("status", Auto), ("ignored", Auto)]);
    rig.reactivate();
    let reads = rig.origins();
    assert!(reads.iter().all(|(_, origin)| *origin == Auto), "{reads:?}");
    assert_eq!(
        reads.iter().filter(|(what, _)| *what == "ignored").count(),
        1
    );
}

#[gpui::test]
fn the_folders_of_a_manual_refresh_are_the_users(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.origins();
    rig.refresh_now();
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.origins(), vec![("status", User), ("ignored", User)]);
}

#[gpui::test]
fn each_list_read_is_handed_to_the_watcher(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(list(&["target", "out"])));
    rig.signal(Changes::WORK_FILES | Changes::IGNORE_RULES);
    assert_eq!(rig.last_list(0), Some(list(&["target", "out"])));
}

#[gpui::test]
fn a_list_that_lost_a_folder_reads_the_status_once_more_and_no_more(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, Answer::List(list(&["target", "out"])));
    let before = (rig.statuses(), rig.folder_reads());
    // The rule for `out/` was removed: changes in it were dropped while it was listed.
    rig.answer(Answer::List(list(&["target"])));
    rig.signal(Changes::WORK_FILES | Changes::IGNORE_RULES);
    assert_eq!(rig.last_list(0), Some(list(&["target"])));
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (2, 1),
        "the refresh's status read, its folder read, then the status once more"
    );
    // Nothing else follows by itself.
    rig.cx.run_until_parked();
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (2, 1)
    );
    // A list that only grows reads nothing more.
    rig.answer(Answer::List(list(&["target", "web"])));
    let before = rig.statuses();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.statuses() - before, 1);
}

#[gpui::test]
fn a_failed_read_leaves_the_watcher_with_no_list_and_no_failed_refresh(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Fails(Error::GitIo {
        command: "git status".into(),
        detail: "broken".into(),
    }));
    let before = rig.statuses();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.last_list(0), Some(Vec::new()), "it hears everything");
    assert_eq!(rig.note(), None, "the refresh itself read what it had to");
    // `target/` is no longer silenced: what it dropped is read once more.
    assert_eq!(rig.statuses() - before, 2);
    // A second failure has nothing more to drop.
    let before = rig.statuses();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.statuses() - before, 1);
}

#[gpui::test]
fn a_stopped_read_leaves_the_watcher_with_no_list(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Fails(Error::git_stopped(
        "git status",
        RunOrigin::Refresh,
    )));
    let before = rig.statuses();
    rig.signal(Changes::INDEX);
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    assert_eq!(
        rig.note(),
        None,
        "no failed refresh: its own reads were done"
    );
    // Git did not answer: the status is not read once more (that refresh would take away the
    // stop note, and wait on a Git that does not answer).
    assert_eq!(rig.statuses() - before, 1);
    // The automatic refresh goes on as before.
    let before = rig.statuses();
    rig.signal(Changes::WORK_FILES);
    assert_eq!(rig.statuses() - before, 1);
}

#[gpui::test]
fn a_stopped_status_read_reads_no_folders_and_leaves_no_list(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.tree.stop_next.store(1, Ordering::SeqCst);
    let before = rig.folder_reads();
    rig.signal(Changes::WORK_FILES | Changes::IGNORE_RULES);
    assert_eq!(
        rig.folder_reads(),
        before,
        "Git did not answer: no more is asked"
    );
    assert_eq!(
        rig.last_list(0),
        Some(Vec::new()),
        "the old list may be stale"
    );
}

#[gpui::test]
fn no_work_tree_gives_the_watcher_nothing(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, Answer::NoWorkTree);
    assert_eq!(rig.folder_reads(), 1);
    rig.signal(Changes::INDEX);
    assert_eq!(rig.folder_reads(), 2);
    assert_eq!(rig.lists(), vec![]);
}

#[gpui::test]
fn a_repository_with_no_watcher_reads_no_folders(cx: &mut TestAppContext) {
    let mut rig = open(cx, true);
    assert!(rig.watches.started.lock().unwrap().is_empty());
    rig.refresh_now();
    rig.feed(chain(main_at(0)));
    rig.reactivate();
    if rig.history_loads() > 1 {
        rig.feed(chain(main_at(0)));
    }
    assert!(rig.statuses() >= 2, "the refreshes ran");
    assert_eq!(rig.folder_reads(), 0);
}

#[gpui::test]
fn a_lost_watcher_started_again_gets_the_list(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(list(&["target", "web"])));
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    // The refresh's load opens the repository again: a new watcher starts there.
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.watches.started.lock().unwrap().len(), 2);
    assert_eq!(rig.last_list(1), Some(list(&["target", "web"])));
    assert!(
        rig.origins()
            .iter()
            .filter(|(what, _)| *what == "ignored")
            .skip(1)
            .all(|(_, origin)| *origin == Auto),
        "the refresh's"
    );
}

#[gpui::test]
fn a_deaf_watcher_started_again_gets_the_list(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(list(&["target", "web"])));
    // The refs moved and the watch heard nothing: it starts again.
    *rig.tree.refs.lock().unwrap() = main_at(1);
    rig.reactivate();
    rig.feed(chain(main_at(1)));
    assert_eq!(rig.watches.started.lock().unwrap().len(), 2);
    assert_eq!(rig.last_list(1), Some(list(&["target", "web"])));
}

/// What a watcher held in its debounce when the refresh took it (`resume()`) is judged by the
/// same rule as a signal: an ignore-rule change held there reads the folders.
#[gpui::test]
fn the_classes_a_watcher_held_are_judged_as_a_signal(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    // A rule was edited just before the rest: heard, still in the debounce. The refs moved
    // too, and no signal came: the refresh takes what the watch held (it is not deaf), and it
    // runs in the refresh after this one.
    *rig.watches.pending.lock().unwrap() = Changes::WORK_FILES | Changes::IGNORE_RULES;
    *rig.tree.refs.lock().unwrap() = main_at(1);
    rig.reactivate();
    let before = rig.folder_reads();
    rig.feed(chain(main_at(1)));
    assert_eq!(rig.watches.started.lock().unwrap().len(), 1, "not deaf");
    assert_eq!(rig.folder_reads() - before, 1);
}

/// Refreshes one after the other, with a folder read that may still run when the next refresh
/// asks for its own: the newer read replaces it, and a list never follows a newer one.
#[gpui::test(iterations = 30)]
fn a_newer_read_replaces_an_older_one_and_the_last_list_stays(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, Answer::Numbered);
    for _ in 0..4 {
        rig.send_unparked(WatchSignal::Changed(
            Changes::WORK_FILES | Changes::IGNORE_RULES,
        ));
        rig.cx.run_until_parked();
        rig.send_unparked(WatchSignal::Changed(Changes::INDEX));
    }
    rig.cx.run_until_parked();
    let given: Vec<usize> = rig
        .lists()
        .iter()
        .map(|(_, list)| list[0].to_str().unwrap().parse().unwrap())
        .collect();
    assert!(given.windows(2).all(|w| w[0] < w[1]), "{given:?}");
    assert_eq!(given.last(), Some(&rig.folder_reads()), "{given:?}");
}

/// A refresh Git stopped is retried once after a pause, reading everything (decided rule). A
/// list that lost a folder in that refresh must not replace the retry with a status read alone:
/// here the folder read ends while the refresh still waits for its history load.
#[gpui::test]
fn a_stale_list_keeps_the_retry_of_a_stopped_refresh_when_it_ends_first(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    rig.signal(Changes::RESCAN);
    assert_eq!(rig.last_list(0), Some(Vec::new()), "the folder read ended");
    let statuses = rig.statuses();
    rig.feed(vec![LoadEvent::Failed(Error::git_stopped(
        "git log",
        RunOrigin::Refresh,
    ))]);
    assert_eq!(
        rig.statuses(),
        statuses,
        "no status read in place of the retry"
    );
    let loads = rig.history_loads();
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), loads + 1, "the retry reads everything");
}

/// [`a_stale_list_keeps_the_retry_of_a_stopped_refresh_when_it_ends_first`], with the folder
/// read ending after the refresh: the history load is stopped before the status read answers.
#[gpui::test(iterations = 8)]
fn a_stale_list_keeps_the_retry_of_a_stopped_refresh_when_it_ends_last(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    let folder_reads = rig.folder_reads();
    rig.send_unparked(WatchSignal::Changed(Changes::RESCAN));
    rig.tick_until("the refresh's history load", |rig| rig.history_loads() == 1);
    rig.feed(vec![LoadEvent::Failed(Error::git_stopped(
        "git log",
        RunOrigin::Refresh,
    ))]);
    assert_eq!(rig.folder_reads(), folder_reads + 1);
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    let (statuses, loads) = (rig.statuses(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), loads + 1, "the retry reads everything");
    assert_eq!(
        rig.statuses(),
        statuses + 1,
        "and only the retry reads the status"
    );
}

/// The reviewer's case: a window return whose refs read Git stopped, and whose folder read
/// lost a folder. The stop note stays, and the retry still runs.
#[gpui::test(iterations = 8)]
fn a_stale_list_in_a_stopped_catch_up_keeps_its_note_and_its_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    rig.tree.stop_refs.store(true, Ordering::SeqCst);
    rig.reactivate();
    rig.tree.stop_refs.store(false, Ordering::SeqCst);
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    assert_eq!(rig.note().as_deref(), Some(REFRESH_STOPPED_NOTE));
    let loads = rig.history_loads();
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), loads + 1, "the retry reads everything");
}

/// A window return whose stash record read Git stopped, and whose folder read lost a folder:
/// the refresh ends stopped, the stop note stays, no other read follows, and the retry reads
/// everything once.
#[gpui::test(iterations = 8)]
fn a_stale_list_in_a_catch_up_whose_stash_record_was_stopped_keeps_the_retry(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    rig.tree.stop_stash.store(true, Ordering::SeqCst);
    let (statuses, folders) = (rig.statuses(), rig.folder_reads());
    rig.reactivate();
    rig.tree.stop_stash.store(false, Ordering::SeqCst);
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    assert_eq!(rig.note().as_deref(), Some(REFRESH_STOPPED_NOTE));
    assert_eq!(rig.history_loads(), 0, "no comparison after a stop");
    assert_eq!(
        (rig.statuses(), rig.folder_reads()),
        (statuses + 1, folders + 1),
        "the catch-up's own reads, and no re-read"
    );
    rig.advance(STOPPED_RETRY_AFTER / 2);
    assert_eq!(rig.statuses(), statuses + 1, "nothing before the retry");
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), 1, "the retry reads everything");
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.statuses(), statuses + 2);
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), 1, "once");
}

/// Working choice of the main agent (an open question): a folder read Git's watchdog stopped
/// in an automatic refresh is retried as a stopped automatic refresh is: once, after the pause,
/// reading everything. The note says Git was stopped until then.
#[gpui::test]
fn a_folder_read_stopped_in_an_automatic_refresh_is_retried_once(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    rig.signal(Changes::INDEX);
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    assert_eq!(rig.note().as_deref(), Some(REFRESH_STOPPED_NOTE));
    let (statuses, loads, folders) = (rig.statuses(), rig.history_loads(), rig.folder_reads());
    // The retry is stopped too: it is not followed by another.
    rig.advance(STOPPED_RETRY_AFTER * 2);
    rig.feed(chain(main_at(0)));
    assert_eq!(
        (rig.statuses(), rig.history_loads(), rig.folder_reads()),
        (statuses + 1, loads + 1, folders + 1),
        "the retry reads everything once"
    );
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.folder_reads(), folders + 1, "no second retry");
    assert_eq!(rig.history_loads(), loads + 1);
    // A retry that reads the folders brings the list back.
    rig.answer(Answer::List(list(&["target"])));
    rig.signal(Changes::INDEX);
    assert_eq!(rig.last_list(0), Some(list(&["target"])));
}

/// [`a_folder_read_stopped_in_an_automatic_refresh_is_retried_once`], with the folder read
/// ending while the refresh still waits for its history load: the retry is armed when the
/// refresh ends.
#[gpui::test]
fn a_folder_read_stopped_before_its_refresh_ends_is_retried_once(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    rig.signal(Changes::RESCAN);
    assert_eq!(
        rig.last_list(0),
        Some(Vec::new()),
        "the folder read ended first"
    );
    assert_eq!(
        rig.history_loads(),
        1,
        "the refresh waits for its history load"
    );
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.note().as_deref(), Some(REFRESH_STOPPED_NOTE));
    let (statuses, loads) = (rig.statuses(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    rig.feed(chain(main_at(0)));
    assert_eq!(
        (rig.statuses(), rig.history_loads()),
        (statuses + 1, loads + 1),
        "the retry reads everything once"
    );
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.history_loads(), loads + 1, "no second retry");
}

/// A manual refresh that Git stopped is not retried, and nothing more is read for it until a
/// change on disk or another manual refresh: a list that lost a folder in it, ending after it,
/// reads no status either (working choice, an open question).
#[gpui::test(iterations = 8)]
fn a_stale_list_after_a_stopped_manual_refresh_reads_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    let folder_reads = rig.folder_reads();
    rig.main
        .update(rig.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
    rig.tick_until("the refresh's history load", |rig| rig.history_loads() == 1);
    {
        let loads = rig.loads.borrow();
        let stopped = Error::git_stopped("git log", RunOrigin::User);
        loads
            .last()
            .unwrap()
            .unbounded_send(LoadEvent::Failed(stopped))
            .unwrap();
    }
    rig.tick_until("the refresh ends", |rig| rig.folder_reads() > folder_reads);
    let statuses = rig.statuses();
    rig.cx.run_until_parked();
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(rig.statuses(), statuses, "no status read follows");
}

/// Starts a refresh with `start`, whose history load gives `events` and whose status read
/// Git answers last: the refresh ends with its status read, before its folder read asks Git.
/// Then everything that follows runs.
fn refresh_then_its_folder_read(
    rig: &mut Rig<'_>,
    start: impl FnOnce(&mut Rig<'_>),
    events: Vec<LoadEvent<CommitBatch>>,
) {
    let scheduler = rig
        .cx
        .executor()
        .dispatcher()
        .as_test()
        .unwrap()
        .scheduler()
        .clone();
    *rig.tree.tick.lock().unwrap() = Some(Arc::new(move || scheduler.tick()));
    let (loads, folder_reads) = (rig.history_loads(), rig.folder_reads());
    *rig.next_load.borrow_mut() = events;
    rig.tree.status_last.store(true, Ordering::SeqCst);
    start(rig);
    rig.cx.run_until_parked();
    assert_eq!(rig.history_loads(), loads + 1);
    assert_eq!(rig.folder_reads(), folder_reads + 1);
}

/// A list that lost a folder ends while a refresh that Git did not stop still runs: the status
/// is read once more after it.
#[gpui::test]
fn a_stale_list_during_a_running_refresh_reads_the_status_after_it(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::List(Vec::new()));
    let statuses = rig.statuses();
    rig.signal(Changes::RESCAN);
    assert_eq!(
        rig.last_list(0),
        Some(Vec::new()),
        "the folder read ended first"
    );
    assert_eq!(
        rig.history_loads(),
        1,
        "the refresh still waits for its load"
    );
    assert_eq!(rig.statuses(), statuses + 1);
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.statuses(), statuses + 2, "the status is read once more");
}

/// The retry's own folder read is stopped by Git and ends after the retry ended: no second
/// retry, or a silent Git would bring one every few minutes without end.
#[gpui::test(iterations = 8)]
fn a_folder_read_the_retry_lost_after_it_ended_arms_no_second_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    rig.signal(Changes::INDEX);
    let loads = rig.history_loads();
    refresh_then_its_folder_read(
        &mut rig,
        |rig| rig.clock_forward(STOPPED_RETRY_AFTER * 2),
        chain(main_at(0)),
    );
    assert_eq!(rig.history_loads(), loads + 1, "the retry ran");
    let (statuses, folders) = (rig.statuses(), rig.folder_reads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.statuses(), rig.folder_reads(), rig.history_loads()),
        (statuses, folders, loads + 1),
        "no second retry"
    );
}

/// A manual refresh's folder read that Git stopped, ending after the refresh ended: no retry.
#[gpui::test(iterations = 8)]
fn a_manual_folder_read_stopped_after_its_refresh_ended_arms_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    let loads = rig.history_loads();
    refresh_then_its_folder_read(
        &mut rig,
        |rig| {
            rig.main
                .update(rig.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx))
        },
        chain(main_at(0)),
    );
    let (statuses, folders) = (rig.statuses(), rig.folder_reads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!(
        (rig.statuses(), rig.folder_reads(), rig.history_loads()),
        (statuses, folders, loads + 1),
        "no retry for a manual refresh"
    );
}

/// A refresh Git stopped arms its retry; its folder read, stopped too after Git kept it for a
/// minute and a half, ends later: the retry keeps its time, three minutes after the refresh.
#[gpui::test(iterations = 8)]
fn a_stopped_folder_read_keeps_the_time_of_the_waiting_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    let scheduler = rig
        .cx
        .executor()
        .dispatcher()
        .as_test()
        .unwrap()
        .scheduler()
        .clone();
    // Git keeps the folder read while everything else runs, then a minute and a half more.
    *rig.tree.slow.lock().unwrap() = Some(Arc::new(move || {
        while scheduler.tick() {}
        scheduler.clock().advance(STOPPED_RETRY_AFTER / 2)
    }));
    let stopped = Error::git_stopped("git log", RunOrigin::Refresh);
    refresh_then_its_folder_read(
        &mut rig,
        |rig| rig.send_unparked(WatchSignal::Changed(Changes::RESCAN)),
        vec![LoadEvent::Failed(stopped)],
    );
    *rig.tree.slow.lock().unwrap() = None;
    let loads = rig.history_loads();
    // A minute and a half after the refresh (and its folder read): the retry is not due yet.
    rig.advance(STOPPED_RETRY_AFTER / 4);
    assert_eq!(rig.history_loads(), loads);
    rig.advance(STOPPED_RETRY_AFTER / 2);
    assert_eq!(rig.history_loads(), loads + 1, "the retry ran at its time");
}

#[gpui::test]
fn a_folder_read_stopped_in_a_manual_refresh_arms_no_retry(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.answer(Answer::Stopped);
    rig.refresh_now();
    rig.feed(chain(main_at(0)));
    assert_eq!(rig.last_list(0), Some(Vec::new()));
    let (statuses, loads) = (rig.statuses(), rig.history_loads());
    rig.advance(STOPPED_RETRY_AFTER * 2);
    assert_eq!((rig.statuses(), rig.history_loads()), (statuses, loads));
}

/// The catch-up reads the status and the folders also when it compares the history: a
/// comparison owed by a failed load.
#[gpui::test]
fn a_catch_up_that_owes_a_comparison_reads_the_status_and_the_folders(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    rig.signal(Changes::REFS);
    rig.feed(vec![LoadEvent::Failed(Error::GitIo {
        command: "git log".into(),
        detail: "broken".into(),
    })]);
    let before = (rig.statuses(), rig.folder_reads(), rig.history_loads());
    rig.reactivate();
    assert_eq!(rig.history_loads(), before.2 + 1, "it compares the history");
    // Counted before its history load ends: no refresh can follow it before that.
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (1, 1)
    );
    rig.feed(chain(main_at(0)));
}

/// A catch-up that carries a stash change held while the window was hidden compares the
/// history, and reads the status and the folders too.
#[gpui::test]
fn a_catch_up_with_a_held_stash_change_reads_the_status_and_the_folders(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let window = rig.cx.update(|window, _| window.window_handle());
    rig.cx.deactivate_window();
    rig.cx
        .simulate_window_visibility_change(window, gpui::WindowVisibility::Hidden);
    rig.cx.run_until_parked();
    rig.signal(Changes::STASH);
    assert_eq!(rig.history_loads(), 0, "held while hidden");
    let before = (rig.statuses(), rig.folder_reads());
    rig.cx
        .simulate_window_visibility_change(window, gpui::WindowVisibility::Visible);
    rig.cx.update(|window, _| window.activate_window());
    rig.cx.run_until_parked();
    assert_eq!(rig.history_loads(), 1, "the catch-up compares the history");
    // Counted before its history load ends: no refresh can follow it before that.
    assert_eq!(
        (rig.statuses() - before.0, rig.folder_reads() - before.1),
        (1, 1)
    );
    rig.feed(chain(main_at(0)));
}

/// Most reads find the list the watcher holds: it is not handed over again. A new watcher
/// still gets it.
#[gpui::test]
fn the_same_list_is_not_handed_to_the_watcher_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    assert_eq!(rig.lists().len(), 1);
    rig.signal(Changes::INDEX);
    rig.signal(Changes::WORK_FILES | Changes::IGNORE_RULES);
    assert_eq!(rig.folder_reads(), 3);
    assert_eq!(rig.lists().len(), 1, "read, and the same: not handed over");
    rig.send(WatchSignal::Lost(CannotWatch::Internal));
    rig.feed(chain(main_at(0)));
    assert_eq!(
        rig.last_list(1),
        Some(list(&["target"])),
        "a new watcher gets it"
    );
}

/// Two refreshes one after the other, the second asked for once the first one's status read
/// ended. When the first one's folder read asks Git before the second refresh's status read,
/// Git holds it until the second one's folder read has answered (see [`Answer::Held`]): the
/// older list arrives last, and must not reach the watcher. Rounds go on until four reads were
/// held, since the scheduler decides which asks Git first.
#[gpui::test(iterations = 4)]
fn a_read_replaced_while_it_is_out_never_reaches_the_watcher(cx: &mut TestAppContext) {
    let mut rig = open(cx, false);
    let scheduler = rig
        .cx
        .executor()
        .dispatcher()
        .as_test()
        .unwrap()
        .scheduler()
        .clone();
    *rig.tree.tick.lock().unwrap() = Some(Arc::new(move || scheduler.tick()));
    rig.answer(Answer::Held);
    let opened = rig.lists().len();
    for round in 0..64 {
        let statuses = rig.statuses();
        rig.tree.hold_at.store(statuses + 1, Ordering::SeqCst);
        rig.tree.released.store(false, Ordering::SeqCst);
        rig.send_unparked(WatchSignal::Changed(
            Changes::WORK_FILES | Changes::IGNORE_RULES,
        ));
        rig.tick_until("the first status read", |rig| rig.statuses() > statuses);
        rig.send_unparked(WatchSignal::Changed(Changes::INDEX));
        rig.cx.run_until_parked();
        let lists = rig.lists().split_off(opened);
        assert!(
            lists
                .iter()
                .all(|(_, list)| list[0].to_str().unwrap().starts_with("newer")),
            "round {round}: {lists:?}"
        );
        if rig.tree.held.load(Ordering::SeqCst) == 4 {
            return;
        }
    }
    panic!(
        "{} reads held in 64 rounds",
        rig.tree.held.load(Ordering::SeqCst)
    );
}

/// The first repository's tab is closed, and another opened, while a folder read of the first
/// one is out (it waits for its turn to ask Git): its list reaches neither watcher, and the new
/// repository's watcher gets its own list.
#[gpui::test(iterations = 8)]
fn reopening_another_repository_drops_the_read_that_is_out(cx: &mut TestAppContext) {
    let mut rig = open_with(cx, false, Answer::ByRepository);
    assert_eq!(rig.lists(), vec![(0, list(&["repo1"]))]);
    rig.send_unparked(WatchSignal::Changed(Changes::INDEX));
    rig.tick_until("the folder read waits for its turn", |rig| {
        rig.statuses() == 2 && rig.pending() == (0, 1)
    });
    assert_eq!(
        rig.folder_reads(),
        1,
        "the read is out and has not asked Git"
    );
    let other = PathBuf::from("/work/other");
    // The other repository opens in a tab of its own, and the first one's tab is closed in the
    // same turn, while its read is out.
    rig.main.update(rig.cx, |m, cx| {
        let first = m.tabs()[0].id;
        m.open_repository(other, cx);
        m.close_tab(first, cx);
    });
    rig.cx.run_until_parked();
    assert_eq!(rig.history_loads(), 1, "the other repository loads");
    rig.feed(as_repo(chain(main_at(0)), "other"));
    assert_eq!(rig.watches.started.lock().unwrap().len(), 2);
    assert_eq!(
        rig.lists(),
        vec![(0, list(&["repo1"])), (1, list(&["repo2"]))],
        "the old watcher keeps its list, the new one gets its own"
    );
}
