//! The search box of the window: the toolbar's "Search commits", its keys, its focus and the count
//! beside it. On GPUI's test platform. Which rows are marked and how stepping picks them is in
//! `search_graph.rs`.

mod common;

use common::*;
use gitmedussa::{
    bind_graph_keys, bind_main_keys, bind_text_input_keys, open_main_window_with_loader, GraphView,
    MainView, RowMark, Selection, Session, StartState, TextInput,
};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, Window};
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
        if cx.update(|window, app| window.simulate_next_frame(app)) == 0 {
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
    assert!(g
        .read_with(cx, |g, _| g.search_marks())
        .iter()
        .all(|(_, m)| *m == RowMark::Plain));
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
