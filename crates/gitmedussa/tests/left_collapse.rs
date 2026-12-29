//! The left panel collapses to a thin strip that says "Branches", as the right panel does: the
//! control in its header, the strip, what the panel keeps while it is away, the saved state, a
//! narrow window, the tabs, the keyboard, and what a collapsed panel costs. One state for the
//! window, saved in the settings file.

mod common;
mod divider_common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{
    tooltip_with_key, Remembered, StartState, BRANCHES_STRIP_LABEL, HIDE_BRANCHES, RIGHT_STRIP_W,
    SAVE_PAUSE, SHOW_BRANCHES, TOGGLE_BRANCHES_KEY,
};
use gitmedussa_core::settings::{LayoutKey, Settings, SettingsStore};
use gpui::{point, px, size, Bounds, Focusable, Modifiers, Pixels, TestAppContext};
use session_common::*;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;
use tabs_common::{folder as tab_folder, open_start, Rig};

const STRIP: f32 = 28.;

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

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn w(b: Bounds<Pixels>) -> f32 {
    f32::from(b.size.width)
}

fn is_open(rig: &mut Rig<'_>) -> bool {
    rig.main.read_with(rig.cx, |m, cx| m.left_panel_open(cx))
}

fn set_open(rig: &mut Rig<'_>, open: bool) {
    rig.main
        .update(rig.cx, |m, cx| m.set_left_panel_open(open, cx));
    rig.cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn window_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.viewport_size().width))
}

fn saved(dir: &TempDir) -> Settings {
    Settings::parse(&std::fs::read(dir.file()).expect("a settings file")).settings
}

// ---- the control in the header ----------------------------------------------------------------

#[gpui::test]
fn the_panel_starts_open_with_the_control_at_the_right_end_of_the_filter_row(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(is_open(&mut rig));
    assert!(!drawn(rig.cx, "left-panel-strip"));
    let panel = bounds(rig.cx, "left-panel");
    let control = bounds(rig.cx, "left-panel-close");
    assert!(panel.contains(&control.center()));
    assert!(control.left() > panel.center().x, "at the right end");
    assert!(
        control.top() - panel.top() < px(50.),
        "in the row of the filter box"
    );
    // The divider's strip is the panel's last 6 pixels: the control does not lie on it.
    assert!(control.right() <= bounds(rig.cx, "left-panel-resize").left());
}

#[gpui::test]
fn the_filter_box_leaves_the_control_clear(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&tab_folder("one"), 5);
    let filter = bounds(rig.cx, "lp-filter");
    let control = bounds(rig.cx, "left-panel-close");
    assert!(filter.right() <= control.left(), "{filter:?} {control:?}");
    assert!(control.top() >= filter.top() && control.bottom() <= filter.bottom());
}

#[gpui::test]
fn the_empty_panel_has_the_control_too(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(drawn(rig.cx, "left-panel-close"));
    click(rig.cx, "left-panel-close");
    assert!(!is_open(&mut rig));
}

#[gpui::test]
fn the_control_says_hide_branches_with_its_shortcut_when_the_pointer_rests_on_it(
    cx: &mut TestAppContext,
) {
    let rig = open_start(cx, false, StartState::Welcome);
    let text = tooltip_with_key(
        HIDE_BRANCHES,
        TOGGLE_BRANCHES_KEY,
        cfg!(target_os = "macos"),
    );
    assert!(text.starts_with("Hide branches ("), "{text}");
    let at = bounds(rig.cx, "left-panel-close").center();
    rig.cx.simulate_mouse_move(at, None, Modifiers::none());
    rig.cx.advance_clock(Duration::from_millis(600));
    rig.cx.run_until_parked();
    let selector: &'static str = Box::leak(format!("text-tip: {text}").into_boxed_str());
    assert!(drawn(rig.cx, selector));
}

// ---- collapsing and opening --------------------------------------------------------------------

#[gpui::test]
fn the_control_collapses_the_panel_to_a_strip_and_the_centre_gets_the_room(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    click(rig.cx, "left-panel-close");
    assert!(!is_open(&mut rig));
    let strip = bounds(rig.cx, "left-panel-strip");
    assert_eq!(w(strip), STRIP);
    assert_eq!(f32::from(strip.left()), 0.);
    for selector in ["left-panel", "left-panel-close", "left-panel-resize"] {
        assert!(!drawn(rig.cx, selector), "`{selector}` is drawn collapsed");
    }
    // Both panels are strips: 1280 - 28 - 28.
    let total = window_width(rig.cx);
    assert_eq!(total, 1280.);
    assert_eq!(w(bounds(rig.cx, "centre-slot")), total - STRIP - STRIP);
    assert_eq!(RIGHT_STRIP_W, STRIP);
}

#[gpui::test]
fn the_strip_has_the_glyph_at_the_top_and_its_label_written_down_it(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    set_open(&mut rig, false);
    let strip = bounds(rig.cx, "left-panel-strip");
    let glyph = bounds(rig.cx, "left-panel-strip-glyph");
    assert!(strip.contains(&glyph.center()));
    assert!(
        glyph.top() - strip.top() < px(24.),
        "the glyph is at the top"
    );
    assert!(
        (glyph.center().x - strip.center().x).abs() < px(1.),
        "centred"
    );
    assert_eq!(BRANCHES_STRIP_LABEL, "Branches");
    let mut above = glyph.bottom();
    for i in 0..BRANCHES_STRIP_LABEL.len() {
        let selector: &'static str =
            Box::leak(format!("left-panel-strip-letter-{i}").into_boxed_str());
        let letter = bounds(rig.cx, selector);
        assert!(letter.top() >= above - px(0.5), "letter {i} is below");
        assert!((letter.center().x - strip.center().x).abs() < px(1.));
        above = letter.bottom();
    }
    let selector: &'static str = Box::leak(
        format!("left-panel-strip-letter-{}", BRANCHES_STRIP_LABEL.len()).into_boxed_str(),
    );
    assert!(!drawn(rig.cx, selector));
}

#[gpui::test]
fn the_right_strip_has_the_glyph_where_the_arrow_was(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    let strip = bounds(rig.cx, "right-panel-strip");
    let glyph = bounds(rig.cx, "right-panel-strip-glyph");
    assert!(strip.contains(&glyph.center()));
    assert!(glyph.top() - strip.top() < px(24.));
    let _ = &mut rig;
}

#[gpui::test]
fn a_click_anywhere_on_the_strip_opens_the_panel_at_its_width(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-strip-click");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 310\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    set_open(&mut rig, false);
    let strip = bounds(rig.cx, "left-panel-strip");
    // Near the bottom, far from the glyph and the label.
    let at = point(strip.center().x, strip.bottom() - px(10.));
    rig.cx.simulate_click(at, Modifiers::none());
    rig.cx.run_until_parked();
    assert!(is_open(&mut rig));
    assert!(!drawn(rig.cx, "left-panel-strip"));
    assert_eq!(w(bounds(rig.cx, "left-panel")), 310.);
    assert!(drawn(rig.cx, "left-panel-close"));
    assert!(drawn(rig.cx, "left-panel-resize"));
}

#[gpui::test]
fn the_strip_says_show_branches_with_its_shortcut_when_the_pointer_rests_on_it(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    set_open(&mut rig, false);
    let text = tooltip_with_key(
        SHOW_BRANCHES,
        TOGGLE_BRANCHES_KEY,
        cfg!(target_os = "macos"),
    );
    assert!(text.starts_with("Show branches ("), "{text}");
    let at = bounds(rig.cx, "left-panel-strip").center();
    rig.cx.simulate_mouse_move(at, None, Modifiers::none());
    rig.cx.advance_clock(Duration::from_millis(600));
    rig.cx.run_until_parked();
    let selector: &'static str = Box::leak(format!("text-tip: {text}").into_boxed_str());
    assert!(drawn(rig.cx, selector));
}

#[gpui::test]
fn the_right_panel_collapses_and_opens_on_its_own_and_both_strips_can_show(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    set_open(&mut rig, false);
    assert!(drawn(rig.cx, "left-panel-strip") && drawn(rig.cx, "right-panel-strip"));
    rig.main
        .update(rig.cx, |m, cx| m.set_right_panel_open(true, cx));
    rig.cx.run_until_parked();
    assert!(drawn(rig.cx, "left-panel-strip") && drawn(rig.cx, "right-panel"));
    assert_eq!(w(bounds(rig.cx, "centre-slot")), 1280. - STRIP - 330.);
}

// ---- a narrow window ---------------------------------------------------------------------------

#[gpui::test]
fn a_narrow_window_with_the_left_panel_collapsed_and_open(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-narrow-strip");
    std::fs::write(dir.file(), "gitmedussa-settings 1\npanel.left = 480\n").unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    rig.cx.simulate_resize(size(px(800.), px(600.)));
    rig.cx.run_until_parked();
    // The right panel is a strip too: 800 - 28 - 360 leaves 412 for the left panel.
    assert_eq!(w(bounds(rig.cx, "left-panel")), 412.);
    set_open(&mut rig, false);
    assert_eq!(w(bounds(rig.cx, "left-panel-strip")), STRIP);
    assert_eq!(w(bounds(rig.cx, "centre-slot")), 800. - STRIP - STRIP);
    rig.cx.simulate_resize(size(px(300.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(
        w(bounds(rig.cx, "left-panel-strip")),
        STRIP,
        "the strip never gives way"
    );
    set_open(&mut rig, true);
    assert_eq!(w(bounds(rig.cx, "left-panel")), 180.);
    rig.cx.simulate_resize(size(px(1280.), px(800.)));
    rig.cx.run_until_parked();
    assert_eq!(
        w(bounds(rig.cx, "left-panel")),
        480.,
        "the saved width is back"
    );
}

#[gpui::test]
fn with_the_right_panel_open_only_it_gives_way_when_the_left_panel_is_collapsed(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.main
        .update(rig.cx, |m, cx| m.set_right_panel_open(true, cx));
    set_open(&mut rig, false);
    // 700 - 28 - 360 leaves 312 for the right panel.
    rig.cx.simulate_resize(size(px(700.), px(600.)));
    rig.cx.run_until_parked();
    assert_eq!(w(bounds(rig.cx, "right-panel")), 312.);
    assert!(w(bounds(rig.cx, "centre-slot")) >= 360. - 0.5);
}

#[gpui::test]
fn the_right_panel_may_take_the_room_the_collapsed_left_panel_left(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.main
        .update(rig.cx, |m, cx| m.set_right_panel_open(true, cx));
    rig.cx.simulate_resize(size(px(1000.), px(600.)));
    rig.cx.run_until_parked();
    set_open(&mut rig, false);
    let from = bounds(rig.cx, "right-panel-resize").center();
    divider_common::press_and_move(rig.cx, from, &[point(px(0.), from.y)]);
    divider_common::release(rig.cx, point(px(0.), from.y));
    // Open, 1000 - 240 - 360 would leave 400; collapsed, 1000 - 28 - 360 leaves 612, so the
    // maximum applies.
    assert_eq!(w(bounds(rig.cx, "right-panel")), 612.0f32.min(640.));
}

// ---- tabs --------------------------------------------------------------------------------------

#[gpui::test]
fn one_state_serves_every_tab(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    let one = rig.open_and_load(&tab_folder("one"), 5);
    let two = rig.open_and_load(&tab_folder("two"), 5);
    set_open(&mut rig, false);
    assert!(drawn(rig.cx, "left-panel-strip"));
    rig.select(one);
    assert!(!is_open(&mut rig));
    assert!(drawn(rig.cx, "left-panel-strip"), "tab one shows the strip");
    click(rig.cx, "left-panel-strip");
    assert!(drawn(rig.cx, "left-panel"));
    rig.select(two);
    assert!(is_open(&mut rig));
    assert!(drawn(rig.cx, "left-panel"), "tab two shows it open");
    assert!(!drawn(rig.cx, "left-panel-strip"));
}

// ---- the keyboard ------------------------------------------------------------------------------

#[gpui::test]
fn a_filter_box_that_had_the_keyboard_gives_it_to_the_graph_when_the_panel_collapses(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&tab_folder("one"), 5);
    let panel = rig
        .main
        .read_with(rig.cx, |m, _| m.left_panel().expect("a panel"));
    let input = panel.read_with(rig.cx, |p, _| p.input());
    rig.cx.update(|window, app| {
        let focus = input.focus_handle(app);
        window.focus(&focus, app);
    });
    rig.cx.run_until_parked();
    let filter_has_it = |rig: &mut Rig<'_>| {
        rig.cx
            .update(|window, app| input.focus_handle(app).is_focused(window))
    };
    assert!(filter_has_it(&mut rig));
    set_open(&mut rig, false);
    assert!(!filter_has_it(&mut rig), "the box is gone, so is its focus");
    let graph = rig.graph();
    let graph_has_it = rig
        .cx
        .update(|window, app| graph.focus_handle(app).is_focused(window));
    assert!(graph_has_it, "the graph has the keyboard");
    // And the keys work there.
    rig.cx.simulate_keystrokes("down");
    assert!(graph.read_with(rig.cx, |g, _| g.selection()).is_some());
}

#[gpui::test]
fn a_collapse_leaves_the_keyboard_alone_when_the_filter_box_did_not_have_it(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&tab_folder("one"), 5);
    let search = rig.main.read_with(rig.cx, |m, _| m.search_input());
    rig.cx.update(|window, app| {
        let focus = search.focus_handle(app);
        window.focus(&focus, app);
    });
    rig.cx.run_until_parked();
    set_open(&mut rig, false);
    let kept = rig
        .cx
        .update(|window, app| search.focus_handle(app).is_focused(window));
    assert!(kept, "the search box keeps the keyboard");
}

// ---- what is saved -----------------------------------------------------------------------------

#[gpui::test]
fn the_state_survives_a_restart_through_the_settings_folder(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-restart");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    set_open(&mut rig, false);
    assert_eq!(writes(&count), 0, "the pause comes first");
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
    assert!(
        dir.text().contains("\nlayout.left_collapsed = on\n"),
        "{}",
        dir.text()
    );
    assert!(saved(&dir).view.layout.left_collapsed);
    drop(rig);
    // A new window started from the folder shows the strip.
    let mut again = open_start(cx, false, start_from(&dir.store()));
    assert!(!is_open(&mut again));
    assert!(drawn(again.cx, "left-panel-strip"));
    assert!(!drawn(again.cx, "left-panel"));
    // Opened again, the key is gone from the file.
    let count = attach(&mut again, dir.store());
    set_open(&mut again, true);
    pass_the_pause(&mut again);
    assert_eq!(writes(&count), 1);
    assert!(
        !dir.text().contains("left_collapsed = on"),
        "{}",
        dir.text()
    );
}

#[gpui::test]
fn a_settings_file_of_version_0_5_0_starts_with_the_panel_open(cx: &mut TestAppContext) {
    let dir = TempDir::new("left-050");
    std::fs::write(
        dir.file(),
        "gitmedussa-settings 1\npanel.left = 310\npanel.right = 450\npanel.details_collapsed = off\n",
    )
    .unwrap();
    let mut rig = open_start(cx, false, start_from(&dir.store()));
    assert!(is_open(&mut rig));
    assert!(drawn(rig.cx, "left-panel"));
    assert_eq!(w(bounds(rig.cx, "left-panel")), 310.);
}

#[gpui::test]
fn a_collapse_writes_the_file_once_and_a_change_that_changes_nothing_writes_nothing(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("left-once");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let count = attach(&mut rig, dir.store());
    set_open(&mut rig, true);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 0, "already open: nothing changed");
    set_open(&mut rig, false);
    set_open(&mut rig, false);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1, "once for the collapse");
    // The width is not written by a collapse.
    assert_eq!(saved(&dir).view.layout.size(LayoutKey::LeftPanel), None);
    // A pointer on the strip and a resize write nothing.
    let at = bounds(rig.cx, "left-panel-strip").center();
    rig.cx.simulate_mouse_move(at, None, Modifiers::none());
    rig.cx.simulate_resize(size(px(900.), px(600.)));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&count), 1);
}

// ---- the cost ----------------------------------------------------------------------------------

#[gpui::test]
fn a_collapsed_panel_draws_none_of_its_content(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&tab_folder("one"), 5);
    for selector in ["lp-filter", "lp-list", "lp-row-0"] {
        assert!(drawn(rig.cx, selector), "`{selector}` is drawn open");
    }
    set_open(&mut rig, false);
    for selector in ["lp-filter", "lp-list", "lp-row-0", "lp-scrollbar"] {
        assert!(!drawn(rig.cx, selector), "`{selector}` is drawn collapsed");
    }
    set_open(&mut rig, true);
    assert!(drawn(rig.cx, "lp-row-0"), "back, with its rows");
}
