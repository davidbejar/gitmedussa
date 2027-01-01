//! The commit search in the graph view: which rows it marks, the count it reports, how it steps
//! through the matches and when it works. On GPUI's test platform, with histories in memory.
//! The window's box, its keys and its focus are in `search_window.rs`.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    GraphView, MainView, RowMark, Selection, Session, StartState, open_main_window_with_loader,
};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, CommitView, LoadEvent, RowIndex,
};
use gpui::{Entity, TestAppContext};
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// A window on a history of `commits` commits whose load has not ended (the sender is kept).
fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Entity<GraphView>, &mut VisualTestContext, Tx) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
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
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = view.read_with(cx, |m, _| m.graph().expect("a graph view"));
    (graph, cx, tx)
}

/// The first batch of a history of `total` commits: commits `0..count`.
fn first_load(count: u32, total: u32) -> (CommitBatchBuilder, Vec<LoadEvent<CommitBatch>>) {
    let mut builder = CommitBatchBuilder::new();
    let events = vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, count, total)),
    ];
    (builder, events)
}

/// A load of commits with the given `(subject, author)` pairs, newest first, in one batch,
/// finished.
fn written(commits: &[(&str, &str)]) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    for (k, (subject, author)) in commits.iter().enumerate() {
        let k = k as u32;
        let parents = if (k as usize) + 1 < commits.len() {
            vec![oid(k + 1)]
        } else {
            vec![]
        };
        builder.push(CommitView {
            id: oid(k),
            parents: &parents,
            author_name: author,
            author_email: "someone@example.org",
            author_time: 1_700_000_000 - i64::from(k) * 3600,
            author_utc_offset_minutes: 0,
            subject,
        });
    }
    vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(builder.take_batch()),
        LoadEvent::Finished {
            total: commits.len() as u32,
            stashes_unresolved: false,
        },
    ]
}

/// Delivers the frames the window asks for, until it asks for no more.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..400 {
        cx.run_until_parked();
        if cx.update(|window, app| window.run_next_frame_callbacks(app)) == 0 {
            return;
        }
    }
    panic!("the window keeps asking for frames");
}

fn query(graph: &Entity<GraphView>, text: &str, cx: &mut VisualTestContext) {
    graph.update(cx, |g, cx| {
        g.set_search_query(text, cx);
    });
    settle(cx);
}

fn marks(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Vec<(RowIndex, RowMark)> {
    graph.read_with(cx, |g, _| g.search_marks())
}

/// The rows of `expected` that are on screen: the plan covers only those.
fn on_screen(
    graph: &Entity<GraphView>,
    expected: &[RowIndex],
    cx: &mut VisualTestContext,
) -> Vec<RowIndex> {
    let planned: Vec<RowIndex> = marks(graph, cx).iter().map(|(row, _)| *row).collect();
    let shown: Vec<RowIndex> = expected
        .iter()
        .copied()
        .filter(|row| planned.contains(row))
        .collect();
    assert!(
        !shown.is_empty(),
        "none of the expected rows is on screen: the comparison would prove nothing"
    );
    shown
}

fn matching(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Vec<RowIndex> {
    marks(graph, cx)
        .into_iter()
        .filter(|(_, mark)| *mark == RowMark::Match)
        .map(|(row, _)| row)
        .collect()
}

fn count_text(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Option<String> {
    graph.update(cx, |g, _| g.search_count_text().map(|t| t.to_string()))
}

fn step(graph: &Entity<GraphView>, back: bool, cx: &mut VisualTestContext) -> Option<RowIndex> {
    let moved = graph.update(cx, |g, cx| g.step_search(back, cx));
    settle(cx);
    moved
}

fn selection(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Option<Selection> {
    graph.read_with(cx, |g, _| g.selection())
}

// ---- marking the rows --------------------------------------------------------------------------

#[gpui::test]
fn without_a_query_no_row_is_marked_and_the_search_never_runs(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    settle(cx);
    let rows = marks(&graph, cx);
    assert!(!rows.is_empty(), "rows are planned");
    assert!(rows.iter().all(|(_, mark)| *mark == RowMark::Plain));
    assert_eq!(graph.read_with(cx, |g, _| g.search_advances()), 0);
    assert_eq!(count_text(&graph, cx), None);
}

#[gpui::test]
fn matching_rows_are_marked_and_the_others_dimmed(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 1", cx);
    // "Commit number 1" and 10..=19.
    let expected: Vec<RowIndex> = std::iter::once(1).chain(10..20).collect();
    assert_eq!(matching(&graph, cx), on_screen(&graph, &expected, cx));
    let rows = marks(&graph, cx);
    assert!(
        rows.iter()
            .filter(|(row, _)| !expected.contains(row))
            .all(|(_, mark)| *mark == RowMark::Dim)
    );
}

#[gpui::test]
fn the_search_looks_in_the_author_and_in_the_hash(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "GRACE", cx);
    // The second of three authors, ignoring case.
    let expected: Vec<RowIndex> = (0..30).filter(|k| k % 3 == 1).collect();
    assert_eq!(matching(&graph, cx), on_screen(&graph, &expected, cx));
    assert_eq!(graph.read_with(cx, |g, _| g.search_match_count()), 10);
    // The test ids start with the commit's number in eight hex digits.
    query(&graph, "00000007", cx);
    assert_eq!(matching(&graph, cx), vec![7]);
}

#[gpui::test]
fn text_that_is_not_ascii_is_searched_ignoring_case(cx: &mut TestAppContext) {
    let events = written(&[
        ("Fix the caf\u{e9} menu", "Ada"),
        ("Add tests", "Zo\u{eb} Ng"),
        ("Refactor", "Ada"),
    ]);
    let (graph, cx, _tx) = open(cx, events);
    query(&graph, "CAF\u{c9}", cx);
    assert_eq!(matching(&graph, cx), vec![0]);
    query(&graph, "zo\u{cb}", cx);
    assert_eq!(matching(&graph, cx), vec![1]);
}

#[gpui::test]
fn a_query_with_no_match_dims_every_row_and_says_so(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "no such text", cx);
    assert!(matching(&graph, cx).is_empty());
    assert!(marks(&graph, cx).iter().all(|(_, m)| *m == RowMark::Dim));
    assert_eq!(count_text(&graph, cx).as_deref(), Some("No matches"));
}

#[gpui::test]
fn a_very_long_query_is_cut_and_finds_nothing(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, &"x".repeat(300), cx);
    assert!(matching(&graph, cx).is_empty());
    assert_eq!(count_text(&graph, cx).as_deref(), Some("No matches"));
}

#[gpui::test]
fn clearing_the_query_gives_back_the_plan_a_graph_without_search_has(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    settle(cx);
    let plain = cx.update(|window, _| window.painted_quads());
    query(&graph, "number 1", cx);
    let searched = cx.update(|window, _| window.painted_quads());
    assert_ne!(searched.len(), plain.len(), "the matches are highlighted");
    query(&graph, "", cx);
    let cleared = cx.update(|window, _| window.painted_quads());
    assert_eq!(cleared.len(), plain.len());
    assert!(marks(&graph, cx).iter().all(|(_, m)| *m == RowMark::Plain));
    assert_eq!(count_text(&graph, cx), None);
    assert_eq!(graph.read_with(cx, |g, _| g.search_heap_bytes()), 0);
}

// ---- the count ---------------------------------------------------------------------------------

#[gpui::test]
fn the_count_says_how_many_match_and_where_the_selected_one_stands(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 1", cx);
    assert_eq!(count_text(&graph, cx).as_deref(), Some("11 matches"));
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(12, cx));
    settle(cx);
    assert_eq!(count_text(&graph, cx).as_deref(), Some("4 of 11"));
    // A selected row that is not a match leaves the total alone.
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(5, cx));
    settle(cx);
    assert_eq!(count_text(&graph, cx).as_deref(), Some("11 matches"));
}

// ---- stepping ----------------------------------------------------------------------------------

#[gpui::test]
fn next_goes_to_the_first_match_with_nothing_selected_then_on_and_round(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 2", cx); // 2 and 20..=29
    assert_eq!(selection(&graph, cx), None, "typing does not jump");
    assert_eq!(step(&graph, false, cx), Some(2));
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(2)));
    assert_eq!(step(&graph, false, cx), Some(20));
    assert_eq!(step(&graph, false, cx), Some(21));
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(29, cx));
    assert_eq!(step(&graph, false, cx), Some(2), "wraps round");
}

#[gpui::test]
fn previous_goes_back_and_round_and_from_nothing_to_the_last_match(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 2", cx);
    assert_eq!(step(&graph, true, cx), Some(29), "from nothing: the last");
    assert_eq!(step(&graph, true, cx), Some(28));
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(2, cx));
    assert_eq!(step(&graph, true, cx), Some(29), "wraps round");
}

#[gpui::test]
fn stepping_from_a_row_that_is_not_a_match_goes_to_the_next_match_after_it(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 2", cx);
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(10, cx));
    assert_eq!(step(&graph, false, cx), Some(20));
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(10, cx));
    assert_eq!(step(&graph, true, cx), Some(2));
}

#[gpui::test]
fn stepping_with_no_match_or_no_query_does_nothing(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    assert_eq!(step(&graph, false, cx), None, "no query");
    query(&graph, "no such text", cx);
    assert_eq!(step(&graph, false, cx), None);
    assert_eq!(selection(&graph, cx), None);
}

#[gpui::test]
fn stepping_scrolls_the_match_into_view(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(300, 300, false));
    query(&graph, "number 29", cx); // 29 and 290..=299
    assert_eq!(step(&graph, false, cx), Some(29));
    let top = graph.read_with(cx, |g, _| g.scroll_top());
    assert!(top > 0.);
    assert_eq!(step(&graph, true, cx), Some(299));
    let after = graph.read_with(cx, |g, _| g.scroll_top());
    assert!(
        after > top,
        "the list followed the match: {top} then {after}"
    );
}

// ---- when the search works ---------------------------------------------------------------------

#[gpui::test]
fn the_search_goes_on_one_slice_a_frame_and_stops_when_it_has_caught_up(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(100, 100, false));
    settle(cx);
    graph.update(cx, |g, _| g.set_search_slice_rows(Some(10)));
    graph.update(cx, |g, cx| {
        g.set_search_query("number 7", cx);
    });
    cx.run_until_parked();
    assert!(!graph.read_with(cx, |g, _| g.search_caught_up()));
    let first = graph.read_with(cx, |g, _| g.search_advances());
    assert_eq!(first, 1, "one slice in the frame that saw the query");
    settle(cx);
    assert!(graph.read_with(cx, |g, _| g.search_caught_up()));
    let done = graph.read_with(cx, |g, _| g.search_advances());
    assert!(
        (10..=12).contains(&done),
        "100 rows in slices of 10: {done}"
    );
    // Idle: more frames and more time do nothing.
    for _ in 0..5 {
        cx.update(|window, app| window.run_next_frame_callbacks(app));
        cx.run_until_parked();
    }
    assert_eq!(graph.read_with(cx, |g, _| g.search_advances()), done);
}

#[gpui::test]
fn rows_not_looked_at_yet_are_neither_highlighted_nor_dimmed(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(100, 100, false));
    settle(cx);
    graph.update(cx, |g, _| g.set_search_slice_rows(Some(8)));
    graph.update(cx, |g, cx| {
        g.set_search_query("number", cx);
    });
    cx.run_until_parked(); // one frame: a few rows looked at (the authors count in the budget)
    let rows = marks(&graph, cx);
    let looked_at = rows
        .iter()
        .take_while(|(_, m)| *m == RowMark::Match)
        .count();
    assert!(looked_at > 0 && looked_at < 8, "{rows:?}");
    assert!(
        rows[looked_at..].iter().all(|(_, m)| *m == RowMark::Plain),
        "{rows:?}"
    );
}

#[gpui::test]
fn a_query_set_before_any_row_has_loaded_is_searched_as_rows_come(cx: &mut TestAppContext) {
    let (graph, cx, tx) = open(
        cx,
        vec![LoadEvent::Opened(info(false, CommitGraph::Single))],
    );
    query(&graph, "number 1", cx);
    assert_eq!(count_text(&graph, cx), None, "nothing loaded: nothing said");
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 20, 20)))
        .unwrap();
    settle(cx);
    assert_eq!(count_text(&graph, cx).as_deref(), Some("11 matches"));
}

#[gpui::test]
fn rows_that_arrive_after_the_search_caught_up_are_searched_without_starting_again(
    cx: &mut TestAppContext,
) {
    let (mut builder, events) = first_load(20, 40);
    let (graph, cx, tx) = open(cx, events);
    query(&graph, "number 3", cx); // 3 so far
    assert_eq!(count_text(&graph, cx).as_deref(), Some("1 match"));
    let before = graph.read_with(cx, |g, _| g.search_advances());
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 20, 20, 40)))
        .unwrap();
    settle(cx);
    // 3 and 30..=39.
    assert_eq!(count_text(&graph, cx).as_deref(), Some("11 matches"));
    let slices = graph.read_with(cx, |g, _| g.search_advances()) - before;
    assert!(slices <= 2, "only the new rows: {slices} slices");
    let expected: Vec<RowIndex> = std::iter::once(3).chain(30..40).collect();
    assert_eq!(matching(&graph, cx), on_screen(&graph, &expected, cx));
}

#[gpui::test]
fn the_search_does_not_run_for_a_frame_that_is_not_drawn_with_a_query(cx: &mut TestAppContext) {
    let (graph, cx, tx) = open(cx, whole_load(30, 30, false));
    settle(cx);
    drop(tx);
    cx.run_until_parked();
    assert_eq!(graph.read_with(cx, |g, _| g.search_advances()), 0);
    assert_eq!(graph.read_with(cx, |g, _| g.search_heap_bytes()), 0);
}

// ---- a refresh that replaces the table -----------------------------------------------------------

#[gpui::test]
fn a_rebuild_keeps_the_old_rows_plain_while_frozen_then_searches_the_new_table(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 3", cx); // row 3 only
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(3, cx));
    settle(cx);
    assert_eq!(count_text(&graph, cx).as_deref(), Some("1 of 1"));
    // The new load has the same commits and five more at the bottom; nothing has reached the
    // visible rows yet, so the view stays frozen on the old ones.
    let (tx, fresh) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(false, CommitGraph::Single)))
        .unwrap();
    graph.update(cx, |g, cx| g.rebuild(fresh, cx));
    settle(cx);
    assert!(graph.read_with(cx, |g, _| g.is_frozen()));
    assert!(marks(&graph, cx).iter().all(|(_, m)| *m == RowMark::Plain));
    let before = graph.read_with(cx, |g, _| g.search_advances());
    settle(cx);
    assert_eq!(graph.read_with(cx, |g, _| g.search_advances()), before);
    assert_eq!(
        step(&graph, false, cx),
        None,
        "no stepping through frozen rows"
    );
    // The rows arrive: the freeze ends and the search runs on the new table.
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 35, 35)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: 35,
        stashes_unresolved: false,
    })
    .unwrap();
    settle(cx);
    assert!(!graph.read_with(cx, |g, _| g.is_frozen()));
    assert_eq!(graph.read_with(cx, |g, _| g.search_match_count()), 6);
    assert_eq!(
        matching(&graph, cx),
        on_screen(&graph, &[3, 30, 31, 32, 33, 34], cx)
    );
    assert_eq!(count_text(&graph, cx).as_deref(), Some("1 of 6"));
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(3)));
}

#[gpui::test]
fn closing_the_view_ends_what_the_search_found(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    query(&graph, "number 1", cx);
    graph.update(cx, |g, cx| g.stop(cx));
    settle(cx);
    assert_eq!(graph.read_with(cx, |g, _| g.search_match_count()), 0);
    assert!(
        graph.read_with(cx, |g, _| g.search_active()),
        "the query stays for the next load"
    );
}

// ---- what is painted -----------------------------------------------------------------------------

/// The alphas of the solid fills painted over the full height of row `n`.
fn row_fills(cx: &mut VisualTestContext, n: u32) -> Vec<f32> {
    let row = cx
        .debug_bounds(leak(format!("graph-row-{n}")))
        .expect("the row is drawn");
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|q| {
                (q.bounds.origin.y.0 / scale - f32::from(row.top())).abs() < 0.01
                    && (q.bounds.size.height.0 / scale - f32::from(row.size.height)).abs() < 0.01
            })
            .filter_map(|q| q.background.as_solid().map(|c: gpui::Hsla| c.a))
            .collect()
    })
}

fn has_alpha(fills: &[f32], alpha: f32) -> bool {
    fills.iter().any(|a| (a - alpha).abs() < 0.005)
}

#[gpui::test]
fn a_matching_row_is_washed_in_the_accent_and_a_row_that_does_not_match_is_dimmed(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    settle(cx);
    assert!(
        has_alpha(&row_fills(cx, 5), 0.075),
        "the lane wash, undimmed"
    );
    query(&graph, "number 1", cx); // row 1 and 10..=19; row 5 does not match
    assert!(has_alpha(&row_fills(cx, 1), 0.10), "{:?}", row_fills(cx, 1));
    assert!(!has_alpha(&row_fills(cx, 5), 0.10));
    assert!(
        !has_alpha(&row_fills(cx, 5), 0.075),
        "the wash of a dimmed row is fainter: {:?}",
        row_fills(cx, 5)
    );
    assert!(has_alpha(&row_fills(cx, 5), 0.075 * 0.32));
}

#[gpui::test]
fn the_selected_row_looks_the_same_on_a_match_and_on_a_row_that_does_not_match(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    settle(cx);
    graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(5, cx));
    settle(cx);
    let plain = row_fills(cx, 5);
    assert!(has_alpha(&plain, 0.17));
    query(&graph, "number 1", cx); // row 5 does not match
    assert_eq!(row_fills(cx, 5), plain, "not dimmed");
    query(&graph, "number 5", cx); // row 5 matches
    assert_eq!(
        row_fills(cx, 5),
        plain,
        "not washed on top of the selection"
    );
}

#[gpui::test]
fn the_one_column_graph_beside_a_diff_is_searched_and_marked_too(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, whole_load(30, 30, false));
    graph.update(cx, |g, cx| g.set_narrow(true, cx));
    settle(cx);
    query(&graph, "number 1", cx);
    let rows = marks(&graph, cx);
    assert!(rows.contains(&(10, RowMark::Match)), "{rows:?}");
    assert!(rows.contains(&(5, RowMark::Dim)), "{rows:?}");
    assert_eq!(count_text(&graph, cx).as_deref(), Some("11 matches"));
}
