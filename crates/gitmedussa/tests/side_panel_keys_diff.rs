//! The panel keys while a diff is open: they work and the diff stays.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY};
use gpui::TestAppContext;

#[gpui::test]
fn the_keys_work_while_a_diff_is_open(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_main_keys);
    let (rig, cx) = diff_wiring_common::open(cx);
    diff_wiring_common::select_commit(&rig, cx);
    diff_wiring_common::click(cx, "details-row-0");
    rig.answer(cx, diff_wiring_common::text("a\n", "b\n"));
    assert!(rig.has_diff(cx));
    cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(!rig.main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(rig.has_diff(cx), "the diff stays");
    cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(!rig.main.read_with(cx, |m, _| m.right_panel_open()));
    assert!(rig.has_diff(cx), "the diff stays");
    cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(rig.main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(rig.main.read_with(cx, |m, _| m.right_panel_open()));
}
