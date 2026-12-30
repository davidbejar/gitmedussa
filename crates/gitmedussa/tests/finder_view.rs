//! The finder's panel on GPUI's test platform: typing, keys, the mouse, scrolling, and what it
//! tells its owner. The panel is the whole window here; the layer around it is tested in
//! `overlay_layer.rs` and `finder_window.rs`.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{
    bind_finder_keys, bind_overlay_keys, bind_text_input_keys, Entry, EntryId, FinderEvent,
    FinderMode, FinderView, Group,
};
use gitmedussa_core::fuzzy::MatchKind;
use gpui::{point, Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

const BRANCHES: Group = Group::new(0, "BRANCHES");
const COMMANDS: Group = Group::new(1, "COMMANDS");
const FILES: Group = Group::new(2, "FILES");

type Log = Rc<RefCell<Vec<FinderEvent>>>;

fn branch(label: &str) -> Entry {
    Entry::new(format!("branch:{label}"), label, BRANCHES).kind(MatchKind::Name)
}

fn command(label: &str) -> Entry {
    Entry::new(format!("cmd:{label}"), label, COMMANDS)
}

fn file(label: &str) -> Entry {
    Entry::new(format!("file:{label}"), label, FILES).kind(MatchKind::Path)
}

fn sample() -> Vec<Entry> {
    vec![
        command("Refresh"),
        command("Discard all changes").disabled(),
        branch("main"),
        branch("feature/offline-sync"),
        file("src/sync/socket.ts"),
        file("src/sync/queue.ts"),
        command("Stash changes"),
    ]
}

fn open(
    cx: &mut TestAppContext,
    entries: Vec<Entry>,
) -> (Entity<FinderView>, Log, &mut VisualTestContext) {
    cx.update(|cx| {
        bind_text_input_keys(cx);
        bind_overlay_keys(cx);
        bind_finder_keys(cx);
    });
    let (view, cx) =
        cx.add_visual_window(move |_, cx| FinderView::new(entries, FinderMode::Everything, cx));
    let log: Log = Rc::default();
    let sink = Rc::clone(&log);
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &FinderEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach()
    });
    view.update_in(cx, |view, window, cx| view.focus(window, cx));
    cx.run_until_parked();
    (view, log, cx)
}

fn labels(view: &Entity<FinderView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, _| view.row_labels())
}

fn selected(view: &Entity<FinderView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.selected_label())
}

fn click_row(cx: &mut VisualTestContext, row: usize) {
    let bounds = cx
        .debug_bounds(common::leak(format!("finder-row-{row}")))
        .unwrap_or_else(|| panic!("row {row} is drawn"));
    cx.simulate_click(bounds.center(), Modifiers::none());
}

#[gpui::test]
fn the_empty_query_lists_the_groups_in_their_order_with_their_counts(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    assert_eq!(
        labels(&view, cx),
        [
            "main",
            "feature/offline-sync",
            "Refresh",
            "Stash changes",
            "Discard all changes",
            "src/sync/socket.ts",
            "src/sync/queue.ts"
        ]
    );
    let groups = view.read_with(cx, |view, _| view.group_counts());
    assert_eq!(
        groups,
        [
            ("BRANCHES".to_string(), 2),
            ("COMMANDS".to_string(), 3),
            ("FILES".to_string(), 2)
        ]
    );
}

#[gpui::test]
fn typing_filters_and_ranks_the_rows(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    cx.simulate_input("sync");
    let mut rows = labels(&view, cx);
    // The branch group comes first; the two files follow in whichever order the matcher ranks.
    assert_eq!(rows.remove(0), "feature/offline-sync");
    rows.sort();
    assert_eq!(rows, ["src/sync/queue.ts", "src/sync/socket.ts"]);
    assert_eq!(view.read_with(cx, |view, cx| view.query(cx)), "sync");
}

#[gpui::test]
fn the_matched_characters_are_emphasised(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    cx.simulate_input("sync");
    assert_eq!(view.read_with(cx, |view, _| view.emphasis(0)), vec![16..20]);
}

#[gpui::test]
fn the_best_match_is_selected_after_each_keystroke(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    assert_eq!(selected(&view, cx).as_deref(), Some("main"));
    cx.simulate_keystrokes("down down");
    assert_eq!(selected(&view, cx).as_deref(), Some("Refresh"));
    cx.simulate_input("s");
    assert_eq!(
        selected(&view, cx),
        view.read_with(cx, |v, _| v.row_labels().first().cloned())
    );
}

#[gpui::test]
fn the_arrows_move_the_selection_and_wrap(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    cx.simulate_keystrokes("up");
    assert_eq!(selected(&view, cx).as_deref(), Some("src/sync/queue.ts"));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&view, cx).as_deref(), Some("main"));
}

#[gpui::test]
fn enter_runs_the_selected_entry_once(cx: &mut TestAppContext) {
    let (_, log, cx) = open(cx, sample());
    cx.simulate_keystrokes("down down enter");
    assert_eq!(
        *log.borrow(),
        [FinderEvent::Run(EntryId::new("cmd:Refresh"))]
    );
}

#[gpui::test]
fn enter_with_no_rows_does_nothing(cx: &mut TestAppContext) {
    let (_, log, cx) = open(cx, sample());
    cx.simulate_input("zzzzz");
    cx.simulate_keystrokes("enter");
    assert!(log.borrow().is_empty());
}

#[gpui::test]
fn a_disabled_entry_cannot_be_run_by_enter_or_by_a_click(cx: &mut TestAppContext) {
    let (view, log, cx) = open(cx, sample());
    // The disabled command is the fifth row.
    cx.simulate_keystrokes("down down down down");
    assert_eq!(selected(&view, cx).as_deref(), Some("Discard all changes"));
    cx.simulate_keystrokes("enter");
    assert!(log.borrow().is_empty());
    click_row(cx, 4);
    assert!(log.borrow().is_empty());
}

#[gpui::test]
fn a_click_on_a_row_runs_it(cx: &mut TestAppContext) {
    let (_, log, cx) = open(cx, sample());
    click_row(cx, 3);
    assert_eq!(
        *log.borrow(),
        [FinderEvent::Run(EntryId::new("cmd:Stash changes"))]
    );
}

#[gpui::test]
fn hovering_a_row_does_not_move_the_selection(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    let bounds = cx.debug_bounds("finder-row-3").expect("drawn");
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    assert_eq!(selected(&view, cx).as_deref(), Some("main"));
}

#[gpui::test]
fn escape_closes_at_once_even_with_text_in_the_box(cx: &mut TestAppContext) {
    let (view, log, cx) = open(cx, sample());
    cx.simulate_input("sync");
    cx.simulate_keystrokes("escape");
    assert_eq!(*log.borrow(), [FinderEvent::Closed]);
    // The text is left as it was: the owner drops the whole finder.
    assert_eq!(view.read_with(cx, |view, cx| view.query(cx)), "sync");
}

#[gpui::test]
fn escape_in_an_empty_box_closes_too(cx: &mut TestAppContext) {
    let (_, log, cx) = open(cx, sample());
    cx.simulate_keystrokes("escape");
    assert_eq!(*log.borrow(), [FinderEvent::Closed]);
}

#[gpui::test]
fn nothing_matching_shows_the_empty_state_of_the_mockup(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    assert_eq!(view.read_with(cx, |view, cx| view.empty_message(cx)), None);
    cx.simulate_input("zzzz");
    assert_eq!(
        view.read_with(cx, |view, cx| view.empty_message(cx)),
        Some((
            "Nothing matches \u{201c}zzzz\u{201d}".to_string(),
            "Try part of a branch name, a command such as Stash, or a file path.".to_string()
        ))
    );
    assert!(cx.debug_bounds("finder-empty").is_some());
    assert!(cx.debug_bounds("finder-row-0").is_none());
}

#[gpui::test]
fn the_footer_counts_the_results_and_says_what_enter_does(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, sample());
    assert_eq!(
        view.read_with(cx, |view, _| view.status()),
        "7 results, Enter to run"
    );
}

#[gpui::test]
fn page_down_and_page_up_move_by_a_page(cx: &mut TestAppContext) {
    let many: Vec<Entry> = (0..60)
        .map(|n| command(&format!("Command {n:02}")))
        .collect();
    let (view, _, cx) = open(cx, many);
    cx.simulate_keystrokes("pagedown");
    let after = selected(&view, cx).unwrap();
    assert_ne!(after, "Command 00");
    assert_ne!(after, "Command 01");
    cx.simulate_keystrokes("pageup");
    assert_eq!(selected(&view, cx).as_deref(), Some("Command 00"));
}

#[gpui::test]
fn the_selected_row_is_always_scrolled_into_view(cx: &mut TestAppContext) {
    let many: Vec<Entry> = (0..60)
        .map(|n| command(&format!("Command {n:02}")))
        .collect();
    let (view, _, cx) = open(cx, many);
    assert_eq!(view.read_with(cx, |view, _| view.scroll_offset()), 0.);
    // Up from the first row wraps to the last.
    cx.simulate_keystrokes("up");
    assert_eq!(selected(&view, cx).as_deref(), Some("Command 59"));
    assert!(view.read_with(cx, |view, _| view.scroll_offset()) > 0.);
    let list = cx
        .debug_bounds("finder-results")
        .expect("the list is drawn");
    let row = cx
        .debug_bounds("finder-row-59")
        .expect("the selected row is drawn");
    assert!(
        row.top() >= list.top() && row.bottom() <= list.bottom(),
        "{row:?} in {list:?}"
    );
    // And back to the top.
    cx.simulate_keystrokes("down");
    assert_eq!(view.read_with(cx, |view, _| view.scroll_offset()), 0.);
    let row = cx
        .debug_bounds("finder-row-0")
        .expect("the first row is drawn");
    assert!(row.top() >= list.top());
}

#[gpui::test]
fn thousands_of_entries_draw_only_the_rows_in_view(cx: &mut TestAppContext) {
    let many: Vec<Entry> = (0..5000)
        .map(|n| file(&format!("src/module{n}/file.rs")))
        .collect();
    let (view, _, cx) = open(cx, many);
    let groups = view.read_with(cx, |view, _| view.group_counts());
    assert_eq!(groups, [("FILES".to_string(), 5000)]);
    assert!(cx.debug_bounds("finder-row-0").is_some());
    assert!(cx.debug_bounds("finder-row-30").is_none());
}

#[gpui::test]
fn typing_scrolls_the_list_back_to_the_top(cx: &mut TestAppContext) {
    let many: Vec<Entry> = (0..60)
        .map(|n| command(&format!("Command {n:02}")))
        .collect();
    let (view, _, cx) = open(cx, many);
    cx.simulate_keystrokes("up");
    assert!(view.read_with(cx, |view, _| view.scroll_offset()) > 0.);
    cx.simulate_input("c");
    assert_eq!(view.read_with(cx, |view, _| view.scroll_offset()), 0.);
}

#[gpui::test]
fn the_wheel_scrolls_the_list_and_does_not_move_the_selection(cx: &mut TestAppContext) {
    let many: Vec<Entry> = (0..60)
        .map(|n| command(&format!("Command {n:02}")))
        .collect();
    let (view, _, cx) = open(cx, many);
    let list = cx.debug_bounds("finder-results").expect("drawn");
    cx.simulate_event(gpui::ScrollEvent {
        position: list.center(),
        delta: gpui::ScrollDelta::Pixels(point(gpui::px(0.), gpui::px(-120.))),
        ..Default::default()
    });
    assert!(view.read_with(cx, |view, _| view.scroll_offset()) > 0.);
    assert_eq!(selected(&view, cx).as_deref(), Some("Command 00"));
}
