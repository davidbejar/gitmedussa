//! The window's size, remembered between runs (DES-0146): what it opens at, what a resize saves
//! and when, and what a maximised or full-screen window leaves alone. On GPUI's test platform,
//! whose screen is 1920 by 1080 points.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{Remembered, SAVE_PAUSE, StartState};
use gitmedussa_core::settings::{Settings, SettingsStore};
use gpui::{TestAppContext, px, size};
use session_common::*;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use tabs_common::{Rig, open_start};

fn start_from(store: &SettingsStore) -> StartState {
    StartState::Restored(Box::new(Remembered::new(store.settings(), None)))
}

/// A settings folder whose file holds this window size.
fn folder_with(name: &str, saved: Option<(f32, f32)>) -> TempDir {
    let dir = TempDir::new(name);
    let mut store = dir.store();
    store.update(|s| s.view.layout.set_window_size(saved));
    store.save().unwrap();
    dir
}

/// A window started from the folder's settings, with the store attached.
fn open<'a>(cx: &'a mut TestAppContext, dir: &TempDir) -> (Rig<'a>, Arc<AtomicUsize>) {
    let store = dir.store();
    let rig = open_start(cx, false, start_from(&store));
    let (writer, count) = counting_writer();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    rig.cx.run_until_parked();
    (rig, count)
}

fn content(rig: &mut Rig<'_>) -> (f32, f32) {
    let size = rig.cx.update(|window, _| window.viewport_size());
    (f32::from(size.width), f32::from(size.height))
}

fn resize(rig: &mut Rig<'_>, width: f32, height: f32) {
    rig.cx.simulate_resize(size(px(width), px(height)));
    rig.cx.run_until_parked();
}

fn advance(rig: &mut Rig<'_>, by: Duration) {
    rig.cx.advance_clock(by);
    rig.cx.run_until_parked();
}

/// Lets the window settle and what that asks for be written.
fn settle(rig: &mut Rig<'_>) {
    for _ in 0..2 {
        advance(rig, SAVE_PAUSE + Duration::from_millis(1));
    }
}

fn saved(dir: &TempDir) -> Option<(f32, f32)> {
    let bytes = std::fs::read(dir.file()).expect("a settings file");
    Settings::parse(&bytes).settings.view.layout.window_size()
}

#[gpui::test]
fn without_a_saved_size_the_window_opens_at_the_default(cx: &mut TestAppContext) {
    let dir = folder_with("size-none", None);
    let (mut rig, _) = open(cx, &dir);
    assert_eq!(content(&mut rig), (1280., 800.));
}

#[gpui::test]
fn the_window_opens_at_the_saved_size(cx: &mut TestAppContext) {
    let dir = folder_with("size-saved", Some((1500., 900.)));
    let (mut rig, writes_made) = open(cx, &dir);
    assert_eq!(content(&mut rig), (1500., 900.));
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 0, "opening changes nothing");
}

#[gpui::test]
fn a_saved_size_larger_than_the_screen_is_cut_to_it_and_kept(cx: &mut TestAppContext) {
    let dir = folder_with("size-large", Some((3000., 2000.)));
    let (mut rig, writes_made) = open(cx, &dir);
    assert_eq!(content(&mut rig), (1920., 1080.));
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 0);
    // The larger screen gets it back: a write for another reason keeps the saved size.
    rig.main
        .update(rig.cx, |m, cx| m.save_settings_now(cx).unwrap());
    assert_eq!(saved(&dir), Some((3000., 2000.)));
}

#[gpui::test]
fn a_resize_is_saved_once_after_it_has_stopped(cx: &mut TestAppContext) {
    let dir = folder_with("size-resize", None);
    let (mut rig, writes_made) = open(cx, &dir);
    for step in 1..=20u8 {
        resize(&mut rig, 1300. + f32::from(step) * 10., 820.);
        advance(&mut rig, SAVE_PAUSE / 2);
    }
    assert_eq!(
        writes(&writes_made),
        0,
        "nothing while the window is dragged"
    );
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 1);
    assert_eq!(saved(&dir), Some((1500., 820.)));
}

#[gpui::test]
fn a_size_with_a_fraction_is_saved_in_whole_points(cx: &mut TestAppContext) {
    let dir = folder_with("size-fraction", None);
    let (mut rig, _) = open(cx, &dir);
    resize(&mut rig, 1333.4, 799.6);
    settle(&mut rig);
    assert_eq!(saved(&dir), Some((1333., 800.)));
}

#[gpui::test]
fn a_maximised_window_keeps_the_last_normal_size(cx: &mut TestAppContext) {
    let dir = folder_with("size-zoom", None);
    let (mut rig, writes_made) = open(cx, &dir);
    resize(&mut rig, 1400., 850.);
    settle(&mut rig);
    rig.cx.update(|window, _| window.zoom_window());
    resize(&mut rig, 1920., 1055.);
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 1);
    rig.main
        .update(rig.cx, |m, cx| m.save_settings_now(cx).unwrap());
    assert_eq!(saved(&dir), Some((1400., 850.)));
}

#[gpui::test]
fn a_full_screen_window_keeps_the_last_normal_size(cx: &mut TestAppContext) {
    let dir = folder_with("size-full", Some((1400., 850.)));
    let (mut rig, writes_made) = open(cx, &dir);
    rig.cx.update(|window, _| window.toggle_fullscreen());
    resize(&mut rig, 1920., 1080.);
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 0);
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    assert_eq!(snapshot.view.layout.window_size(), Some((1400., 850.)));
}

#[gpui::test]
fn a_window_maximised_before_the_resize_settles_saves_no_maximised_size(cx: &mut TestAppContext) {
    let dir = folder_with("size-zoom-fast", Some((1400., 850.)));
    let (mut rig, _) = open(cx, &dir);
    // What an animated zoom does: sizes on the way, then the zoomed one.
    resize(&mut rig, 1600., 950.);
    rig.cx.update(|window, _| window.zoom_window());
    resize(&mut rig, 1920., 1055.);
    settle(&mut rig);
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    assert_eq!(snapshot.view.layout.window_size(), Some((1400., 850.)));
}

#[gpui::test]
fn closing_the_window_saves_a_size_that_has_not_settled_yet(cx: &mut TestAppContext) {
    let dir = folder_with("size-close", None);
    let (mut rig, _) = open(cx, &dir);
    resize(&mut rig, 1234., 765.);
    assert!(rig.cx.simulate_close());
    assert_eq!(saved(&dir), Some((1234., 765.)));
}

#[gpui::test]
fn the_quit_saves_a_size_that_has_not_settled_yet(cx: &mut TestAppContext) {
    let dir = folder_with("size-quit", None);
    let (mut rig, writes_made) = open(cx, &dir);
    resize(&mut rig, 1111., 777.);
    assert_eq!(writes(&writes_made), 0);
    rig.cx.cx.update(|cx| cx.shutdown());
    assert_eq!(saved(&dir), Some((1111., 777.)));
}

#[gpui::test]
fn a_size_no_window_is_used_at_is_not_taken_in(cx: &mut TestAppContext) {
    let dir = folder_with("size-minimised", Some((1400., 850.)));
    let (mut rig, writes_made) = open(cx, &dir);
    // An empty window, as a hidden one may report.
    resize(&mut rig, 0., 0.);
    settle(&mut rig);
    // And back: nothing changed.
    resize(&mut rig, 1400., 850.);
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 0);
    assert_eq!(saved(&dir), Some((1400., 850.)));
}

#[gpui::test]
fn a_resize_back_to_the_first_size_is_saved_too(cx: &mut TestAppContext) {
    let dir = folder_with("size-back", None);
    let (mut rig, writes_made) = open(cx, &dir);
    resize(&mut rig, 1500., 900.);
    settle(&mut rig);
    resize(&mut rig, 1280., 800.);
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 2);
    assert_eq!(saved(&dir), Some((1280., 800.)));
}

/// On Windows the program may resize the window right after the open, to get the content it asked
/// for. That resize arrives after the store is attached, and it is not one of the user's: a saved
/// size that was cut to the screen stays.
#[gpui::test]
fn the_programs_own_correction_of_the_size_is_not_saved(cx: &mut TestAppContext) {
    let dir = folder_with("size-corrected", Some((3000., 2000.)));
    let (mut rig, writes_made) = open(cx, &dir);
    rig.main.update(rig.cx, |m, _| {
        m.expect_window_size(size(px(1919.), px(1079.)))
    });
    resize(&mut rig, 1919., 1079.);
    settle(&mut rig);
    assert_eq!(writes(&writes_made), 0);
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    assert_eq!(snapshot.view.layout.window_size(), Some((3000., 2000.)));
    // The user's own resizes are saved as ever, the size it opened at among them.
    resize(&mut rig, 1920., 1080.);
    settle(&mut rig);
    assert_eq!(saved(&dir), Some((1920., 1080.)));
}

/// A correction that never arrived must not swallow a later resize of the user's to that size.
#[gpui::test]
fn a_correction_that_never_came_is_forgotten_at_the_users_next_resize(cx: &mut TestAppContext) {
    let dir = folder_with("size-never-corrected", None);
    let (mut rig, _) = open(cx, &dir);
    rig.main.update(rig.cx, |m, _| {
        m.expect_window_size(size(px(1300.), px(810.)))
    });
    resize(&mut rig, 1500., 900.);
    settle(&mut rig);
    resize(&mut rig, 1300., 810.);
    settle(&mut rig);
    assert_eq!(saved(&dir), Some((1300., 810.)));
}
