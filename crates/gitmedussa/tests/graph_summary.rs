//! What the graph view tells the commit details panel: the selection event, the summary of a
//! selected commit taken from the store and the layout, and jumping to a parent.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, CommitSummary, GraphView, MainView, Selection, SelectionChanged,
    Session, StartState,
};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, CommitView, GitRef, LoadEvent, RefKind,
};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Entity<GraphView>, &mut VisualTestContext, Tx) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let work_tree = has_work_tree(&events);
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    if work_tree {
        show_dirty(&graph, cx);
    }
    (graph, cx, tx)
}

fn chain(commits: u32, total: u32) -> (CommitBatchBuilder, Vec<LoadEvent<CommitBatch>>) {
    let mut builder = CommitBatchBuilder::new();
    let events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, total)),
    ];
    (builder, events)
}

fn log_selection(
    cx: &mut VisualTestContext,
    graph: &Entity<GraphView>,
) -> Rc<RefCell<Vec<SelectionChanged>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    cx.update(|_, app| {
        app.subscribe(graph, move |_, event: &SelectionChanged, _| {
            sink.borrow_mut().push(*event)
        })
        .detach();
    });
    log
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn summary(
    cx: &mut VisualTestContext,
    graph: &Entity<GraphView>,
    row: u32,
) -> Option<CommitSummary> {
    graph.update(cx, |g, _| g.commit_summary(row))
}

// ---- the selection event ---------------------------------------------------------------------

#[gpui::test]
fn a_click_and_the_keys_each_say_what_was_selected(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    let log = log_selection(cx, &graph);
    click(cx, "graph-row-3");
    cx.simulate_keystrokes("down down up");
    click(cx, "wip-row");
    assert_eq!(
        *log.borrow(),
        [
            SelectionChanged(Some(Selection::Commit(3))),
            SelectionChanged(Some(Selection::Commit(4))),
            SelectionChanged(Some(Selection::Commit(5))),
            SelectionChanged(Some(Selection::Commit(4))),
            SelectionChanged(Some(Selection::Wip)),
        ]
    );
}

#[gpui::test]
fn selecting_what_is_selected_already_says_nothing(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    click(cx, "graph-row-0");
    let log = log_selection(cx, &graph);
    // A jump to the selected commit (a ref in the left panel) selects what is selected already. (A
    // second click on the selected row clears the selection since 2026-12-10.)
    cx.update(|window, app| graph.update(app, |g, cx| g.select_commit_row(0, window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("up up up"); // wip row, then stuck at the top
    assert_eq!(
        *log.borrow(),
        [SelectionChanged(Some(Selection::Wip))],
        "up at the top changes nothing, and neither does a jump to the selected commit"
    );
}

// ---- the summary ---------------------------------------------------------------------------

#[gpui::test]
fn the_summary_holds_what_the_store_knows(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    let s = summary(cx, &graph, 3).expect("row 3 is loaded");
    assert_eq!((s.row, s.id), (3, oid(3)));
    assert_eq!(s.subject.as_ref(), "Commit number 3");
    assert_eq!(s.author_name.as_ref(), "Ada Lovelace");
    assert_eq!(s.author_email.as_ref(), "someone@example.org");
    assert_eq!(s.author_time, 1_700_000_000 - 3 * 3600);
    assert_eq!(s.author_utc_offset_minutes, 60);
    assert!(!s.is_stash);
    assert_eq!(s.first_parent(), Some(oid(4)));
    assert!(summary(cx, &graph, 50).is_none(), "not loaded");
}

#[gpui::test]
fn a_loaded_parent_is_found_with_its_row_and_subject(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    let s = summary(cx, &graph, 3).unwrap();
    assert_eq!(s.parents.len(), 1);
    assert_eq!(s.parents[0].id, oid(4));
    assert_eq!(s.parents[0].row, Some(4));
    assert_eq!(
        s.parents[0].subject.as_ref().map(|s| s.as_ref()),
        Some("Commit number 4")
    );
    assert!(!s.has_unresolved_parent());
    let root = summary(cx, &graph, 49).unwrap();
    assert!(root.parents.is_empty());
    assert_eq!(root.first_parent(), None);
}

#[gpui::test]
fn a_merge_has_both_parents_in_order(cx: &mut TestAppContext) {
    let mut builder = CommitBatchBuilder::new();
    let ids = [oid(0), oid(1), oid(2), oid(3)];
    let parents: [&[gitmedussa_core::ObjectId]; 4] = [&[ids[1], ids[3]], &[ids[2]], &[ids[3]], &[]];
    for (k, p) in parents.iter().enumerate() {
        builder.push(CommitView {
            id: ids[k],
            parents: p,
            author_name: "A",
            author_email: "a@b",
            author_time: 1_700_000_000,
            author_utc_offset_minutes: 0,
            subject: "s",
        });
    }
    let events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(builder.take_batch()),
    ];
    let (graph, cx, _tx) = open(cx, events);
    let s = summary(cx, &graph, 0).unwrap();
    let rows: Vec<_> = s.parents.iter().map(|p| (p.id, p.row)).collect();
    assert_eq!(rows, [(ids[1], Some(1)), (ids[3], Some(3))]);
}

#[gpui::test]
fn a_parent_that_is_not_loaded_yet_has_no_row_until_it_arrives(cx: &mut TestAppContext) {
    let (mut builder, events) = chain(10, 50);
    let (graph, cx, tx) = open(cx, events);
    let mut s = summary(cx, &graph, 9).unwrap();
    assert_eq!(s.parents[0].id, oid(10));
    assert_eq!(s.parents[0].row, None);
    assert!(s.has_unresolved_parent());
    assert!(
        !graph.read_with(cx, |g, _| g.resolve_parents(&mut s.clone())),
        "nothing new yet"
    );

    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 10, 40, 50)))
        .unwrap();
    cx.run_until_parked();
    assert!(graph.read_with(cx, |g, _| g.resolve_parents(&mut s)));
    assert_eq!(s.parents[0].row, Some(10));
    assert!(s.parents[0].subject.is_some());
    assert!(!s.has_unresolved_parent());
}

#[gpui::test]
fn a_parent_the_history_does_not_have_stays_without_a_row(cx: &mut TestAppContext) {
    // A shallow history: commit 49 names a parent that is never loaded.
    let (_, events) = chain(50, 51);
    let (graph, cx, _tx) = open(cx, events);
    let s = summary(cx, &graph, 49).unwrap();
    assert_eq!(s.parents[0].row, None);
}

#[gpui::test]
fn a_commit_with_a_stash_label_is_a_stash(cx: &mut TestAppContext) {
    let (_, mut events) = chain(10, 10);
    events.push(LoadEvent::RefsKnown(vec![
        branch("main", 0, true),
        GitRef {
            kind: RefKind::Stash,
            name: "stash@{0}".into(),
            target: oid(2),
            is_checked_out: false,
        },
    ]));
    let (graph, cx, _tx) = open(cx, events);
    assert!(summary(cx, &graph, 2).unwrap().is_stash);
    assert!(!summary(cx, &graph, 0).unwrap().is_stash);
}

#[gpui::test]
fn the_lane_colour_is_the_one_the_layout_gives_the_node(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    let s = summary(cx, &graph, 3).unwrap();
    let painted = graph.read_with(cx, |g, _| {
        let rows = g.painted_rows();
        rows.window
            .get((3 - rows.first) as usize)
            .map(|r| r.node_color)
    });
    assert_eq!(Some(s.lane_color), painted);
}

// ---- jumping to a row --------------------------------------------------------------------------

#[gpui::test]
fn selecting_a_row_scrolls_it_into_view_and_says_so(cx: &mut TestAppContext) {
    let (_, events) = chain(500, 500);
    let (graph, cx, _tx) = open(cx, events);
    let log = log_selection(cx, &graph);
    assert!(
        cx.debug_bounds("graph-row-300").is_none(),
        "far below the first screen"
    );
    graph.update_in(cx, |g, window, cx| g.select_commit_row(300, window, cx));
    cx.run_until_parked();
    assert_eq!(
        graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(300))
    );
    assert!(
        cx.debug_bounds("graph-row-300").is_some(),
        "it was scrolled into view"
    );
    assert_eq!(
        *log.borrow(),
        [SelectionChanged(Some(Selection::Commit(300)))]
    );
}

#[gpui::test]
fn the_arrow_keys_go_on_from_a_row_selected_by_a_jump(cx: &mut TestAppContext) {
    let (_, events) = chain(500, 500);
    let (graph, cx, _tx) = open(cx, events);
    graph.update_in(cx, |g, window, cx| g.select_commit_row(300, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    assert_eq!(
        graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(301))
    );
}

#[gpui::test]
fn selecting_a_row_that_is_not_loaded_does_nothing(cx: &mut TestAppContext) {
    let (_, events) = chain(50, 50);
    let (graph, cx, _tx) = open(cx, events);
    let log = log_selection(cx, &graph);
    graph.update_in(cx, |g, window, cx| g.select_commit_row(80, window, cx));
    assert_eq!(graph.read_with(cx, |g, _| g.selection()), None);
    assert!(log.borrow().is_empty());
}
