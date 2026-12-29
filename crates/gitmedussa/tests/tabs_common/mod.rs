//! A window with the loader, the details worker, the work tree's port and the watcher all
//! injected, and counters for what each of them made and dropped: the rig of the tab tests.
#![allow(dead_code)]

use super::common::keep::IntoMut as _;
use super::common::{self, branch, chain_batch};
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_refresh, DetailsPort, MainView, PageId, Session, StartState, StartWatch,
    StartWorkTree, StartWorker, WatchPort, WatchSink, WorkTreePort,
};
use gitmedussa_core::{
    Changes, CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent, ObjectId,
    Result, RunOrigin, UntrackedFolder, WatchRoots, WorkTreeDiff, WorkTreeFileRequest,
    WorkTreeStatus,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// What the injected parts were asked to do, over the whole test.
#[derive(Default)]
pub struct Counts {
    pub watchers_started: AtomicUsize,
    pub watchers_dropped: AtomicUsize,
    pub workers_made: AtomicUsize,
    pub workers_dropped: AtomicUsize,
    /// Status reads of every work tree port.
    pub status_reads: AtomicUsize,
    /// Watchers refuse to start while this is set.
    pub refuse: AtomicBool,
    /// What every watcher answers to "do your folders still lead where you started?".
    pub moved: AtomicBool,
    /// The sinks of the watchers started, in order, with the folders they watch.
    pub sinks: Mutex<Vec<(WatchRoots, WatchSink)>>,
}

impl Counts {
    pub fn get(counter: &AtomicUsize) -> usize {
        counter.load(Ordering::SeqCst)
    }
}

struct Hand(Arc<Counts>);

impl WatchPort for Hand {
    fn still_valid(&self) -> bool {
        !self.0.moved.load(Ordering::SeqCst)
    }
    fn events_heard(&self) -> u64 {
        0
    }
    fn set_ignored_dirs(&self, _: Vec<PathBuf>) {}
    fn take_pending(&self) -> Changes {
        Changes::NONE
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.0.watchers_dropped.fetch_add(1, Ordering::SeqCst);
    }
}

struct Worker(Arc<Counts>);

impl DetailsPort for Worker {
    fn request(&self, _: gitmedussa_core::DetailsRequest) -> gitmedussa_core::Generation {
        1
    }
    fn supersede(&self) -> gitmedussa_core::Generation {
        1
    }
    fn request_compare(&self, _: gitmedussa_core::CompareRequest) -> gitmedussa_core::Generation {
        1
    }
    fn request_file(&self, _: gitmedussa_core::FileRequest) -> gitmedussa_core::Generation {
        1
    }
    fn request_md5(&self, _: ObjectId) -> Option<gitmedussa_core::Generation> {
        None
    }
    fn release_file(&self) -> gitmedussa_core::Generation {
        1
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.0.workers_dropped.fetch_add(1, Ordering::SeqCst);
    }
}

struct Port(Arc<Counts>);

impl WorkTreePort for Port {
    fn read_status(&self, _: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.0.status_reads.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }
    fn untracked_files(&self, _: &[u8], _: usize, _: RunOrigin) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }
    fn diff(&self, _: &WorkTreeFileRequest, _: RunOrigin) -> WorkTreeDiff {
        WorkTreeDiff::UsesFilter
    }
    fn read_stash_record(&self, _: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        Ok(Vec::new())
    }
    fn read_refs(&self, _: RunOrigin) -> Result<Vec<GitRef>> {
        Ok(vec![branch("main", 0, true)])
    }
}

/// A repository's whole history: `total` commits, a work tree at `work_tree`.
pub fn history(work_tree: &Path, total: u32) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(gitmedussa_core::RepositoryInfo {
            work_tree: Some(work_tree.to_path_buf()),
            git_dir: work_tree.join(".git"),
            common_dir: work_tree.join(".git"),
            is_bare: false,
            commit_graph: CommitGraph::Single,
            opened_inside_work_tree: true,
        }),
        LoadEvent::Commits(chain_batch(&mut builder, 0, total, total)),
        LoadEvent::RefsKnown(vec![branch("main", 0, true)]),
        LoadEvent::Finished {
            total,
            stashes_unresolved: false,
        },
    ]
}

/// A window at the welcome screen with everything injected.
pub struct Rig<'a> {
    pub main: Entity<MainView>,
    pub cx: &'a mut VisualTestContext,
    /// Every load that was started, with the folder it was for.
    pub loads: Rc<RefCell<Vec<(PathBuf, Tx)>>>,
    pub counts: Arc<Counts>,
}

pub fn open(cx: &mut TestAppContext) -> Rig<'_> {
    open_with(cx, false)
}

/// [`open`] with watchers that refuse to start: no repository has automatic refreshes.
pub fn open_unwatched(cx: &mut TestAppContext) -> Rig<'_> {
    open_with(cx, true)
}

fn open_with(cx: &mut TestAppContext, refuse: bool) -> Rig<'_> {
    open_start(cx, refuse, StartState::Welcome)
}

/// A window that starts with `start`; when it names a tab to show first, that tab's load is
/// started before the window opens, as the application does (it is `loads[0]`).
pub fn open_start(cx: &mut TestAppContext, refuse: bool, start: StartState) -> Rig<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_main_keys);
    let loads: Rc<RefCell<Vec<(PathBuf, Tx)>>> = Rc::default();
    let made = Rc::clone(&loads);
    let counts = Arc::new(Counts::default());
    counts.refuse.store(refuse, Ordering::SeqCst);
    let c = Arc::clone(&counts);
    let start_watch: StartWatch = Arc::new(move |roots: &WatchRoots, sink: WatchSink| {
        if c.refuse.load(Ordering::SeqCst) {
            return Err(gitmedussa_core::CannotWatch::Unsupported);
        }
        c.watchers_started.fetch_add(1, Ordering::SeqCst);
        c.sinks.lock().unwrap().push((roots.clone(), sink));
        Ok(Box::new(Hand(Arc::clone(&c))) as Box<dyn WatchPort>)
    });
    let c = Arc::clone(&counts);
    let start_work_tree: StartWorkTree = Rc::new(move |_| Arc::new(Port(c.clone())));
    let c = Arc::clone(&counts);
    let start_details: StartWorker = Rc::new(move |_: &Path, _, _| {
        c.workers_made.fetch_add(1, Ordering::SeqCst);
        Box::new(Worker(c.clone())) as Box<dyn DetailsPort>
    });
    let first_load = start.first_path().map(|path| {
        let (tx, session) = Session::injected();
        loads.borrow_mut().push((path.to_path_buf(), tx));
        session
    });
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            start,
            first_load,
            Rc::new(move |folder: &Path, _| {
                let (tx, session) = Session::injected();
                made.borrow_mut().push((folder.to_path_buf(), tx));
                session
            }),
            Some(start_details),
            Some(start_work_tree),
            start_watch,
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    Rig {
        main,
        cx,
        loads,
        counts,
    }
}

impl Rig<'_> {
    /// How many loads were started.
    pub fn load_count(&self) -> usize {
        self.loads.borrow().len()
    }

    /// Opens `folder` as the user does, and lets everything that follows run.
    pub fn open_folder(&mut self, folder: &Path) {
        let folder = folder.to_path_buf();
        self.main
            .update(self.cx, |m, cx| m.open_repository(folder, cx));
        self.cx.run_until_parked();
    }

    /// Sends `events` to the last load started for `folder`.
    pub fn feed(&mut self, folder: &Path, events: Vec<LoadEvent<CommitBatch>>) {
        {
            let loads = self.loads.borrow();
            let (_, tx) = loads
                .iter()
                .rev()
                .find(|(f, _)| f == folder)
                .unwrap_or_else(|| panic!("no load for {folder:?}"));
            for event in events {
                tx.unbounded_send(event).unwrap();
            }
        }
        self.cx.run_until_parked();
        // The left panel reads the refs after a frame has drawn the rows.
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    /// Opens `folder` and loads its whole history of `total` commits, with the top of its work
    /// tree at `folder` itself.
    pub fn open_and_load(&mut self, folder: &Path, total: u32) -> PageId {
        self.open_folder(folder);
        self.feed(folder, history(folder, total));
        self.active()
    }

    pub fn active(&mut self) -> PageId {
        self.main
            .read_with(self.cx, |m, _| m.active_page())
            .expect("a tab is shown")
    }

    pub fn select(&mut self, id: PageId) -> bool {
        let selected = self
            .main
            .update_in(self.cx, |m, window, cx| m.select_page(id, window, cx));
        self.cx.run_until_parked();
        selected
    }

    pub fn close(&mut self, id: PageId) -> Option<gitmedussa::ClosedTab> {
        let closed = self.main.update(self.cx, |m, cx| m.close_tab(id, cx));
        self.cx.run_until_parked();
        closed
    }

    /// The tabs as `(folder name, active)`, in order.
    pub fn titles(&mut self) -> Vec<(String, bool)> {
        self.main.read_with(self.cx, |m, _| {
            m.tabs()
                .into_iter()
                .map(|tab| (tab.title.to_string(), tab.active))
                .collect()
        })
    }

    pub fn ids(&mut self) -> Vec<PageId> {
        self.main
            .read_with(self.cx, |m, _| m.tabs().into_iter().map(|t| t.id).collect())
    }

    pub fn graph(&mut self) -> Entity<gitmedussa::GraphView> {
        self.main.read_with(self.cx, |m, _| m.graph().unwrap())
    }

    /// The tab events, from now on.
    pub fn events(&mut self) -> Rc<RefCell<Vec<gitmedussa::TabEvent>>> {
        let seen: Rc<RefCell<Vec<gitmedussa::TabEvent>>> = Rc::default();
        let log = Rc::clone(&seen);
        let subscription = self.cx.update(|_, cx| {
            cx.subscribe(&self.main, move |_, event: &gitmedussa::TabEvent, _| {
                log.borrow_mut().push(event.clone())
            })
        });
        std::mem::forget(subscription);
        seen
    }
}

pub fn folder(name: &str) -> PathBuf {
    PathBuf::from("projects").join(name)
}

// `Error` is used by tests that fail a load.
pub fn failed() -> LoadEvent<CommitBatch> {
    LoadEvent::Failed(Error::GitNotFound)
}
