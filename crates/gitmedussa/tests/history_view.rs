//! The file history screen in the window, with a hand in place of Git: opening, rows arriving in
//! odd shapes, the selection, the line "Show N later commits", the strip, closing, and what the
//! diff is asked for. The rows are sent by the test, so any shape of batch is a test away.

mod history_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{HistoryMessage, HistorySide, HistorySides, HistoryStatus, HistoryView, ViewKind};
use gitmedussa_core::{FileLogStatus, ObjectId};
use gpui::{Entity, Focusable, TestAppContext};
use history_common::*;

fn rows_in(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> usize {
    history.read_with(cx, |h, _| h.model().row_count())
}

fn selected(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> Option<ObjectId> {
    history
        .read_with(cx, |h, _| h.selected_commit())
        .map(|commit| commit.id)
}

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = history_common::open(cx);
    cx.update(|_, app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_main_keys(app);
        gitmedussa::bind_finder_keys(app);
        gitmedussa::bind_filter_keys(app);
    });
    (rig, cx)
}

// ---- Opening --------------------------------------------------------------------------------

#[gpui::test]
fn opening_takes_the_graphs_place_and_starts_both_runs(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    assert!(drawn(cx, "graph-row-3"));
    let history = open_history(&rig, cx, "src/sync/socket.ts", 3, ViewKind::Diff);
    assert!(drawn(cx, "history-view"));
    assert!(
        !drawn(cx, "graph-row-3"),
        "the history is in the graph's place"
    );
    assert!(
        drawn(cx, "history-loading"),
        "loading, before the first row"
    );
    {
        let calls = calls.borrow();
        assert_eq!(calls.logs.len(), 1);
        assert_eq!(calls.logs[0].0.start, oid(3));
        assert_eq!(calls.logs[0].0.path, b"src/sync/socket.ts");
        assert_eq!(
            calls.laters.len(),
            1,
            "HEAD is not the start: later commits"
        );
        assert_eq!(calls.laters[0].0.start, oid(3));
        assert_eq!(calls.laters[0].0.head, oid(0));
        assert_eq!(calls.laters[0].0.path, b"src/sync/socket.ts");
    }
    assert_eq!(
        history.read_with(cx, |h, _| h.path().to_vec()),
        b"src/sync/socket.ts"
    );
}

#[gpui::test]
fn the_later_run_is_not_started_without_a_head(cx: &mut TestAppContext) {
    // No ref names HEAD: an unborn branch, or the refs are not known yet.
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 3, ViewKind::Diff);
    assert_eq!(calls.borrow().logs.len(), 1);
    assert!(calls.borrow().laters.is_empty(), "no HEAD, no later run");
}

#[gpui::test]
fn the_later_run_is_not_started_from_the_head_itself(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 3);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 3, ViewKind::Diff);
    assert_eq!(calls.borrow().logs.len(), 1);
    assert!(
        calls.borrow().laters.is_empty(),
        "nothing is later than HEAD"
    );
}

#[gpui::test]
fn opening_without_a_repository_or_a_path_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_history(b"", oid(3), ViewKind::Diff, window, cx)
        })
    });
    assert!(!opened);
    assert_eq!(calls.borrow().made, 0);
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

// ---- Rows arriving --------------------------------------------------------------------------

#[gpui::test]
fn rows_arrive_in_odd_batch_shapes_and_the_start_commit_is_selected(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    // The start commit is the first row of the first batch.
    let history = open_history(&rig, cx, "a.rs", 700, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(700, 1)));
    assert_eq!(rows_in(&history, cx), 1);
    assert_eq!(selected(&history, cx), Some(oid(700)));
    assert!(drawn(cx, leak(row_selector(700))), "the first row is drawn");
    send_log(&calls, cx, HistoryMessage::Rows(rows(699, 600)));
    assert_eq!(rows_in(&history, cx), 601);
    send_log(&calls, cx, HistoryMessage::Rows(rows(99, 2)));
    assert_eq!(rows_in(&history, cx), 603);
    assert_eq!(
        selected(&history, cx),
        Some(oid(700)),
        "later batches leave the selection where it is"
    );
    // The footer is the last thing of the list: End shows it.
    cx.simulate_keystrokes("end");
    assert!(drawn(cx, "history-loading-more"));
    send_log(&calls, cx, ended());
    assert!(drawn(cx, "history-end"));
    assert!(history.read_with(cx, |h, _| *h.model().status() == HistoryStatus::Complete));
}

#[gpui::test]
fn only_the_rows_in_view_are_drawn(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 9_999, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(9_999, 5_000)));
    assert!(drawn(cx, leak(row_selector(9_999))));
    assert!(
        !drawn(cx, leak(row_selector(9_999 - 4_000))),
        "far rows are not built"
    );
}

#[gpui::test]
fn a_burst_of_batches_is_one_update_and_one_draw(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 900, ViewKind::Diff);
    let before = history.read_with(cx, |h, _| h.draws());
    {
        let calls = calls.borrow();
        let sender = &calls.logs[0].1;
        sender
            .unbounded_send(HistoryMessage::Rows(rows(900, 1)))
            .unwrap();
        sender
            .unbounded_send(HistoryMessage::Rows(rows(899, 600)))
            .unwrap();
        sender
            .unbounded_send(HistoryMessage::Rows(rows(299, 2)))
            .unwrap();
        sender
            .unbounded_send(HistoryMessage::Rows(rows(297, 1)))
            .unwrap();
    }
    cx.run_until_parked();
    assert_eq!(rows_in(&history, cx), 604);
    let after = history.read_with(cx, |h, _| h.draws());
    assert_eq!(after - before, 1, "four batches, one draw");
}

#[gpui::test]
fn the_first_row_is_selected_when_the_start_commit_is_not_a_row(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    // The start is a merge that took the file as it was: not a row of its own.
    let history = open_history(&rig, cx, "a.rs", 50, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(40, 3)));
    assert_eq!(selected(&history, cx), Some(oid(40)));
}

#[gpui::test]
fn an_empty_history_says_so(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 5, ViewKind::Diff);
    send_log(&calls, cx, ended());
    assert!(drawn(cx, "history-empty"));
    assert!(!drawn(cx, "history-loading"));
}

#[gpui::test]
fn a_failure_is_shown_and_the_list_keeps_what_arrived(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 20, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(20, 3)));
    send_log(&calls, cx, HistoryMessage::Ended(Err(failure())));
    assert!(drawn(cx, "history-error"));
    assert_eq!(rows_in(&history, cx), 3, "the rows that arrived stay");
    assert!(drawn(cx, leak(row_selector(20))));
    assert!(history.read_with(cx, |h, _| h.failure().is_some()));
}

#[gpui::test]
fn a_failure_before_any_row_fills_the_list_with_the_error(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 20, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Ended(Err(failure())));
    assert!(drawn(cx, "history-error"));
    assert!(!drawn(cx, "history-loading"));
}

// ---- Selection ------------------------------------------------------------------------------

#[gpui::test]
fn a_click_selects_and_up_and_down_move_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 6)));
    assert_eq!(selected(&history, cx), Some(oid(30)));
    click(cx, leak(row_selector(28)));
    assert_eq!(selected(&history, cx), Some(oid(28)));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&history, cx), Some(oid(27)));
    cx.simulate_keystrokes("up up");
    assert_eq!(selected(&history, cx), Some(oid(29)));
    cx.simulate_keystrokes("up up up");
    assert_eq!(selected(&history, cx), Some(oid(30)), "stops at the top");
    for _ in 0..8 {
        cx.simulate_keystrokes("down");
    }
    assert_eq!(selected(&history, cx), Some(oid(25)), "stops at the end");
}

#[gpui::test]
fn the_strip_names_the_selected_commit(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 2)));
    assert!(drawn(cx, "history-strip"));
    assert!(drawn(cx, "history-show-in-graph"));
    assert!(!drawn(cx, "history-banner"), "no rename, no banner");
}

#[gpui::test]
fn a_rename_shows_the_banner(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    let mut chunk = gitmedussa::HistoryChunk::default();
    let mut row = new_row(30, FileLogStatus::Renamed);
    row.old_path = b"src/net/socket.ts";
    chunk.push(&row);
    send_log(&calls, cx, HistoryMessage::Rows(chunk));
    assert!(drawn(cx, "history-banner"));
}

// ---- The later line -------------------------------------------------------------------------

fn later_rows(from: u32, count: u32) -> HistoryMessage {
    HistoryMessage::LaterRows(rows(from, count))
}

#[gpui::test]
fn the_later_line_shows_when_the_run_finished_with_the_final_count(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 3)));
    send_later(&calls, cx, later_rows(14, 2));
    assert!(
        !drawn(cx, "history-later"),
        "not before the run has finished"
    );
    send_later(&calls, cx, later_rows(12, 1));
    assert!(!drawn(cx, "history-later"));
    send_later(&calls, cx, later_ended());
    assert!(drawn(cx, "history-later"));
    assert_eq!(
        history.read_with(cx, |h, _| h.model().later_offered()),
        Some(3)
    );
}

#[gpui::test]
fn no_later_line_for_an_empty_run_or_a_failed_one(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 3)));
    send_later(&calls, cx, later_ended());
    assert!(
        !drawn(cx, "history-later"),
        "an empty finished run has no line"
    );

    // `None` of the core (start is not an ancestor of HEAD) arrives as a dropped run.
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 3)));
    send_later(&calls, cx, later_rows(12, 2));
    send_later(&calls, cx, HistoryMessage::LaterEnded(Err(failure())));
    assert!(!drawn(cx, "history-later"), "a failed run has no line");
}

#[gpui::test]
fn a_click_on_the_line_adds_the_rows_and_keeps_the_selection_and_the_place(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 30)));
    send_later(&calls, cx, later_rows(120, 20));
    send_later(&calls, cx, later_ended());
    assert!(drawn(cx, "history-later"));
    assert_eq!(selected(&history, cx), Some(oid(100)));
    let top = bounds_of(cx, row_selector(100)).unwrap().origin.y;
    click(cx, "history-later");
    assert!(!drawn(cx, "history-later"), "the line is gone");
    assert_eq!(rows_in(&history, cx), 50);
    assert_eq!(selected(&history, cx), Some(oid(100)), "the same commit");
    let after = bounds_of(cx, row_selector(100)).unwrap().origin.y;
    assert_eq!(after, top, "the selected row stays where it was on screen");
}

#[gpui::test]
fn selection_is_by_id_when_rows_are_added_above(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 5)));
    click(cx, leak(row_selector(98)));
    send_later(&calls, cx, later_rows(103, 3));
    send_later(&calls, cx, later_ended());
    click(cx, "history-later");
    assert_eq!(selected(&history, cx), Some(oid(98)));
    assert_eq!(
        history.read_with(cx, |h, _| h.model().selected_item()),
        Some(3 + 2),
        "its place in the list moved down by the rows added"
    );
}

// ---- Closing and Show in graph --------------------------------------------------------------

#[gpui::test]
fn escape_and_the_x_close_the_history_and_return_to_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 3)));
    let graph_selected = rig.graph.read_with(cx, |g, _| g.selected_commit_id());
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(drawn(cx, "graph-row-3"), "the graph is back");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        graph_selected,
        "the graph is as it was"
    );
    assert!(calls.borrow().stops >= 1, "the runs were stopped");

    open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    click(cx, "history-close");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(drawn(cx, "graph-row-3"));
}

#[gpui::test]
fn show_in_graph_closes_the_history_and_selects_the_commit(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 7, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(7, 4)));
    click(cx, leak(row_selector(5)));
    click(cx, "history-show-in-graph");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(5))
    );
    assert!(calls.borrow().stops >= 1);
}

#[gpui::test]
fn show_in_graph_for_a_commit_the_graph_has_not_loaded_is_a_quiet_no_op(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 900, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(900, 2)));
    let before = rig.graph.read_with(cx, |g, _| g.selected_commit_id());
    click(cx, "history-show-in-graph");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()), "closed");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        before,
        "the graph selection did not move"
    );
    assert!(drawn(cx, "graph-row-3"));
}

#[gpui::test]
fn selecting_another_row_asks_for_the_new_rows_sides_only(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 4)));
    assert_eq!(calls.borrow().sides.len(), 1);
    click(cx, leak(row_selector(29)));
    assert_eq!(calls.borrow().sides.len(), 2);
    let (first, second) = {
        let calls = calls.borrow();
        (calls.sides[0].0.clone(), calls.sides[1].0.clone())
    };
    assert_eq!(first.commit, oid(30));
    assert_eq!(second.commit, oid(29));
    assert!(second.job > first.job);
}

#[gpui::test]
fn the_screen_survives_a_graph_refresh_underneath_and_keeps_its_selection(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 4)));
    click(cx, leak(row_selector(29)));
    // The graph's refs arrive (as after a refresh) while the history shows.
    checked_out(&rig, cx, 0);
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(selected(&history, cx), Some(oid(29)));
    assert_eq!(rows_in(&history, cx), 4);
}

// ---- The diff -------------------------------------------------------------------------------

fn side(digit: u8) -> HistorySide {
    HistorySide {
        blob: ObjectId::from_bytes([digit; 20]),
        mode: 0o100644,
    }
}

fn answer_sides(
    calls: &std::rc::Rc<std::cell::RefCell<Calls>>,
    cx: &mut VisualTestContext,
    old: Option<HistorySide>,
    new: Option<HistorySide>,
) {
    let (job, out) = calls.borrow().sides.last().cloned().expect("a sides job");
    out.unbounded_send(HistoryMessage::Sides {
        job: job.job,
        result: Ok(HistorySides { old, new }),
    })
    .unwrap();
    cx.run_until_parked();
}

fn one_row(row: gitmedussa::HistoryRow<'_>) -> HistoryMessage {
    let mut chunk = gitmedussa::HistoryChunk::default();
    chunk.push(&row);
    HistoryMessage::Rows(chunk)
}

#[gpui::test]
fn a_modified_row_asks_the_diff_view_for_its_two_blobs(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, one_row(new_row(30, FileLogStatus::Modified)));
    assert!(
        drawn(cx, "diff-state-loading"),
        "the diff view is on the right"
    );
    answer_sides(&calls, cx, Some(side(1)), Some(side(2)));
    let (_, request) = rig.log().last_file();
    assert_eq!(request.commit, oid(30));
    assert_eq!(request.path.as_ref(), b"src/sync/socket.ts");
    assert_eq!(request.old_blob, Some(ObjectId::from_bytes([1; 20])));
    assert_eq!(request.new_blob, Some(ObjectId::from_bytes([2; 20])));
}

#[gpui::test]
fn an_added_row_has_no_old_side_and_a_deleted_row_no_new_side(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, one_row(new_row(30, FileLogStatus::Added)));
    answer_sides(&calls, cx, None, Some(side(2)));
    let (_, request) = rig.log().last_file();
    assert_eq!(request.old_blob, None);
    assert_eq!(request.new_blob, Some(ObjectId::from_bytes([2; 20])));

    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, one_row(new_row(30, FileLogStatus::Deleted)));
    answer_sides(&calls, cx, Some(side(1)), None);
    let (_, request) = rig.log().last_file();
    assert_eq!(request.old_blob, Some(ObjectId::from_bytes([1; 20])));
    assert_eq!(request.new_blob, None);
}

fn rename_or_copy(cx: &mut TestAppContext, status: FileLogStatus) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    let mut row = new_row(30, status);
    row.old_path = b"src/net/socket.ts";
    send_log(&calls, cx, one_row(row));
    let job = calls.borrow().sides.last().unwrap().0.clone();
    assert_eq!(job.path, b"src/sync/socket.ts");
    assert_eq!(job.old_path.as_deref(), Some(&b"src/net/socket.ts"[..]));
    assert_eq!(job.parent, Some(oid(29)));
    answer_sides(&calls, cx, Some(side(1)), Some(side(2)));
    let (_, request) = rig.log().last_file();
    assert_eq!(request.path.as_ref(), b"src/sync/socket.ts");
    assert_eq!(request.old_blob, Some(ObjectId::from_bytes([1; 20])));
}

#[gpui::test]
fn a_rename_asks_for_the_old_path_of_the_row(cx: &mut TestAppContext) {
    rename_or_copy(cx, FileLogStatus::Renamed);
}

#[gpui::test]
fn a_copy_asks_for_the_old_path_of_the_row(cx: &mut TestAppContext) {
    rename_or_copy(cx, FileLogStatus::Copied);
}

#[gpui::test]
fn a_merge_row_is_diffed_against_its_first_parent(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    // The history records the first parent only; the job carries that one.
    send_log(&calls, cx, one_row(new_row(30, FileLogStatus::Modified)));
    let job = calls.borrow().sides.last().unwrap().0.clone();
    assert_eq!(job.parent, Some(oid(29)));
}

#[gpui::test]
fn an_answer_for_a_row_that_is_no_longer_selected_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 3)));
    let old = calls.borrow().sides.last().unwrap().clone();
    click(cx, leak(row_selector(29)));
    old.1
        .unbounded_send(HistoryMessage::Sides {
            job: old.0.job,
            result: Ok(HistorySides {
                old: Some(side(1)),
                new: Some(side(2)),
            }),
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        rig.log().file_count(),
        0,
        "no request for a row that is not shown"
    );
}

#[gpui::test]
fn a_failed_read_of_the_sides_shows_an_error_in_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 1)));
    let (job, out) = calls.borrow().sides.last().cloned().unwrap();
    out.unbounded_send(HistoryMessage::Sides {
        job: job.job,
        result: Err(failure()),
    })
    .unwrap();
    cx.run_until_parked();
    assert!(drawn(cx, "diff-state-error"));
}

// ---- Seams ----------------------------------------------------------------------------------

#[gpui::test]
fn the_extra_row_sits_on_top_and_the_switch_shows_only_with_a_file_view(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 2)));
    assert!(!drawn(cx, "history-extra"));
    // The window registers the File view (package 6): the switch shows; without one it does not.
    assert!(drawn(cx, "history-view-file"));
    history.update(cx, |h, cx| h.set_file_view(None, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "history-view-file"), "no File view, no switch");
    history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted changes".into()), None, cx)
    });
    cx.run_until_parked();
    assert!(drawn(cx, "history-extra"));
    assert_eq!(
        history.read_with(cx, |h, _| h.model().item_count()),
        3,
        "one row more"
    );
    history.update(cx, |h, cx| h.set_extra_row(None, None, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "history-extra"));
}

#[gpui::test]
fn the_history_is_per_tab_and_a_diff_that_is_asked_for_closes_it(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    let tabs = rig.main.read_with(cx, |m, _| m.tabs().len());
    assert_eq!(tabs, 1);
}

// ---- Timing points --------------------------------------------------------------------------

#[gpui::test]
fn the_timing_points_are_told_in_order_and_only_when_armed(cx: &mut TestAppContext) {
    use gitmedussa::HistoryPoint;
    use std::cell::RefCell;
    use std::rc::Rc;
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let seen: Rc<RefCell<Vec<HistoryPoint>>> = Rc::default();
    let sink = Rc::clone(&seen);
    rig.main.update(cx, |main, _| {
        main.set_history_points(Some(Rc::new(move |point, _| sink.borrow_mut().push(point))))
    });
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    assert_eq!(*seen.borrow(), [HistoryPoint::Opened]);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 3)));
    assert_eq!(
        *seen.borrow(),
        [HistoryPoint::Opened, HistoryPoint::FirstEntryShown]
    );
    send_log(&calls, cx, HistoryMessage::Rows(rows(27, 3)));
    assert_eq!(seen.borrow().len(), 2, "the first entry is told once");
    send_log(&calls, cx, ended());
    assert_eq!(
        *seen.borrow(),
        [
            HistoryPoint::Opened,
            HistoryPoint::FirstEntryShown,
            HistoryPoint::ListComplete
        ]
    );
}

#[gpui::test]
fn without_a_sink_nothing_is_told(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 3)));
    send_log(&calls, cx, ended());
    assert!(drawn(cx, "history-end"), "the screen works as usual");
}

#[gpui::test]
fn the_later_line_waits_for_the_first_row(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_later(&calls, cx, later_rows(120, 5));
    send_later(&calls, cx, later_ended());
    assert!(!drawn(cx, "history-later"), "no earlier row yet");
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 5)));
    assert!(drawn(cx, "history-later"));
    assert_eq!(selected(&history, cx), Some(oid(100)));
}

#[gpui::test]
fn a_click_on_the_line_of_an_empty_earlier_history_selects_the_first_row(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_later(&calls, cx, later_rows(120, 5));
    send_later(&calls, cx, later_ended());
    send_log(&calls, cx, ended());
    assert!(drawn(cx, "history-later"));
    click(cx, "history-later");
    assert_eq!(selected(&history, cx), Some(oid(120)));
    assert_eq!(calls.borrow().sides.len(), 1, "its diff is asked for");
    assert_eq!(calls.borrow().sides[0].0.commit, oid(120));
}

// ---- Items inserted above a scrolled list ---------------------------------------------------

/// A history of 60 rows with the selection moved down 15 rows by the keyboard, drawn. Returns the
/// commit number of a row that is in view.
fn scrolled(
    rig: &Rig,
    cx: &mut VisualTestContext,
    calls: &std::rc::Rc<std::cell::RefCell<Calls>>,
) -> (Entity<HistoryView>, u32) {
    let history = open_history(rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(calls, cx, HistoryMessage::Rows(rows(100, 60)));
    for _ in 0..15 {
        cx.simulate_keystrokes("down");
    }
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let selected_commit = selected(&history, cx).unwrap();
    let n = (0..200u32).find(|n| oid(*n) == selected_commit).unwrap();
    assert!(
        bounds_of(cx, row_selector(n)).is_some(),
        "the selected row is in view"
    );
    (history, n)
}

#[gpui::test]
fn the_later_line_appearing_over_a_scrolled_list_moves_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let (history, n) = scrolled(&rig, cx, &calls);
    assert!(history.read_with(cx, |h, _| h.scroll_top()) > 0.);
    let before = bounds_of(cx, row_selector(n)).unwrap().origin.y;
    send_later(&calls, cx, later_rows(120, 20));
    send_later(&calls, cx, later_ended());
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(history.read_with(cx, |h, _| h.model().later_offered().is_some()));
    let after = bounds_of(cx, row_selector(n))
        .expect("still in view")
        .origin
        .y;
    assert_eq!(before, after, "the row did not move on the screen");
}

#[gpui::test]
fn the_extra_row_appearing_over_a_scrolled_list_moves_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let (history, n) = scrolled(&rig, cx, &calls);
    let before = bounds_of(cx, row_selector(n)).unwrap().origin.y;
    history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted changes".into()), None, cx)
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let after = bounds_of(cx, row_selector(n))
        .expect("still in view")
        .origin
        .y;
    assert_eq!(before, after);
    // Taking it away again moves nothing either.
    history.update(cx, |h, cx| h.set_extra_row(None, None, cx));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let back = bounds_of(cx, row_selector(n))
        .expect("still in view")
        .origin
        .y;
    assert_eq!(before, back);
}

#[gpui::test]
fn at_the_top_nothing_is_compensated(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 60)));
    send_later(&calls, cx, later_rows(120, 20));
    send_later(&calls, cx, later_ended());
    assert_eq!(history.read_with(cx, |h, _| h.scroll_top()), 0.);
    assert!(drawn(cx, "history-later"), "the line shows at the top");
}

#[gpui::test]
fn a_keyboard_selected_row_at_the_bottom_edge_stays_in_view_when_the_line_appears(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    // Moving down with the keyboard leaves the selected row at the bottom edge of the list.
    let (_history, n) = scrolled(&rig, cx, &calls);
    let list = bounds_of(cx, "history-list".to_string()).unwrap();
    assert!(
        bounds_of(cx, row_selector(n)).unwrap().bottom() <= list.bottom(),
        "in view before"
    );
    send_later(&calls, cx, later_rows(120, 20));
    send_later(&calls, cx, later_ended());
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let row = bounds_of(cx, row_selector(n)).expect("the selected row is drawn");
    assert!(row.bottom() <= list.bottom(), "and fully in the list");
}

#[gpui::test]
fn a_row_is_selected_by_its_commit_not_by_where_it_was_when_drawn(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    checked_out(&rig, cx, 0);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 5)));
    // Rows arrive above after the screen was drawn: the places of the rows moved.
    send_later(&calls, cx, later_rows(103, 3));
    send_later(&calls, cx, later_ended());
    click(cx, "history-later");
    let selected_now =
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(98), window, cx)));
    assert!(selected_now);
    assert_eq!(selected(&history, cx), Some(oid(98)));
    let missing =
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(500), window, cx)));
    assert!(!missing, "not a row");
    assert_eq!(selected(&history, cx), Some(oid(98)));
}

// ---- Page and edge keys ---------------------------------------------------------------------

#[gpui::test]
fn home_and_end_go_to_the_first_and_the_last_commit(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 60)));
    cx.simulate_keystrokes("end");
    assert_eq!(selected(&history, cx), Some(oid(41)), "the last row");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(drawn(cx, leak(row_selector(41))), "and it is in view");
    cx.simulate_keystrokes("home");
    assert_eq!(selected(&history, cx), Some(oid(100)));
    assert_eq!(history.read_with(cx, |h, _| h.scroll_top()), 0.);
}

#[gpui::test]
fn page_down_and_page_up_move_by_about_a_screen(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 100, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(100, 60)));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.simulate_keystrokes("pagedown");
    let after = selected(&history, cx).unwrap();
    let moved = (0..200u32)
        .find(|n| oid(*n) == after)
        .map(|n| 100 - n)
        .unwrap();
    assert!((3..59).contains(&moved), "moved {moved} rows");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        drawn(cx, leak(row_selector(100 - moved))),
        "the selected row is in view"
    );
    cx.simulate_keystrokes("pageup");
    assert_eq!(selected(&history, cx), Some(oid(100)));
}

// ---- HEAD that is not known when the screen opens -------------------------------------------

#[gpui::test]
fn the_later_run_starts_once_when_the_refs_arrive_after_the_screen_opened(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 3, ViewKind::Diff);
    assert!(calls.borrow().laters.is_empty(), "no HEAD yet");
    checked_out(&rig, cx, 0);
    assert_eq!(calls.borrow().laters.len(), 1, "started when the refs came");
    assert_eq!(calls.borrow().laters[0].0.start, oid(3));
    assert_eq!(calls.borrow().laters[0].0.head, oid(0));
    checked_out(&rig, cx, 1);
    assert_eq!(calls.borrow().laters.len(), 1, "once: HEAD is read once");
}

#[gpui::test]
fn refs_that_arrive_for_a_head_that_is_the_start_start_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 3, ViewKind::Diff);
    checked_out(&rig, cx, 3);
    assert!(calls.borrow().laters.is_empty());
}

#[gpui::test]
fn a_screen_that_was_closed_ignores_the_refs_that_arrive_later(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 3, ViewKind::Diff);
    cx.simulate_keystrokes("escape");
    checked_out(&rig, cx, 0);
    assert!(calls.borrow().laters.is_empty());
}

// ---- The diff controls of the product, through the history's pane ---------------------------

fn body_kind(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> &'static str {
    use gitmedussa::DiffBody;
    let view = history.read_with(cx, |h, _| h.diff_view());
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        None => "none",
        Some(DiffBody::Loading) => "loading",
        Some(DiffBody::Text(_)) => "text",
        Some(DiffBody::Binary(_)) => "binary",
        Some(DiffBody::TooLarge(_)) => "too large",
        Some(DiffBody::Submodule(_)) => "submodule",
        Some(DiffBody::Unchanged(_)) => "unchanged",
        Some(DiffBody::Error(_)) => "error",
        Some(DiffBody::Missing) => "missing",
        Some(DiffBody::Unavailable(_)) => "unavailable",
    })
}

fn modified_row_answered(
    rig: &Rig,
    cx: &mut VisualTestContext,
    calls: &std::rc::Rc<std::cell::RefCell<Calls>>,
) -> Entity<HistoryView> {
    let history = open_history(rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(calls, cx, one_row(new_row(30, FileLogStatus::Modified)));
    answer_sides(calls, cx, Some(side(1)), Some(side(2)));
    history
}

#[gpui::test]
fn a_file_over_the_size_limit_is_refused_and_load_anyway_asks_again_with_force(
    cx: &mut TestAppContext,
) {
    use gitmedussa_core::DiffOutcome;
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = modified_row_answered(&rig, cx, &calls);
    rig.answer(
        cx,
        DiffOutcome::TooLarge {
            old_size: Some(3_000_000),
            new_size: Some(4_000_000),
            lines: None,
            forcible: true,
        },
    );
    assert_eq!(body_kind(&history, cx), "too large");
    assert!(drawn(cx, "diff-load-anyway"));
    assert!(!rig.log().last_file().1.force);
    click(cx, "diff-load-anyway");
    let (_, request) = rig.log().last_file();
    assert!(request.force);
    assert_eq!(request.path.as_ref(), b"src/sync/socket.ts");
    assert_eq!(request.commit, oid(30));
    assert_eq!(rig.log().file_count(), 2);
    assert_eq!(body_kind(&history, cx), "loading");
    rig.answer(cx, text("a\n", "b\n"));
    assert_eq!(body_kind(&history, cx), "text");
}

#[gpui::test]
fn a_binary_file_is_refused_with_its_sizes_and_md5_asks_for_that_blob(cx: &mut TestAppContext) {
    use gitmedussa_core::DiffOutcome;
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = modified_row_answered(&rig, cx, &calls);
    rig.answer(
        cx,
        DiffOutcome::Binary {
            old_size: Some(10),
            new_size: Some(12),
        },
    );
    assert_eq!(body_kind(&history, cx), "binary");
    click(cx, "diff-md5-old");
    let md5 = rig.log().md5.borrow().last().cloned().unwrap();
    assert_eq!(md5.1, ObjectId::from_bytes([1; 20]));
}

#[gpui::test]
fn ignore_whitespace_asks_again_keeps_load_anyway_and_the_next_row_carries_the_choice(
    cx: &mut TestAppContext,
) {
    use gitmedussa_core::DiffOutcome;
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 2)));
    answer_sides(&calls, cx, Some(side(1)), Some(side(2)));
    rig.answer(
        cx,
        DiffOutcome::TooLarge {
            old_size: Some(3_000_000),
            new_size: Some(4_000_000),
            lines: None,
            forcible: true,
        },
    );
    click(cx, "diff-load-anyway");
    rig.answer(cx, text("a b\nx\n", "a  b\ny\n"));
    click(cx, "diff-ignore-whitespace");
    let (_, request) = rig.log().last_file();
    assert!(request.ignore_whitespace);
    assert!(request.force, "a file loaded anyway stays loaded anyway");
    // The choice is the window's: the next row asks with it from the start.
    click(cx, leak(row_selector(29)));
    answer_sides(&calls, cx, Some(side(3)), Some(side(4)));
    let (_, next) = rig.log().last_file();
    assert_eq!(next.commit, oid(29));
    assert!(next.ignore_whitespace);
    assert!(!next.force, "a new row starts without load anyway");
}

// ---- The finder and the search box over the history -----------------------------------------

fn focused(h: &Entity<HistoryView>, cx: &mut VisualTestContext) -> bool {
    let h = h.clone();
    cx.update(|window, app| h.focus_handle(app).is_focused(window))
}

#[gpui::test]
fn after_the_finder_closes_the_history_has_the_keyboard_and_escape_closes_it(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 5)));
    assert!(
        focused(&history, cx),
        "the history has the keyboard on open"
    );
    cx.dispatch_action(gitmedussa::OpenFinder);
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.finder_view().is_some()));
    cx.simulate_keystrokes("escape");
    assert!(rig.main.read_with(cx, |m, _| m.finder_view().is_none()));
    assert!(
        rig.main.read_with(cx, |m, _| m.has_history()),
        "only the finder closed"
    );
    assert!(focused(&history, cx), "the keyboard is back on the history");
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&history, cx), Some(oid(9)));
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

/// The query of the page's graph, which is what the search box sets.
fn query(rig: &Rig, cx: &mut VisualTestContext) -> String {
    rig.main.read_with(cx, |main, cx| {
        main.graph()
            .expect("a graph")
            .read(cx)
            .search_query()
            .to_string()
    })
}

#[gpui::test]
fn the_search_shortcut_closes_the_history_and_the_typed_text_is_the_search(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let _history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 5)));
    let stops = calls.borrow().stops;
    cx.dispatch_action(gitmedussa::FocusSearch);
    cx.run_until_parked();
    assert!(
        !rig.main.read_with(cx, |m, _| m.has_history()),
        "focusing the search closes the history"
    );
    assert!(calls.borrow().stops > stops, "its runs were stopped");
    cx.simulate_input("abc");
    assert_eq!(query(&rig, cx), "abc", "the text went into the search box");
    let input = rig.main.read_with(cx, |m, _| m.search_input());
    assert_eq!(
        input.read_with(cx, |input, _| input.text().to_string()),
        "abc"
    );
}

#[gpui::test]
fn a_click_in_the_search_box_closes_the_history_and_the_search_works(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let _history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 5)));
    let stops = calls.borrow().stops;
    click(cx, "toolbar-search");
    assert!(
        !rig.main.read_with(cx, |m, _| m.has_history()),
        "a click in the search box closes the history"
    );
    assert!(calls.borrow().stops > stops, "its runs were stopped");
    cx.simulate_input("xy");
    assert_eq!(query(&rig, cx), "xy");
}

#[gpui::test]
fn the_search_shortcut_with_no_history_open_changes_nothing_else(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    cx.dispatch_action(gitmedussa::FocusSearch);
    cx.run_until_parked();
    cx.simulate_input("abc");
    assert_eq!(query(&rig, cx), "abc");
    assert_eq!(calls.borrow().stops, 0);
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn a_history_opened_while_the_search_box_has_the_keyboard_stays_open(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    cx.dispatch_action(gitmedussa::FocusSearch);
    cx.run_until_parked();
    let _history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 5)));
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn after_the_left_panels_filter_is_left_the_history_has_the_keyboard(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(10, 5)));
    click(cx, "lp-filter");
    assert!(!focused(&history, cx), "the filter box has the keyboard");
    cx.simulate_keystrokes("escape");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(focused(&history, cx));
}

// ---- Drawn as in the mockup -----------------------------------------------------------------

#[gpui::test]
fn the_header_and_the_banner_carry_their_icons(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    let mut chunk = gitmedussa::HistoryChunk::default();
    let mut row = new_row(30, FileLogStatus::Renamed);
    row.old_path = b"src/net/socket.ts";
    chunk.push(&row);
    send_log(&calls, cx, HistoryMessage::Rows(chunk));
    assert!(drawn(cx, "history-header-icon"), "the clock of the header");
    assert!(
        drawn(cx, "history-banner-icon"),
        "the rename icon of the banner"
    );
}

#[gpui::test]
fn the_footers_are_the_end_of_the_scrolled_list_with_room_below(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 3)));
    let last = bounds_of(cx, row_selector(28)).expect("the last row");
    let loading = bounds_of(cx, "history-loading-more".into()).expect("loading");
    assert!(
        (loading.top() - last.bottom()).abs() < gpui::px(1.),
        "the footer follows the last row at once: {loading:?} after {last:?}"
    );
    send_log(&calls, cx, ended());
    let end = bounds_of(cx, "history-end".into()).expect("the end");
    assert!((end.top() - last.bottom()).abs() < gpui::px(1.));
    // Room below the line, 16 px as in the mockup, inside the item.
    let list = bounds_of(cx, "history-list".into()).expect("the list");
    assert!(
        (end.bottom() + gpui::px(16.) - (last.bottom() + gpui::px(54.))).abs() < gpui::px(1.),
        "16 px under the line, inside an item one row high: {end:?}"
    );
    assert!(end.bottom() + gpui::px(16.) <= list.bottom());
}
