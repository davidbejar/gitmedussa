//! The error page of a history load that stopped or failed after some rows arrived: a way back
//! to the rows already loaded ("Show the rows loaded"), the partial graph with its "incomplete"
//! note, and what the rest of the window does with a partial graph. Everything is injected: each
//! history load is a session fed by the test, and the watcher is a hand that never signals.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    DetailsPort, GraphView, MainView, PanelBackend, PanelEvent, RefreshReason, Selection, Session,
    StartState, StartWatch, StartWorkTree, StartWorker, TrackingSink, WatchPort, WatchSink,
    WorkTreePort, open_main_window_with_refresh,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{
    Changes, CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent, ObjectId,
    RefKind, Result, RunOrigin, WatchRoots, WatchSignal, WorkTreeDiff, WorkTreeFileRequest,
    WorkTreeStatus,
};
use gpui::{Entity, Focusable, Modifiers, TestAppContext};
use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// A watcher that hears nothing.
struct Deaf;

impl WatchPort for Deaf {
    fn still_valid(&self) -> bool {
        true
    }

    fn events_heard(&self) -> u64 {
        0
    }

    fn set_ignored_dirs(&self, _: Vec<PathBuf>) {}

    fn take_pending(&self) -> Changes {
        Changes::NONE
    }
}

/// The left panel's Git work, with nothing to say.
struct Quiet;

impl PanelBackend for Quiet {
    fn open(&self, _: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _: &Path,
        _: Option<String>,
        _: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        sink(Ok(Tracking::empty()));
        Some(Box::new(()))
    }
}

/// The work tree's Git work, with nothing in the work tree and the refs of the partial load
/// (`far` is a branch whose commit was not loaded). The refs can be changed to make a catch-up
/// compare the history.
struct Port {
    refs: Mutex<Vec<GitRef>>,
}

impl WorkTreePort for Port {
    fn read_status(&self, _: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        Ok(None)
    }

    fn untracked_files(
        &self,
        _: &[u8],
        _: usize,
        _: RunOrigin,
    ) -> Result<Option<gitmedussa_core::UntrackedFolder>> {
        Ok(None)
    }

    fn diff(&self, _: &WorkTreeFileRequest, _: RunOrigin) -> WorkTreeDiff {
        WorkTreeDiff::UsesFilter
    }

    fn read_stash_record(&self, _: RunOrigin) -> Result<Vec<(ObjectId, usize)>> {
        Ok(Vec::new())
    }

    fn read_refs(&self, _: RunOrigin) -> Result<Vec<GitRef>> {
        Ok(self.refs.lock().unwrap().clone())
    }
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

/// How the first load ends after its rows.
fn broke() -> Error {
    Error::git_failed("git log", Some(128), "fatal: bad object")
}

/// A load that stops after commits `0..rows` of a history of 100 (its parents are not loaded).
fn partial(rows: u32, end: Option<Error>) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    let mut events = vec![LoadEvent::Opened(info(true, CommitGraph::Single))];
    if rows > 0 {
        events.push(LoadEvent::Commits(chain_batch(&mut builder, 0, rows, 100)));
        events.push(LoadEvent::RefsKnown(vec![
            branch("main", 0, true),
            branch("far", 900, false),
        ]));
    }
    events.extend(end.map(LoadEvent::Failed));
    events
}

/// A whole load of the 100 commits.
fn whole() -> Vec<LoadEvent<CommitBatch>> {
    whole_load(100, 100, true)
}

struct Rig<'a> {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    /// The folder and the sender of each load started: the first one, then those of refreshes
    /// and retries.
    loads: Rc<RefCell<Vec<(PathBuf, Tx)>>>,
    /// The sink of the watcher the window started, to signal changes through.
    sink: Arc<Mutex<Option<WatchSink>>>,
    port: Arc<Port>,
}

/// A window on a repository whose first load is `events`.
fn open(cx: &mut TestAppContext, events: Vec<LoadEvent<CommitBatch>>) -> Rig<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_main_keys);
    let folder = std::env::temp_dir();
    let (tx, session) = Session::injected();
    let first = tx.clone();
    let loads = Rc::new(RefCell::new(vec![(folder.clone(), tx)]));
    let made = Rc::clone(&loads);
    let sink: Arc<Mutex<Option<WatchSink>>> = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&sink);
    let start_watch: StartWatch = Arc::new(move |_: &WatchRoots, watch_sink: WatchSink| {
        *kept.lock().unwrap() = Some(watch_sink);
        Ok(Box::new(Deaf) as Box<dyn WatchPort>)
    });
    let port = Arc::new(Port {
        refs: Mutex::new(vec![branch("main", 0, true), branch("far", 900, false)]),
    });
    let shared = Arc::clone(&port);
    let start_work_tree: StartWorkTree = Rc::new(move |_| shared.clone() as Arc<dyn WorkTreePort>);
    let start_details: StartWorker =
        Rc::new(|_: &Path, _, _| Box::new(Silent(AtomicU64::new(0))) as Box<dyn DetailsPort>);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            StartState::Repository(folder),
            Some(session),
            Rc::new(move |folder: &Path, _: RunOrigin| {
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
    main.update(cx, |m, cx| m.set_panel_backend(Arc::new(Quiet), cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    for event in events {
        first.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    Rig {
        main,
        graph,
        cx,
        loads,
        sink,
        port,
    }
}

impl Rig<'_> {
    fn present(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        let at = self
            .cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
            .center();
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }

    /// The rows of the graph shown: a retry gives the folder a graph view of its own.
    fn rows(&mut self) -> u32 {
        let graph = self.main.read_with(self.cx, |m, _| m.graph().unwrap());
        graph.read_with(self.cx, |g, _| g.row_count())
    }

    fn loads(&self) -> usize {
        self.loads.borrow().len()
    }

    /// Feeds the last load `events`.
    fn feed(&mut self, events: Vec<LoadEvent<CommitBatch>>) {
        {
            let loads = self.loads.borrow();
            let (_, tx) = loads.last().unwrap();
            for event in events {
                tx.unbounded_send(event).unwrap();
            }
        }
        self.cx.run_until_parked();
    }

    fn partial_shown(&mut self) -> bool {
        self.main.read_with(self.cx, |m, _| m.partial_graph_shown())
    }

    fn error(&mut self) -> Option<Error> {
        self.main.read_with(self.cx, |m, _| m.error().cloned())
    }

    fn status(&mut self) -> String {
        self.main
            .read_with(self.cx, |m, _| m.status_text().to_string())
    }

    fn refresh_now(&mut self) {
        self.main
            .update(self.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
        self.cx.run_until_parked();
    }

    /// The watcher hears `changes`.
    fn signal(&mut self, changes: Changes) {
        {
            let sink = self.sink.lock().unwrap();
            (sink.as_ref().expect("a watcher was started"))(WatchSignal::Changed(changes));
        }
        self.cx.run_until_parked();
    }

    fn graph_has_focus(&mut self) -> bool {
        let focus = self.graph.read_with(self.cx, |g, cx| g.focus_handle(cx));
        self.cx.update(|window, _| focus.is_focused(window))
    }

    fn shown_in_details(&mut self) -> Option<ObjectId> {
        self.main.read_with(self.cx, |m, cx| {
            m.details()
                .unwrap()
                .read(cx)
                .shown()
                .map(|shown| shown.summary.id)
        })
    }

    /// The status bar note the window shows now.
    fn note(&mut self) -> Option<String> {
        self.main
            .read_with(self.cx, |m, _| m.status_note().map(str::to_string))
    }

    /// The user presses "Show the rows loaded".
    fn show_rows(&mut self) {
        self.click("show-rows-loaded");
    }
}

#[gpui::test]
fn the_rows_that_arrived_before_the_failure_are_kept_under_the_error_page(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    assert_eq!(rig.error(), Some(broke()));
    assert!(rig.present("error-message"));
    assert_eq!(rig.rows(), 40, "the graph keeps what it loaded");
    assert_eq!(rig.status(), "40 commits loaded");
}

#[gpui::test]
fn a_failure_after_rows_offers_both_buttons_beside_the_other_folder(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    for selector in ["retry-load", "show-rows-loaded", "open-another-folder"] {
        assert!(rig.present(selector), "`{selector}` is missing");
    }
    assert!(!rig.present("status-incomplete"), "no note on the page");
    assert!(!rig.partial_shown());
}

#[gpui::test]
fn a_failure_with_no_rows_offers_retry_and_not_the_rows(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(0, Some(broke())));
    assert!(rig.present("error-message"));
    assert!(rig.present("retry-load"));
    assert!(rig.present("open-another-folder"));
    assert!(!rig.present("show-rows-loaded"));
}

#[gpui::test]
fn a_stopped_load_is_the_same_page(cx: &mut TestAppContext) {
    let stopped = Error::git_stopped("git log", RunOrigin::User);
    let mut rig = open(cx, partial(12, Some(stopped)));
    assert!(rig.present("error-message"));
    assert!(rig.present("show-rows-loaded"));
    rig.show_rows();
    assert!(rig.partial_shown());
    assert_eq!(rig.rows(), 12);
}

#[gpui::test]
fn showing_the_rows_takes_the_page_away_and_adds_the_incomplete_note(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    assert!(rig.partial_shown());
    assert!(!rig.present("error-message"));
    assert!(rig.present("graph-view"), "the graph is drawn");
    assert!(rig.present("graph-row-0"));
    assert!(
        rig.present("status-incomplete"),
        "the note is in the status bar"
    );
    let note = rig.main.read_with(rig.cx, |m, _| m.incomplete_note());
    assert_eq!(note, Some("History is incomplete."));
    // The failure is still on record, and the count still says how many rows there are.
    assert_eq!(rig.error(), Some(broke()));
    assert_eq!(rig.status(), "40 commits loaded");
    // The same failure arriving again after a draw does not bring the page back.
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    assert!(rig.partial_shown());
}

#[gpui::test]
fn the_left_panel_is_the_live_one_on_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    assert!(!rig.present("lp-filter"), "the empty panel under the page");
    rig.show_rows();
    assert!(rig.present("lp-filter"));
}

#[gpui::test]
fn the_note_leads_back_to_the_page_and_the_button_to_the_rows_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.click("status-incomplete");
    assert!(!rig.partial_shown());
    assert!(rig.present("error-message"));
    assert!(!rig.present("status-incomplete"));
    assert_eq!(rig.rows(), 40, "nothing was dropped on the way");
    rig.show_rows();
    assert!(rig.partial_shown());
    assert!(rig.present("status-incomplete"));
}

#[gpui::test]
fn retry_loads_the_same_repository_again_by_the_top_of_its_work_tree(cx: &mut TestAppContext) {
    // The folder was opened inside the repository: the load names a work tree that holds it.
    let top = std::env::temp_dir()
        .parent()
        .expect("a parent")
        .to_path_buf();
    let mut events = partial(40, Some(broke()));
    if let LoadEvent::Opened(info) = &mut events[0] {
        info.work_tree = Some(top.clone());
    }
    let mut rig = open(cx, events);
    assert_eq!(rig.loads(), 1);
    rig.click("retry-load");
    assert_eq!(rig.loads(), 2);
    let (folder, _) = rig.loads.borrow()[1].clone();
    // Retry loads the top the load named (a tab opened from a subfolder keeps the repository's
    // name and is saved by it).
    assert_eq!(folder, top);
    assert!(
        rig.loads.borrow()[0].1.is_closed(),
        "the old load is stopped"
    );
    assert_eq!(rig.error(), None);
    assert!(!rig.present("error-message"));
    assert_eq!(rig.rows(), 0, "the old rows are gone");
    rig.feed(whole());
    assert_eq!(rig.rows(), 100);
    assert!(!rig.present("error-message"));
}

#[gpui::test]
fn a_row_of_the_partial_graph_can_be_selected(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.click("graph-row-3");
    let selection = rig.graph.read_with(rig.cx, |g, _| g.selection());
    assert_eq!(selection, Some(Selection::Commit(3)));
    assert!(
        rig.partial_shown(),
        "selecting does not bring the page back"
    );
}

#[gpui::test]
fn a_jump_from_the_left_panel_to_a_commit_that_was_not_loaded_does_nothing(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    let panel = rig.main.read_with(rig.cx, |m, _| m.left_panel().unwrap());
    panel.update(rig.cx, |_, cx| cx.emit(PanelEvent::Jump(oid(25))));
    rig.cx.run_until_parked();
    let selection = rig.graph.read_with(rig.cx, |g, _| g.selection());
    assert_eq!(
        selection,
        Some(Selection::Commit(25)),
        "a loaded one selects"
    );
    panel.update(rig.cx, |_, cx| cx.emit(PanelEvent::Jump(oid(900))));
    rig.cx.run_until_parked();
    let selection = rig.graph.read_with(rig.cx, |g, _| g.selection());
    assert_eq!(
        selection,
        Some(Selection::Commit(25)),
        "an unloaded one does not"
    );
    assert!(rig.partial_shown());
}

#[gpui::test]
fn a_successful_refresh_replaces_the_partial_graph_and_takes_the_note_away(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.refresh_now();
    assert_eq!(rig.loads(), 2, "the refresh reads the history");
    // The first batch has more rows than the 40 shown: the same load fills the new graph.
    rig.feed(whole());
    assert_eq!(rig.rows(), 100);
    assert_eq!(rig.error(), None);
    assert!(!rig.partial_shown());
    assert!(!rig.present("status-incomplete"));
    assert!(!rig.present("error-message"));
    assert_eq!(rig.status(), "100 commits loaded");
}

#[gpui::test]
fn a_successful_refresh_behind_the_page_takes_the_page_away(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.refresh_now();
    rig.feed(whole());
    assert_eq!(rig.rows(), 100);
    assert_eq!(rig.error(), None);
    assert!(!rig.present("error-message"));
    assert!(rig.present("graph-view"));
}

#[gpui::test]
fn a_failing_refresh_keeps_the_partial_graph_and_its_note(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.refresh_now();
    rig.feed(vec![LoadEvent::Failed(Error::git_failed(
        "git log",
        Some(128),
        "fatal: again",
    ))]);
    assert!(rig.partial_shown());
    assert_eq!(rig.rows(), 40);
    assert!(rig.present("status-incomplete"));
    assert!(!rig.present("error-message"));
    // One note at a time: the incomplete history hides the note of the failed refresh.
    assert_eq!(rig.note().as_deref(), Some("History is incomplete."));
    assert!(!rig.present("status-note"), "the other note is hidden");
    // The hidden note shows by itself when the incomplete one goes away, with no other event.
    rig.click("status-incomplete");
    assert!(!rig.present("status-incomplete"));
    assert_eq!(
        rig.note().as_deref(),
        Some("Refresh failed. What is shown may be out of date.")
    );
    assert!(rig.present("status-note"));
    // And it goes again when the rows are shown again.
    rig.show_rows();
    assert!(rig.present("status-incomplete"));
    assert!(!rig.present("status-note"));
}

#[gpui::test]
fn a_refresh_that_fails_after_it_started_a_new_graph_stays_on_the_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.refresh_now();
    // The first batch has more rows than the 40 shown: the same load fills a new graph, and
    // then fails too, with another error.
    let again = Error::git_failed("git log", Some(128), "fatal: again");
    let mut events = whole();
    events.pop();
    events.push(LoadEvent::Failed(again.clone()));
    rig.feed(events);
    assert_eq!(rig.rows(), 100, "the new graph is what is shown");
    assert!(rig.partial_shown(), "the graph stays");
    assert!(!rig.present("error-message"));
    assert!(rig.present("status-incomplete"));
    assert_eq!(rig.error(), Some(again));
}

#[gpui::test]
fn another_repository_starts_without_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.main.update(rig.cx, |m, cx| {
        m.open_repository(PathBuf::from("another"), cx)
    });
    rig.cx.run_until_parked();
    assert!(!rig.partial_shown());
    assert_eq!(rig.error(), None);
    assert!(!rig.present("status-incomplete"));
    rig.feed(as_repo(partial(5, Some(broke())), "another"));
    assert!(
        rig.present("error-message"),
        "the next failure shows its page"
    );
    assert!(!rig.partial_shown());
    // Closing the new tab shows the first one again, with its partial graph; closing that one
    // leaves nothing.
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert!(rig.partial_shown());
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert!(!rig.partial_shown());
}

#[gpui::test]
fn a_tag_that_is_not_loaded_is_still_a_ref(cx: &mut TestAppContext) {
    // The refs of the partial load name commits that were not loaded: that is the case the
    // jump test above relies on.
    let rig = open(cx, partial(40, Some(broke())));
    let refs: Vec<GitRef> = rig.graph.read_with(rig.cx, |g, _| g.refs().to_vec());
    assert!(
        refs.iter()
            .any(|r| r.kind == RefKind::LocalBranch && r.target == oid(900))
    );
}

#[gpui::test]
fn the_graph_takes_the_keys_when_the_rows_are_shown_and_the_page_when_it_comes_back(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx, partial(40, Some(broke())));
    assert!(!rig.graph_has_focus(), "the page is drawn, not the graph");
    rig.show_rows();
    assert!(rig.graph_has_focus());
    rig.cx.simulate_keystrokes("down");
    let selection = rig.graph.read_with(rig.cx, |g, _| g.selection());
    assert!(selection.is_some(), "an arrow key reaches the graph");
    rig.click("status-incomplete");
    assert!(!rig.graph_has_focus());
    let root = rig.main.read_with(rig.cx, |m, cx| m.focus_handle(cx));
    assert!(
        rig.cx.update(|window, _| root.is_focused(window)),
        "the window keeps the keys for the page"
    );
}

#[gpui::test]
fn closing_the_repository_takes_the_note_away(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    assert!(!rig.partial_shown());
    assert!(!rig.present("status-incomplete"));
    assert!(rig.present("welcome"));
}

#[gpui::test]
fn the_details_follow_a_selection_in_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.click("graph-row-3");
    assert_eq!(rig.shown_in_details(), Some(oid(3)));
    // The last row loaded: its parent was not.
    rig.graph.update_in(rig.cx, |g, window, cx| {
        g.select_commit_id(&oid(39), window, cx)
    });
    rig.cx.run_until_parked();
    assert_eq!(rig.shown_in_details(), Some(oid(39)));
}

#[gpui::test]
fn an_automatic_refresh_that_finds_the_rest_replaces_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    // The refs moved: the refresh compares the history.
    *rig.port.refs.lock().unwrap() = vec![branch("main", 1, true)];
    rig.signal(Changes::REFS);
    assert_eq!(rig.loads(), 2);
    rig.feed(whole());
    assert_eq!(rig.rows(), 100);
    assert!(!rig.partial_shown());
    assert!(!rig.present("status-incomplete"));
    assert_eq!(rig.error(), None);
}

#[gpui::test]
fn an_automatic_refresh_that_fails_keeps_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    *rig.port.refs.lock().unwrap() = vec![branch("main", 1, true)];
    rig.signal(Changes::REFS);
    rig.feed(vec![LoadEvent::Failed(broke())]);
    assert!(rig.partial_shown());
    assert_eq!(rig.rows(), 40);
    assert!(rig.present("status-incomplete"));
}

#[gpui::test]
fn a_refresh_whose_load_comes_in_many_batches_replaces_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.refresh_now();
    assert_eq!(rig.loads(), 2);
    // Batches of 20 rows: the first 40 are the same, the rest differs from what is shown: the
    // comparison ends as a restart, and a new load fills the new graph.
    rig.feed(whole_load(100, 20, true));
    assert_eq!(rig.loads(), 3, "a new load was started");
    rig.feed(whole_load(100, 20, true));
    assert_eq!(rig.rows(), 100);
    assert!(!rig.partial_shown());
    assert!(!rig.present("status-incomplete"));
    assert_eq!(rig.error(), None);
}

#[gpui::test]
fn a_restarted_refresh_that_fails_keeps_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    rig.refresh_now();
    rig.feed(whole_load(100, 20, true));
    assert_eq!(rig.loads(), 3);
    let again = Error::git_failed("git log", Some(128), "fatal: again");
    let mut events = whole_load(100, 20, true);
    events.truncate(3);
    events.push(LoadEvent::Failed(again.clone()));
    rig.feed(events);
    assert!(rig.partial_shown(), "the graph stays");
    assert!(rig.present("status-incomplete"));
    assert!(!rig.present("error-message"));
    assert_eq!(rig.error(), Some(again));
}

#[gpui::test]
fn a_later_error_does_not_take_the_keys_from_the_partial_graph(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    rig.show_rows();
    assert!(rig.graph_has_focus());
    rig.refresh_now();
    // The refresh's load fills a new graph and fails with another error.
    let again = Error::git_failed("git log", Some(128), "fatal: again");
    let mut events = whole();
    events.pop();
    events.push(LoadEvent::Failed(again.clone()));
    rig.feed(events);
    assert_eq!(rig.error(), Some(again));
    assert!(rig.partial_shown());
    assert!(rig.graph_has_focus(), "the graph keeps the keys");
}
