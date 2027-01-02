//! The window of the tests of the "Uncommitted changes" row: the history window of
//! `history_window` (real repository, real `git` through the stand-in) with the work tree read
//! through a counting port, as the application's window reads it. The stand-in is the `git` of
//! both the history's runs and the work-tree port's.

#![allow(dead_code)]

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;
#[path = "../history_window/mod.rs"]
pub mod base;

pub use base::*;

use gitmedussa::{
    HistoryView, MainView, RealWorkTree, Session, StartLoad, StartState, StartWorkTree,
    UncommittedPanel, WorkTreePort, open_main_window_with_work_tree, source_with_git,
};
use gitmedussa_core::{
    CommitBatchBuilder, CommitGraph, LoadEvent, Result, RunOrigin, UntrackedFolder, WorkTreeDiff,
    WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{Entity, TestAppContext};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The real port of the work tree, counting what is asked of it.
pub struct Spy {
    real: RealWorkTree,
    pub statuses: AtomicUsize,
    pub diffs: Mutex<Vec<WorkTreeFileRequest>>,
}

impl WorkTreePort for Spy {
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.real.read_status(origin)
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.real.untracked_files(folder, limit, origin)
    }

    fn diff(&self, request: &WorkTreeFileRequest, origin: RunOrigin) -> WorkTreeDiff {
        self.diffs.lock().unwrap().push(request.clone());
        self.real.diff(request, origin)
    }

    fn diff_stoppable(
        &self,
        request: &WorkTreeFileRequest,
        origin: RunOrigin,
        stop: &gitmedussa::HistoryStop,
    ) -> WorkTreeDiff {
        self.diffs.lock().unwrap().push(request.clone());
        self.real.diff_stoppable(request, origin, stop)
    }
}

impl Spy {
    pub fn statuses(&self) -> usize {
        self.statuses.load(Ordering::SeqCst)
    }

    pub fn diffs(&self) -> Vec<WorkTreeFileRequest> {
        self.diffs.lock().unwrap().clone()
    }
}

pub struct Rig {
    pub world: World,
    pub spy: Arc<Spy>,
}

/// A window on the repository of `history_window` (four commits of `notes.txt` on `main`, the
/// checked-out branch) after `setup` changed its work tree. The git of the history and of the
/// work tree is the stand-in in `mode`.
pub fn open_with_work_tree<'a>(
    cx: &'a mut TestAppContext,
    test: &str,
    mode: &str,
    head: Head,
    setup: impl FnOnce(&Path),
) -> (Rig, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    let dir = Dir(std::env::temp_dir().join(format!(
        "gitmedussa-history-wip-{test}-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&dir.0);
    let folder = dir.0.join("repo");
    let commits = repository(&folder);
    setup(&folder);
    let program = install_stand_in(&dir, mode);
    let (events, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    let mut info = base::common::info(true, CommitGraph::Single);
    info.work_tree = Some(folder.clone());
    info.git_dir = folder.join(".git");
    info.common_dir = folder.join(".git");
    events.unbounded_send(LoadEvent::Opened(info)).unwrap();
    let refs = refs_of(&commits, head);
    if !refs.is_empty() {
        events.unbounded_send(LoadEvent::RefsKnown(refs)).unwrap();
    }
    events
        .unbounded_send(LoadEvent::Commits(base::common::chain_batch(
            &mut builder,
            0,
            5,
            5,
        )))
        .unwrap();
    let spy = Arc::new(Spy {
        real: RealWorkTree::with_program(&folder, Some(program.clone())),
        statuses: AtomicUsize::new(0),
        diffs: Mutex::new(Vec::new()),
    });
    let made = Arc::clone(&spy);
    let start: StartWorkTree = Rc::new(move |_| made.clone() as Arc<dyn WorkTreePort>);
    let loader: StartLoad = Rc::new(|_, _| Session::injected().1);
    let window = base::common::open_now(cx, |cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_history_keys(cx);
        gitmedussa::bind_diff_keys(cx);
        gitmedussa::bind_graph_keys(cx);
        open_main_window_with_work_tree(
            StartState::Repository(folder.clone()),
            Some(session),
            loader,
            None,
            start,
            |_, _| {},
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    main.update(cx, |main, _| {
        main.set_history_source(source_with_git(program))
    });
    (
        Rig {
            world: World {
                dir,
                commits,
                main,
                loads: events,
            },
            spy,
        },
        cx,
    )
}

impl Rig {
    pub fn folder(&self) -> PathBuf {
        self.world.dir.0.join("repo")
    }

    pub fn panel(&self, cx: &mut VisualTestContext) -> Entity<UncommittedPanel> {
        self.world
            .main
            .read_with(cx, |main, _| main.uncommitted().unwrap())
    }

    pub fn history(&self, cx: &mut VisualTestContext) -> Option<Entity<HistoryView>> {
        self.world.main.read_with(cx, |main, _| main.history_view())
    }

    /// Waits for the panel's first read of the work tree to be applied.
    pub fn wait_for_status(&self, cx: &mut VisualTestContext) {
        let panel = self.panel(cx);
        until(cx, "the first status read", |cx| {
            panel.read_with(cx, |panel, _| panel.snapshot().is_some())
        });
    }

    /// The window's refresh of the work tree, as the automatic refresh does it: the panel reads
    /// the status again, and everything that follows the status follows it.
    pub fn refresh(&self, cx: &mut VisualTestContext) {
        let panel = self.panel(cx);
        let before = panel.read_with(cx, |panel, _| panel.reads_ended());
        panel.update(cx, |panel, cx| panel.refresh(cx));
        until(cx, "a status read", |cx| {
            panel.read_with(cx, |panel, _| panel.reads_ended() > before)
        });
        settle(cx, 150);
    }

    /// Opens the history of `path` from the newest commit of `main`, with the status read first.
    /// The rows are not waited for: the row of the uncommitted changes needs only the status.
    pub fn show_path(&self, cx: &mut VisualTestContext, path: &str) -> Entity<HistoryView> {
        self.show_path_as(cx, path, gitmedussa::ViewKind::Diff)
    }

    /// [`Rig::show_path`], on the Diff side or the File side.
    pub fn show_path_as(
        &self,
        cx: &mut VisualTestContext,
        path: &str,
        kind: gitmedussa::ViewKind,
    ) -> Entity<HistoryView> {
        self.wait_for_status(cx);
        let start = self.world.commits.main[0];
        let opened = cx.update(|window, app| {
            self.world.main.update(app, |main, cx| {
                main.open_file_history(path.as_bytes(), start, kind, window, cx)
            })
        });
        assert!(opened);
        cx.run_until_parked();
        self.history(cx).expect("the history is open")
    }

    /// Opens the history of `notes.txt` from commit `main[n]`, with the status read first, and
    /// waits for its four rows.
    pub fn show_notes(&self, cx: &mut VisualTestContext, n: usize) -> Entity<HistoryView> {
        self.wait_for_status(cx);
        show(&self.world, cx, self.world.commits.main[n]);
        let history = self.history(cx).expect("the history is open");
        // The start and the commits before it.
        let rows = 4 - n;
        until(cx, "the rows", |cx| {
            history.read_with(cx, |h, _| h.model().row_count()) == rows
        });
        history
    }
}

/// Writes `text` to `name` in the work tree.
pub fn write(folder: &Path, name: &str, text: &str) {
    std::fs::write(folder.join(name), text).unwrap();
}

/// Waits for `done`, letting the window's foreground tasks run while it waits. The limit is a
/// safety net only: these events take milliseconds on an idle machine, and many seconds of a
/// busy one must not fail a test. It stays under the two minutes after which a stand-in nobody
/// stopped ends by itself, so that waiting for its beat to stop cannot be met that way.
pub fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            std::time::Instant::now() < end,
            "timed out waiting for {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}
