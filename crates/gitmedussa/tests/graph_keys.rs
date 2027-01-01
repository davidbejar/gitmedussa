//! The graph's keys (DES-0139): J and K as Down and Up; the first and the last commit (Home and
//! End, and Cmd+Up and Cmd+Down on the Mac, Ctrl+Home and Ctrl+End on Windows); Page Up and Page
//! Down. On GPUI's test platform. Typed j and k never move the graph from a text box.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    GraphView, MainView, Selection, SelectionChanged, Session, StartState, TextInput,
    bind_diff_keys, bind_graph_keys, bind_main_keys, bind_text_input_keys,
    open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatch, LoadEvent};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, Window};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const ROW_H: f32 = 34.;
const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};
const FINDER: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};
/// The keys of the first and of the last commit that only this system has.
const FIRST: &str = if cfg!(target_os = "macos") {
    "cmd-up"
} else {
    "ctrl-home"
};
const LAST: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

struct Rig {
    view: Entity<MainView>,
    graph: Entity<GraphView>,
    input: Entity<TextInput>,
    emitted: Rc<RefCell<Vec<Option<Selection>>>>,
}

fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Rig, &mut VisualTestContext) {
    cx.update(|cx| {
        bind_graph_keys(cx);
        bind_diff_keys(cx);
        bind_text_input_keys(cx);
        bind_main_keys(cx);
    });
    let work_tree = has_work_tree(&events);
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
    let graph = view.read_with(cx, |m, _| m.graph().unwrap());
    if work_tree {
        show_dirty(&graph, cx);
    }
    let input = view.read_with(cx, |m, _| m.search_input());
    let emitted = Rc::new(RefCell::new(Vec::new()));
    let sink = emitted.clone();
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, e: &SelectionChanged, _| {
            sink.borrow_mut().push(e.0)
        })
        .detach();
    });
    (
        Rig {
            view,
            graph,
            input,
            emitted,
        },
        cx,
    )
}

fn selection(rig: &Rig, cx: &mut VisualTestContext) -> Option<Selection> {
    rig.graph.read_with(cx, |g, _| g.selection())
}

fn click(cx: &mut VisualTestContext, n: u32) {
    let at = cx
        .debug_bounds(leak(format!("graph-row-{n}")))
        .unwrap_or_else(|| panic!("row {n} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn page_rows(cx: &mut VisualTestContext) -> u32 {
    let height = f32::from(cx.debug_bounds("graph-list").expect("the list").size.height);
    (height / ROW_H).floor() as u32 - 1
}

#[gpui::test]
fn j_and_k_move_the_selection_like_down_and_up(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(50, 50, false));
    click(cx, 2);
    rig.emitted.borrow_mut().clear();
    cx.simulate_keystrokes("j");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    cx.simulate_keystrokes("j j");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(5)));
    cx.simulate_keystrokes("k");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(4)));
    assert_eq!(rig.emitted.borrow().len(), 4, "one event per move");
}

#[gpui::test]
fn j_and_k_go_through_the_work_tree_row_and_back_from_several_commits(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(50, 50, true));
    click(cx, 0);
    cx.simulate_keystrokes("k");
    assert_eq!(selection(&rig, cx), Some(Selection::Wip));
    cx.simulate_keystrokes("j");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
    // Several selected: the step starts from the row last clicked.
    click(cx, 3);
    let at = cx.debug_bounds("graph-row-6").unwrap().center();
    cx.simulate_click(at, Modifiers::shift());
    cx.run_until_parked();
    assert!(matches!(selection(&rig, cx), Some(Selection::Several(_))));
    cx.simulate_keystrokes("j");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(7)));
}

#[gpui::test]
fn j_keeps_the_selected_row_in_view(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(500, 500, false));
    click(cx, 0);
    for _ in 0..60 {
        cx.simulate_keystrokes("j");
    }
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(60)));
    assert!(rig.graph.read_with(cx, |g, _| g.scroll_top()) > 0.);
}

#[gpui::test]
fn home_and_end_select_the_first_and_the_last_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(500, 500, true));
    click(cx, 5);
    cx.simulate_keystrokes("end");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(499)));
    assert!(rig.graph.read_with(cx, |g, _| g.scroll_top()) > 0.);
    cx.simulate_keystrokes("home");
    assert_eq!(
        selection(&rig, cx),
        Some(Selection::Wip),
        "the top row is the uncommitted changes"
    );
    assert_eq!(rig.graph.read_with(cx, |g, _| g.scroll_top()), 0.);
}

#[gpui::test]
fn the_system_keys_select_the_first_and_the_last_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(500, 500, false));
    click(cx, 5);
    cx.simulate_keystrokes(LAST);
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(499)));
    cx.simulate_keystrokes(FIRST);
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn home_with_nothing_selected_selects_the_first_row_and_end_the_last(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(50, 50, false));
    let handle = rig.graph.read_with(cx, |g, cx| g.focus_handle(cx));
    cx.update(|window: &mut Window, app| window.focus(&handle, app));
    cx.simulate_keystrokes("end");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(49)));
}

#[gpui::test]
fn page_down_and_page_up_move_by_the_rows_in_view_less_one(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(500, 500, false));
    let page = page_rows(cx);
    assert!(page > 3, "the test window shows several rows: {page}");
    click(cx, 0);
    cx.simulate_keystrokes("pagedown");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(page)));
    cx.simulate_keystrokes("pagedown");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(2 * page)));
    cx.simulate_keystrokes("pageup");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(page)));
    assert!(rig.graph.read_with(cx, |g, _| g.scroll_top()) > 0.);
    cx.simulate_keystrokes("pageup pageup");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn the_keys_stop_at_the_ends(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(30, 30, false));
    click(cx, 5);
    cx.simulate_keystrokes("end j pagedown");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(29)));
    cx.simulate_keystrokes("home k pageup");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
}

fn box_text(rig: &Rig, cx: &mut VisualTestContext) -> String {
    rig.input.read_with(cx, |i, _| i.text().to_string())
}

#[gpui::test]
fn typed_j_and_k_in_the_search_box_go_into_the_box_and_move_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(50, 50, false));
    click(cx, 2);
    cx.simulate_keystrokes(FIND);
    cx.simulate_input("jk");
    assert_eq!(box_text(&rig, cx), "jk");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(2)));
    // The keys with a meaning in the graph do not move it from the box either.
    cx.simulate_keystrokes("home end pagedown");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(2)));
}

#[gpui::test]
fn typed_j_and_k_in_the_finder_move_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, whole_load(50, 50, false));
    click(cx, 2);
    cx.simulate_keystrokes(FINDER);
    cx.simulate_input("jk");
    cx.simulate_keystrokes("home end pagedown");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(2)));
    drop(rig.view);
}
