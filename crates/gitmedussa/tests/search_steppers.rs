//! The two arrows at the right end of the search box (previous and next match), and the short form
//! of the count in a narrow window. On GPUI's test platform. Stepping itself (which row is next)
//! is in `search_graph.rs`; the box, its keys and its focus are in `search_window.rs`.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    bind_diff_keys, bind_graph_keys, bind_main_keys, bind_text_input_keys,
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState, TextInput,
    STEPPER_W,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, Window};
use std::path::PathBuf;
use std::rc::Rc;

const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};
const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};
const UP: &str = "toolbar-search-input-up";
const DOWN: &str = "toolbar-search-input-down";
const FIELD: &str = "toolbar-search-input";

struct Shown {
    view: Entity<MainView>,
    input: Entity<TextInput>,
}

fn repository(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<gitmedussa_core::CommitBatch>>,
) -> (Shown, &mut VisualTestContext) {
    cx.update(|cx| {
        bind_graph_keys(cx);
        bind_diff_keys(cx);
        bind_text_input_keys(cx);
        bind_main_keys(cx);
    });
    let (tx, session) = Session::injected();
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    std::mem::forget(tx);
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
    let input = view.read_with(cx, |m, _| m.search_input());
    (Shown { view, input }, cx)
}

fn graph(shown: &Shown, cx: &mut VisualTestContext) -> Entity<GraphView> {
    shown.view.read_with(cx, |m, _| m.graph().expect("a graph"))
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..400 {
        cx.run_until_parked();
        if cx.update(|window, app| window.run_next_frame_callbacks(app)) == 0 {
            draw_once(cx);
            return;
        }
    }
    panic!("the window keeps asking for frames");
}

fn draw_once(cx: &mut VisualTestContext) {
    cx.update(|window, app| {
        window.draw(app);
    });
    cx.run_until_parked();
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

fn focus_graph(shown: &Shown, cx: &mut VisualTestContext) {
    let graph = graph(shown, cx);
    let handle = graph.read_with(cx, |g, cx| g.focus_handle(cx));
    cx.update(|window: &mut Window, app| window.focus(&handle, app));
    settle(cx);
}

fn type_in_box(shown: &Shown, text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(FIND);
    assert!(box_focused(shown, cx), "{FIND} puts the caret in the box");
    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input(text);
    settle(cx);
}

fn selection(shown: &Shown, cx: &mut VisualTestContext) -> Option<Selection> {
    graph(shown, cx).read_with(cx, |g, _| g.selection())
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

fn text(shown: &Shown, cx: &mut VisualTestContext) -> String {
    shown.input.read_with(cx, |i, _| i.text().to_string())
}

fn resize(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(600.)));
    settle(cx);
}

fn shown_count(shown: &Shown, cx: &mut VisualTestContext) -> Option<String> {
    shown
        .view
        .read_with(cx, |m, _| m.search_count_shown().map(|c| c.to_string()))
}

// ---- when the arrows are there -----------------------------------------------------------------

#[gpui::test]
fn the_arrows_are_there_only_while_there_are_matches(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    settle(cx);
    assert!(!present(cx, UP) && !present(cx, DOWN), "no query");
    type_in_box(&shown, "number 2", cx);
    assert!(present(cx, UP) && present(cx, DOWN), "matches");
    type_in_box(&shown, "no such text", cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("No matches"));
    assert!(!present(cx, UP) && !present(cx, DOWN), "no matches");
    type_in_box(&shown, "number 2", cx);
    assert!(present(cx, UP) && present(cx, DOWN));
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(text(&shown, cx), "");
    assert!(
        !present(cx, UP) && !present(cx, DOWN),
        "the query is cleared"
    );
    assert_eq!(shown.input.read_with(cx, |i, _| i.steppers_look()), None);
}

// ---- what a click does ---------------------------------------------------------------------------

#[gpui::test]
fn down_and_up_step_as_enter_and_shift_enter_do(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx); // 2 and 20..=29
    assert_eq!(selection(&shown, cx), None);
    click(DOWN, cx);
    assert_eq!(
        selection(&shown, cx),
        Some(Selection::Commit(2)),
        "the first"
    );
    click(DOWN, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(20)));
    click(UP, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)));
    click(UP, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(29)), "round");
    click(DOWN, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)), "round");
    // The keys go on from where the clicks left off.
    cx.simulate_keystrokes("enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(20)));
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)));
}

#[gpui::test]
fn up_with_nothing_selected_goes_to_the_last_match(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx);
    click(UP, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(29)));
}

// ---- the keyboard and the caret -----------------------------------------------------------------

#[gpui::test]
fn a_click_on_an_arrow_leaves_the_keyboard_in_the_box_and_the_caret_where_it_was(
    cx: &mut TestAppContext,
) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx);
    cx.simulate_keystrokes("home"); // the caret at the start, nothing selected
    for selector in [DOWN, UP] {
        click(selector, cx);
        assert!(box_focused(&shown, cx), "{selector}: the keyboard stays");
        assert_eq!(text(&shown, cx), "number 2");
        assert_eq!(shown.input.read_with(cx, |i, _| i.selected_text().len()), 0);
    }
    cx.simulate_input("X");
    assert_eq!(text(&shown, cx), "Xnumber 2", "the caret did not move");
}

#[gpui::test]
fn a_click_with_the_keyboard_elsewhere_steps_and_leaves_it_there(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx);
    focus_graph(&shown, cx);
    assert!(graph_focused(&shown, cx));
    click(DOWN, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(2)));
    assert!(
        !box_focused(&shown, cx),
        "a click does not take the keyboard"
    );
    assert!(graph_focused(&shown, cx));
    assert_eq!(text(&shown, cx), "number 2");
}

// ---- the look ------------------------------------------------------------------------------------

#[gpui::test]
fn the_down_arrow_takes_the_accent_while_the_box_has_the_keyboard(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx);
    let look = |cx: &mut VisualTestContext| {
        shown
            .view
            .read_with(cx, |m, cx| m.search_steppers_look(cx))
            .expect("the arrows are drawn")
    };
    assert!(look(cx).down_accent);
    assert!(!look(cx).dimmed);
    focus_graph(&shown, cx);
    assert!(!look(cx).down_accent, "the keyboard is elsewhere");
    cx.simulate_keystrokes(FIND);
    settle(cx);
    assert!(look(cx).down_accent, "and back");
}

#[gpui::test]
fn while_the_rows_are_frozen_the_arrows_are_dimmed_and_do_nothing(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 3", cx); // row 3 only
    click(DOWN, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(3)));
    // A new load whose rows have not reached the screen: the view stays frozen on the old ones.
    let (tx, fresh) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(false, CommitGraph::Single)))
        .unwrap();
    let g = graph(&shown, cx);
    g.update(cx, |g, cx| g.rebuild(fresh, cx));
    settle(cx);
    assert!(g.read_with(cx, |g, _| g.is_frozen()));
    let look = shown
        .view
        .read_with(cx, |m, cx| m.search_steppers_look(cx))
        .expect("the arrows are still drawn");
    assert!(look.dimmed);
    assert!(!look.down_accent);
    let caret_text = text(&shown, cx);
    let frozen_selection = selection(&shown, cx);
    for selector in [DOWN, UP] {
        click(selector, cx);
        assert_eq!(selection(&shown, cx), frozen_selection);
        assert_eq!(text(&shown, cx), caret_text);
        assert!(box_focused(&shown, cx));
    }
    // The rows arrive and the arrows work again.
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 35, 35)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: 35,
        stashes_unresolved: false,
    })
    .unwrap();
    settle(cx);
    let look = shown
        .view
        .read_with(cx, |m, cx| m.search_steppers_look(cx))
        .expect("drawn");
    assert!(!look.dimmed);
    click(DOWN, cx);
    assert_eq!(selection(&shown, cx), Some(Selection::Commit(30)));
}

// ---- the room of the text ------------------------------------------------------------------------

#[gpui::test]
fn the_text_of_the_box_does_not_run_under_the_arrows(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    resize(1000., cx);
    type_in_box(&shown, "no such text", cx);
    let field = cx.debug_bounds(FIELD).expect("the box");
    let plain = shown
        .input
        .read_with(cx, |i, _| i.text_bounds())
        .expect("the text was laid out");
    assert!(
        field.right() - plain.right() < gpui::px(2. * STEPPER_W),
        "without arrows the old padding: {field:?} {plain:?}"
    );
    type_in_box(&shown, "number 1", cx);
    let field = cx.debug_bounds(FIELD).expect("the box");
    let text = shown
        .input
        .read_with(cx, |i, _| i.text_bounds())
        .expect("the text was laid out");
    let up = cx.debug_bounds(UP).expect("up");
    let down = cx.debug_bounds(DOWN).expect("down");
    assert!(text.right() <= up.left(), "{text:?} under {up:?}");
    assert!(
        field.right() - text.right() >= gpui::px(2. * STEPPER_W),
        "the arrows' width is reserved: {field:?} {text:?}"
    );
    assert!(up.right() <= down.left() + gpui::px(0.5));
    assert!(down.right() <= field.right() && up.left() >= field.left());
    assert_eq!(up.size.width, gpui::px(STEPPER_W));
    assert_eq!(down.size.width, gpui::px(STEPPER_W));
    // The text still has room to read.
    assert!(text.size.width > gpui::px(10.), "room: {text:?}");
}

// ---- the short count -----------------------------------------------------------------------------

#[gpui::test]
fn in_a_narrow_window_the_count_takes_its_short_form(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    resize(1000., cx);
    type_in_box(&shown, "number 1", cx); // 1 and 10..=19
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("0/11"));
    click(DOWN, cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("1/11"));
    type_in_box(&shown, "no such text", cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("No matches"));
}

#[gpui::test]
fn in_a_wide_window_the_count_keeps_its_texts(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    resize(1700., cx);
    type_in_box(&shown, "number 1", cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("11 matches"));
    click(DOWN, cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("1 of 11"));
    type_in_box(&shown, "no such text", cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("No matches"));
}

#[gpui::test]
fn the_count_changes_form_where_the_graph_changes_layout(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 1", cx);
    // The default panels are 210 and 330 wide: the centre is 734 wide, the least the wide layout
    // takes, in a window 1274 wide.
    resize(1274., cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("11 matches"));
    resize(1273., cx);
    assert_eq!(shown_count(&shown, cx).as_deref(), Some("0/11"));
    resize(1274., cx);
    assert_eq!(
        shown_count(&shown, cx).as_deref(),
        Some("11 matches"),
        "and back"
    );
}

// Quiet when nothing searches.
#[gpui::test]
fn a_quiet_window_with_the_arrows_asks_for_no_frame(cx: &mut TestAppContext) {
    let (shown, cx) = repository(cx, whole_load(30, 30, false));
    type_in_box(&shown, "number 2", cx);
    assert!(present(cx, DOWN));
    draw_once(cx);
    assert_eq!(
        cx.update(|window, app| window.run_next_frame_callbacks(app)),
        0,
        "the arrows ask for no next frame"
    );
}
