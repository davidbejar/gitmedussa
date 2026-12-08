//! The error page of a history load that stopped or failed after some rows arrived: a way back
//! to the rows already loaded ("Show the rows loaded"), the partial graph with its "incomplete"
//! note, and what the rest of the window does with a partial graph. Everything is injected: each
//! history load is a session fed by the test, and the watcher is a hand that never signals.

mod common;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_refresh, GraphView, MainView, PanelBackend, PanelEvent, RefreshReason,
    Selection, Session, StartState, StartWatch, TrackingSink, WatchPort, WatchSink,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{
    Changes, CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent, RefKind,
    RunOrigin, WatchRoots,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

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
    let start_watch: StartWatch =
        Arc::new(|_: &WatchRoots, _: WatchSink| Ok(Box::new(Deaf) as Box<dyn WatchPort>));
    let window = cx.update(|cx| {
        open_main_window_with_refresh(
            StartState::Repository(folder),
            Some(session),
            Rc::new(move |folder: &Path, _: RunOrigin| {
                let (tx, session) = Session::injected();
                made.borrow_mut().push((folder.to_path_buf(), tx));
                session
            }),
            None,
            None,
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

    fn rows(&mut self) -> u32 {
        self.graph.read_with(self.cx, |g, _| g.row_count())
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
fn retry_loads_the_same_folder_again(cx: &mut TestAppContext) {
    let mut rig = open(cx, partial(40, Some(broke())));
    assert_eq!(rig.loads(), 1);
    rig.click("retry-load");
    assert_eq!(rig.loads(), 2);
    let (folder, _) = rig.loads.borrow()[1].clone();
    assert_eq!(folder, std::env::temp_dir());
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
    let panel = rig.main.read_with(rig.cx, |m, _| m.left_panel());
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
    let note = rig
        .main
        .read_with(rig.cx, |m, _| m.status_note().map(str::to_string));
    assert_eq!(
        note.as_deref(),
        Some("Refresh failed. What is shown may be out of date.")
    );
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
    rig.main
        .update(rig.cx, |m, cx| m.open_repository(std::env::temp_dir(), cx));
    rig.cx.run_until_parked();
    assert!(!rig.partial_shown());
    assert_eq!(rig.error(), None);
    assert!(!rig.present("status-incomplete"));
    rig.feed(partial(5, Some(broke())));
    assert!(
        rig.present("error-message"),
        "the next failure shows its page"
    );
    assert!(!rig.partial_shown());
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
    assert!(refs
        .iter()
        .any(|r| r.kind == RefKind::LocalBranch && r.target == oid(900)));
}
