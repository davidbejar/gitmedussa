//! The right-click menu on a file of a commit (the right panel): what opens, where, what each
//! item does, and everything that closes or moves the menu. The window is the diff wiring's rig
//! (a hand in place of the details worker) with a hand in place of the history's source.

#[path = "file_view_common/mod.rs"]
mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{ChangeStatus, CommitDetailsPanel, ContextMenu, HistoryView, MenuEvent, ViewKind};
use gitmedussa_core::{DetailsReply, FileListing, changed_files_from_output};
use gpui::{Entity, Focusable, Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px};
use std::cell::RefCell;
use std::rc::Rc;

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(|app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_main_keys(app);
    });
    let (rig, cx) = open(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (rig, cx)
}

fn menu(rig: &Rig, cx: &mut VisualTestContext) -> Option<Entity<ContextMenu>> {
    rig.main.read_with(cx, |main, _| main.file_menu())
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    let menu = menu(rig, cx).expect("a menu is open");
    menu.read_with(cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|item| (item.label.to_string(), item.enabled))
            .collect()
    })
}

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

fn right_click_row(cx: &mut VisualTestContext, selector: &'static str) {
    let at = row_centre(cx, selector);
    right_click(cx, at);
}

fn row_centre(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center()
}

fn item(cx: &mut VisualTestContext, n: usize) -> Point<Pixels> {
    row_centre(
        cx,
        Box::leak(format!("context-menu-item-{n}").into_boxed_str()),
    )
}

fn choose(cx: &mut VisualTestContext, n: usize) {
    let at = item(cx, n);
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, app| {
        app.read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text())
    })
}

fn mark(rig: &Rig, cx: &mut VisualTestContext) -> Option<usize> {
    rig.panel
        .read_with(cx, |panel: &CommitDetailsPanel, _| panel.menu_mark())
}

fn history(rig: &Rig, cx: &mut VisualTestContext) -> Option<Entity<HistoryView>> {
    rig.main.read_with(cx, |main, _| main.history_view())
}

/// A commit whose list has a modified, an added, a deleted and a renamed file.
fn listing() -> FileListing {
    let blob = |n: char| n.to_string().repeat(40);
    let raw = format!(
        ":100644 100644 {a} {b} M\0src/lib.rs\0\
         :000000 100644 {z} {c} A\0src/new.rs\0\
         :100644 000000 {d} {z} D\0src/old.rs\0\
         :100644 100644 {e} {f} R090\0docs/old name.md\0docs/new name.md\0",
        a = blob('1'),
        b = blob('2'),
        c = blob('3'),
        d = blob('4'),
        e = blob('5'),
        f = blob('6'),
        z = "0".repeat(40),
    );
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

/// Selects commit row 3 and gives it [`listing`]. Returns the calls recorded by the history hand.
fn commit_selected(rig: &Rig, cx: &mut VisualTestContext) -> Rc<RefCell<Calls>> {
    let calls = arm(rig, cx);
    checked_out(rig, cx, 0);
    click(cx, "graph-row-3");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .expect("a commit is shown");
    rig.details_reply(cx, generation, DetailsReply::Files(listing()));
    calls
}

#[gpui::test]
fn a_right_click_on_a_file_opens_the_menu_with_the_three_items_in_order(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    assert!(
        menu(&rig, cx).is_none(),
        "nothing is built before the click"
    );
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    assert_eq!(
        labels(&rig, cx),
        [
            ("File history".to_string(), true),
            ("File blame".to_string(), true),
            ("Copy file path".to_string(), true)
        ]
    );
}

#[gpui::test]
fn the_menu_opens_at_the_pointer_and_stays_in_the_window(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    let panel = cx.debug_bounds("context-menu").expect("the menu is drawn");
    let window = cx.update(|window, _| window.viewport_size());
    assert!(
        panel.left() >= px(0.) && panel.right() <= window.width,
        "{panel:?}"
    );
    assert!(
        panel.top() >= px(0.) && panel.bottom() <= window.height,
        "{panel:?}"
    );
    // The right panel is at the right edge: the menu flipped to the left of the pointer. The
    // menu's corner is on a whole pixel, the pointer is not.
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    assert!(
        near(panel.left(), at.x) || near(panel.right(), at.x),
        "a side of the menu is at the pointer: {panel:?} {at:?}"
    );
    assert!(
        near(panel.top(), at.y) || near(panel.bottom(), at.y),
        "an edge of the menu is at the pointer: {panel:?} {at:?}"
    );
}

#[gpui::test]
fn a_right_click_does_not_select_the_file_or_open_its_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let before = rig.log().file_count();
    let at = row_centre(cx, "details-row-1");
    right_click(cx, at);
    assert!(menu(&rig, cx).is_some());
    assert_eq!(rig.selected_file(cx), None);
    assert!(!rig.has_diff(cx));
    assert_eq!(rig.log().file_count(), before, "no diff was asked for");
}

#[gpui::test]
fn the_row_under_the_menu_is_shown_as_its_target(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    assert_eq!(mark(&rig, cx), None);
    assert!(!drawn(cx, "details-row-target"));
    let at = row_centre(cx, "details-row-1");
    right_click(cx, at);
    assert_eq!(mark(&rig, cx), Some(1));
    let target = cx
        .debug_bounds("details-row-target")
        .expect("the target is drawn");
    let row = cx.debug_bounds("details-row-1").unwrap();
    assert_eq!(target, row);
    assert_target_look(cx, "details-row-target");
    cx.simulate_keystrokes("escape");
    assert_eq!(mark(&rig, cx), None, "the mark goes with the menu");
    assert!(!drawn(cx, "details-row-target"));
}

#[gpui::test]
fn the_rows_own_left_click_still_opens_its_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    click(cx, "details-row-0");
    assert_eq!(rig.selected_file(cx), Some(0));
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn file_history_opens_the_diff_side_of_the_file_from_that_commit(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    choose(cx, 0);
    assert!(menu(&rig, cx).is_none(), "choosing closes the menu");
    let history = history(&rig, cx).expect("the history is open");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    assert!(!history.read_with(cx, |h, _| h.blame_wanted()));
    let calls = calls.borrow();
    assert_eq!(calls.logs[0].0.path, b"src/lib.rs");
    assert_eq!(calls.logs[0].0.start, oid(3));
}

#[gpui::test]
fn file_blame_opens_the_history_with_blame_wanted(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-1");
    right_click(cx, at);
    choose(cx, 1);
    let history = history(&rig, cx).expect("the history is open");
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    assert_eq!(calls.borrow().logs[0].0.path, b"src/new.rs");
}

#[gpui::test]
fn file_blame_shows_the_file_side_with_show_blame_on_and_asks_for_blame_after_the_text(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    let calls = commit_selected(&rig, cx);
    let files = arm_files(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    choose(cx, 1);
    send_log(&calls, cx, HistoryMessage::Rows(rows(3, 3)));
    let history = history(&rig, cx).expect("the history is open");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(view.read_with(cx, |v, _| v.blame_on()));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    {
        let calls = files.borrow();
        assert_eq!(calls.loads.len(), 1);
        assert_eq!(
            calls.loads[0].0.path, b"src/sync/socket.ts",
            "the row's name"
        );
        assert_eq!(calls.loads[0].0.wanted, wanted_commit(3));
        assert!(calls.blames.is_empty(), "blame waits for the text");
    }
    answer(&files, cx, numbered_text(10));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_eq!(files.borrow().blames.len(), 1);
}

#[gpui::test]
fn file_history_from_the_menu_stays_on_the_diff_side_with_blame_off(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let files = arm_files(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    choose(cx, 0);
    let history = history(&rig, cx).expect("the history is open");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
    assert!(files.borrow().loads.is_empty());
}

#[gpui::test]
fn copy_file_path_puts_the_path_on_the_clipboard_and_closes_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("src/lib.rs"));
    assert!(menu(&rig, cx).is_none());
    assert!(history(&rig, cx).is_none(), "copying opens nothing");
}

#[gpui::test]
fn a_renamed_file_copies_and_opens_the_new_path(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-3");
    right_click(cx, at);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("docs/new name.md"));
    right_click_row(cx, "details-row-3");
    choose(cx, 0);
    assert_eq!(calls.borrow().logs[0].0.path, b"docs/new name.md");
}

#[gpui::test]
fn a_file_the_commit_deleted_cannot_be_blamed(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-2");
    right_click(cx, at);
    assert_eq!(
        labels(&rig, cx)
            .iter()
            .map(|(_, on)| *on)
            .collect::<Vec<_>>(),
        [true, false, true]
    );
    choose(cx, 1);
    assert!(menu(&rig, cx).is_some(), "a disabled item cannot be chosen");
    assert!(history(&rig, cx).is_none());
}

#[gpui::test]
fn escape_closes_the_menu_and_the_keyboard_goes_back_to_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let before = cx.update(|window, app| window.focused(app));
    right_click_row(cx, "details-row-0");
    let menu_focus = menu(&rig, cx)
        .unwrap()
        .read_with(cx, |m, app| m.focus_handle(app));
    cx.update(|window, _| assert!(menu_focus.is_focused(window), "the menu has the keys"));
    cx.simulate_keystrokes("escape");
    assert!(menu(&rig, cx).is_none());
    let after = cx.update(|window, app| window.focused(app));
    assert_eq!(after, before, "the keyboard is where it was");
}

#[gpui::test]
fn the_keys_choose_an_item(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    cx.simulate_keystrokes("down down down enter");
    assert_eq!(clipboard(cx).as_deref(), Some("src/lib.rs"));
}

#[gpui::test]
fn after_choosing_file_history_escape_closes_the_history(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    cx.simulate_keystrokes("down enter");
    assert!(history(&rig, cx).is_some());
    cx.simulate_keystrokes("escape");
    assert!(history(&rig, cx).is_none(), "the history had the keyboard");
}

#[gpui::test]
fn a_click_outside_closes_the_menu_without_selecting_what_is_under_it(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    // Another file row, on the right end that the menu does not cover.
    let row = cx.debug_bounds("details-row-1").unwrap();
    let outside = point(row.right() - px(10.), row.center().y);
    assert!(!cx.debug_bounds("context-menu").unwrap().contains(&outside));
    cx.simulate_click(outside, Modifiers::none());
    assert!(menu(&rig, cx).is_none());
    assert_eq!(
        rig.selected_file(cx),
        None,
        "the click only closed the menu"
    );
}

#[gpui::test]
fn the_wheel_closes_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    right_click(cx, at);
    assert!(menu(&rig, cx).is_some());
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(300.), px(300.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn the_window_losing_the_keyboard_closes_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    assert!(menu(&rig, cx).is_some());
    cx.deactivate_window();
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn a_second_right_click_moves_the_menu_to_the_other_row(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    let first = menu(&rig, cx).unwrap();
    // The menu covers the row under the pointer and what is below it, to the left of the
    // pointer: press on the right end of the second row, which it does not cover.
    let second = cx.debug_bounds("details-row-1").unwrap();
    right_click(cx, point(second.right() - px(10.), second.center().y));
    let moved = menu(&rig, cx).expect("a menu is open");
    assert_ne!(
        moved.entity_id(),
        first.entity_id(),
        "one menu at a time, a new one"
    );
    assert_eq!(mark(&rig, cx), Some(1), "the mark moved with it");
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("src/new.rs"));
}

#[gpui::test]
fn a_menu_event_of_a_closed_menu_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    let menu = menu(&rig, cx).unwrap();
    cx.simulate_keystrokes("escape");
    menu.update(cx, |_, cx| cx.emit(MenuEvent::Chosen(0)));
    cx.run_until_parked();
    assert!(history(&rig, cx).is_none());
}

#[gpui::test]
fn the_menu_works_over_the_history_screen_and_replaces_it(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = commit_selected(&rig, cx);
    // The history takes the middle only: the right panel's rows are still there.
    open_history(&rig, cx, "src/other.rs", 3, ViewKind::Diff);
    assert!(
        drawn(cx, "details-row-0"),
        "the panel's files are still drawn"
    );
    right_click_row(cx, "details-row-0");
    assert!(menu(&rig, cx).is_some());
    choose(cx, 0);
    assert_eq!(calls.borrow().logs.len(), 2, "a second history was started");
    assert_eq!(calls.borrow().logs[1].0.path, b"src/lib.rs");
    assert!(
        calls.borrow().stops >= 1,
        "the first screen's runs were stopped"
    );
}

#[gpui::test]
fn the_selected_row_keeps_its_mark_under_the_target_mark(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    click(cx, "details-row-0");
    right_click_row(cx, "details-row-1");
    assert_eq!(rig.selected_file(cx), Some(0));
    assert!(drawn(cx, "details-row-selected"));
    assert!(drawn(cx, "details-row-target"));
    let _ = ChangeStatus::Added;
}

// ---- One menu, and it belongs to the tab ---------------------------------------------------

fn other_tab(rig: &Rig, cx: &mut VisualTestContext) -> gitmedussa::PageId {
    cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            let id = main.add_page(std::path::PathBuf::from("/work/other"), cx);
            main.select_page(id, window, cx);
            id
        })
    })
}

#[gpui::test]
fn switching_tabs_closes_the_menu_and_the_mark_is_gone_when_coming_back(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let first = rig.main.read_with(cx, |main, _| main.tabs()[0].id);
    right_click_row(cx, "details-row-0");
    assert!(menu(&rig, cx).is_some());
    other_tab(&rig, cx);
    cx.run_until_parked();
    assert!(menu(&rig, cx).is_none(), "the other tab shows no menu");
    assert!(!drawn(cx, "context-menu"));
    cx.update(|window, app| {
        rig.main
            .update(app, |main, cx| main.select_page(first, window, cx));
    });
    cx.run_until_parked();
    assert!(
        menu(&rig, cx).is_none(),
        "the menu did not wait for the tab"
    );
    assert_eq!(mark(&rig, cx), None);
    assert!(!drawn(cx, "details-row-target"));
}

#[gpui::test]
fn closing_the_tab_with_a_menu_open_drops_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let first = rig.main.read_with(cx, |main, _| main.tabs()[0].id);
    right_click_row(cx, "details-row-0");
    let tab = other_tab(&rig, cx);
    cx.update(|window, app| {
        rig.main
            .update(app, |main, cx| main.select_page(first, window, cx));
    });
    right_click_row(cx, "details-row-0");
    let open = menu(&rig, cx).expect("a menu is open");
    let weak = open.downgrade();
    drop(open);
    rig.main.update(cx, |main, cx| {
        main.close_tab(first, cx);
    });
    cx.run_until_parked();
    assert!(menu(&rig, cx).is_none());
    assert!(
        weak.upgrade().is_none(),
        "the menu itself is gone, not only hidden"
    );
    // The other tab is shown now and has its keys.
    let shown = rig.main.read_with(cx, |main, _| {
        main.tabs().iter().find(|t| t.active).map(|t| t.id)
    });
    assert_eq!(shown, Some(tab));
}

#[gpui::test]
fn the_finder_and_the_about_dialog_take_the_menus_place(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    cx.simulate_keystrokes("secondary-p");
    assert!(menu(&rig, cx).is_none(), "the finder closed the menu");
    assert!(rig.main.read_with(cx, |m, _| m.finder_view().is_some()));
    cx.simulate_keystrokes("escape");
    right_click_row(cx, "details-row-0");
    assert!(menu(&rig, cx).is_some());
    cx.update(|window, app| window.dispatch_action(Box::new(gitmedussa::About), app));
    cx.run_until_parked();
    assert!(menu(&rig, cx).is_none(), "the About dialog closed the menu");
}

#[gpui::test]
fn the_menu_takes_the_keyboard_back_when_something_behind_takes_it(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    let menu_focus = menu(&rig, cx)
        .unwrap()
        .read_with(cx, |m, app| m.focus_handle(app));
    // A load that ends puts the keyboard on the graph.
    let graph_focus = rig.graph.read_with(cx, |g, app| g.focus_handle(app));
    cx.update(|window, app| window.focus(&graph_focus, app));
    rig.main.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.update(|window, _| assert!(menu_focus.is_focused(window)));
    // And Escape still closes the menu and gives the keyboard to the graph.
    cx.simulate_keystrokes("escape");
    assert!(menu(&rig, cx).is_none());
    cx.update(|window, _| assert!(graph_focus.is_focused(window)));
}

#[gpui::test]
fn showing_another_commit_takes_the_target_mark_off(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-1");
    assert_eq!(mark(&rig, cx), Some(1));
    rig.graph.update_in(cx, |graph, window, cx| {
        graph.select_commit_row(4, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        mark(&rig, cx),
        None,
        "row 1 of the next commit is not the target"
    );
}

#[gpui::test]
fn closing_the_only_tab_drops_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    let only = rig.main.read_with(cx, |main, _| main.tabs()[0].id);
    right_click_row(cx, "details-row-0");
    let weak = menu(&rig, cx).expect("a menu is open").downgrade();
    rig.main.update(cx, |main, cx| {
        main.close_tab(only, cx);
    });
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "the menu went with the only tab");
}

#[gpui::test]
fn going_back_to_the_welcome_screen_drops_the_menu(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    let weak = menu(&rig, cx).expect("a menu is open").downgrade();
    rig.main.update(cx, |main, cx| main.show_welcome(cx));
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "the menu went with every tab");
}

#[gpui::test]
fn loading_the_repository_again_drops_the_menu_and_the_keys_work_again(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    let weak = menu(&rig, cx).expect("a menu is open").downgrade();
    rig.main.update(cx, |main, cx| main.retry(cx));
    cx.run_until_parked();
    assert!(menu(&rig, cx).is_none());
    assert!(
        weak.upgrade().is_none(),
        "the menu went with the old page, it is not only hidden"
    );
    cx.simulate_keystrokes("secondary-p");
    assert!(
        rig.main.read_with(cx, |m, _| m.finder_view().is_some()),
        "a key of the window works again"
    );
}

#[gpui::test]
fn showing_nothing_takes_the_target_mark_off(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-1");
    assert_eq!(mark(&rig, cx), Some(1));
    rig.panel.update(cx, |panel, cx| panel.clear(cx));
    assert_eq!(mark(&rig, cx), None);
}

#[gpui::test]
fn the_file_menu_has_a_separator_between_blame_and_copy(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    commit_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    assert!(!drawn(cx, "context-menu-separator-0"));
    assert!(!drawn(cx, "context-menu-separator-1"));
    assert!(drawn(cx, "context-menu-separator-2"));
    assert_eq!(labels(&rig, cx).len(), 3, "the separator is not an item");
}

// ---- A file of a comparison of several commits ----------------------------------------------------

/// Commits 2 and 5 selected (a comparison from commit 5 to commit 2), given [`listing`]. Returns
/// the calls recorded by the history hand.
fn comparison_selected(rig: &Rig, cx: &mut VisualTestContext) -> Rc<RefCell<Calls>> {
    let calls = arm(rig, cx);
    checked_out(rig, cx, 0);
    click(cx, "graph-row-2");
    let at = row_centre(cx, "graph-row-5");
    let cmd = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(at, cmd);
    cx.run_until_parked();
    let generation = rig
        .panel
        .read_with(cx, |p, _| {
            let shown = p.shown()?;
            shown.comparison.as_ref()?;
            Some(shown.generation)
        })
        .expect("a comparison is shown");
    rig.details_reply(cx, generation, DetailsReply::Files(listing()));
    calls
}

#[gpui::test]
fn file_history_of_a_comparison_starts_at_its_newest_end(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = comparison_selected(&rig, cx);
    right_click_row(cx, "details-row-0");
    choose(cx, 0);
    let history = history(&rig, cx).expect("the history is open");
    assert!(!history.read_with(cx, |h, _| h.blame_wanted()));
    let calls = calls.borrow();
    assert_eq!(calls.logs[0].0.path, b"src/lib.rs");
    assert_eq!(
        calls.logs[0].0.start,
        oid(2),
        "the newest end, not commit 5"
    );
}

#[gpui::test]
fn file_blame_of_a_comparison_starts_at_its_newest_end(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = comparison_selected(&rig, cx);
    right_click_row(cx, "details-row-1");
    choose(cx, 1);
    let history = history(&rig, cx).expect("the history is open");
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    let calls = calls.borrow();
    assert_eq!(calls.logs[0].0.path, b"src/new.rs");
    assert_eq!(
        calls.logs[0].0.start,
        oid(2),
        "the newest end, not commit 5"
    );
}

#[gpui::test]
fn the_history_icon_of_a_comparison_file_starts_at_its_newest_end(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = comparison_selected(&rig, cx);
    let at = row_centre(cx, "details-row-0");
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let icon = row_centre(cx, "details-history-0");
    cx.simulate_click(icon, Modifiers::none());
    cx.run_until_parked();
    assert!(history(&rig, cx).is_some(), "the history is open");
    let calls = calls.borrow();
    assert_eq!(calls.logs[0].0.path, b"src/lib.rs");
    assert_eq!(
        calls.logs[0].0.start,
        oid(2),
        "the newest end, not commit 5"
    );
}
