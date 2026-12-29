//! The two dividers of the file history screen: the edge between the list of commits and the
//! Diff / File view, and the edge between the blame gutter and the code. Each is dragged between
//! its limits, put back by a double-click, saved once at the end of a drag, cut (not forgotten)
//! by a narrow window, and does not let a press through to what lies under it.

mod divider_common;
mod file_view_common;
mod session_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use divider_common::{double_click, press_and_move, release, single_click, wheel};
use file_view_common::*;
use gitmedussa::{HistoryView, ViewKind, SAVE_PAUSE};
use gitmedussa_core::blame::BlameFile;
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{point, px, size, Hsla, Modifiers, Pixels, TestAppContext};
use session_common::{counting_writer, writes, TempDir};
use std::time::Duration;

const LIST: &str = "history-list";
const LIST_STRIP: &str = "history-divider";
const GUTTER: &str = "file-gutter-0";
const GUTTER_STRIP: &str = "blame-divider";

fn width(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
    f32::from(cx.debug_bounds(selector).expect("drawn").size.width)
}

fn centre(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Point<Pixels> {
    cx.debug_bounds(selector).expect("drawn").center()
}

/// The left edge of `selector`.
fn left(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
    f32::from(cx.debug_bounds(selector).expect("drawn").left())
}

fn layout_with(key: LayoutKey, size: f32) -> LayoutSettings {
    let mut layout = LayoutSettings::default();
    layout.set_size(key, Some(size));
    layout
}

fn set_saved(fv: &Fv, cx: &mut VisualTestContext, layout: LayoutSettings) {
    let sizes = fv.history.read_with(cx, |h, _| h.sizes().clone());
    sizes.update(cx, |sizes, cx| sizes.load(layout, cx));
    cx.run_until_parked();
}

fn drag_to_x(cx: &mut VisualTestContext, strip: &'static str, x: f32) {
    let from = centre(cx, strip);
    let to = point(px(x), from.y);
    press_and_move(cx, from, &[to]);
    release(cx, to);
}

fn snapshot_size(fv: &Fv, cx: &mut VisualTestContext, key: LayoutKey) -> Option<f32> {
    fv.rig
        .main
        .read_with(cx, |m, cx| m.settings_snapshot(cx))
        .view
        .layout
        .size(key)
}

fn pass_the_pause(cx: &mut VisualTestContext) {
    cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    cx.run_until_parked();
}

fn attach(
    fv: &Fv,
    cx: &mut VisualTestContext,
    dir: &TempDir,
) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    let (writer, count) = counting_writer();
    let store = dir.store();
    fv.rig.main.update_in(cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    cx.run_until_parked();
    count
}

// ---- The list's divider -----------------------------------------------------------------------

#[gpui::test]
fn the_list_has_its_old_width_and_a_strip_on_its_inner_edge(cx: &mut TestAppContext) {
    let (_fv, cx) = open_fv(cx, ViewKind::Diff);
    assert_eq!(width(cx, LIST), 304.);
    let strip = cx.debug_bounds(LIST_STRIP).expect("the strip is drawn");
    assert_eq!(f32::from(strip.size.width), 6.);
    let list = cx.debug_bounds(LIST).unwrap();
    assert_eq!(
        strip.right(),
        list.right(),
        "inside the list, on its right edge"
    );
}

#[gpui::test]
fn dragging_the_strip_sets_the_width_between_the_limits(cx: &mut TestAppContext) {
    let (_fv, cx) = open_fv(cx, ViewKind::Diff);
    let edge = left(cx, LIST);
    drag_to_x(cx, LIST_STRIP, edge + 400.);
    assert!((width(cx, LIST) - 400.).abs() <= 3.5, "{}", width(cx, LIST));
    drag_to_x(cx, LIST_STRIP, edge + 5000.);
    assert_eq!(width(cx, LIST), 560.);
    drag_to_x(cx, LIST_STRIP, edge + 1.);
    assert_eq!(width(cx, LIST), 220.);
    // The view keeps its room at the maximum.
    drag_to_x(cx, LIST_STRIP, edge + 5000.);
    let view = width(cx, "history-view");
    assert!(view - width(cx, LIST) >= 320. - 0.5, "{view}");
}

#[gpui::test]
fn a_drag_of_the_list_redraws_the_screen_once_per_move(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    let from = centre(cx, LIST_STRIP);
    press_and_move(cx, from, &[]);
    let before = fv.history.read_with(cx, |h, _| h.draws());
    for step in 1..=5 {
        cx.simulate_mouse_move(
            point(from.x + px(10. * step as f32), from.y),
            gpui::MouseButton::Left,
            gpui::Modifiers::none(),
        );
    }
    cx.run_until_parked();
    let drawn = fv.history.read_with(cx, |h, _| h.draws()) - before;
    assert!(drawn <= 5, "{drawn} draws for 5 moves");
    release(cx, from);
}

#[gpui::test]
fn a_double_click_puts_the_list_back_to_its_default(cx: &mut TestAppContext) {
    let (_fv, cx) = open_fv(cx, ViewKind::Diff);
    let edge = left(cx, LIST);
    drag_to_x(cx, LIST_STRIP, edge + 450.);
    assert!(width(cx, LIST) > 400.);
    let at = centre(cx, LIST_STRIP);
    double_click(cx, at);
    assert_eq!(width(cx, LIST), 304.);
}

#[gpui::test]
fn the_list_width_is_saved_once_when_the_drag_ends_and_never_while_it_moves(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("history-list-once");
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    let count = attach(&fv, cx, &dir);
    let edge = left(cx, LIST);
    let from = centre(cx, LIST_STRIP);
    press_and_move(cx, from, &[point(px(edge + 380.), from.y)]);
    pass_the_pause(cx);
    assert_eq!(writes(&count), 0, "mid-drag");
    release(cx, point(px(edge + 380.), from.y));
    assert_eq!(writes(&count), 0, "the pause follows the release");
    pass_the_pause(cx);
    assert_eq!(writes(&count), 1);
    let saved = snapshot_size(&fv, cx, LayoutKey::HistoryList).expect("a saved width");
    assert!((saved - 380.).abs() <= 3.5, "{saved}");
    // A reset saves "nothing": the default.
    let at = centre(cx, LIST_STRIP);
    double_click(cx, at);
    pass_the_pause(cx);
    assert_eq!(writes(&count), 2);
    assert_eq!(snapshot_size(&fv, cx, LayoutKey::HistoryList), None);
}

#[gpui::test]
fn a_single_click_on_the_list_strip_changes_and_writes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("history-list-click");
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    let count = attach(&fv, cx, &dir);
    let at = centre(cx, LIST_STRIP);
    single_click(cx, at);
    single_click(cx, at);
    pass_the_pause(cx);
    assert_eq!(width(cx, LIST), 304.);
    assert_eq!(writes(&count), 0);
}

#[gpui::test]
fn a_narrow_window_shows_less_and_keeps_the_saved_width(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    set_saved(&fv, cx, layout_with(LayoutKey::HistoryList, 500.));
    assert_eq!(width(cx, LIST), 500.);
    // 860 less the left panel (240) and the strip of the right one (28) leaves 622.
    cx.simulate_resize(size(px(860.), px(600.)));
    cx.run_until_parked();
    assert_eq!(width(cx, LIST), 622. - 320.);
    cx.simulate_resize(size(px(500.), px(600.)));
    cx.run_until_parked();
    assert_eq!(width(cx, LIST), 220.);
    assert_eq!(snapshot_size(&fv, cx, LayoutKey::HistoryList), Some(500.));
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.run_until_parked();
    assert_eq!(width(cx, LIST), 500.);
}

#[gpui::test]
fn a_saved_width_is_shown_and_a_settings_file_without_one_gives_the_old_width(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    // A 0.5.0 file has no such key: the layout is empty.
    set_saved(&fv, cx, LayoutSettings::default());
    assert_eq!(width(cx, LIST), 304.);
    set_saved(&fv, cx, layout_with(LayoutKey::HistoryList, 420.));
    assert_eq!(width(cx, LIST), 420.);
}

#[gpui::test]
fn the_size_is_one_for_all_screens_a_new_screen_shows_it(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    let edge = left(cx, LIST);
    drag_to_x(cx, LIST_STRIP, edge + 450.);
    let wide = width(cx, LIST);
    assert!(wide > 400.);
    let again = open_history(&fv.rig, cx, "b.rs", 30, ViewKind::Diff);
    let _: gpui::Entity<HistoryView> = again;
    assert_eq!(width(cx, LIST), wide);
}

fn row_selector(n: u32) -> &'static str {
    Box::leak(format!("history-row-{}", id(n)).into_boxed_str())
}

fn selected_id(fv: &Fv, cx: &mut VisualTestContext) -> Option<gitmedussa_core::ObjectId> {
    fv.history
        .read_with(cx, |h, _| h.selected_commit().map(|c| c.id))
}

#[gpui::test]
fn a_press_on_the_strip_does_not_click_the_row_under_it_and_the_wheel_still_scrolls(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    send_log(&fv.history_calls, cx, HistoryMessage::Rows(rows(27, 27)));
    assert_eq!(selected_id(&fv, cx), Some(id(30)));
    let row = cx.debug_bounds(row_selector(29)).expect("a row");
    let strip = cx.debug_bounds(LIST_STRIP).expect("the strip");
    let at = point(strip.center().x, row.center().y);
    single_click(cx, at);
    assert_eq!(
        selected_id(&fv, cx),
        Some(id(30)),
        "the row under the strip"
    );
    // Control: a click left of the strip selects the row.
    let beside = point(strip.left() - px(30.), row.center().y);
    single_click(cx, beside);
    assert_eq!(selected_id(&fv, cx), Some(id(29)));
    // The wheel over the strip scrolls the list.
    let top = cx
        .debug_bounds(row_selector(30))
        .expect("the first row")
        .top();
    wheel(cx, at, 60.);
    let after = cx.debug_bounds(row_selector(30)).map(|b| b.top());
    assert!(
        after.is_none_or(|after| after < top),
        "the list did not scroll"
    );
}

// ---- The gutter's divider ---------------------------------------------------------------------

fn blaming(cx: &mut TestAppContext, lines: u32) -> (Fv, &mut VisualTestContext, Feed) {
    let (fv, cx) = open_file_side(cx);
    fv.view.update(cx, |v, cx| {
        v.record_painted(true);
        cx.notify()
    });
    answer(&fv.files, cx, numbered_text(lines));
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(
        &fv.files,
        cx,
        feed.commit(29, "Ada Lovelace", "a.rs", &[(0, lines)]),
    );
    (fv, cx, feed)
}

/// The painted 1 px quads in the border colour (`#2e333c`) that are as high as the gutter's
/// strip, as (left, top, height) in points.
fn border_lines(cx: &mut VisualTestContext) -> Vec<(f32, f32, f32)> {
    let colour = Hsla::from(gpui::rgb(0x2e333c));
    let strip_h = f32::from(
        cx.debug_bounds(GUTTER_STRIP)
            .expect("the strip")
            .size
            .height,
    );
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|q| {
                q.background.as_solid().is_some_and(|c| {
                    (c.h - colour.h).abs() < 0.01
                        && (c.s - colour.s).abs() < 0.01
                        && (c.l - colour.l).abs() < 0.01
                })
            })
            .map(|q| {
                let b = q.bounds;
                (
                    b.origin.x.0 / scale,
                    b.size.width.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.height.0 / scale,
                )
            })
            .filter(|(_, w, _, h)| (w - 1.).abs() < 0.01 && (h - strip_h).abs() < 0.6)
            .map(|(l, _, t, h)| (l, t, h))
            .collect()
    })
}

#[gpui::test]
fn the_gutter_edge_shows_a_one_px_line_at_rest_and_the_accent_line_under_the_pointer(
    cx: &mut TestAppContext,
) {
    let (_fv, cx, _) = blaming(cx, 100);
    let gutter = cx.debug_bounds(GUTTER).unwrap();
    let none = Modifiers::none();
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
    cx.run_until_parked();
    // On the first pixel after the gutter's colour band, which the strip covers.
    let lines = border_lines(cx);
    assert!(
        lines
            .iter()
            .any(|(left, ..)| (left - f32::from(gutter.right())).abs() < 0.01),
        "{lines:?} against the gutter's right edge {:?}",
        gutter.right()
    );
    // It takes no layout width: the gutter keeps its width.
    assert_eq!(width(cx, GUTTER), 248.);
    // Under the pointer the accent line takes its place.
    let strip = centre(cx, GUTTER_STRIP);
    cx.simulate_mouse_move(strip, None, none);
    cx.run_until_parked();
    let lines = border_lines(cx);
    assert!(
        !lines
            .iter()
            .any(|(left, ..)| (left - f32::from(gutter.right())).abs() < 0.01),
        "{lines:?}"
    );
}

#[gpui::test]
fn the_gutter_has_its_old_width_and_one_strip_on_its_inner_edge(cx: &mut TestAppContext) {
    let (_fv, cx, _) = blaming(cx, 100);
    assert_eq!(width(cx, GUTTER), 248.);
    let strip = cx.debug_bounds(GUTTER_STRIP).expect("the strip is drawn");
    assert_eq!(f32::from(strip.size.width), 6.);
    let gutter = cx.debug_bounds(GUTTER).unwrap();
    assert_eq!(strip.right(), gutter.right());
}

#[gpui::test]
fn there_is_no_strip_with_blame_off_on_the_diff_side_or_over_a_notice(cx: &mut TestAppContext) {
    // The strip is made inside the text body, which nothing renders in these three states (the
    // File view is not in the tree on the Diff side, and a notice replaces the text). So the
    // check is on the rendered tree: no "blame-divider" is there, and the code has no guard of
    // its own to mutate.
    // Blame off.
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    assert!(!drawn(cx, GUTTER_STRIP));
    // A notice replaces the text.
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    answer_other(&fv.files, cx, BlameFile::Binary { size: 10 });
    assert!(!drawn(cx, GUTTER_STRIP));
    // The Diff side.
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, GUTTER_STRIP));
}

#[gpui::test]
fn dragging_the_gutter_strip_sets_the_width_between_the_limits(cx: &mut TestAppContext) {
    let (_fv, cx, _) = blaming(cx, 100);
    let edge = left(cx, GUTTER);
    drag_to_x(cx, GUTTER_STRIP, edge + 300.);
    assert!(
        (width(cx, GUTTER) - 300.).abs() <= 3.5,
        "{}",
        width(cx, GUTTER)
    );
    drag_to_x(cx, GUTTER_STRIP, edge + 5000.);
    assert_eq!(width(cx, GUTTER), 400.);
    drag_to_x(cx, GUTTER_STRIP, edge + 1.);
    assert_eq!(width(cx, GUTTER), 140.);
}

#[gpui::test]
fn the_pinned_entry_has_the_width_of_the_gutter(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 100);
    let edge = left(cx, GUTTER);
    drag_to_x(cx, GUTTER_STRIP, edge + 330.);
    fv.view.update(cx, |v, cx| v.scroll_to_line(10, cx));
    cx.run_until_parked();
    assert!(drawn(cx, "file-gutter-pin"));
    assert_eq!(width(cx, "file-gutter-pin"), width(cx, "file-gutter-10"));
    assert!(width(cx, "file-gutter-pin") > 300.);
}

#[gpui::test]
fn a_double_click_resets_the_gutter_and_a_drag_is_saved_once(cx: &mut TestAppContext) {
    let dir = TempDir::new("blame-gutter-once");
    let (fv, cx, _) = blaming(cx, 100);
    let count = attach(&fv, cx, &dir);
    let edge = left(cx, GUTTER);
    let from = centre(cx, GUTTER_STRIP);
    press_and_move(cx, from, &[point(px(edge + 320.), from.y)]);
    pass_the_pause(cx);
    assert_eq!(writes(&count), 0, "mid-drag");
    release(cx, point(px(edge + 320.), from.y));
    pass_the_pause(cx);
    assert_eq!(writes(&count), 1);
    let saved = snapshot_size(&fv, cx, LayoutKey::BlameGutter).expect("a saved width");
    assert!((saved - 320.).abs() <= 3.5, "{saved}");
    let at = centre(cx, GUTTER_STRIP);
    double_click(cx, at);
    assert_eq!(width(cx, GUTTER), 248.);
    pass_the_pause(cx);
    assert_eq!(writes(&count), 2);
    assert_eq!(snapshot_size(&fv, cx, LayoutKey::BlameGutter), None);
}

#[gpui::test]
fn a_narrow_window_shows_a_narrower_gutter_and_keeps_the_saved_width(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 100);
    set_saved(&fv, cx, layout_with(LayoutKey::BlameGutter, 360.));
    assert_eq!(width(cx, GUTTER), 360.);
    // 800 less 268 of the panels, less the list at 220 (the window is short of room for the
    // list too): the File view is 312 wide, and the code keeps 214.
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.run_until_parked();
    assert!(width(cx, GUTTER) < 360.);
    assert!(width(cx, GUTTER) >= 140.);
    assert_eq!(snapshot_size(&fv, cx, LayoutKey::BlameGutter), Some(360.));
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.run_until_parked();
    assert_eq!(width(cx, GUTTER), 360.);
}

#[gpui::test]
fn a_settings_file_without_the_key_gives_the_old_gutter(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 100);
    set_saved(&fv, cx, layout_with(LayoutKey::BlameGutter, 250.));
    assert_eq!(width(cx, GUTTER), 250.);
    set_saved(&fv, cx, LayoutSettings::default());
    assert_eq!(width(cx, GUTTER), 248.);
}

#[gpui::test]
fn a_press_on_the_gutter_strip_does_not_click_the_entry_under_it_and_the_wheel_scrolls(
    cx: &mut TestAppContext,
) {
    let (fv, cx, _) = blaming(cx, 200);
    assert_eq!(selected_id(&fv, cx), Some(id(30)));
    let strip = cx.debug_bounds(GUTTER_STRIP).unwrap();
    let entry = cx.debug_bounds(GUTTER).unwrap();
    let at = point(strip.center().x, entry.center().y);
    single_click(cx, at);
    assert_eq!(
        selected_id(&fv, cx),
        Some(id(30)),
        "the entry under the strip"
    );
    // Control: a click on the entry itself selects its commit.
    single_click(cx, point(entry.left() + px(40.), entry.center().y));
    assert_eq!(selected_id(&fv, cx), Some(id(29)));
    let first = |fv: &Fv, cx: &mut VisualTestContext| {
        let _ = cx;
        fv.view
            .read_with(cx, |v, _| v.painted().first().map(|l| l.line))
    };
    let before = first(&fv, cx);
    wheel(cx, at, 400.);
    assert_ne!(
        first(&fv, cx),
        before,
        "the wheel over the strip scrolled the text"
    );
}

// ---- What an entry shows at a width -----------------------------------------------------------

fn with_gutter(fv: &Fv, cx: &mut VisualTestContext, w: f32) {
    set_saved(fv, cx, layout_with(LayoutKey::BlameGutter, w));
}

#[gpui::test]
fn an_entry_cuts_the_author_first_then_hides_the_age_and_keeps_the_avatar_and_the_hash(
    cx: &mut TestAppContext,
) {
    let (fv, cx, _) = blaming(cx, 100);
    let mut authors = Vec::new();
    for w in [140., 180., 207., 300., 400.] {
        with_gutter(&fv, cx, w);
        assert!(drawn(cx, "file-gutter-avatar-0"), "avatar at {w}");
        assert!(drawn(cx, "file-gutter-short-0"), "hash at {w}");
        assert_eq!(drawn(cx, "file-gutter-age-0"), w >= 207., "age at {w}");
        authors.push(width(cx, "file-gutter-author-0"));
    }
    // The author's room is what gives way first: it grows with the gutter, and drops once, where
    // the age comes in and takes its share.
    assert!(authors[0] < authors[1], "{authors:?}");
    assert!(authors[1] > authors[2], "{authors:?}");
    assert!(
        authors[2] < authors[3] && authors[3] < authors[4],
        "{authors:?}"
    );
    // At the widest the room is wide enough for a long name.
    assert!(authors[4] >= 240., "{authors:?}");
}
