//! The graph with a stash row and the uncommitted-changes row at once (selection, keys and a
//! jump from the panel keep landing on the right row), and the status bar's count with a stash
//! row in the history.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// 50 commits in a chain; commit 5 is a stash made on commit 6.
fn open(cx: &mut TestAppContext) -> (Entity<MainView>, Entity<GraphView>, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)))
        .unwrap();
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(
        5,
        6,
        0,
        "WIP on main: half done",
    )]))
    .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: 50,
        stashes_unresolved: false,
    })
    .unwrap();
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
    (main, graph, cx)
}

fn selection(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Option<Selection> {
    graph.read_with(cx, |g, _| g.selection())
}

fn row(n: u32) -> &'static str {
    Box::leak(format!("graph-row-{n}").into_boxed_str())
}

#[gpui::test]
fn the_status_bar_counts_commits_and_leaves_the_stash_row_out(cx: &mut TestAppContext) {
    let (main, graph, cx) = open(cx);
    assert_eq!(
        graph.read_with(cx, |g, _| (g.row_count(), g.commit_count())),
        (50, 49)
    );
    let status = main.read_with(cx, |m, _| m.status_text().to_string());
    assert_eq!(status, "49 commits loaded");
}

#[gpui::test]
fn with_a_stash_row_and_the_uncommitted_row_selection_keys_and_jumps_land_right(
    cx: &mut TestAppContext,
) {
    let (_main, graph, cx) = open(cx);
    graph.update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(0))), cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("wip-row").is_some());
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
    // The stash row is where it was among the commits, below the uncommitted row.
    let wip = cx.debug_bounds("wip-row").unwrap();
    let first = cx.debug_bounds(row(0)).unwrap();
    assert_eq!(first.top(), wip.bottom());

    // Keys walk through the stash row like through any commit, and up from the first commit
    // reaches the uncommitted row.
    graph.update_in(cx, |g, window, cx| g.select_commit_row(4, window, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(6)));
    cx.simulate_keystrokes("up up");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(4)));
    graph.update_in(cx, |g, window, cx| g.select_commit_row(0, window, cx));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));

    // A click selects the stash row, and the uncommitted row after it.
    let at = cx.debug_bounds(row(5)).unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    let at = cx.debug_bounds("wip-row").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));

    // A jump from the panel to the stash's commit lands on its row.
    let found = graph.update_in(cx, |g, window, cx| g.select_commit_id(&oid(5), window, cx));
    assert!(found);
    cx.run_until_parked();
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    assert!(cx.debug_bounds(row(5)).is_some());
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
}

/// What the graph view held each time it told the window it had changed: its row count and how
/// many stashes it knew then.
type Seen = Rc<RefCell<Vec<(u32, usize)>>>;

/// The window is open and has drawn nothing of the load; `events` are then queued all at once and
/// the next frame is drawn. Every change of the graph view is noted.
fn open_then_send(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<gitmedussa_core::CommitBatch>>,
) -> (Seen, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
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
    // The window opens with the first event of a load only; the graph view exists after it.
    let seen = Seen::default();
    let mut events = events.into_iter();
    tx.unbounded_send(events.next().expect("an Opened event"))
        .unwrap();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().expect("the graph exists once opened"));
    let log = Rc::clone(&seen);
    cx.update(|_, cx| {
        let sink = Rc::clone(&log);
        cx.observe(&graph, move |graph, cx| {
            let view = graph.read(cx);
            sink.borrow_mut()
                .push((view.row_count(), view.stashes().len()));
        })
        .detach();
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    // Keep the sender: a closed channel ends the session.
    std::mem::forget(tx);
    (seen, cx)
}

fn batch_and_stash(stash_first: bool) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    let mut events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)),
    ];
    let stashes = LoadEvent::StashesKnown(vec![stash(5, 6, 0, "WIP on main: half done")]);
    if stash_first {
        events.insert(1, stashes);
    } else {
        events.push(stashes);
    }
    events
}

/// The loader sends the batch and then the stashes it holds; the session applies everything that
/// is queued before a frame is drawn, so the row is never drawn as a plain commit first.
#[gpui::test]
fn a_stash_row_is_drawn_as_a_stash_in_the_frame_of_its_batch(cx: &mut TestAppContext) {
    let (seen, cx) = open_then_send(cx, batch_and_stash(false));
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
    let seen = seen.borrow();
    assert!(!seen.is_empty(), "the view told the window nothing");
    assert!(
        seen.iter()
            .all(|&(rows, stashes)| rows == 0 || stashes == 1),
        "a frame showed the rows without the stash: {seen:?}"
    );
}

#[gpui::test]
fn a_stash_row_is_drawn_as_a_stash_when_the_stashes_came_first(cx: &mut TestAppContext) {
    let (seen, cx) = open_then_send(cx, batch_and_stash(true));
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
    let seen = seen.borrow();
    assert!(
        seen.iter()
            .all(|&(rows, stashes)| rows == 0 || stashes == 1),
        "a frame showed the rows without the stash: {seen:?}"
    );
}
