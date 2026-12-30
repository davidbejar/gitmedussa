//! The panel keys while the file history is open: they work and the history stays. (The stand-in
//! `git` is the one of `history_window`.)

mod history_window;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY};
use gpui::TestAppContext;

#[gpui::test]
fn the_keys_work_while_the_file_history_is_open(cx: &mut TestAppContext) {
    let (world, cx) = history_window::open(cx, "side-keys", "pass", history_window::Head::Unknown);
    history_window::show(&world, cx, world.commits.main[0]);
    assert!(world.main.read_with(cx, |m, _| m.has_history()));
    cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(!world.main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(world.main.read_with(cx, |m, _| m.has_history()));
    cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(world.main.read_with(cx, |m, _| m.right_panel_open()));
    assert!(world.main.read_with(cx, |m, _| m.has_history()));
}

/// With the left panel collapsed the file history gets the centre the strip leaves: it starts at
/// the strip's edge (28 points, not the panel's width), ends where the right panel starts, and
/// its list keeps a width between its limits. The window hands the history `total - left - right`
/// with the width that is drawn, not the wanted one.
#[gpui::test]
fn the_history_takes_the_room_of_a_collapsed_left_panel(cx: &mut TestAppContext) {
    let (world, cx) = history_window::open(cx, "side-room", "pass", history_window::Head::Unknown);
    history_window::show(&world, cx, world.commits.main[0]);
    let view =
        |cx: &mut crate::visual::VisualTestContext| cx.debug_bounds("history-view").expect("drawn");
    let open_view = view(cx);
    let left_open_width = f32::from(
        cx.debug_bounds("left-panel")
            .expect("the panel is open")
            .size
            .width,
    );
    world
        .main
        .update(cx, |m, cx| m.set_left_panel_open(false, cx));
    cx.run_until_parked();
    let strip = cx.debug_bounds("left-panel-strip").expect("the strip");
    let strip_width = f32::from(strip.size.width);
    let collapsed_view = view(cx);
    assert_eq!(
        f32::from(collapsed_view.left()),
        f32::from(strip.right()),
        "the history starts at the strip's edge"
    );
    let gained = f32::from(collapsed_view.size.width) - f32::from(open_view.size.width);
    assert!(
        (gained - (left_open_width - strip_width)).abs() < 1.5,
        "the history gained the panel's width less the strip's: {gained}"
    );
    // The right edge did not move.
    assert!((f32::from(collapsed_view.right()) - f32::from(open_view.right())).abs() < 1.5);
    // The list is between its limits and the rest of the screen has room.
    let list = f32::from(
        cx.debug_bounds("history-list")
            .expect("the list")
            .size
            .width,
    );
    assert!((220. - 0.5..=560. + 0.5).contains(&list), "{list}");
    assert!(f32::from(collapsed_view.size.width) - list > 100.);
    // Open again: back where it was.
    world
        .main
        .update(cx, |m, cx| m.set_left_panel_open(true, cx));
    cx.run_until_parked();
    let back = view(cx);
    assert_eq!(back.size.width, open_view.size.width);
}
