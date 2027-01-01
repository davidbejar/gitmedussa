//! The right panel collapses to a thin strip at the right edge while nothing is selected (decided
//! 2026-12-10): when it opens and closes, the strip itself, what the user does by hand, the keys
//! and clicks that end a selection, and what a collapsed panel costs. The worker is a hand that
//! records what is asked (see `diff_wiring_common`).

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{
    GraphView, HIDE_DETAILS, MainView, RIGHT_STRIP_W, SHOW_DETAILS, STRIP_LABEL, Selection,
};
use gpui::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, TestAppContext,
    point, px,
};
use std::time::Duration;

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn w(b: Bounds<Pixels>) -> f32 {
    f32::from(b.size.width)
}

fn is_open(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    rig.main.read_with(cx, |m, _| m.right_panel_open())
}

fn selection(rig: &Rig, cx: &mut VisualTestContext) -> Option<Selection> {
    rig.graph.read_with(cx, |g, _| g.selection())
}

fn set_open(main: &Entity<MainView>, cx: &mut VisualTestContext, open: bool) {
    main.update(cx, |m, cx| m.set_right_panel_open(open, cx));
    cx.run_until_parked();
}

fn window_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.viewport_size().width))
}

/// What the commit worker has been asked so far.
fn requests(rig: &Rig) -> usize {
    rig.log().commits.borrow().len()
}

fn graph_focused(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, app| {
        gpui::Focusable::focus_handle(rig.graph.read(app), app).is_focused(window)
    })
}

/// A tooltip as the window shows it: the words, then the shortcut that toggles the panel.
fn tip(words: &str) -> gpui::SharedString {
    gitmedussa::tooltip_with_key(
        words,
        gitmedussa::TOGGLE_DETAILS_KEY,
        cfg!(target_os = "macos"),
    )
}

/// A second press of a double click on `selector`.
fn double_click(cx: &mut VisualTestContext, selector: &'static str) {
    let position = bounds(cx, selector).center();
    let none = Modifiers::none();
    for click_count in [1, 2] {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: none,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: none,
            click_count,
        });
    }
    cx.run_until_parked();
}

/// What the right panel draws while it is open, whatever it shows.
const PANEL_CONTENT: [&str; 6] = [
    "right-panel",
    "staging-form",
    "details-header",
    "uncommitted-panel",
    "stash-panel",
    "right-panel-resize",
];

// ---- at start, and the automatic rule ----------------------------------------------------------

#[gpui::test]
fn the_window_starts_with_the_panel_collapsed_to_the_strip(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    assert!(!is_open(&rig, cx));
    let strip = bounds(cx, "right-panel-strip");
    assert_eq!(w(strip), RIGHT_STRIP_W);
    assert_eq!(w(strip), 28.);
    assert_eq!(f32::from(strip.right()), window_width(cx));
    for selector in PANEL_CONTENT {
        assert!(
            !drawn(cx, selector),
            "`{selector}` is drawn while collapsed"
        );
    }
    // The centre gets the panel's width less the strip: 1280 - 210 - 28.
    assert_eq!(w(bounds(cx, "centre-slot")), 1042.);
    // The width the panel opens at is untouched.
    assert_eq!(
        rig.main.read_with(cx, |m, cx| m.right_panel_width(cx)),
        px(330.)
    );
}

#[gpui::test]
fn a_click_on_a_commit_opens_the_panel_at_its_width_and_the_strip_goes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    assert!(is_open(&rig, cx));
    assert_eq!(w(bounds(cx, "right-panel")), 330.);
    assert!(drawn(cx, "right-panel-resize"));
    assert!(!drawn(cx, "right-panel-strip"));
    assert_eq!(w(bounds(cx, "centre-slot")), 740.);
}

#[gpui::test]
fn the_keys_open_the_panel_too(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cx.update(|window, app| {
        let focus = gpui::Focusable::focus_handle(rig.graph.read(app), app);
        window.focus(&focus, app);
    });
    cx.simulate_keystrokes("down");
    // The rig shows the uncommitted-changes row, the first row of the list.
    assert_eq!(selection(&rig, cx), Some(Selection::Wip));
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn the_rows_stay_where_they_are_when_the_panel_opens_and_closes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let header = drawn(cx, "graph-header");
    let top = bounds(cx, "graph-row-3").top();
    click(cx, "graph-row-3");
    assert!(is_open(&rig, cx));
    assert_eq!(
        drawn(cx, "graph-header"),
        header,
        "the layout did not change"
    );
    assert_eq!(
        bounds(cx, "graph-row-3").top(),
        top,
        "the row moved under the pointer"
    );
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&rig, cx));
    assert_eq!(drawn(cx, "graph-header"), header);
    assert_eq!(bounds(cx, "graph-row-3").top(), top);
}

#[gpui::test]
fn two_clicks_at_one_place_select_a_row_and_clear_it_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let at = bounds(cx, "graph-row-3").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(selection(&rig, cx), None);
}

#[gpui::test]
fn collapsing_gives_the_freed_width_to_the_message_column(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    let open = rig.graph.read_with(cx, |g, _| g.column_budget());
    cx.simulate_keystrokes("escape");
    let collapsed = rig.graph.read_with(cx, |g, _| g.column_budget());
    assert_eq!(open.mode, collapsed.mode);
    assert_eq!(
        open.meta, collapsed.meta,
        "the columns right of the message keep theirs"
    );
    assert_eq!(open.graph, collapsed.graph, "the graph keeps its own rule");
    let freed = 330. - RIGHT_STRIP_W;
    let labels = collapsed.labels - open.labels;
    assert!((collapsed.message - open.message - (freed - labels)).abs() < 0.5);
    assert!(collapsed.message - open.message > freed / 2.);
}

#[gpui::test]
fn a_click_on_the_uncommitted_row_opens_the_panel_with_its_lists(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "wip-row");
    assert_eq!(selection(&rig, cx), Some(Selection::Wip));
    assert!(is_open(&rig, cx));
    assert!(rig.main.read_with(cx, |m, _| m.uncommitted_shown()));
    assert!(drawn(cx, "uncommitted-panel"));
    // Pressed again, it is cleared like any other row.
    click(cx, "wip-row");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
}

#[gpui::test]
fn the_uncommitted_row_that_goes_while_selected_moves_the_selection_to_head(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "wip-row");
    click(cx, "right-panel-close");
    // The work tree is clean now: the row goes, `HEAD`'s commit (row 0) is selected, and that
    // change of selection opens the panel closed by hand.
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(clean(Some(0))), cx));
    cx.run_until_parked();
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn the_uncommitted_row_that_goes_with_no_head_row_collapses_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // `HEAD` at a commit that is not loaded.
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(900))), cx));
    cx.run_until_parked();
    click(cx, "wip-row");
    assert!(is_open(&rig, cx));
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(clean(Some(900))), cx));
    cx.run_until_parked();
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
}

#[gpui::test]
fn the_arrow_leaves_the_uncommitted_panels_switch_uncovered(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    click(cx, "wip-row");
    let arrow = bounds(cx, "right-panel-close");
    let tree = bounds(cx, "uncommitted-layout-tree");
    assert!(
        tree.right() <= arrow.left(),
        "{tree:?} runs under {arrow:?}"
    );
}

#[gpui::test]
fn a_click_on_a_stash_row_opens_the_panel_with_the_stash(cx: &mut TestAppContext) {
    let mut events = gitmedussa_test_history();
    events.push(gitmedussa_core::LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    let (rig, cx) = open_with(cx, events);
    assert!(!is_open(&rig, cx));
    click(cx, "graph-row-1");
    assert!(
        rig.main.read_with(cx, |m, _| m.stash_shown()),
        "row 1 is the stash"
    );
    assert!(is_open(&rig, cx));
    assert!(drawn(cx, "stash-panel"));
}

/// Four commits in a chain (commit 1 is the stash's own commit in the test above).
fn gitmedussa_test_history() -> Vec<gitmedussa_core::LoadEvent<gitmedussa_core::CommitBatch>> {
    history_from(&[&[1], &[2], &[3], &[]], true)
}

// ---- by hand ------------------------------------------------------------------------------------

#[gpui::test]
fn a_click_on_the_strip_opens_the_panel_with_nothing_selected(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "right-panel-strip");
    assert!(is_open(&rig, cx));
    assert_eq!(selection(&rig, cx), None);
    // Nothing is selected: the panel says so.
    assert!(drawn(cx, "staging-form"));
    assert_eq!(w(bounds(cx, "right-panel")), 330.);
}

#[gpui::test]
fn the_arrow_in_the_header_collapses_the_panel_with_a_commit_selected(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    assert!(drawn(cx, "right-panel-close"));
    click(cx, "right-panel-close");
    assert!(!is_open(&rig, cx));
    assert!(drawn(cx, "right-panel-strip"));
    assert_eq!(
        selection(&rig, cx),
        Some(Selection::Commit(3)),
        "the commit stays selected"
    );
}

#[gpui::test]
fn the_arrow_sits_in_the_header_right_of_everything_else(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    let panel = bounds(cx, "right-panel");
    let header = bounds(cx, "details-header");
    let arrow = bounds(cx, "right-panel-close");
    assert!(arrow.top() >= header.top() && arrow.bottom() <= header.bottom());
    assert!(arrow.right() <= panel.right() && arrow.left() > panel.center().x);
    let date = bounds(cx, "details-relative-date");
    assert!(
        date.right() <= arrow.left(),
        "{date:?} runs under {arrow:?}"
    );
    let _ = rig;
}

#[gpui::test]
fn the_choice_by_hand_holds_until_the_selection_changes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    click(cx, "right-panel-close");
    assert!(!is_open(&rig, cx));
    click(cx, "graph-row-5");
    assert!(
        is_open(&rig, cx),
        "another commit: the automatic rule again"
    );
    // Opened by hand with nothing selected, then a selection that ends: collapsed.
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&rig, cx));
    click(cx, "right-panel-strip");
    assert!(is_open(&rig, cx));
    click(cx, "graph-row-2");
    cx.simulate_keystrokes("escape");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
}

#[gpui::test]
fn the_panel_opens_again_at_the_width_the_user_dragged(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    let total = window_width(cx);
    let handle = bounds(cx, "right-panel-resize").center();
    let none = Modifiers::none();
    let to = point(px(total - 450.), handle.y);
    cx.simulate_mouse_down(handle, MouseButton::Left, none);
    cx.simulate_mouse_move(handle + point(px(-5.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    cx.run_until_parked();
    assert!((w(bounds(cx, "right-panel")) - 450.).abs() < 1.5);
    click(cx, "right-panel-close");
    assert!(
        (f32::from(rig.main.read_with(cx, |m, cx| m.right_panel_width(cx))) - 450.).abs() < 1.5
    );
    click(cx, "right-panel-strip");
    assert!((w(bounds(cx, "right-panel")) - 450.).abs() < 1.5);
}

#[gpui::test]
fn collapsed_the_left_panel_may_take_the_room_the_right_panel_left(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    cx.run_until_parked();
    let handle = bounds(cx, "left-panel-resize").center();
    let none = Modifiers::none();
    let to = point(px(470.), handle.y);
    cx.simulate_mouse_down(handle, MouseButton::Left, none);
    cx.simulate_mouse_move(handle + point(px(5.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    cx.run_until_parked();
    // Open, 1000 - 330 - 360 would leave only 310.
    let left = f32::from(rig.main.read_with(cx, |m, cx| m.left_panel_width(cx)));
    assert!((left - 470.).abs() < 1.5, "{left}");
    assert!(w(bounds(cx, "centre-slot")) >= 360. - 0.5);
}

#[gpui::test]
fn on_the_error_page_the_strip_leaves_the_keys_with_the_window(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rig.main.update(cx, |m, cx| {
        m.show_error(gitmedussa_core::Error::GitNotFound, cx)
    });
    cx.run_until_parked();
    click(cx, "right-panel-strip");
    assert!(is_open(&rig, cx));
    let root = cx.update(|window, app| {
        gpui::Focusable::focus_handle(rig.main.read(app), app).is_focused(window)
    });
    assert!(root, "the graph is not drawn: the window keeps the keys");
    assert!(!graph_focused(&rig, cx));
}

// ---- the strip ----------------------------------------------------------------------------------

#[gpui::test]
fn the_strip_has_the_glyph_at_the_top_and_its_label_written_down_it(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    let strip = bounds(cx, "right-panel-strip");
    let arrow = bounds(cx, "right-panel-strip-glyph");
    assert!(strip.contains(&arrow.center()));
    assert!(
        arrow.top() - strip.top() < px(24.),
        "the glyph is at the top"
    );
    assert_eq!(STRIP_LABEL, "Details");
    let mut above = arrow.bottom();
    for i in 0..STRIP_LABEL.len() {
        let letter = bounds(cx, leak(format!("right-panel-strip-letter-{i}")));
        assert!(
            letter.top() >= above - px(0.5),
            "letter {i} is below the one above"
        );
        assert!(
            (letter.center().x - strip.center().x).abs() < px(1.),
            "letter {i} is centred"
        );
        above = letter.bottom();
    }
    assert!(
        cx.debug_bounds(leak(format!(
            "right-panel-strip-letter-{}",
            STRIP_LABEL.len()
        )))
        .is_none()
    );
}

#[gpui::test]
fn the_whole_strip_is_clickable(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let strip = bounds(cx, "right-panel-strip");
    // Near the bottom, far from the arrow and the label.
    let at = point(strip.center().x, strip.bottom() - px(10.));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn the_strip_says_show_details_when_the_pointer_rests_on_it(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    assert_eq!(SHOW_DETAILS, "Show details");
    let at = bounds(cx, "right-panel-strip").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(drawn(cx, leak(format!("text-tip: {}", tip(SHOW_DETAILS)))));
}

#[gpui::test]
fn the_arrow_says_hide_details_when_the_pointer_rests_on_it(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    click(cx, "graph-row-3");
    assert_eq!(HIDE_DETAILS, "Hide details");
    let at = bounds(cx, "right-panel-close").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(drawn(cx, leak(format!("text-tip: {}", tip(HIDE_DETAILS)))));
}

/// Whether the open diff of `rig` has the keyboard.
fn diff_focused(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    let diff = rig.diff(cx).expect("a diff is open");
    cx.update(|window, app| gpui::Focusable::focus_handle(diff.read(app), app).is_focused(window))
}

#[gpui::test]
fn after_a_click_on_the_strip_or_the_arrow_an_open_diff_keeps_the_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    // A click on a file gives the list the keys (DES-0141): Right hands them to the diff.
    cx.simulate_keystrokes("right");
    assert!(diff_focused(&rig, cx));
    click(cx, "right-panel-close");
    assert!(rig.has_diff(cx), "closing the panel keeps the diff");
    assert!(diff_focused(&rig, cx), "after the arrow");
    click(cx, "right-panel-strip");
    assert!(diff_focused(&rig, cx), "after the strip");
    // The next key goes to the diff: Escape closes it.
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
}

#[gpui::test]
fn after_a_click_on_the_strip_or_the_arrow_the_graph_keeps_the_keys(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    click(cx, "right-panel-close");
    assert!(graph_focused(&rig, cx));
    click(cx, "right-panel-strip");
    assert!(graph_focused(&rig, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(4)));
}

// ---- what it costs ------------------------------------------------------------------------------

#[gpui::test]
fn closed_by_hand_the_panel_lays_out_nothing_of_its_content(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    assert!(drawn(cx, "details-header"));
    click(cx, "right-panel-close");
    for selector in PANEL_CONTENT {
        assert!(
            !drawn(cx, selector),
            "`{selector}` is drawn while collapsed"
        );
    }
}

#[gpui::test]
fn opening_again_reads_nothing_that_is_loaded(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let generation = select_commit(&rig, cx);
    let asked = requests(&rig);
    assert_eq!(asked, 1);
    click(cx, "right-panel-close");
    click(cx, "right-panel-strip");
    assert_eq!(requests(&rig), asked, "nothing is asked again");
    assert_eq!(
        rig.panel
            .read_with(cx, |p, _| p.shown().map(|s| s.generation)),
        Some(generation),
        "the commit shown is the one that was loaded"
    );
    assert!(drawn(cx, "details-row-0"), "its files are there at once");
}

#[gpui::test]
fn opening_and_closing_draws_the_graph_once_at_its_new_width(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    let notified = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = notified.clone();
    let _watch = cx.update(|_, app| {
        app.observe(&rig.graph, move |_: Entity<GraphView>, _| {
            counter.set(counter.get() + 1)
        })
    });
    set_open(&rig.main, cx, false);
    assert_eq!(notified.get(), 0, "the graph asked for another draw");
    let centre = w(bounds(cx, "centre-slot"));
    assert_eq!(centre, 1042.);
    let budget = rig.graph.read_with(cx, |g, _| g.column_budget());
    let sum = budget.labels + budget.graph + budget.message + budget.meta + 14.;
    assert!((sum - centre).abs() < 0.5, "{budget:?} for {centre}");
    set_open(&rig.main, cx, true);
    assert_eq!(notified.get(), 0, "the graph asked for another draw");
    let budget = rig.graph.read_with(cx, |g, _| g.column_budget());
    let sum = budget.labels + budget.graph + budget.message + budget.meta + 14.;
    assert!((sum - 740.).abs() < 0.5, "{budget:?}");
}

#[gpui::test]
fn at_fractional_scales_the_width_the_window_gives_the_graph_settles(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    for scale in [1.25, 1.5, 1.75] {
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        // A left panel at a width that is no whole number of device pixels.
        let handle = bounds(cx, "left-panel-resize").center();
        let none = Modifiers::none();
        let to = point(px(301.3), handle.y);
        cx.simulate_mouse_down(handle, MouseButton::Left, none);
        cx.simulate_mouse_move(handle + point(px(5.), px(0.)), MouseButton::Left, none);
        cx.simulate_mouse_move(to, MouseButton::Left, none);
        cx.simulate_mouse_up(to, MouseButton::Left, none);
        cx.run_until_parked();
        for open in [true, false] {
            set_open(&rig.main, cx, open);
            let notified = std::rc::Rc::new(std::cell::Cell::new(0));
            let counter = notified.clone();
            let _watch = cx.update(|_, app| {
                app.observe(&rig.graph, move |_: Entity<GraphView>, _| {
                    counter.set(counter.get() + 1)
                })
            });
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            assert_eq!(
                notified.get(),
                0,
                "scale {scale}, open {open}: the graph drew again"
            );
        }
    }
}

// ---- ending a selection -------------------------------------------------------------------------

#[gpui::test]
fn escape_clears_the_selection_and_the_panel_collapses(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
    // The details panel let go of the commit, and the worker was told.
    assert!(rig.panel.read_with(cx, |p, _| p.shown().is_none()));
}

#[gpui::test]
fn escape_first_closes_an_open_diff_and_clears_the_selection_when_pressed_again(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    assert!(rig.has_diff(cx));
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx), "the first Escape closes the diff");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    assert!(is_open(&rig, cx));
    cx.simulate_keystrokes("escape");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
}

#[gpui::test]
fn a_click_on_the_selected_row_clears_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
    click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn a_double_click_on_a_row_leaves_it_selected(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    double_click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn a_double_click_on_the_selected_row_clears_the_selection_once(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    assert!(is_open(&rig, cx));
    // The first press clears; the second press of the same double click is ignored.
    double_click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
    // A later single click selects as usual.
    click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    assert!(is_open(&rig, cx));
}

#[gpui::test]
fn in_the_one_column_graph_a_click_on_the_selected_row_closes_the_diff_first(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    assert!(drawn(cx, "narrow-row-3"));
    click(cx, "narrow-row-3");
    assert!(!rig.has_diff(cx), "the diff closed");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    assert!(is_open(&rig, cx));
    // The full graph is back: a click on the selected row now clears it.
    click(cx, "graph-row-3");
    assert_eq!(selection(&rig, cx), None);
    assert!(!is_open(&rig, cx));
}

#[gpui::test]
fn escape_with_nothing_selected_changes_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "right-panel-strip");
    cx.simulate_keystrokes("escape");
    assert!(
        is_open(&rig, cx),
        "opened by hand, and no selection changed"
    );
}

// ---- the repository goes away -------------------------------------------------------------------

#[gpui::test]
fn closing_the_repository_collapses_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert!(!is_open(&rig, cx));
    assert!(drawn(cx, "right-panel-strip"));
}

#[gpui::test]
fn opening_another_repository_collapses_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "right-panel-strip");
    assert!(is_open(&rig, cx));
    rig.main.update(cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("projects").join("other"), cx)
    });
    cx.run_until_parked();
    assert!(!is_open(&rig, cx));
}
