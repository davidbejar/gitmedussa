//! The keys of the file list of the commit details (DES-0141): Up, Down, J and K move between the
//! files, Enter opens a file, the open diff follows, the list keeps the keys, Right or Tab hands
//! them to the diff, Left hands them back, and Escape and Left leave the list for the graph.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gpui::{TestAppContext, Window};

fn list_has_keys(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    let handle = rig.panel.read_with(cx, |p, _| p.files_focus().clone());
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn diff_has_keys(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    let view = rig.diff(cx).expect("a diff");
    let handle = view.read_with(cx, gpui::Focusable::focus_handle);
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn graph_has_keys(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    let handle = rig.graph.read_with(cx, gpui::Focusable::focus_handle);
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn give_list_the_keys(rig: &Rig, cx: &mut VisualTestContext) {
    let handle = rig.panel.read_with(cx, |p, _| p.files_focus().clone());
    cx.update(|window: &mut Window, app| window.focus(&handle, app));
    cx.run_until_parked();
}

fn path_asked_last(rig: &Rig) -> Vec<u8> {
    rig.log().last_file().1.path.to_vec()
}

#[gpui::test]
fn a_click_on_a_file_opens_its_diff_and_the_list_keeps_the_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    assert!(rig.has_diff(cx));
    assert!(list_has_keys(&rig, cx));
    assert!(!diff_has_keys(&rig, cx));
}

#[gpui::test]
fn with_a_diff_open_the_arrows_and_j_and_k_move_between_files_and_the_diff_follows(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    assert_eq!(rig.log().file_count(), 1);
    cx.simulate_keystrokes("down");
    assert_eq!(rig.selected_file(cx), Some(1));
    assert_eq!(rig.log().file_count(), 2);
    assert_eq!(path_asked_last(&rig), b"src/new.rs");
    cx.simulate_keystrokes("up");
    assert_eq!(rig.selected_file(cx), Some(0));
    assert_eq!(path_asked_last(&rig), b"src/lib.rs");
    cx.simulate_keystrokes("j");
    assert_eq!(rig.selected_file(cx), Some(1));
    cx.simulate_keystrokes("k");
    assert_eq!(rig.selected_file(cx), Some(0));
    assert_eq!(rig.log().file_count(), 5);
    assert!(list_has_keys(&rig, cx), "the list keeps the keys");
    cx.simulate_keystrokes("up");
    assert_eq!(rig.selected_file(cx), Some(0), "it stops at the first file");
    cx.simulate_keystrokes("down down");
    assert_eq!(rig.selected_file(cx), Some(1), "and at the last");
}

#[gpui::test]
fn without_a_diff_the_keys_only_move_and_enter_opens_the_file(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    give_list_the_keys(&rig, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(
        rig.selected_file(cx),
        Some(0),
        "the first press marks the first file"
    );
    cx.simulate_keystrokes("j");
    assert_eq!(rig.selected_file(cx), Some(1));
    assert!(!rig.has_diff(cx));
    assert_eq!(rig.log().file_count(), 0, "nothing was asked of the worker");
    cx.simulate_keystrokes("enter");
    assert!(rig.has_diff(cx));
    assert_eq!(path_asked_last(&rig), b"src/new.rs");
    assert!(
        list_has_keys(&rig, cx),
        "after Enter the list keeps the keys"
    );
    cx.simulate_keystrokes("up");
    assert_eq!(path_asked_last(&rig), b"src/lib.rs", "now the diff follows");
}

#[gpui::test]
fn right_and_tab_hand_the_keys_to_the_diff_and_left_hands_them_back(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    for key in ["right", "tab"] {
        cx.simulate_keystrokes(key);
        assert!(diff_has_keys(&rig, cx), "{key}");
        assert!(!list_has_keys(&rig, cx));
        cx.simulate_keystrokes("left");
        assert!(list_has_keys(&rig, cx), "left after {key}");
        assert!(!diff_has_keys(&rig, cx));
    }
}

#[gpui::test]
fn right_without_a_diff_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    give_list_the_keys(&rig, cx);
    cx.simulate_keystrokes("right tab");
    assert!(list_has_keys(&rig, cx));
}

#[gpui::test]
fn escape_in_the_list_closes_the_diff_and_gives_the_graph_the_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
    assert!(graph_has_keys(&rig, cx));
    assert!(rig.graph.read_with(cx, |g, _| g.selection()).is_some());
    cx.simulate_keystrokes("escape");
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selection()), None);
}

#[gpui::test]
fn left_in_the_list_goes_back_to_the_graph_and_leaves_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    cx.simulate_keystrokes("left");
    assert!(rig.has_diff(cx));
    assert!(graph_has_keys(&rig, cx));
}

#[gpui::test]
fn a_click_in_the_panel_outside_the_list_still_gives_the_keys_to_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    click(cx, "details-layout-tree");
    assert!(diff_has_keys(&rig, cx));
}

#[gpui::test]
fn the_files_of_a_comparison_are_moved_through_and_opened_the_same_way(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    let at = cx.debug_bounds("graph-row-5").unwrap().center();
    let secondary = cx.update(|_, app| gpui::Modifiers::secondary_key(app));
    cx.simulate_click(at, secondary);
    cx.run_until_parked();
    let (generation, _) = rig.log().compares.borrow()[0];
    rig.details_reply(
        cx,
        generation,
        gitmedussa_core::DetailsReply::FilesFinal(files(true)),
    );
    give_list_the_keys(&rig, cx);
    cx.simulate_keystrokes("j");
    assert_eq!(rig.selected_file(cx), Some(0));
    cx.simulate_keystrokes("j enter");
    assert_eq!(path_asked_last(&rig), b"src/new.rs");
    assert_eq!(rig.log().last_file().1.commit, oid(2), "the newest end");
    cx.simulate_keystrokes("k");
    assert_eq!(path_asked_last(&rig), b"src/lib.rs");
    assert!(list_has_keys(&rig, cx));
}

#[gpui::test]
fn the_tree_layout_passes_over_directory_rows(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-layout-tree");
    give_list_the_keys(&rig, cx);
    // Rows: src/, lib.rs, new.rs.
    cx.simulate_keystrokes("j");
    assert_eq!(rig.selected_file(cx), Some(0));
    cx.simulate_keystrokes("j");
    assert_eq!(rig.selected_file(cx), Some(1));
}

// ---- Page Up, Page Down, Home and End scroll the open diff while the list has the keys ------------

fn scroll_top(rig: &Rig, cx: &mut VisualTestContext) -> f64 {
    let view = rig.diff(cx).expect("a diff");
    view.read_with(cx, |v, _| v.scroll_top())
}

/// A click on the first file, and a long text diff answered for it.
fn open_long_diff(rig: &Rig, cx: &mut VisualTestContext) {
    click(cx, "details-row-0");
    let new: String = numbered(400).replace("line", "edited line");
    rig.answer(cx, text(&numbered(400), &new));
    cx.run_until_parked();
}

#[gpui::test]
fn page_keys_scroll_the_open_diff_while_the_list_keeps_the_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    open_long_diff(&rig, cx);
    assert!(list_has_keys(&rig, cx));
    assert_eq!(scroll_top(&rig, cx), 0.);
    cx.simulate_keystrokes("pagedown");
    let page = scroll_top(&rig, cx);
    assert!(page > 0., "Page Down scrolled the diff");
    assert!(list_has_keys(&rig, cx) && !diff_has_keys(&rig, cx));
    cx.simulate_keystrokes("pagedown");
    assert!(scroll_top(&rig, cx) > page);
    cx.simulate_keystrokes("pageup pageup");
    assert_eq!(scroll_top(&rig, cx), 0., "Page Up went back");
    cx.simulate_keystrokes("end");
    let end = scroll_top(&rig, cx);
    assert!(end > 1_000., "End scrolled to the last row: {end}");
    cx.simulate_keystrokes("pagedown");
    assert_eq!(scroll_top(&rig, cx), end, "nothing below the end");
    cx.simulate_keystrokes("home");
    assert_eq!(scroll_top(&rig, cx), 0.);
    assert!(list_has_keys(&rig, cx), "the list kept the keys throughout");
    assert_eq!(rig.selected_file(cx), Some(0), "the mark did not move");
}

#[gpui::test]
fn the_list_scrolls_the_diff_by_the_same_amounts_as_the_diff_itself(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    open_long_diff(&rig, cx);
    cx.simulate_keystrokes("pagedown");
    let from_list = scroll_top(&rig, cx);
    assert!(from_list > 0.);
    cx.simulate_keystrokes("home right");
    assert!(diff_has_keys(&rig, cx));
    cx.simulate_keystrokes("pagedown");
    assert_eq!(scroll_top(&rig, cx), from_list);
    cx.simulate_keystrokes("end");
    let diff_end = scroll_top(&rig, cx);
    cx.simulate_keystrokes("left home");
    assert!(list_has_keys(&rig, cx));
    cx.simulate_keystrokes("end");
    assert_eq!(scroll_top(&rig, cx), diff_end);
}

#[gpui::test]
fn without_a_diff_the_page_keys_do_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    give_list_the_keys(&rig, cx);
    cx.simulate_keystrokes("j");
    cx.simulate_keystrokes("pagedown pageup home end");
    assert!(!rig.has_diff(cx));
    assert!(list_has_keys(&rig, cx));
    assert_eq!(rig.selected_file(cx), Some(0));
    assert_eq!(rig.log().file_count(), 0);
}

#[gpui::test]
fn the_comparison_list_scrolls_the_open_diff_with_the_page_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    let at = cx.debug_bounds("graph-row-5").unwrap().center();
    let secondary = cx.update(|_, app| gpui::Modifiers::secondary_key(app));
    cx.simulate_click(at, secondary);
    cx.run_until_parked();
    let (generation, _) = rig.log().compares.borrow()[0];
    rig.details_reply(
        cx,
        generation,
        gitmedussa_core::DetailsReply::FilesFinal(files(true)),
    );
    give_list_the_keys(&rig, cx);
    cx.simulate_keystrokes("j enter");
    let new: String = numbered(400).replace("line", "edited line");
    rig.answer(cx, text(&numbered(400), &new));
    cx.run_until_parked();
    assert!(list_has_keys(&rig, cx));
    cx.simulate_keystrokes("pagedown");
    assert!(scroll_top(&rig, cx) > 0.);
    cx.simulate_keystrokes("end");
    assert!(scroll_top(&rig, cx) > 1_000.);
    cx.simulate_keystrokes("home");
    assert_eq!(scroll_top(&rig, cx), 0.);
    assert!(list_has_keys(&rig, cx));
}
