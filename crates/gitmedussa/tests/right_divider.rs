//! The right panel's edge as the shared divider: its width is saved once when a drag ends and
//! never while it moves, a double-click puts it back, a new window shows the saved width, a
//! narrow window shows less and keeps what was saved, and a collapsed panel has no divider.

mod common;
mod divider_common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use divider_common::{double_click, press_and_move, release, single_click};
use gitmedussa::{Remembered, StartState, SAVE_PAUSE};
use gitmedussa_core::settings::{LayoutKey, Settings, SettingsStore};
use gpui::{point, px, size, Pixels, TestAppContext};
use session_common::*;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;
use tabs_common::{open_start, Rig};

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

fn open_the_panel(rig: &mut Rig<'_>) {
    rig.main
        .update(rig.cx, |m, cx| m.set_right_panel_open(true, cx));
    rig.cx.run_until_parked();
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
    cx.debug_bounds("right-panel-resize")
        .expect("drawn")
        .center()
}

fn window_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.viewport_size().width))
}

/// The right width the snapshot would write.
fn right_in_snapshot(rig: &mut Rig<'_>) -> Option<f32> {
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    snapshot.view.layout.size(LayoutKey::RightPanel)
}

#[gpui::test]
fn the_width_is_written_once_when_the_drag_ends_and_never_while_it_moves(cx: &mut TestAppContext) {
    let dir = TempDir::new("right-once");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    open_the_panel(&mut rig);
    let total = window_width(rig.cx);
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(total - 420.), from.y)]);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "mid-drag, after one pause");
    rig.cx.simulate_mouse_move(
        point(px(total - 460.), from.y),
        gpui::MouseButton::Left,
        gpui::Modifiers::none(),
    );
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "mid-drag, after two pauses");
    assert!(!dir.file().exists());
    release(rig.cx, point(px(total - 460.), from.y));
    assert_eq!(writes(&count), 0, "the pause follows the release");
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1, "once, for the whole drag");
    let right = saved(&dir)
        .view
        .layout
        .size(LayoutKey::RightPanel)
        .expect("a saved width");
    assert!((right - 460.).abs() < 6.5, "{right}");
}

#[gpui::test]
fn a_double_click_puts_the_width_back_to_the_default_and_saves_it(cx: &mut TestAppContext) {
    let dir = TempDir::new("right-reset");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    open_the_panel(&mut rig);
    let total = window_width(rig.cx);
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(total - 500.), from.y)]);
    release(rig.cx, point(px(total - 500.), from.y));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    assert!(width(rig.cx, "right-panel") > px(450.));
    let at = handle(rig.cx);
    double_click(rig.cx, at);
    assert_eq!(width(rig.cx, "right-panel"), px(330.));
    assert_eq!(writes(&count), 1, "the pause comes first");
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 2);
    assert_eq!(saved(&dir).view.layout.size(LayoutKey::RightPanel), None);
}

#[gpui::test]
fn a_new_window_started_with_the_saved_file_shows_the_saved_width(cx: &mut TestAppContext) {
    let dir = TempDir::new("right-restore");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.right = 450\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    open_the_panel(&mut rig);
    assert_eq!(width(rig.cx, "right-panel"), px(450.));
}

#[gpui::test]
fn a_narrow_window_shows_less_and_leaves_the_saved_width_as_it_was(cx: &mut TestAppContext) {
    let dir = TempDir::new("right-narrow");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.right = 600\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    open_the_panel(&mut rig);
    assert_eq!(width(rig.cx, "right-panel"), px(600.));
    // 1000 - 210 - 360 leaves 430 for the right panel.
    rig.cx.simulate_resize(size(px(1000.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "right-panel"), px(430.));
    // Narrower than the minimums: the minimum, and still the saved width.
    rig.cx.simulate_resize(size(px(300.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "right-panel"), px(280.));
    assert_eq!(right_in_snapshot(&mut rig), Some(600.));
    rig.cx.simulate_resize(size(px(1280.), px(800.)));
    rig.cx.run_until_parked();
    assert_eq!(width(rig.cx, "right-panel"), px(600.));
}

#[gpui::test]
fn a_saved_width_over_the_maximum_is_shown_at_the_maximum_and_kept_in_the_file(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("right-over");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.right = 900\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    open_the_panel(&mut rig);
    assert_eq!(width(rig.cx, "right-panel"), px(640.));
    assert_eq!(right_in_snapshot(&mut rig), Some(900.));
}

#[gpui::test]
fn the_limits_hold_at_both_ends(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    open_the_panel(&mut rig);
    let total = window_width(rig.cx);
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(0.), from.y)]);
    release(rig.cx, point(px(0.), from.y));
    assert_eq!(width(rig.cx, "right-panel"), px(640.));
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(total), from.y)]);
    release(rig.cx, point(px(total), from.y));
    assert_eq!(width(rig.cx, "right-panel"), px(280.));
}

#[gpui::test]
fn a_drag_in_a_narrow_window_stops_where_the_centre_would_be_squeezed(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    open_the_panel(&mut rig);
    rig.cx.simulate_resize(size(px(900.), px(600.)));
    rig.cx.run_until_parked();
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(0.), from.y)]);
    release(rig.cx, point(px(0.), from.y));
    // 900 - 210 - 360 leaves 330.
    assert_eq!(width(rig.cx, "right-panel"), px(330.));
    assert!(width(rig.cx, "centre-slot") >= px(360.) - px(0.5));
}

#[gpui::test]
fn a_single_click_on_the_edge_changes_nothing_and_writes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("right-click");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.right = 450\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    let count = attach(&mut rig, dir.store());
    open_the_panel(&mut rig);
    let at = handle(rig.cx);
    single_click(rig.cx, at);
    single_click(rig.cx, at);
    pass_the_pause(&mut rig);
    assert_eq!(width(rig.cx, "right-panel"), px(450.));
    assert_eq!(right_in_snapshot(&mut rig), Some(450.));
    assert_eq!(writes(&count), 0);
}

#[gpui::test]
fn the_strip_lies_on_the_panel_and_a_collapsed_panel_has_no_divider(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(
        rig.cx.debug_bounds("right-panel-resize").is_none(),
        "collapsed at start"
    );
    open_the_panel(&mut rig);
    let panel = rig.cx.debug_bounds("right-panel").expect("drawn");
    let strip = rig.cx.debug_bounds("right-panel-resize").expect("drawn");
    assert_eq!(strip.left(), panel.left());
    assert_eq!(strip.size.height, panel.size.height);
    assert_eq!(strip.size.width, px(6.));
}

#[gpui::test]
fn the_left_panel_is_not_squeezed_by_a_drag_of_the_right_one(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    open_the_panel(&mut rig);
    rig.cx.simulate_resize(size(px(1000.), px(600.)));
    rig.cx.run_until_parked();
    let from = handle(rig.cx);
    press_and_move(rig.cx, from, &[point(px(0.), from.y)]);
    release(rig.cx, point(px(0.), from.y));
    // 1000 - 210 - 360 leaves 430 for the right panel; the left keeps its 210.
    assert_eq!(width(rig.cx, "left-panel"), px(210.));
    assert_eq!(width(rig.cx, "right-panel"), px(430.));
}
