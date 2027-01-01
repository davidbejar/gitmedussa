//! The one-column graph beside an open diff (docs/design/mockup/Diff.dc.html, the `tiny` list):
//! where it sits, what a row shows, that it shares the scroll position and the selection with the
//! full graph, what a click does to the open diff, and the keys. The worker is a hand that
//! records what is asked (see `diff_wiring_common`).

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{DiffBody, Selection};
use gitmedussa_core::{
    DetailsReply, FileListing, FileReply, GitRef, LoadEvent, RefKind, changed_files_from_output,
};
use gpui::TestAppContext;

/// The width of the column, the mockup's 44 px.
const NARROW_W: f32 = 44.;

fn row(n: u32) -> &'static str {
    leak(format!("narrow-row-{n}"))
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn body_kind(rig: &Rig, cx: &mut VisualTestContext) -> &'static str {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        Some(DiffBody::Loading) => "loading",
        Some(DiffBody::Text(_)) => "text",
        _ => "other",
    })
}

/// Commit 3 selected, its file `src/lib.rs` open with a text diff.
fn open_diff(rig: &Rig, cx: &mut VisualTestContext) {
    select_commit(rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
}

/// The listing of a commit that changes only `src/new.rs`.
fn only_new() -> FileListing {
    let raw = format!(
        ":000000 100644 {} {} A\0src/new.rs\0",
        "0".repeat(40),
        "3".repeat(40)
    );
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

fn shown_commit(rig: &Rig, cx: &mut VisualTestContext) -> Option<gitmedussa_core::ObjectId> {
    rig.panel
        .read_with(cx, |p, _| p.shown().map(|s| s.summary.id))
}

fn last_details_generation(rig: &Rig) -> u64 {
    rig.log()
        .commits
        .borrow()
        .last()
        .expect("a commit request")
        .0
}

// ---- where it sits and what it shows -----------------------------------------------------------

#[gpui::test]
fn an_open_diff_has_the_one_column_graph_on_its_left_inside_the_centre_slot(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    let slot = cx.debug_bounds("centre-slot").unwrap();
    let narrow = cx
        .debug_bounds("graph-narrow")
        .expect("the column is drawn");
    let diff = cx.debug_bounds("diff-view").expect("the diff is drawn");
    assert!(!present(cx, "graph-view"), "the full graph is not drawn");
    assert_eq!(f32::from(narrow.size.width), NARROW_W);
    assert_eq!(narrow.origin, slot.origin);
    assert_eq!(narrow.size.height, slot.size.height);
    assert_eq!(diff.origin.x, narrow.right());
    assert_eq!(diff.right(), slot.right(), "the diff takes the rest");
    assert_eq!(diff.size.height, slot.size.height);
}

#[gpui::test]
fn the_column_has_no_header_no_dividers_and_none_of_the_full_graphs_cells(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    assert!(present(cx, row(3)));
    for selector in [
        "graph-header",
        "graph-row-3",
        "graph-row-3-message",
        "graph-row-3-author",
        "graph-row-3-graph",
    ] {
        assert!(
            !present(cx, selector),
            "{selector} belongs to the full graph"
        );
    }
}

#[gpui::test]
fn only_the_visible_rows_are_drawn(cx: &mut TestAppContext) {
    let (rig, cx) = open_with_many(cx);
    open_diff(&rig, cx);
    let drawn_rows = (0..2000).filter(|&n| present(cx, row(n))).count();
    assert!(drawn_rows > 5, "rows are drawn: {drawn_rows}");
    assert!(drawn_rows < 60, "the list is virtual: {drawn_rows}");
}

fn open_with_many(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    open_with(cx, chain(2000, 2000))
}

#[gpui::test]
fn the_work_tree_row_is_the_first_row_and_commits_have_nodes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    let wip = cx.debug_bounds("narrow-wip-row").expect("the wip row");
    let first = cx.debug_bounds(row(0)).expect("the first commit");
    assert!(wip.bottom() <= first.top() + gpui::px(0.5));
    assert!(present(cx, "narrow-row-0-node"));
    assert!(
        present(cx, "narrow-row-0-avatar"),
        "a commit shows its author"
    );
    assert!(!present(cx, "narrow-row-0-merge"));
}

#[gpui::test]
fn a_merge_is_a_small_filled_dot_without_an_avatar(cx: &mut TestAppContext) {
    // Commit 0 merges 1 and 2; both continue to 3.
    let events = history_from(&[&[1, 2], &[3], &[3], &[]], true);
    let (rig, cx) = open_with(cx, events);
    open_diff(&rig, cx);
    assert!(present(cx, "narrow-row-0-merge"));
    assert!(!present(cx, "narrow-row-0-avatar"));
    assert!(present(cx, "narrow-row-1-avatar"));
    assert!(!present(cx, "narrow-row-1-merge"));
}

fn with_a_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![GitRef {
        kind: RefKind::Stash,
        name: "stash@{0}".into(),
        target: oid(1),
        is_checked_out: false,
    }]));
    events
}

#[gpui::test]
fn a_stash_is_a_tiny_snake_and_not_a_node(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    assert!(present(cx, "narrow-row-1-stash"), "the snake's box");
    assert!(present(cx, "narrow-row-1-stash-head"), "its head");
    assert!(!present(cx, "narrow-row-0-stash"));
    assert!(!present(cx, "narrow-row-1-avatar"));
    assert!(!present(cx, "narrow-row-1-node"), "no node on the line");
}

#[gpui::test]
fn the_tiny_snake_leans_right_out_of_the_line_and_stays_inside_the_strip(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    let strip = cx.debug_bounds("graph-narrow").expect("the strip");
    let row = cx.debug_bounds(row(1)).expect("the row");
    let snake = cx.debug_bounds("narrow-row-1-stash").expect("the box");
    // The line's middle is 22 points from the strip's left edge.
    let axis = f32::from(strip.left()) + 22.;
    let near = f32::from(snake.left()) - axis;
    let far = f32::from(snake.right()) - axis;
    assert!((-1.5..=0.5).contains(&near), "starts at the line: {near}");
    assert!(
        (15. ..=19.5).contains(&far),
        "reaches about 18 points: {far}"
    );
    assert!(snake.right() <= strip.right(), "{snake:?} in {strip:?}");
    assert!(snake.top() >= row.top() && snake.bottom() <= row.bottom());
}

/// `HEAD` three rows down, so that the tail of the uncommitted row runs through the stash row 1.
fn head_below_the_stash(rig: &Rig, cx: &mut VisualTestContext) {
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(3))), cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_stash_snake_on_the_tail_of_the_uncommitted_row_is_clear_of_it(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    head_below_the_stash(&rig, cx);
    let strip = cx.debug_bounds("graph-narrow").expect("the strip");
    let tail = cx
        .debug_bounds("narrow-row-1-link-down")
        .expect("the tail runs through the stash row");
    let snake = cx.debug_bounds("narrow-row-1-stash").expect("the box");
    // The widest the tail is in this row: its box is as wide as the tail at the head.
    let tail_right = f32::from(tail.right());
    let axis = f32::from(strip.left()) + 22.;
    assert!(
        (tail_right - axis - 3.6).abs() < 0.6,
        "the tail's box is 7.2 wide about the line"
    );
    // The head is moved clear of the tail's band: the box's body root is on the band's side, and
    // everything of the head is right of the band's edge in this row (the shape's own numbers
    // are tested in `stash_snake`).
    let near = f32::from(snake.left()) - axis;
    // Off the tail a snake's box starts a point left of the line (see the test below); here the
    // tail is narrowing (4.9 wide at the top of the row), so it moves by a point and a half.
    assert!(near > 0., "moved right, off the tail's band: {near}");
    assert!(snake.right() <= strip.right(), "{snake:?} in {strip:?}");
}

#[gpui::test]
fn a_stash_snake_off_the_tail_stays_where_it_was(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    // `HEAD` is the first commit, so the tail ends above the stash row.
    assert!(!present(cx, "narrow-row-1-link-down"));
    let strip = cx.debug_bounds("graph-narrow").expect("the strip");
    let snake = cx.debug_bounds("narrow-row-1-stash").expect("the box");
    let near = f32::from(snake.left()) - (f32::from(strip.left()) + 22.);
    assert!((-1.5..=0.5).contains(&near), "starts at the line: {near}");
}

// ---- shared scroll position and selection ------------------------------------------------------

#[gpui::test]
fn the_column_and_the_full_graph_share_one_scroll_position(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    // Six rows down (the work-tree row is the first one of the list), in the column.
    rig.graph.update(cx, |g, cx| g.scroll_by(204., cx));
    cx.run_until_parked();
    assert!(present(cx, row(5)), "the column scrolled");
    assert!(!present(cx, row(4)));
    click(cx, "diff-close");
    assert_eq!(rig.graph.read_with(cx, |g, _| g.scroll_top()), 204.);
    assert!(
        present(cx, "graph-row-5"),
        "the full graph starts where the column was"
    );
    assert!(!present(cx, "graph-row-4"));
    // Scrolled in the full graph, then the diff opens again: the column starts there.
    rig.graph.update(cx, |g, cx| g.scroll_by(340., cx));
    cx.run_until_parked();
    click(cx, "details-row-0");
    assert!(rig.has_diff(cx));
    assert_eq!(rig.graph.read_with(cx, |g, _| g.scroll_top()), 544.);
    assert!(present(cx, row(15)));
    assert!(!present(cx, row(14)));
}

#[gpui::test]
fn the_selected_commit_is_marked_in_the_column(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    assert!(present(cx, "narrow-row-3-selected"));
    assert!(!present(cx, "narrow-row-4-selected"));
    click(cx, row(4));
    assert!(present(cx, "narrow-row-4-selected"));
    assert!(!present(cx, "narrow-row-3-selected"));
}

#[gpui::test]
fn closing_the_diff_gives_the_full_graph_its_width_and_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    click(cx, "diff-close");
    assert!(!present(cx, "graph-narrow"));
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(5))
    );
    let slot = cx.debug_bounds("centre-slot").unwrap();
    let graph = cx.debug_bounds("graph-view").expect("the full graph");
    assert_eq!(
        graph.size.width, slot.size.width,
        "laid out at the slot width"
    );
    assert!(
        rig.graph.read_with(cx, |g, _| g.column_budget().graph) > 0.,
        "a budget from the real width"
    );
}

// ---- clicking in the column --------------------------------------------------------------------

#[gpui::test]
fn a_click_selects_the_commit_and_shows_it_in_the_details(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(5))
    );
    assert_eq!(shown_commit(&rig, cx), Some(oid(5)));
}

#[gpui::test]
fn a_click_keeps_the_diff_open_loading_the_same_path_and_the_old_text_is_gone(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    let view = rig.diff(cx).unwrap().entity_id();
    click(cx, row(5));
    assert!(rig.has_diff(cx), "the diff stays");
    assert!(present(cx, "graph-narrow"));
    assert_eq!(rig.diff(cx).unwrap().entity_id(), view);
    assert_eq!(body_kind(&rig, cx), "loading", "not the old commit's text");
    assert_eq!(
        rig.log().file_count(),
        1,
        "nothing is asked before the list"
    );
    assert_eq!(rig.log().releases.get(), 0);
}

#[gpui::test]
fn when_the_new_commit_changes_the_file_its_diff_opens_in_the_same_view(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    let view = rig.diff(cx).unwrap().entity_id();
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    assert_eq!(rig.diff(cx).unwrap().entity_id(), view);
    assert_eq!(rig.log().file_count(), 2);
    let (_, request) = rig.log().last_file();
    assert_eq!(request.commit, oid(5));
    assert_eq!(request.path.as_ref(), b"src/lib.rs");
    assert_eq!(rig.selected_file(cx), Some(0), "marked in the panel");
    assert_eq!(body_kind(&rig, cx), "loading");
    rig.answer(cx, text("x\n", "y\n"));
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn the_file_found_at_another_index_is_the_one_opened(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-1");
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    let (_, request) = rig.log().last_file();
    assert_eq!(request.path.as_ref(), b"src/new.rs");
    assert_eq!(rig.selected_file(cx), Some(1));
}

#[gpui::test]
fn when_the_new_commit_does_not_change_the_file_the_diff_closes_as_before(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(only_new()));
    assert!(!rig.has_diff(cx));
    assert_eq!(rig.log().releases.get(), 1, "the worker let go of the file");
    assert_eq!(rig.selected_file(cx), None);
    assert!(present(cx, "graph-row-5"), "the full graph is back");
    assert!(!present(cx, "graph-narrow"));
    assert_eq!(rig.log().file_count(), 1);
}

#[gpui::test]
fn a_list_that_fails_closes_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    rig.details_reply(
        cx,
        generation,
        DetailsReply::FilesFailed(gitmedussa_core::Error::malformed_output(
            "git diff-tree",
            "broken",
        )),
    );
    assert!(!rig.has_diff(cx));
    assert!(present(cx, "graph-view"));
}

#[gpui::test]
fn a_late_reply_for_the_old_commits_file_is_not_shown_under_the_new_selection(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (old_generation, _) = rig.log().last_file();
    click(cx, row(5));
    rig.file_reply(cx, old_generation, FileReply::Diff(text("a\n", "b\n")));
    assert_eq!(body_kind(&rig, cx), "loading");
}

#[gpui::test]
fn the_counts_that_follow_the_list_do_not_open_the_file_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    assert_eq!(rig.log().file_count(), 2);
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    assert_eq!(rig.log().file_count(), 2, "asked once");
}

#[gpui::test]
fn a_second_click_before_the_list_arrives_replaces_the_first(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    let first = last_details_generation(&rig);
    click(cx, row(6));
    let second = last_details_generation(&rig);
    rig.details_reply(cx, first, DetailsReply::Files(files(false)));
    assert_eq!(rig.log().file_count(), 1, "the first list is stale");
    rig.details_reply(cx, second, DetailsReply::Files(files(false)));
    assert_eq!(rig.log().file_count(), 2);
    assert_eq!(rig.log().last_file().1.commit, oid(6));
}

#[gpui::test]
fn going_back_to_the_first_commit_before_the_list_arrives_still_opens_its_file(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    click(cx, row(3));
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    assert_eq!(rig.log().file_count(), 2, "the file is asked for again");
    rig.answer(cx, text("x\n", "y\n"));
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn a_control_of_the_diff_asks_nothing_while_it_waits_for_the_list(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    if present(cx, "diff-ignore-whitespace") {
        click(cx, "diff-ignore-whitespace");
    }
    assert_eq!(
        rig.log().file_count(),
        1,
        "nothing of the old commit is asked"
    );
    let generation = last_details_generation(&rig);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    let (_, request) = rig.log().last_file();
    assert_eq!(request.commit, oid(5));
}

#[gpui::test]
fn the_work_tree_row_closes_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, "narrow-wip-row");
    assert!(!rig.has_diff(cx));
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Wip)
    );
    assert!(present(cx, "wip-row"), "the full graph is back");
}

// ---- keys --------------------------------------------------------------------------------------

#[gpui::test]
fn after_a_click_the_arrow_keys_walk_the_commits_and_the_diff_follows(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    cx.simulate_keystrokes("down");
    assert_eq!(shown_commit(&rig, cx), Some(oid(6)));
    cx.simulate_keystrokes("up up");
    assert_eq!(shown_commit(&rig, cx), Some(oid(4)));
    assert!(rig.has_diff(cx), "the diff stays while the user walks");
}

#[gpui::test]
fn escape_still_closes_the_diff_after_a_click_in_the_column(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
    assert!(present(cx, "graph-view"));
    assert_eq!(rig.log().releases.get(), 1);
}

#[gpui::test]
fn escape_while_the_list_is_pending_drops_the_wish_to_open_the_file(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    click(cx, row(5));
    let generation = last_details_generation(&rig);
    cx.simulate_keystrokes("escape");
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    assert!(!rig.has_diff(cx));
    assert_eq!(rig.log().file_count(), 1, "nothing was asked");
}

#[gpui::test]
fn escape_in_the_full_graph_clears_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    cx.simulate_keystrokes("escape");
    assert!(present(cx, "graph-view"));
    // Since 2026-12-10 Escape with no diff open clears the selection (and the right panel
    // collapses).
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selection()), None);
}

// ---- the window --------------------------------------------------------------------------------

#[gpui::test]
fn another_repository_gets_the_full_graph_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    rig.main.update(cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("projects").join("other"), cx)
    });
    cx.run_until_parked();
    assert!(!rig.has_diff(cx));
    assert!(!present(cx, "graph-narrow"));
    // The other repository has a graph view of its own.
    let graph = rig.main.read_with(cx, |m, _| m.graph().unwrap());
    assert!(!graph.read_with(cx, |g, _| g.is_narrow()));
}

#[gpui::test]
fn closing_the_repository_and_opening_one_again_gets_the_full_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_diff(&rig, cx);
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    rig.main.update(cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("projects").join("again"), cx)
    });
    cx.run_until_parked();
    assert!(!present(cx, "graph-narrow"));
    // The repository opened again has a graph view of its own.
    let graph = rig.main.read_with(cx, |m, _| m.graph().unwrap());
    assert!(!graph.read_with(cx, |g, _| g.is_narrow()));
}

// ---- the edge that reveals the labels column --------------------------------------------------

use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, point, px};

/// The widest the column can be dragged: the strip and a labels column 300 points wide.
const NARROW_MAX: f32 = 344.;

/// Commit 1 carries the branch `feature/x`.
fn with_a_branch() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![GitRef {
        kind: RefKind::LocalBranch,
        name: "feature/x".into(),
        target: oid(1),
        is_checked_out: false,
    }]));
    events
}

fn edge_at(cx: &mut VisualTestContext) -> Point<Pixels> {
    let edge = cx
        .debug_bounds("graph-narrow-edge")
        .expect("the edge is drawn");
    point(edge.center().x, cx.debug_bounds(row(3)).unwrap().center().y)
}

/// Presses on the edge and drags it to `to_x` (from the window's left), then releases there.
fn drag_edge(cx: &mut VisualTestContext, to_x: f32) {
    let from = edge_at(cx);
    let none = Modifiers::none();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(to_x), from.y), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(to_x), from.y), MouseButton::Left, none);
    cx.run_until_parked();
}

fn narrow_width(cx: &mut VisualTestContext) -> f32 {
    f32::from(cx.debug_bounds("graph-narrow").unwrap().size.width)
}

fn saved_narrow(rig: &Rig, cx: &mut VisualTestContext) -> Option<f32> {
    rig.main
        .read_with(cx, |m, cx| m.settings_snapshot(cx).view.columns.narrow)
}

#[gpui::test]
fn at_rest_the_one_column_graph_has_an_edge_and_no_labels_column(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    let narrow = cx.debug_bounds("graph-narrow").unwrap();
    let edge = cx.debug_bounds("graph-narrow-edge").expect("the edge");
    assert!(edge.right() <= narrow.right() && edge.left() >= narrow.right() - px(8.));
    assert_eq!(narrow_width(cx), NARROW_W);
    assert!(!present(cx, "graph-row-1-labels"));
    assert_eq!(saved_narrow(&rig, cx), None);
}

#[gpui::test]
fn dragging_the_edge_widens_the_graph_shows_the_labels_column_and_saves_the_width(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 200.);
    assert!(
        (narrow_width(cx) - 200.).abs() < 1.5,
        "{}",
        narrow_width(cx)
    );
    let narrow = cx.debug_bounds("graph-narrow").unwrap();
    let diff = cx.debug_bounds("diff-view").expect("the diff");
    assert_eq!(diff.origin.x, narrow.right(), "the diff takes the rest");
    let labels = cx
        .debug_bounds("graph-row-1-labels")
        .expect("the labels column of the row");
    assert!((f32::from(labels.size.width) - (narrow_width(cx) - NARROW_W)).abs() < 1.5);
    // The labels are on the left of the nodes, as in the full graph: the strip keeps the right end.
    let node = cx.debug_bounds("narrow-row-1-node").expect("the node");
    assert!(labels.left() >= narrow.left(), "{labels:?} in {narrow:?}");
    assert!(
        labels.right() <= node.left() + px(1.),
        "{labels:?} {node:?}"
    );
    let axis = f32::from(narrow.right()) - 22.;
    let middle = f32::from(node.center().x) - axis;
    assert!(
        middle.abs() < 1.5,
        "the line stays 22 from the edge: {middle}"
    );
    assert!(
        present(cx, "narrow-row-1-avatar"),
        "the node is still there"
    );
    let saved = saved_narrow(&rig, cx).expect("the width is saved");
    assert!((saved - 200.).abs() < 1.5, "{saved}");
}

#[gpui::test]
fn the_edge_stops_at_the_strip_and_at_its_widest(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 3000.);
    assert_eq!(narrow_width(cx), NARROW_MAX);
    drag_edge(cx, left - 100.);
    assert_eq!(narrow_width(cx), NARROW_W);
    assert_eq!(saved_narrow(&rig, cx), None, "the strip is the default");
}

#[gpui::test]
fn a_double_click_on_the_edge_puts_the_strip_back(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 200.);
    let at = edge_at(cx);
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
    assert_eq!(narrow_width(cx), NARROW_W);
    assert!(!present(cx, "graph-row-1-labels"));
    assert_eq!(saved_narrow(&rig, cx), None);
}

#[gpui::test]
fn a_right_click_on_a_branch_label_of_the_labels_column_opens_the_hide_and_solo_menu(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 200.);
    let at = cx
        .debug_bounds("graph-row-1-label-0")
        .expect("the branch label in the labels column")
        .center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    let menu = rig
        .main
        .read_with(cx, |m, _| m.file_menu())
        .expect("the menu of Hide, Solo and Show all opens, as on the full graph's labels");
    let words: Vec<String> = menu.read_with(cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|i| i.label.to_string())
            .collect()
    });
    assert_eq!(words, ["Hide", "Solo", "Show all"]);
    // Hide: the branch's label is not drawn in this column any more.
    let at = cx.debug_bounds("context-menu-item-0").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(!present(cx, "graph-row-1-label-0"));
}

#[gpui::test]
fn the_width_stays_when_the_diff_is_closed_and_opened_again(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 180.);
    click(cx, "diff-close");
    assert!(!present(cx, "graph-narrow"));
    click(cx, "details-row-0");
    assert!(rig.has_diff(cx));
    assert!((narrow_width(cx) - 180.).abs() < 1.5);
}

// ---- a small window keeps the diff wide enough ------------------------------------------------

/// What the diff keeps beside the one-column graph, when the window allows it.
const DIFF_MIN: f32 = 316.;

fn diff_width(cx: &mut VisualTestContext) -> f32 {
    f32::from(cx.debug_bounds("diff-view").expect("the diff").size.width)
}

#[gpui::test]
fn in_a_small_window_a_drag_leaves_the_diff_its_minimum_width(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    cx.simulate_resize(gpui::size(px(1000.), px(600.)));
    cx.run_until_parked();
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 340.);
    assert!(
        diff_width(cx) >= DIFF_MIN - 1.,
        "the diff is {} wide",
        diff_width(cx)
    );
    assert!(narrow_width(cx) > NARROW_W, "the labels column still opens");
    assert!(narrow_width(cx) < NARROW_MAX);
}

#[gpui::test]
fn a_narrow_window_shrinks_the_graph_without_changing_the_saved_width(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 300.);
    let saved = saved_narrow(&rig, cx).expect("saved");
    cx.simulate_resize(gpui::size(px(1000.), px(600.)));
    cx.run_until_parked();
    assert!(diff_width(cx) >= DIFF_MIN - 1., "{}", diff_width(cx));
    assert!(narrow_width(cx) < 300.);
    assert_eq!(saved_narrow(&rig, cx), Some(saved), "the choice is kept");
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    cx.run_until_parked();
    assert!(
        (narrow_width(cx) - saved).abs() < 1.5,
        "{}",
        narrow_width(cx)
    );
}

#[gpui::test]
fn a_stash_snake_stays_in_the_strip_at_the_right_end_when_the_graph_is_wide(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, with_a_stash());
    open_diff(&rig, cx);
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
    drag_edge(cx, left + 200.);
    let narrow = cx.debug_bounds("graph-narrow").unwrap();
    let snake = cx.debug_bounds("narrow-row-1-stash").expect("the box");
    let axis = f32::from(narrow.right()) - 22.;
    let near = f32::from(snake.left()) - axis;
    assert!((-1.5..=0.5).contains(&near), "starts at the line: {near}");
    assert!(snake.right() <= narrow.right(), "{snake:?} in {narrow:?}");
}

#[gpui::test]
fn while_the_edge_is_dragged_it_shows_the_held_line_wherever_the_pointer_is(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, with_a_branch());
    open_diff(&rig, cx);
    assert!(!present(cx, "graph-narrow-edge-held"), "not at rest");
    let from = edge_at(cx);
    let none = Modifiers::none();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    // The pointer is far from the edge, which lags behind it at the limit: the line stays.
    cx.simulate_mouse_move(from + point(px(900.), px(0.)), MouseButton::Left, none);
    assert!(present(cx, "graph-narrow-edge-held"), "held while dragged");
    cx.simulate_mouse_up(from + point(px(900.), px(0.)), MouseButton::Left, none);
    cx.run_until_parked();
    assert!(!present(cx, "graph-narrow-edge-held"), "gone when released");
}
