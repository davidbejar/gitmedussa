//! Selection, keys, scrolling, the scrollbar, the resizable graph column, labels and avatars,
//! and the hooks the benchmark uses. On GPUI's test platform.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{point, px, Bounds, Entity, Hsla, Modifiers, MouseButton, Pixels, TestAppContext};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Entity<MainView>, &mut VisualTestContext, Tx) {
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
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    if work_tree {
        let graph = view.read_with(cx, |m, _| m.graph().unwrap());
        show_dirty(&graph, cx);
    }
    (view, cx, tx)
}

/// Opens a second window in the same app.
fn open_again(
    cx: &mut VisualTestContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Entity<MainView>, &mut VisualTestContext, Tx) {
    let (tx, session) = Session::injected();
    let work_tree = has_work_tree(&events);
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("other")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    if work_tree {
        let graph = view.read_with(cx, |m, _| m.graph().unwrap());
        show_dirty(&graph, cx);
    }
    (view, cx, tx)
}

fn history(commits: u32, work_tree: bool) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(work_tree, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, commits)),
    ]
}

fn graph(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Entity<GraphView> {
    view.read_with(cx, |m, _| m.graph().unwrap())
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn row(n: u32) -> &'static str {
    leak(format!("graph-row-{n}"))
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn selection(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<Selection> {
    let graph = graph(view, cx);
    graph.read_with(cx, |g, _| g.selection())
}

fn scroll_top(view: &Entity<MainView>, cx: &mut VisualTestContext) -> f32 {
    let graph = graph(view, cx);
    graph.read_with(cx, |g, _| g.scroll_top())
}

fn f(p: Pixels) -> f32 {
    f32::from(p)
}

// ---- selection ---------------------------------------------------------------------------------

#[gpui::test]
fn nothing_is_selected_at_first(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    assert_eq!(selection(&view, cx), None);
}

#[gpui::test]
fn clicking_a_row_selects_it_and_only_it(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    click(cx, row(3));
    assert_eq!(selection(&view, cx), Some(Selection::Commit(3)));
    click(cx, row(5));
    assert_eq!(selection(&view, cx), Some(Selection::Commit(5)));
}

#[gpui::test]
fn clicking_the_work_tree_row_selects_it(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    click(cx, "wip-row");
    assert_eq!(selection(&view, cx), Some(Selection::Wip));
}

fn highlight_quads(cx: &mut VisualTestContext, row_bounds: Bounds<Pixels>) -> usize {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|q| {
                let b = q.bounds;
                (b.origin.x.0 / scale - f(row_bounds.left())).abs() < 0.01
                    && (b.origin.y.0 / scale - f(row_bounds.top())).abs() < 0.01
                    && (b.size.width.0 / scale - f(row_bounds.size.width)).abs() < 0.01
                    && (b.size.height.0 / scale - f(row_bounds.size.height)).abs() < 0.01
                    && q.background
                        .as_solid()
                        .is_some_and(|c: Hsla| (c.a - 0.17).abs() < 0.01 && c.h > 0.4 && c.h < 0.5)
            })
            .count()
    })
}

#[gpui::test]
fn the_selected_row_is_highlighted_in_the_accent_colour_and_no_other_is(cx: &mut TestAppContext) {
    let (_view, cx, _tx) = open(cx, history(50, true));
    let b3 = bounds(cx, row(3));
    assert_eq!(highlight_quads(cx, b3), 0);
    click(cx, row(3));
    // The selection opened the right panel, so the rows are narrower now: measure them again.
    let (b3, b4) = (bounds(cx, row(3)), bounds(cx, row(4)));
    assert_eq!(highlight_quads(cx, b3), 1);
    assert_eq!(highlight_quads(cx, b4), 0);
    click(cx, row(4));
    assert_eq!(highlight_quads(cx, b3), 0);
    assert_eq!(highlight_quads(cx, b4), 1);
}

#[gpui::test]
fn the_down_and_up_keys_move_the_selection_one_row(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    click(cx, row(2));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(3)));
    cx.simulate_keystrokes("down down");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(5)));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(4)));
}

#[gpui::test]
fn up_from_the_first_commit_goes_to_the_work_tree_row_and_stops_there(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    click(cx, row(0));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&view, cx), Some(Selection::Wip));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&view, cx), Some(Selection::Wip));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn without_a_work_tree_up_stops_at_the_first_commit(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, false));
    click(cx, row(0));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn down_stops_at_the_last_loaded_row(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(3, true));
    click(cx, row(2));
    cx.simulate_keystrokes("down down");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(2)));
}

#[gpui::test]
fn a_new_load_takes_the_keyboard_and_the_first_down_selects_the_first_list_row(
    cx: &mut TestAppContext,
) {
    let (view, cx, _tx) = open(cx, history(50, true));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&view, cx), Some(Selection::Wip));
    let (view, cx, _tx) = open_again(cx, history(50, false));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&view, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn the_selection_is_kept_in_view_by_the_keys(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(500, true));
    click(cx, row(0));
    for _ in 0..60 {
        cx.simulate_keystrokes("down");
    }
    cx.run_until_parked();
    assert_eq!(selection(&view, cx), Some(Selection::Commit(60)));
    let list = bounds(cx, "graph-list");
    let selected = bounds(cx, row(60));
    assert!(
        selected.top() >= list.top() && selected.bottom() <= list.bottom(),
        "{selected:?} {list:?}"
    );
    assert!(scroll_top(&view, cx) > 0.);
}

#[gpui::test]
fn rows_appended_while_scrolled_do_not_move_the_list_or_the_selection(cx: &mut TestAppContext) {
    let (view, cx, tx) = open(cx, history(300, true));
    let graph = graph(&view, cx);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_to_row(100, cx)));
    cx.run_until_parked();
    click(cx, row(102));
    let before = scroll_top(&view, cx);
    assert!(before > 3000., "{before}");
    // A second batch of the same load, from a builder that has made the first one.
    let more = history_batches(300, 300);
    for event in more {
        tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    graph.read_with(cx, |g, _| assert_eq!(g.row_count(), 600));
    assert_eq!(scroll_top(&view, cx), before);
    assert_eq!(selection(&view, cx), Some(Selection::Commit(102)));
}

/// The batches `[first, first + count)` of a history of `first + count` commits, made by a
/// builder that has already made the batch before them (so authors continue).
fn history_batches(first: u32, count: u32) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    let _ = chain_batch(&mut builder, 0, first, first + count);
    vec![LoadEvent::Commits(chain_batch(
        &mut builder,
        first,
        count,
        first + count,
    ))]
}

// ---- scrolling entry points --------------------------------------------------------------------

#[gpui::test]
fn scrolling_to_a_row_puts_it_first_in_the_list(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(2000, true));
    let graph = graph(&view, cx);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_to_row(1000, cx)));
    cx.run_until_parked();
    let list = bounds(cx, "graph-list");
    assert_eq!(bounds(cx, row(1000)).top(), list.top());
    assert!(cx.debug_bounds(row(0)).is_none());
}

#[gpui::test]
fn scrolling_by_pixels_moves_the_list_and_stops_at_both_ends(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(500, true));
    let graph = graph(&view, cx);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_by(340., cx)));
    cx.run_until_parked();
    assert_eq!(scroll_top(&view, cx), 340.);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_by(-10_000., cx)));
    cx.run_until_parked();
    assert_eq!(scroll_top(&view, cx), 0.);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_by(1.0e9, cx)));
    cx.run_until_parked();
    let list = bounds(cx, "graph-list");
    let content = 501. * 34.;
    assert_eq!(scroll_top(&view, cx), content - f(list.size.height));
}

// ---- the scrollbar -----------------------------------------------------------------------------

#[gpui::test]
fn a_list_that_fits_has_no_scrollbar_thumb(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(5, true));
    let graph = graph(&view, cx);
    graph.read_with(cx, |g, _| assert_eq!(g.scrollbar_thumb(), None));
}

#[gpui::test]
fn the_scrollbar_sits_inside_the_list_and_off_its_right_edge(cx: &mut TestAppContext) {
    let (_view, cx, _tx) = open(cx, history(2000, true));
    let track = bounds(cx, "graph-scrollbar");
    let list = bounds(cx, "graph-list");
    assert!(track.right() <= list.right() - px(2.), "{track:?} {list:?}");
    assert!(track.top() >= list.top() && track.bottom() <= list.bottom());
    assert_eq!(f(track.size.width), 10.);
}

#[gpui::test]
fn the_thumb_follows_the_scroll_position(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(20_000, true));
    let graph = graph(&view, cx);
    let at_top = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    assert_eq!(at_top.0, 0.);
    cx.update(|_, cx| graph.update(cx, |g, cx| g.scroll_by(1.0e9, cx)));
    cx.run_until_parked();
    let track = bounds(cx, "graph-scrollbar");
    let at_end = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    assert!(
        (at_end.0 + at_end.1 - f(track.size.height)).abs() < 1.,
        "{at_end:?} {track:?}"
    );
}

#[gpui::test]
fn dragging_the_thumb_scrolls_the_list(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(20_000, true));
    let graph = graph(&view, cx);
    let track = bounds(cx, "graph-scrollbar");
    let (top, len) = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    let x = track.left() + track.size.width / 2.;
    let grab = track.top() + px(top + len / 2.);
    let none = Modifiers::none();
    cx.simulate_mouse_down(point(x, grab), MouseButton::Left, none);
    cx.simulate_mouse_move(point(x, grab + px(100.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(x, grab + px(100.)), MouseButton::Left, none);
    cx.run_until_parked();
    let moved = scroll_top(&view, cx);
    let list = bounds(cx, "graph-list");
    let max = 20_001. * 34. - f(list.size.height);
    let travel = f(track.size.height) - len;
    let expected = max * 100. / travel;
    assert!((moved - expected).abs() < 1.0, "{moved} vs {expected}");
    // A move after the button went up does nothing.
    cx.simulate_mouse_move(point(x, grab + px(300.)), None, none);
    cx.run_until_parked();
    assert_eq!(scroll_top(&view, cx), moved);
}

#[gpui::test]
fn clicking_the_track_below_the_thumb_centres_the_thumb_there(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(20_000, true));
    let graph = graph(&view, cx);
    let track = bounds(cx, "graph-scrollbar");
    let (_, len) = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    let x = track.left() + track.size.width / 2.;
    let y = track.top() + track.size.height * 0.5;
    cx.simulate_click(point(x, y), Modifiers::none());
    cx.run_until_parked();
    let (top, len_now) = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    assert_eq!(len, len_now);
    let centre = top + len / 2.;
    assert!(
        (centre - f(track.size.height) * 0.5).abs() < 1.0,
        "{centre}"
    );
    // The click did not select the row under the pointer.
    assert_eq!(selection(&view, cx), None);
}

// ---- the graph column --------------------------------------------------------------------------

#[gpui::test]
fn dragging_the_edge_of_the_graph_header_resizes_the_column(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    // The default window leaves the centre 660 px, too little for six columns and a wide graph.
    cx.simulate_resize(gpui::size(px(1800.), px(900.)));
    cx.run_until_parked();
    let graph = graph(&view, cx);
    let handle = bounds(cx, "graph-column-resize");
    let header = bounds(cx, "graph-header-graph");
    assert!(
        handle.center().x >= header.right() - px(6.)
            && handle.center().x <= header.right() + px(3.)
    );
    let slot = bounds(cx, "centre-slot");
    let none = Modifiers::none();
    let from = handle.center();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(10.), px(0.)), MouseButton::Left, none);
    let target = slot.left() + px(184. + 300.);
    cx.simulate_mouse_move(point(target, from.y), MouseButton::Left, none);
    cx.simulate_mouse_up(point(target, from.y), MouseButton::Left, none);
    cx.run_until_parked();
    assert_eq!(graph.read_with(cx, |g, _| g.graph_column_width()), 300.);
    assert_eq!(f(bounds(cx, "graph-row-3-graph").size.width), 300.);
    assert_eq!(f(bounds(cx, "graph-header-graph").size.width), 300.);
}

#[gpui::test]
fn the_graph_column_stays_within_its_limits(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(50, true));
    cx.simulate_resize(gpui::size(px(1800.), px(900.)));
    cx.run_until_parked();
    let graph = graph(&view, cx);
    let slot = bounds(cx, "centre-slot");
    let none = Modifiers::none();
    let drag_to = |cx: &mut VisualTestContext, x: Pixels| {
        let handle = cx.debug_bounds("graph-column-resize").expect("the handle");
        let from = handle.center();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(5.), px(0.)), MouseButton::Left, none);
        cx.simulate_mouse_move(point(x, from.y), MouseButton::Left, none);
        cx.simulate_mouse_up(point(x, from.y), MouseButton::Left, none);
        cx.run_until_parked();
    };
    drag_to(cx, slot.left() + px(10.));
    assert_eq!(graph.read_with(cx, |g, _| g.graph_column_width()), 72.);
    drag_to(cx, slot.left() + px(184. + 5000.));
    let width = graph.read_with(cx, |g, _| g.graph_column_width());
    assert!(width <= 720., "{width}");
    let message = bounds(cx, "graph-header-message");
    assert!(
        f(message.size.width) >= 160.,
        "the message column keeps its minimum: {message:?}"
    );
}

// ---- labels and avatars --------------------------------------------------------------------------

fn branch_at(name: &str, row: u32, checked_out: bool, kind: RefKind) -> GitRef {
    GitRef {
        kind,
        name: name.into(),
        target: oid(row),
        is_checked_out: checked_out,
    }
}

#[gpui::test]
fn a_commit_that_is_not_a_merge_shows_an_avatar_on_its_node(cx: &mut TestAppContext) {
    let (_view, cx, _tx) = open(cx, history(50, true));
    let cell = bounds(cx, "graph-row-3-graph");
    let avatar = bounds(cx, "graph-row-3-avatar");
    assert_eq!(f(avatar.size.width), 26.);
    assert_eq!(f(avatar.size.height), 26.);
    assert!((f(avatar.center().x - cell.left()) - 21.).abs() <= 0.5);
    assert!((f(avatar.center().y - cell.top()) - 17.).abs() <= 0.5);
}

#[gpui::test]
fn a_merge_commit_has_a_dot_and_no_avatar(cx: &mut TestAppContext) {
    let (_view, cx, _tx) = open(cx, history_from(&[&[1, 2], &[3], &[3], &[]], true));
    assert!(cx.debug_bounds("graph-row-0-avatar").is_none());
    assert!(cx.debug_bounds("graph-row-1-avatar").is_some());
}

#[gpui::test]
fn the_author_column_has_a_small_avatar(cx: &mut TestAppContext) {
    let (_view, cx, _tx) = open(cx, history(50, true));
    // The author column exists only in the wide layout.
    cx.simulate_resize(gpui::size(px(1800.), px(900.)));
    cx.run_until_parked();
    let small = bounds(cx, "graph-row-3-author-avatar");
    assert_eq!(f(small.size.width), 18.);
}

#[gpui::test]
fn labels_are_drawn_in_the_label_column_with_the_checked_out_branch_first(cx: &mut TestAppContext) {
    let mut events = history(50, true);
    events.push(LoadEvent::RefsKnown(vec![
        branch_at("fix/a", 3, false, RefKind::LocalBranch),
        branch_at("main", 3, true, RefKind::LocalBranch),
        branch_at("v1.0", 3, false, RefKind::Tag),
    ]));
    let (_view, cx, _tx) = open(cx, events);
    let column = bounds(cx, "graph-row-3-labels");
    assert_eq!(f(column.size.width), 184.);
    let first = bounds(cx, "graph-row-3-label-0");
    let second = bounds(cx, "graph-row-3-label-1");
    let third = bounds(cx, "graph-row-3-label-2");
    assert!(first.right() <= second.left() && second.right() <= third.left());
    assert!(third.right() <= column.right());
    assert!(cx.debug_bounds("graph-row-3-more").is_none());
    assert!(
        cx.debug_bounds("graph-row-4-label-0").is_none(),
        "a row without refs has no labels"
    );
    // The checked-out branch is first (the store's order): "main" is narrower than "fix/a".
    assert!(first.size.width < second.size.width);
}

#[gpui::test]
fn labels_that_arrive_after_their_rows_appear_on_rows_already_drawn(cx: &mut TestAppContext) {
    let (_view, cx, tx) = open(cx, history(50, true));
    assert!(cx.debug_bounds("graph-row-3-label-0").is_none());
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch_at(
        "main",
        3,
        true,
        RefKind::LocalBranch,
    )]))
    .unwrap();
    cx.run_until_parked();
    assert!(cx.debug_bounds("graph-row-3-label-0").is_some());
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch_at(
        "other",
        4,
        false,
        RefKind::LocalBranch,
    )]))
    .unwrap();
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("graph-row-3-label-0").is_none(),
        "a later RefsKnown replaces the earlier"
    );
    assert!(cx.debug_bounds("graph-row-4-label-0").is_some());
}

#[gpui::test]
fn labels_that_do_not_fit_are_counted_in_a_more_chip(cx: &mut TestAppContext) {
    let mut events = history(50, true);
    let refs: Vec<GitRef> = (0..6)
        .map(|n| {
            branch_at(
                &format!("feature/branch-number-{n}"),
                3,
                n == 0,
                RefKind::LocalBranch,
            )
        })
        .collect();
    events.push(LoadEvent::RefsKnown(refs));
    let (_view, cx, _tx) = open(cx, events);
    let column = bounds(cx, "graph-row-3-labels");
    let more = bounds(cx, "graph-row-3-more");
    assert!(
        more.right() <= column.right() + px(0.5),
        "{more:?} {column:?}"
    );
    assert!(cx.debug_bounds("graph-row-3-label-0").is_some());
    assert!(cx.debug_bounds("graph-row-3-label-5").is_none());
    let mut shown = 0;
    for n in 0..6 {
        if cx
            .debug_bounds(leak(format!("graph-row-3-label-{n}")))
            .is_some()
        {
            shown += 1;
        }
    }
    assert!((1..6).contains(&shown), "{shown}");
}

// ---- the hooks ---------------------------------------------------------------------------------

fn arm(cx: &mut VisualTestContext, view: &Entity<MainView>) -> Rc<Cell<u32>> {
    let fired = Rc::new(Cell::new(0));
    let counter = fired.clone();
    let graph = graph(view, cx);
    cx.update(|_, cx| {
        graph.update(cx, |g, cx| {
            g.on_first_rows_presented(cx, move |_| counter.set(counter.get() + 1))
        })
    });
    fired
}

#[gpui::test]
fn the_first_rows_hook_fires_once_when_rows_are_already_there(cx: &mut TestAppContext) {
    let (view, cx, tx) = open(cx, history(50, true));
    let fired = arm(cx, &view);
    cx.run_until_parked();
    assert_eq!(fired.get(), 1);
    for event in history_batches(50, 50) {
        tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    assert_eq!(fired.get(), 1, "once");
}

#[gpui::test]
fn the_first_rows_hook_waits_for_the_first_commit_row(cx: &mut TestAppContext) {
    let (view, cx, tx) = open(cx, vec![LoadEvent::Opened(info(true, CommitGraph::Single))]);
    let fired = arm(cx, &view);
    cx.run_until_parked();
    assert_eq!(
        fired.get(),
        0,
        "the work-tree row alone is not a commit row"
    );
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 20, 20)))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(fired.get(), 1);
}

// These tests deliver the frame themselves and nothing reaches a screen (the same limit as the
// tests of `on_first_frame_presented`): they prove the order, that arming
// after the window's open has run makes the window draw again and runs the callback once, after
// that draw has finished. That the frame was really presented can only be seen on a real screen.
#[gpui::test]
fn arming_right_after_the_open_runs_the_hook_once_after_the_next_draw(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    for event in history(10, true) {
        tx.unbounded_send(event).unwrap();
    }
    let runs = Rc::new(Cell::new(0));
    let window_free = Rc::new(Cell::new(false));
    let (counter, free) = (runs.clone(), window_free.clone());
    let window = open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("x")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    cx.update(|cx| {
        let graph = window
            .update(cx, |main, _, _| main.graph().unwrap())
            .unwrap();
        graph.update(cx, |graph, cx| {
            graph.on_first_rows_presented(cx, move |cx| {
                counter.set(counter.get() + 1);
                free.set(window.update(cx, |_, _, _| ()).is_ok());
            })
        });
    });
    assert!(cx.run_frame(), "arming asks for a frame");
    assert_eq!(
        runs.get(),
        1,
        "the rows were already there: one more draw runs it"
    );
    assert!(
        window_free.get(),
        "it ran after the draw, when the window can be updated again"
    );
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(runs.get(), 1, "later frames do not run it again");
    drop(tx);
}

/// The application's own path: the bench arms the hook from `opened`, inside the open's task,
/// right after the window's first draw (`launch` passes its wiring there).
#[gpui::test]
fn arming_from_the_wiring_inside_the_open_runs_the_hook_once_after_the_next_draw(
    cx: &mut TestAppContext,
) {
    cx.update(gitmedussa::bind_graph_keys);
    // The application's window reads the work tree and watches the folder, so it gets a real
    // repository; the history comes from an injected load, so its rows are there at the open.
    cx.executor().allow_parking();
    let folder =
        std::env::temp_dir().join(format!("gitmedussa-arm-in-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    gitmedussa_testrepo::make_small_repo(&folder, 3, 1).expect("a repository");
    let (tx, session) = Session::injected();
    for event in history(10, true) {
        tx.unbounded_send(event).unwrap();
    }
    let runs = Rc::new(Cell::new(0));
    let window_free = Rc::new(Cell::new(false));
    let (counter, free) = (runs.clone(), window_free.clone());
    let window = open_now(cx, |cx| {
        gitmedussa::open_main_window_with_options(
            StartState::Repository(folder.clone()),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            |_, _| {},
            move |window, cx| {
                let graph = window
                    .update(cx, |main, _, _| main.graph().unwrap())
                    .unwrap();
                graph.update(cx, |graph, cx| {
                    graph.on_first_rows_presented(cx, move |cx| {
                        counter.set(counter.get() + 1);
                        free.set(window.update(cx, |_, _, _| ()).is_ok());
                    })
                });
            },
            cx,
        )
    });
    assert!(cx.run_frame(), "the wiring asked for a frame");
    assert_eq!(
        runs.get(),
        1,
        "the rows were there at the open: the draw the wiring asked for runs it"
    );
    assert!(
        window_free.get(),
        "it ran after that draw, when the window can be updated again"
    );
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(runs.get(), 1, "later frames do not run it again");
    drop(tx);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&folder);
}

// ---- the scrollbar while it is dragged ---------------------------------------------------------

/// How many quads of the row hover tint (the text colour at 4 %) are painted.
fn hover_tints(cx: &mut VisualTestContext) -> usize {
    let tint = Hsla::from(gpui::rgb(0xe6e8ec)).opacity(0.04);
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid() == Some(tint))
            .count()
    })
}

#[gpui::test]
fn rows_under_the_pointer_do_not_react_while_the_thumb_is_dragged(cx: &mut TestAppContext) {
    let (view, cx, _tx) = open(cx, history(20_000, true));
    let graph = graph(&view, cx);
    let track = bounds(cx, "graph-scrollbar");
    let (top, len) = graph
        .read_with(cx, |g, _| g.scrollbar_thumb())
        .expect("a thumb");
    let none = Modifiers::none();
    let list = bounds(cx, "graph-list");
    let over_rows = point(list.left() + px(300.), list.top() + px(100.));
    // Without a drag the row under the pointer takes its hover tint.
    cx.simulate_mouse_move(over_rows, None, none);
    cx.run_until_parked();
    assert!(hover_tints(cx) > 0, "the control: a hovered row is tinted");
    // Holding the thumb, the pointer leaves the track over the rows: they stay as they were.
    let x = track.left() + track.size.width / 2.;
    let grab = point(x, track.top() + px(top + len / 2.));
    cx.simulate_mouse_move(grab, None, none);
    cx.simulate_mouse_down(grab, MouseButton::Left, none);
    cx.simulate_mouse_move(over_rows, MouseButton::Left, none);
    cx.simulate_mouse_move(over_rows + point(px(0.), px(2.)), MouseButton::Left, none);
    cx.run_until_parked();
    assert_eq!(hover_tints(cx), 0, "no row is hovered during the drag");
    cx.simulate_mouse_up(over_rows, MouseButton::Left, none);
    cx.simulate_mouse_move(over_rows + point(px(0.), px(40.)), None, none);
    cx.run_until_parked();
    assert!(
        hover_tints(cx) > 0,
        "rows react again after the button is up"
    );
}
