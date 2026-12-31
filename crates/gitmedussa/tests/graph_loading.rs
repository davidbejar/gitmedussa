//! The loader wired to the window, on GPUI's test platform. Events are fed by hand through the
//! session's sender: no Git and no thread is involved, so the test scheduler decides when the
//! foreground task runs.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphEvent, GraphView, LoadStatus, MainView, Session, StartLoad,
    StartState, COMMIT_GRAPH_HINT_MIN_COMMITS,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, Error, LoadEvent};
use gpui::{Entity, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// A loader that makes injected sessions and keeps their senders, with the folder each was for.
#[derive(Clone, Default)]
struct Starts(Rc<RefCell<Vec<(PathBuf, Tx)>>>);

impl Starts {
    fn loader(&self) -> StartLoad {
        let starts = self.0.clone();
        Rc::new(move |folder, _| {
            let (tx, session) = Session::injected();
            starts.borrow_mut().push((folder.to_path_buf(), tx));
            session
        })
    }
    fn folders(&self) -> Vec<PathBuf> {
        self.0.borrow().iter().map(|(f, _)| f.clone()).collect()
    }
    fn tx(&self, n: usize) -> Tx {
        self.0.borrow()[n].1.clone()
    }
}

fn repo() -> PathBuf {
    PathBuf::from("projects").join("lumen-notes")
}

/// Opens the window with an injected first load whose sender is returned.
fn open_with_first_load<'a>(
    cx: &'a mut TestAppContext,
    starts: &Starts,
) -> (Entity<MainView>, &'a mut VisualTestContext, Tx) {
    let (tx, session) = Session::injected();
    let loader = starts.loader();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(StartState::Repository(repo()), Some(session), loader, cx)
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    (view, cx, tx)
}

fn graph(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Entity<GraphView> {
    view.read_with(cx, |main, _| {
        main.graph().expect("a graph view is wired in")
    })
}

fn rows(view: &Entity<MainView>, cx: &mut VisualTestContext) -> u32 {
    let graph = graph(view, cx);
    graph.read_with(cx, |graph, _| graph.row_count())
}

fn send_all(tx: &Tx, events: Vec<LoadEvent<CommitBatch>>) {
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
}

#[gpui::test]
fn what_the_loader_already_sent_is_in_the_very_first_frame(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    send_all(
        &tx,
        vec![
            LoadEvent::Opened(info(true, CommitGraph::Single)),
            LoadEvent::Commits(chain_batch(&mut builder, 0, 64, 1000)),
        ],
    );
    let loader = starts.loader();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(StartState::Repository(repo()), Some(session), loader, cx)
    });
    // No `run_until_parked`: only the open's task, and so the window's own draw, has run.
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    assert_eq!(rows(&view, cx), 64);
    view.read_with(cx, |main, _| {
        assert_eq!(main.commits_loaded(), 64);
        assert!(main.has_centre(), "the graph is in the centre slot");
    });
}

#[gpui::test]
fn batches_sent_after_the_window_opened_are_applied_by_the_foreground_task(
    cx: &mut TestAppContext,
) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 0);
    send_all(&tx, whole_load(10_000, 4096, true));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 10_000);
    view.read_with(cx, |main, _| {
        assert_eq!(main.commits_loaded(), 10_000);
        assert!(main.load_finished());
        assert!(main.error().is_none());
    });
}

#[gpui::test]
fn one_drain_notifies_once_however_many_batches_it_applied(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    cx.run_until_parked();
    let graph = graph(&view, cx);
    let seen = Rc::new(RefCell::new(0));
    let counter = seen.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, _: &GraphEvent, _| {
            *counter.borrow_mut() += 1
        })
    });
    send_all(&tx, whole_load(9_000, 1000, true));
    cx.run_until_parked();
    assert_eq!(
        *seen.borrow(),
        1,
        "ten batches and a final event, one notification"
    );
    assert_eq!(rows(&view, cx), 9_000);
}

/// Sends `count` commits (ids from `first`) in one batch of a history of `total`.
fn send_commits(tx: &Tx, builder: &mut CommitBatchBuilder, first: u32, count: u32, total: u32) {
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        builder, first, count, total,
    )))
    .unwrap();
}

fn hint_visible(view: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |main, _| main.commit_graph_hint_visible())
}

#[gpui::test]
fn a_missing_commit_graph_with_a_small_history_shows_no_hint(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let mut builder = CommitBatchBuilder::new();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)))
        .unwrap();
    send_commits(&tx, &mut builder, 0, 28, 28);
    tx.unbounded_send(LoadEvent::Finished {
        total: 28,
        stashes_unresolved: false,
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!hint_visible(&view, cx));
}

#[gpui::test]
fn the_hint_waits_for_the_threshold_and_then_stays(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let mut builder = CommitBatchBuilder::new();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    let min = COMMIT_GRAPH_HINT_MIN_COMMITS;
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)))
        .unwrap();
    send_commits(&tx, &mut builder, 0, min - 1, min + 1_000);
    cx.run_until_parked();
    assert!(!hint_visible(&view, cx), "one below the threshold");
    send_commits(&tx, &mut builder, min - 1, 1, min + 1_000);
    cx.run_until_parked();
    assert!(hint_visible(&view, cx), "at the threshold");
    send_commits(&tx, &mut builder, min, 1_000, min + 1_000);
    cx.run_until_parked();
    assert!(hint_visible(&view, cx), "and it stays");
}

#[gpui::test]
fn a_present_commit_graph_file_shows_no_hint_however_large_the_history(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let mut builder = CommitBatchBuilder::new();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Chain)))
        .unwrap();
    send_commits(
        &tx,
        &mut builder,
        0,
        COMMIT_GRAPH_HINT_MIN_COMMITS + 1_000,
        COMMIT_GRAPH_HINT_MIN_COMMITS + 1_000,
    );
    cx.run_until_parked();
    assert!(!hint_visible(&view, cx));
}

#[gpui::test]
fn a_dismissed_hint_stays_hidden_as_the_history_grows(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let mut builder = CommitBatchBuilder::new();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    let min = COMMIT_GRAPH_HINT_MIN_COMMITS;
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)))
        .unwrap();
    send_commits(&tx, &mut builder, 0, min, min + 1_000);
    cx.run_until_parked();
    assert!(hint_visible(&view, cx));
    let at = cx
        .debug_bounds("commit-graph-hint-dismiss")
        .expect("the dismiss button")
        .center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(!hint_visible(&view, cx));
    send_commits(&tx, &mut builder, min, 1_000, min + 1_000);
    cx.run_until_parked();
    assert!(!hint_visible(&view, cx));
}

#[gpui::test]
fn a_failed_load_shows_its_error(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    tx.unbounded_send(LoadEvent::Failed(Error::GitNotFound))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.error(), Some(&Error::GitNotFound))
    });
    let graph = graph(&view, cx);
    graph.read_with(cx, |g, _| {
        assert_eq!(g.load_status(), &LoadStatus::Failed(Error::GitNotFound))
    });
}

#[gpui::test]
fn a_channel_that_closes_without_a_final_event_is_a_failure(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 5, 50)))
        .unwrap();
    drop(tx);
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(main.error().is_some());
        assert_eq!(main.commits_loaded(), 5, "the rows that arrived are kept");
    });
}

#[gpui::test]
fn opening_another_folder_starts_a_new_load_and_puts_the_graph_in_the_centre_again(
    cx: &mut TestAppContext,
) {
    let starts = Starts::default();
    let (view, cx, first_tx) = open_with_first_load(cx, &starts);
    send_all(&first_tx, whole_load(100, 50, true));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 100);

    let second = PathBuf::from("projects").join("other");
    cx.update(|_, cx| {
        view.update(cx, |main, cx| main.open_repository(second.clone(), cx));
    });
    cx.run_until_parked();
    assert_eq!(starts.folders(), vec![second]);
    view.read_with(cx, |main, _| {
        assert!(main.has_centre(), "the graph is back in the centre slot");
        assert_eq!(
            main.commits_loaded(),
            0,
            "the count of the old repository is gone"
        );
    });
    assert_eq!(rows(&view, cx), 0, "the old rows are not the ones shown");
    // The first repository goes on in its tab; closing the tab drops its load.
    view.update(cx, |main, cx| {
        let id = main.tabs()[0].id;
        main.close_tab(id, cx);
    });
    cx.run_until_parked();
    assert!(
        first_tx
            .unbounded_send(LoadEvent::Finished {
                total: 0,
                stashes_unresolved: false
            })
            .is_err(),
        "the old load's receiver was dropped, so its loader stops"
    );

    send_all(&starts.tx(0), whole_load(7, 7, true));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 7);
    view.read_with(cx, |main, _| assert_eq!(main.commits_loaded(), 7));
}

#[gpui::test]
fn a_window_without_a_first_load_still_loads_folders_the_user_opens(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let loader = starts.loader();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(StartState::Welcome, None, loader, cx)
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    // Since package 5 of iteration 4 each repository page has a graph view of its own: there
    // is none before a folder is opened (it was one for the window, there from the start).
    assert!(
        view.read_with(cx, |main, _| main.graph().is_none()),
        "no graph before a repository is opened"
    );
    cx.update(|_, cx| {
        view.update(cx, |main, cx| main.open_repository(repo(), cx));
    });
    cx.run_until_parked();
    assert_eq!(starts.folders(), vec![repo()]);
    send_all(&starts.tx(0), whole_load(12, 12, true));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 12);
}

#[gpui::test]
fn the_checked_out_branch_reaches_the_toolbar_and_the_status_bar(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "No branch"));
    // `whole_load` sends refs of its own (main checked out): replace them.
    let mut events = whole_load(20, 20, true);
    events.retain(|e| !matches!(e, LoadEvent::RefsKnown(_)));
    events.insert(2, LoadEvent::RefsKnown(vec![branch("release/2", 3, true)]));
    send_all(&tx, events);
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "release/2"));
    assert!(cx.debug_bounds("toolbar-branch-name").is_some());
    assert!(cx.debug_bounds("status-branch").is_some());
}

#[gpui::test]
fn opening_another_repository_forgets_the_branch_until_its_refs_arrive(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, tx) = open_with_first_load(cx, &starts);
    let mut events = whole_load(5, 5, true);
    events.insert(2, LoadEvent::RefsKnown(vec![branch("main", 1, true)]));
    send_all(&tx, events);
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "main"));
    view.update(cx, |main, cx| {
        main.open_repository(PathBuf::from("projects").join("other"), cx)
    });
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "No branch"));
    send_all(
        &starts.tx(0),
        vec![LoadEvent::RefsKnown(vec![branch("trunk", 1, true)])],
    );
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "trunk"));
}

#[gpui::test]
fn the_branch_text_can_be_set_and_cleared_directly(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx, _tx) = open_with_first_load(cx, &starts);
    view.update(cx, |main, cx| main.set_branch(Some("feature/x"), cx));
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "feature/x"));
    view.update(cx, |main, cx| main.set_branch(None, cx));
    view.read_with(cx, |main, _| assert_eq!(main.branch_text(), "No branch"));
}
