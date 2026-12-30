//! The keys that show and hide the two side panels: Cmd+B (Ctrl+B) for the left panel and
//! Cmd+Alt+B (Ctrl+Alt+B) for the right one. They clash with no key the product binds, they work
//! with the graph on the screen (the diff and the file history are in `side_panel_keys_diff` and
//! `side_panel_keys_history`), they do not type a letter, and they do nothing behind the finder.

mod common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{
    OpenFinder, StartState, ToggleBranchesPanel, ToggleDetailsPanel, TOGGLE_BRANCHES_KEY,
    TOGGLE_DETAILS_KEY,
};
use gpui::{Focusable, Keystroke, TestAppContext};
use tabs_common::{folder, open_start, Rig};

fn left_open(rig: &mut Rig<'_>) -> bool {
    rig.main.read_with(rig.cx, |m, cx| m.left_panel_open(cx))
}

fn right_open(rig: &mut Rig<'_>) -> bool {
    rig.main.read_with(rig.cx, |m, _| m.right_panel_open())
}

// ---- no key is taken twice ----------------------------------------------------------------------

/// Every key the product binds, as the application binds them at start.
fn bind_everything(cx: &mut gpui::App) {
    gitmedussa::bind_graph_keys(cx);
    gitmedussa::bind_diff_keys(cx);
    gitmedussa::bind_history_keys(cx);
    gitmedussa::bind_file_view_keys(cx);
    gitmedussa::bind_filter_keys(cx);
    gitmedussa::bind_main_keys(cx);
}

#[gpui::test]
fn no_key_the_product_binds_is_the_key_of_a_toggle_on_this_system(cx: &mut TestAppContext) {
    cx.update(bind_everything);
    for (key, action) in [
        (TOGGLE_BRANCHES_KEY, "main_window::ToggleBranchesPanel"),
        (TOGGLE_DETAILS_KEY, "main_window::ToggleDetailsPanel"),
    ] {
        let stroke = Keystroke::parse(key).expect("a key");
        let bound = cx.update(|cx| cx.all_bindings_for_input(&[stroke]));
        let names: Vec<&str> = bound.iter().map(|b| b.action().name()).collect();
        assert_eq!(names, [action], "{key} is bound to nothing else");
    }
}

/// Every key string the product binds on either system, written out: the proof for the system
/// this test does not run on. Keep it equal to the bindings (the test above checks the host's).
const MAC: &[&str] = &[
    "cmd-o",
    "cmd-w",
    "ctrl-tab",
    "ctrl-shift-tab",
    "cmd-1",
    "cmd-2",
    "cmd-3",
    "cmd-4",
    "cmd-5",
    "cmd-6",
    "cmd-7",
    "cmd-8",
    "cmd-9",
    "cmd-f",
    "cmd-r",
    "cmd-q",
    "cmd-p",
    "cmd-shift-p",
    "cmd-a",
    "cmd-c",
    "cmd-x",
    "cmd-v",
    "cmd-left",
    "cmd-right",
];
const WINDOWS: &[&str] = &[
    "ctrl-o",
    "ctrl-w",
    "ctrl-tab",
    "ctrl-shift-tab",
    "ctrl-1",
    "ctrl-2",
    "ctrl-3",
    "ctrl-4",
    "ctrl-5",
    "ctrl-6",
    "ctrl-7",
    "ctrl-8",
    "ctrl-9",
    "ctrl-f",
    "ctrl-r",
    "f5",
    "ctrl-p",
    "ctrl-shift-p",
    "ctrl-a",
    "ctrl-c",
    "ctrl-x",
    "ctrl-v",
];

#[test]
fn the_toggle_keys_are_in_neither_systems_inventory_of_bound_keys() {
    for key in ["cmd-b", "cmd-alt-b"] {
        assert!(!MAC.contains(&key), "{key}");
    }
    for key in ["ctrl-b", "ctrl-alt-b"] {
        assert!(!WINDOWS.contains(&key), "{key}");
    }
    // The product's own constants are those keys.
    if cfg!(target_os = "macos") {
        assert_eq!(
            (TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY),
            ("cmd-b", "cmd-alt-b")
        );
    } else {
        assert_eq!(
            (TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY),
            ("ctrl-b", "ctrl-alt-b")
        );
    }
}

// ---- what the keys do -----------------------------------------------------------------------------

#[gpui::test]
fn the_left_key_shows_and_hides_the_left_panel(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(left_open(&mut rig));
    rig.cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(!left_open(&mut rig));
    assert!(rig.cx.debug_bounds("left-panel-strip").is_some());
    rig.cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(left_open(&mut rig));
    assert!(rig.cx.debug_bounds("left-panel").is_some());
}

#[gpui::test]
fn the_right_key_shows_and_hides_the_right_panel_with_nothing_selected(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(!right_open(&mut rig), "collapsed with nothing selected");
    // As a click on the strip does: it opens by hand, and the arrow closes it again.
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(right_open(&mut rig));
    assert!(rig.cx.debug_bounds("right-panel").is_some());
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(!right_open(&mut rig));
    assert!(rig.cx.debug_bounds("right-panel-strip").is_some());
}

#[gpui::test]
fn the_right_key_hides_the_panel_of_a_selected_commit_and_keeps_the_selection(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&folder("one"), 8);
    let graph = rig.graph();
    rig.cx.simulate_keystrokes("down");
    assert!(graph.read_with(rig.cx, |g, _| g.selection()).is_some());
    assert!(right_open(&mut rig));
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(!right_open(&mut rig));
    assert!(graph.read_with(rig.cx, |g, _| g.selection()).is_some());
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(right_open(&mut rig));
}

#[gpui::test]
fn the_keys_leave_the_keyboard_where_it_was_and_the_left_key_in_the_filter_box_collapses_it(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&folder("one"), 5);
    let search = rig.main.read_with(rig.cx, |m, _| m.search_input());
    rig.cx.update(|window, app| {
        let focus = search.focus_handle(app);
        window.focus(&focus, app);
    });
    rig.cx.run_until_parked();
    rig.cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    assert!(!left_open(&mut rig), "the left key works in a text box");
    assert_eq!(search.read_with(rig.cx, |s, _| s.text().to_string()), "");
    let still = rig
        .cx
        .update(|window, app| search.focus_handle(app).is_focused(window));
    assert!(still, "the search box keeps the keyboard");
}

#[gpui::test]
fn the_right_key_types_no_letter_and_works_in_a_text_box_where_it_cannot_be_a_character(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&folder("one"), 5);
    let search = rig.main.read_with(rig.cx, |m, _| m.search_input());
    rig.cx.update(|window, app| {
        let focus = search.focus_handle(app);
        window.focus(&focus, app);
    });
    rig.cx.run_until_parked();
    let before = right_open(&mut rig);
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert_eq!(search.read_with(rig.cx, |s, _| s.text().to_string()), "");
    // On macOS Cmd+Alt+B is no character, so it works; on Windows Ctrl+Alt is AltGr on many
    // keyboards, where B can be a character (Czech and Slovak), so a text box keeps it.
    let toggles_in_a_text_box = cfg!(target_os = "macos");
    assert_eq!(right_open(&mut rig), before != toggles_in_a_text_box);
}

#[gpui::test]
fn the_keys_do_nothing_behind_the_finder(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.cx.dispatch_action(OpenFinder);
    rig.cx.run_until_parked();
    assert!(rig.main.read_with(rig.cx, |m, _| m.finder_view().is_some()));
    rig.cx.simulate_keystrokes(TOGGLE_BRANCHES_KEY);
    rig.cx.simulate_keystrokes(TOGGLE_DETAILS_KEY);
    assert!(left_open(&mut rig));
    assert!(!right_open(&mut rig));
}

#[gpui::test]
fn the_actions_do_the_same_as_the_keys(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.cx.dispatch_action(ToggleBranchesPanel);
    rig.cx.run_until_parked();
    assert!(!left_open(&mut rig));
    rig.cx.dispatch_action(ToggleDetailsPanel);
    rig.cx.run_until_parked();
    assert!(right_open(&mut rig));
}

// ---- the Windows rule, tried on any system ---------------------------------------------------------

#[test]
fn the_right_key_has_no_context_on_macos_and_not_in_a_text_box_on_windows() {
    assert_eq!(gitmedussa::toggle_details_context(true), None);
    assert_eq!(
        gitmedussa::toggle_details_context(false),
        Some("!TextInput")
    );
}

#[test]
fn the_text_box_free_predicate_is_true_in_the_window_and_false_in_a_text_box() {
    let predicate = gpui::KeyBindingContextPredicate::parse("!TextInput").unwrap();
    let ctx = |s: &str| gpui::KeyContext::parse(s).unwrap();
    assert!(predicate.eval(&[ctx("Shell")]));
    assert!(predicate.eval(&[ctx("Shell"), ctx("Graph")]));
    assert!(!predicate.eval(&[ctx("Shell"), ctx("TextInput")]));
    // GPUI's own rule, the reason a lookup through the window finds nothing while nothing is
    // focused: with an empty stack the negation is false too.
    assert!(!predicate.eval(&[]));
}

/// The Windows binding, bound here under another name on any host: it fires in the window and
/// does not in a text box. (The product binds `Ctrl+Alt+B` this way on Windows only.)
#[gpui::test]
fn the_windows_binding_fires_outside_a_text_box_and_not_in_one(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "ctrl-alt-shift-b",
            ToggleDetailsPanel,
            gitmedussa::toggle_details_context(false),
        )]);
    });
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_and_load(&folder("one"), 5);
    rig.cx.simulate_keystrokes("ctrl-alt-shift-b");
    assert!(right_open(&mut rig), "outside a text box it fires");
    let search = rig.main.read_with(rig.cx, |m, _| m.search_input());
    rig.cx.update(|window, app| {
        let focus = search.focus_handle(app);
        window.focus(&focus, app);
    });
    rig.cx.run_until_parked();
    rig.cx.simulate_keystrokes("ctrl-alt-shift-b");
    assert!(right_open(&mut rig), "in a text box it does nothing");
}

/// The same binding on the welcome screen, where nothing inside the window has the keyboard: the
/// window's own element must carry a context, or `!TextInput` is false on an empty stack and the
/// key does nothing there (found by the Windows build of CI).
#[gpui::test]
fn the_windows_binding_fires_on_the_welcome_screen_too(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "ctrl-alt-shift-b",
            ToggleDetailsPanel,
            gitmedussa::toggle_details_context(false),
        )]);
    });
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(!right_open(&mut rig));
    rig.cx.simulate_keystrokes("ctrl-alt-shift-b");
    assert!(right_open(&mut rig));
    rig.cx.simulate_keystrokes("ctrl-alt-shift-b");
    assert!(!right_open(&mut rig));
}
