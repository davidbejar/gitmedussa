//! The panel keys while the file history is open: they work and the history stays. (The stand-in
//! `git` is the one of `history_window`.)

mod history_window;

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
