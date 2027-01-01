//! The search box of the window: the toolbar's "Search commits", its keys, its focus and the count
//! beside it. On GPUI's test platform. Which rows are marked and how stepping picks them is in
//! `search_graph.rs`.

mod common;
#[path = "common/visual.rs"]
mod visual;

mod diff_common;

use crate::visual::VisualTestContext;
use common::*;
use diff_common::{document, hunks, numbered};
use gitmedussa::{
    DiffView, GraphView, MainView, RowMark, Selection, Session, StartState, TextInput,
    bind_diff_keys, bind_graph_keys, bind_main_keys, bind_text_input_keys,
    open_main_window_with_loader,
};
use gpui::{AppContext, Entity, Focusable, Modifiers, TestAppContext, Window};
use std::path::PathBuf;
use std::rc::Rc;

const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};

struct Shown {
    view: Entity<MainView>,
    input: Entity<TextInput>,
}

fn open(
    cx: &mut TestAppContext,
    start: StartState,
    session: Option<Session>,
) -> (Shown, &mut VisualTestContext) {
    cx.update(|cx| {
        bind_graph_keys(cx);
        bind_diff_keys(cx);
        bind_text_input_keys(cx);
        bind_main_keys(cx);
    });
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(start, session, Rc::new(|_, _| Session::injected().1), cx)
    });
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let input = view.read_with(cx, |m, _| m.search_input());
    (Shown { view, input }, cx)
}

fn repository(
    cx: &mut TestAppContext,
    events: Vec<gitmedussa_core::LoadEvent<gitmedussa_core::CommitBatch>>,
) -> (Shown, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    std::mem::forget(tx);
    open(
        cx,
        StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
        Some(session),
    )
}

fn graph(shown: &Shown, cx: &mut VisualTestContext) -> Entity<GraphView> {
    shown.view.read_with(cx, |m, _| m.graph().expect("a graph"))
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..400 {
        cx.run_until_parked();
        if cx.update(|window, app| window.run_next_frame_callbacks(app)) == 0 {
            return;
        }
    }
    panic!("the window keeps asking for frames");
}

fn box_focused(shown: &Shown, cx: &mut VisualTestContext) -> bool {
    let handle = shown.input.read_with(cx, |i, cx| i.focus_handle(cx));
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn graph_focused(shown: &Shown, cx: &mut VisualTestContext) -> bool {
    let graph = graph(shown, cx);
    let handle = graph.read_with(cx, |g, cx| g.focus_handle(cx));
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn type_in_box(shown: &Shown, text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(FIND);
    assert!(box_focused(shown, cx), "{FIND} puts the caret in the box");
    cx.simulate_input(text);
    settle(cx);
}

fn selection(shown: &Shown, cx: &mut VisualTestContext) -> Option<Selection> {
    graph(shown, cx).read_with(cx, |g, _| g.selection())
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

// ---- the box -----------------------------------------------------------------------------------

#[gpui::test]
fn the_box_is_a_live_input_with_a_repository_open(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    assert!(present(cx, "toolbar-search"));
    assert_eq!(
        shown
            .input
            .read_with(cx, |i, _| i.placeholder_text().to_string()),
        "Search commits"
    );
    assert!(shown.input.read_with(cx, |i, _| i.has_icon()));
    // Clicking in it gives it the keyboard.
    let at = cx.debug_bounds("toolbar-search").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert!(box_focused(&shown, cx));
}

#[gpui::test]
fn without_a_repository_the_box_stays_a_dimmed_label_that_takes_nothing(cx: &mut TestAppContext) {
    let (shown, cx) = open(cx, StartState::Welcome, None);
    assert!(present(cx, "toolbar-search"), "drawn, as before");
    let at = cx.debug_bounds("toolbar-search").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert!(!box_focused(&shown, cx));
    cx.simulate_keystrokes(FIND);
    assert!(!box_focused(&shown, cx), "{FIND} has nothing to search");
}

#[gpui::test]
fn the_find_key_puts_the_caret_in_the_box_from_the_graph(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    let g = graph(&shown, cx);
    cx.update(|window, app| g.update(app, |g, cx| g.select_commit_row(3, window, cx)));
    cx.run_until_parked();
    assert!(graph_focused(&shown, cx));
    cx.simulate_keystrokes(FIND);
    assert!(box_focused(&shown, cx));
    assert!(!graph_focused(&shown, cx));
}

#[gpui::test]
fn typing_marks_the_graph_and_shows_the_count(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    assert!(!present(cx, "toolbar-search-count"));
    type_in_box(&shown, "number 1", cx);
    let g = graph(&shown, cx);
    assert_eq!(
        g.read_with(cx, |g, _| g.search_query().to_string()),
        "number 1"
    );
    let marks = g.read_with(cx, |g, _| g.search_marks());
    assert!(marks.contains(&(10, RowMark::Match)));
    assert!(marks.contains(&(5, RowMark::Dim)));
    assert!(present(cx, "toolbar-search-count"), "the count is shown");
    assert_eq!(
        g.update(cx, |g, _| g.search_count_text()).as_deref(),
        Some("11 matches")
    );
    assert_eq!(selection(&shown, cx), None, "typing does not jump");
}

#[gpui::test]
fn enter_and_shift_enter_step_through_the_matches_and_the_box_keeps_the_keyboard(
    cx: &mut TestAppContext,
) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx); // 2 and 20..=29
    cx.simulate_keystrokes("enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)));
    assert!(box_focused(&shown, cx), "focus stays in the box");
    cx.simulate_keystrokes("enter enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(21)));
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(20)));
    cx.simulate_keystrokes("shift-enter shift-enter");
    assert_eq!(
        selection(&shown, cx),
        Some(Selection::Commit(29)),
        "back round"
    );
    assert!(box_focused(&shown, cx));
    let g = graph(&shown, cx);
    assert_eq!(
        g.update(cx, |g, _| g.search_count_text()).as_deref(),
        Some("11 of 11")
    );
}

#[gpui::test]
fn escape_clears_the_box_then_gives_the_keyboard_back_to_the_graph(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 1", cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(shown.input.read_with(cx, |i, _| i.text().to_string()), "");
    let g = graph(&shown, cx);
    assert!(
        !g.read_with(cx, |g, _| g.search_active()),
        "the search ended"
    );
    assert!(box_focused(&shown, cx), "the first Escape only clears");
    assert!(
        g.read_with(cx, |g, _| g.search_marks())
            .iter()
            .all(|(_, m)| *m == RowMark::Plain)
    );
    assert!(!present(cx, "toolbar-search-count"));
    cx.simulate_keystrokes("escape");
    assert!(!box_focused(&shown, cx));
    assert!(graph_focused(&shown, cx));
}

#[gpui::test]
fn the_box_shows_the_query_of_the_graph_of_the_page_shown(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    let g = graph(&shown, cx);
    // A query set from outside (the command palette, a bench mode) shows in the box.
    g.update(cx, |g, cx| {
        g.set_search_query("grace", cx);
    });
    settle(cx);
    assert_eq!(
        shown.input.read_with(cx, |i, _| i.text().to_string()),
        "grace"
    );
    // Closing the repository empties the box; it is a different page's box after that.
    shown.view.update(cx, |m, cx| m.close_repository(cx));
    settle(cx);
    assert_eq!(shown.input.read_with(cx, |i, _| i.text().to_string()), "");
    assert!(!present(cx, "toolbar-search-count"));
}

#[gpui::test]
fn a_repository_opened_after_closing_one_starts_with_an_empty_search(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 1", cx);
    shown.view.update(cx, |m, cx| m.close_repository(cx));
    settle(cx);
    shown.view.update(cx, |m, cx| {
        m.open_repository(PathBuf::from("projects").join("other"), cx)
    });
    settle(cx);
    assert_eq!(shown.input.read_with(cx, |i, _| i.text().to_string()), "");
    if let Some(g) = shown.view.read_with(cx, |m, _| m.graph()) {
        assert!(!g.read_with(cx, |g, _| g.search_active()));
    }
}

#[gpui::test]
fn a_long_text_is_cut_by_the_box_and_the_search_goes_on(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, &"x".repeat(400), cx);
    assert_eq!(shown.input.read_with(cx, |i, _| i.text().len()), 256);
    let g = graph(&shown, cx);
    assert_eq!(g.read_with(cx, |g, _| g.search_match_count()), 0);
}

#[gpui::test]
fn the_find_key_is_listed_for_the_command_palette(cx: &mut TestAppContext) {
    let _ = cx;
    assert_eq!(gitmedussa::FOCUS_SEARCH_KEY, FIND);
}

// ---- review: focus with a diff open, frames at rest, a query from code --------------------------

/// Draws the window once, as the platform does when it asks for a frame.
fn draw_once(cx: &mut VisualTestContext) {
    cx.update(|window, app| {
        window.draw(app);
    });
    cx.run_until_parked();
}

fn diff_focused(diff: &Entity<DiffView>, cx: &mut VisualTestContext) -> bool {
    let handle = diff.read_with(cx, |d, cx| d.focus_handle(cx));
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn show_diff(shown: &Shown, cx: &mut VisualTestContext) -> Entity<DiffView> {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    let diff = shown.view.update_in(cx, |main, window, cx| {
        let choices = main.diff_choices();
        let view = cx.new(|cx| DiffView::new(choices, cx));
        view.update(cx, |view, cx| {
            view.set_document(document(&old, &new, hunks()), cx)
        });
        main.set_diff(view.clone(), window, cx);
        view
    });
    cx.run_until_parked();
    diff
}

#[gpui::test]
fn enter_keeps_the_keyboard_in_the_box_when_the_selection_closes_a_diff(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    let diff = show_diff(&shown, cx);
    assert!(diff_focused(&diff, cx), "the diff has the keyboard first");
    type_in_box(&shown, "number 2", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)));
    assert!(
        !shown.view.read_with(cx, |m, _| m.has_diff()),
        "the new selection closed the diff"
    );
    assert!(box_focused(&shown, cx), "the box keeps the keyboard");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        selection(&shown, cx),
        Some(Selection::Commit(20)),
        "the second Enter still reaches the box"
    );
    assert!(box_focused(&shown, cx));
}

#[gpui::test]
fn the_find_key_works_while_the_diff_has_the_keyboard_and_escape_twice_goes_to_the_graph(
    cx: &mut TestAppContext,
) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    let diff = show_diff(&shown, cx);
    type_in_box(&shown, "number 2", cx);
    assert!(!diff_focused(&diff, cx));
    cx.simulate_keystrokes("escape");
    assert!(box_focused(&shown, cx), "the first Escape only clears");
    cx.simulate_keystrokes("escape");
    assert!(
        graph_focused(&shown, cx),
        "the second Escape gives the graph the keyboard"
    );
    assert!(!box_focused(&shown, cx));
}

#[gpui::test]
fn a_quiet_window_asks_for_no_frame_with_no_query_and_after_a_search_has_caught_up(
    cx: &mut TestAppContext,
) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    settle(cx);
    draw_once(cx);
    assert_eq!(
        cx.update(|window, app| window.run_next_frame_callbacks(app)),
        0,
        "no query: a draw asks for no next frame"
    );
    type_in_box(&shown, "number 1", cx);
    draw_once(cx);
    assert_eq!(
        cx.update(|window, app| window.run_next_frame_callbacks(app)),
        0,
        "caught up: a draw asks for no next frame"
    );
}

#[gpui::test]
fn at_the_smallest_window_the_box_and_its_count_stay_inside_the_toolbar(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    cx.simulate_resize(gpui::size(gpui::px(1000.), gpui::px(600.)));
    type_in_box(&shown, "number 1", cx);
    cx.simulate_keystrokes("enter");
    settle(cx);
    let count = cx.debug_bounds("toolbar-search-count").expect("a count");
    let search = cx.debug_bounds("toolbar-search").expect("the box");
    let toolbar = cx.debug_bounds("toolbar").expect("the toolbar");
    assert!(
        search.right() <= toolbar.right(),
        "the box is not pushed off: {search:?}"
    );
    assert!(count.left() >= toolbar.left() && count.right() <= search.left());
}
