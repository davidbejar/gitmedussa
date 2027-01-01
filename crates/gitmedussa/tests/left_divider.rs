//! The left panel's edge as the shared divider: its width is saved when a drag ends and not
//! while it moves, a double-click puts it back, a new window shows the saved width, and a narrow
//! window shows less and keeps what was saved.

mod common;
mod divider_common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use divider_common::{double_click, press_and_move, release, single_click};
use gitmedussa::{Remembered, SAVE_PAUSE, StartState};
use gitmedussa_core::settings::{LayoutKey, Settings, SettingsStore};
use gpui::{Pixels, TestAppContext, point, px, size};
use session_common::*;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use tabs_common::{Rig, open_start};

fn start_from(store: &SettingsStore) -> StartState {
    StartState::Restored(Box::new(Remembered::new(store.settings(), None)))
}

fn attach(rig: &mut Rig<'_>, store: SettingsStore) -> Arc<AtomicUsize> {
    let (writer, count) = counting_writer();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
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

fn width(cx: &mut VisualTestContext, selector: &'static str) -> Pixels {
    cx.debug_bounds(selector).expect("drawn").size.width
}

fn handle(cx: &mut VisualTestContext) -> gpui::Point<Pixels> {
    cx.debug_bounds("left-panel-resize")
        .expect("drawn")
        .center()
}

/// The left width the snapshot would write.
fn left_in_snapshot(rig: &mut Rig<'_>) -> Option<f32> {
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    snapshot.view.layout.size(LayoutKey::LeftPanel)
}

#[gpui::test]
fn the_width_is_written_once_when_the_drag_ends_and_never_while_it_moves(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-once");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(280.), from.y)]);
    // The pause passes in the middle of the drag: nothing is written.
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "mid-drag, after one pause");
    rig.cx.simulate_mouse_move(
        point(px(320.), from.y),
        gpui::MouseButton::Left,
        gpui::Modifiers::none(),
    );
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "mid-drag, after two pauses");
    assert!(!dir.file().exists());
    release(rig.cx, point(px(320.), from.y));
    assert_eq!(writes(&count), 0, "the pause follows the release");
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1, "once, for the whole drag");
    let width = saved(&dir)
        .view
        .layout
        .size(LayoutKey::LeftPanel)
        .expect("a saved width");
    assert!((width - 320.).abs() < 6.5, "{width}");
}

#[gpui::test]
fn a_double_click_puts_the_width_back_to_the_default_and_saves_it(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-reset");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(330.), from.y)]);
    release(rig.cx, point(px(330.), from.y));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    assert!(width(rig.cx, "left-panel") > px(300.));
    let at = handle(rig.cx);
    double_click(rig.cx, at);
    assert_eq!(width(rig.cx, "left-panel"), px(210.));
    assert_eq!(writes(&count), 1, "the pause comes first");
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 2);
    assert_eq!(saved(&dir).view.layout.size(LayoutKey::LeftPanel), None);
}

#[gpui::test]
fn a_new_window_started_with_the_saved_file_shows_the_saved_width(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-restore");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 310\n").unwrap();
    let rig = open_start(cx, false, start_from(&dir.store()));
    assert_eq!(width(rig.cx, "left-panel"), px(310.));
}

#[gpui::test]
fn a_narrow_window_shows_less_and_leaves_the_saved_width_as_it_was(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-narrow");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 480\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    assert_eq!(width(rig.cx, "left-panel"), px(480.));
    // The right panel is the strip: 800 - 28 - 360 leaves 412 for the left panel.
    rig.cx.simulate_resize(size(px(800.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "left-panel"), px(412.));
    // Narrower than the minimums: the minimum, and still the saved width.
    rig.cx.simulate_resize(size(px(300.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "left-panel"), px(180.));
    assert_eq!(left_in_snapshot(&mut rig), Some(480.));
    rig.cx.simulate_resize(size(px(1280.), px(800.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "left-panel"), px(480.));
}

#[gpui::test]
fn a_saved_width_over_the_maximum_is_shown_at_the_maximum_and_kept_in_the_file(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("left-over");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 900\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    assert_eq!(width(rig.cx, "left-panel"), px(480.));
    assert_eq!(left_in_snapshot(&mut rig), Some(900.));
}

#[gpui::test]
fn a_drag_in_a_narrow_window_stops_where_the_centre_would_be_squeezed(cx: &mut TestAppContext) {
    let rig = open_start(cx, false, StartState::Welcome);
    rig.cx.simulate_resize(size(px(800.), px(600.)));
    rig.cx.run_until_parked();
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(790.), from.y)]);
    release(rig.cx, point(px(790.), from.y));
    assert_eq!(width(rig.cx, "left-panel"), px(412.));
    assert!(width(rig.cx, "centre-slot") >= px(360.) - px(0.5));
}

#[gpui::test]
fn with_the_right_panel_open_a_narrow_window_leaves_the_left_panel_only_its_minimum(
    cx: &mut TestAppContext,
) {
    let rig = open_start(cx, false, StartState::Welcome);
    rig.main
        .update(rig.cx, |m, cx| m.set_right_panel_open(true, cx));
    rig.cx.simulate_resize(size(px(840.), px(600.)));
    rig.cx.run_until_parked();
    // 840 - 360 - 330 leaves 150, under the minimum: a drag gives the minimum, and never
    // squeezes the right panel's saved width.
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(800.), from.y)]);
    release(rig.cx, point(px(800.), from.y));
    assert_eq!(width(rig.cx, "left-panel"), px(180.));
    let right = rig.main.read_with(rig.cx, |m, cx| m.right_panel_width(cx));
    assert_eq!(right, px(330.));
}

#[gpui::test]
fn a_single_click_on_the_edge_changes_nothing_and_writes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-click");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 310\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    let count = attach(&mut rig, dir.store());
    let at = handle(rig.cx);
    single_click(rig.cx, at);
    single_click(rig.cx, at);
    pass_the_pause(&mut rig);
    assert_eq!(width(rig.cx, "left-panel"), px(310.));
    assert_eq!(left_in_snapshot(&mut rig), Some(310.));
    assert_eq!(writes(&count), 0);
}
