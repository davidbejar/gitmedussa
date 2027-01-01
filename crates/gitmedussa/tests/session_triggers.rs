//! What asks for a save besides the tab events (those are in `session_save.rs`): a drag of a
//! panel divider, Path or Tree, a choice in the diff view, a change of window focus, and the
//! window being closed. Each test has a settings folder of its own.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{DiffMode, DiffView, FileLayout, Remembered, SAVE_PAUSE, StartState};
use gitmedussa_core::settings::{DiffModeSetting, FileLayoutSetting, Settings};
use gpui::{AppContext as _, Modifiers, MouseButton, TestAppContext, point, px};
use session_common::*;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use tabs_common::{Rig, open_start};

fn attach(rig: &mut Rig<'_>, dir: &TempDir) -> Arc<AtomicUsize> {
    let (writer, count) = counting_writer();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(dir.store(), writer, window, cx)
    });
    rig.cx.run_until_parked();
    count
}

fn pass_the_pause(rig: &mut Rig<'_>) {
    rig.cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    rig.cx.run_until_parked();
}

fn saved(dir: &TempDir) -> Settings {
    Settings::parse(&std::fs::read(dir.file()).expect("a settings file")).settings
}

#[gpui::test]
fn a_drag_of_a_panel_divider_is_saved(cx: &mut TestAppContext) {
    let dir = TempDir::new("drag");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, &dir);
    let handle = rig
        .cx
        .debug_bounds("left-panel-resize")
        .expect("the divider is drawn")
        .center();
    let none = Modifiers::none();
    rig.cx.simulate_mouse_down(handle, MouseButton::Left, none);
    let nudge = handle + point(px(5.), px(0.));
    rig.cx.simulate_mouse_move(nudge, MouseButton::Left, none);
    let to = point(px(300.), handle.y);
    rig.cx.simulate_mouse_move(to, MouseButton::Left, none);
    rig.cx.simulate_mouse_up(to, MouseButton::Left, none);
    rig.cx.run_until_parked();
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    let width = saved(&dir)
        .view
        .layout
        .size(gitmedussa_core::settings::LayoutKey::LeftPanel)
        .expect("a saved width");
    assert!((width - 300.).abs() < 1.5, "{width}");
}

#[gpui::test]
fn choosing_path_or_tree_is_saved(cx: &mut TestAppContext) {
    let dir = TempDir::new("layout");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, &dir);
    rig.main.update(rig.cx, |m, cx| {
        let mut choices = m.panel_choices(cx);
        choices.uncommitted = FileLayout::Tree;
        m.set_panel_choices(choices, cx);
    });
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    assert_eq!(saved(&dir).view.uncommitted_layout, FileLayoutSetting::Tree);
}

#[gpui::test]
fn a_choice_in_the_diff_view_is_saved(cx: &mut TestAppContext) {
    let dir = TempDir::new("diffview");
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&folder("one"), 3);
    let count = attach(&mut rig, &dir);
    let choices = rig.main.read_with(rig.cx, |m, _| m.diff_choices());
    let view = rig.main.update_in(rig.cx, |m, window, cx| {
        let view = cx.new(|cx| DiffView::new(choices, cx));
        m.set_diff(view.clone(), window, cx);
        view
    });
    rig.cx.run_until_parked();
    pass_the_pause(&mut rig);
    let before = writes(&count);
    view.update(rig.cx, |view, cx| view.set_mode(DiffMode::Split, cx));
    rig.cx.run_until_parked();
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), before + 1);
    assert_eq!(saved(&dir).view.diff.mode, DiffModeSetting::Split);
}

#[gpui::test]
fn leaving_the_window_saves_the_choices_that_have_no_event(cx: &mut TestAppContext) {
    let dir = TempDir::new("focus");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, &dir);
    rig.main.update(rig.cx, |m, _| {
        let mut diff = m.diff_choices().get();
        diff.whole_file = true;
        m.diff_choices().set(diff);
    });
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "nothing told the window");
    rig.cx.deactivate_window();
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    assert!(saved(&dir).view.diff.whole_file);
}

#[gpui::test]
fn closing_the_window_writes_the_last_state_at_once(cx: &mut TestAppContext) {
    let dir = TempDir::new("close");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, &dir);
    rig.open_folder(&folder("one"));
    assert!(!dir.file().exists(), "the pause has not passed");
    assert!(rig.cx.simulate_close());
    assert_eq!(saved(&dir).tabs.tabs(), [folder("one")]);
    assert_eq!(
        writes(&count),
        0,
        "written on this thread, not by the writer seam"
    );
}

#[gpui::test]
fn three_restored_tabs_are_in_the_recents_active_first_then_in_tab_order(cx: &mut TestAppContext) {
    let saved_tabs = settings(&["a", "b", "c"], 1, &[]);
    let rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(&saved_tabs, None))),
    );
    rig.main.read_with(rig.cx, |m, _| {
        assert_eq!(
            m.recent_repositories(),
            [folder("b"), folder("a"), folder("c")]
        );
    });
}

#[gpui::test]
fn switching_apps_with_nothing_changed_rewrites_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("focus-quiet");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, &dir);
    rig.open_folder(&folder("one"));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    let before = std::fs::read(dir.file()).unwrap();
    for _ in 0..3 {
        rig.cx.deactivate_window();
        pass_the_pause(&mut rig);
        rig.cx.update(|window, _| window.activate_window());
        pass_the_pause(&mut rig);
    }
    assert_eq!(writes(&count), 1, "the snapshot is what the disk has");
    assert_eq!(std::fs::read(dir.file()).unwrap(), before);
}
