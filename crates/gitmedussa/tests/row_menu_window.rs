//! The right-click menu on a commit row of the graph (DES-0157): which rows have one, what it
//! offers in each shape, what its choices do, and what it leaves alone (the label's own menu, the
//! selection, the keyboard). In the main window, on GPUI's test platform.

#[path = "common/visual.rs"]
mod visual;
#[path = "diff_wiring_common/mod.rs"]
mod worker;

use crate::visual::VisualTestContext;
use gitmedussa::{RowMenuRequested, Session};
use gitmedussa_core::{GitRef, LoadEvent, RefKind};
use gpui::{
    Focusable, Modifiers, MouseButton, Point, ScrollDelta, ScrollEvent, TestAppContext, point, px,
    size,
};
use std::cell::Cell;
use std::rc::Rc;
use worker::*;

fn git_ref(kind: RefKind, name: &str, target: u32) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: kind == RefKind::LocalBranch && name == "main",
    }
}

fn local(name: &str, target: u32) -> GitRef {
    git_ref(RefKind::LocalBranch, name, target)
}

fn remote(name: &str, target: u32) -> GitRef {
    git_ref(RefKind::RemoteBranch, name, target)
}

/// Commit 0 carries main and origin/main; commit 2 the five branches b1 to b4 and origin/b1;
/// commit 4 feature/a; commit 6 the tag v1.0; the others nothing. A straight line of `total`
/// commits, so that hiding a branch hides none of them.
fn refs() -> Vec<GitRef> {
    vec![
        local("main", 0),
        remote("origin/main", 0),
        local("b1", 2),
        local("b2", 2),
        local("b3", 2),
        local("b4", 2),
        remote("origin/b1", 2),
        local("feature/a", 4),
        git_ref(RefKind::Tag, "v1.0", 6),
    ]
}

fn line(total: u32) -> Vec<Vec<u32>> {
    (0..total)
        .map(|k| if k + 1 < total { vec![k + 1] } else { vec![] })
        .collect()
}

fn events(total: u32, work_tree: bool) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let parents = line(total);
    let slices: Vec<&[u32]> = parents.iter().map(Vec::as_slice).collect();
    let mut events = history_from(&slices, work_tree);
    events.push(LoadEvent::RefsKnown(refs()));
    events.push(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    });
    events
}

struct Open<'a> {
    rig: Rig,
    cx: &'a mut VisualTestContext,
    /// How many row menus the graph asked for.
    asked: Rc<Cell<u32>>,
}

fn open_events(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<gitmedussa_core::CommitBatch>>,
) -> Open<'_> {
    cx.update(gitmedussa::bind_main_keys);
    cx.update(gitmedussa::bind_menu_keys);
    cx.update(gitmedussa::bind_overlay_keys);
    let (rig, cx) = open_with(cx, events);
    cx.update(|window, _| window.activate_window());
    let asked = Rc::new(Cell::new(0));
    let count = Rc::clone(&asked);
    cx.update(|_, app| {
        app.subscribe(&rig.graph, move |_, _: &RowMenuRequested, _| {
            count.set(count.get() + 1)
        })
        .detach()
    });
    cx.run_until_parked();
    Open { rig, cx, asked }
}

fn open(cx: &mut TestAppContext) -> Open<'_> {
    open_events(cx, events(12, false))
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn center(cx: &mut VisualTestContext, selector: String) -> Point<gpui::Pixels> {
    cx.debug_bounds(leak(selector.clone()))
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
        .center()
}

fn right_click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

/// A right-click on the message of commit row `row`, away from its labels.
fn right_click_row(cx: &mut VisualTestContext, row: u32) {
    let bounds = cx
        .debug_bounds(leak(format!("graph-row-{row}")))
        .unwrap_or_else(|| panic!("row {row} is not drawn"));
    let at = point(bounds.right() - px(60.), bounds.center().y);
    right_click(cx, at);
}

/// The open menu's lines: (label, enabled, has a submenu); none when no menu is open.
fn menu(o: &mut Open) -> Option<Vec<(String, bool, bool)>> {
    let menu = o.rig.main.read_with(o.cx, |m, _| m.file_menu())?;
    Some(menu.read_with(o.cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|i| (i.label.to_string(), i.enabled, i.has_submenu()))
            .collect()
    }))
}

fn words(o: &mut Open) -> Option<Vec<String>> {
    menu(o).map(|lines| lines.into_iter().map(|l| l.0).collect())
}

fn choose(cx: &mut VisualTestContext, n: usize) {
    let at = center(cx, format!("context-menu-item-{n}"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn hidden(o: &mut Open, branch: &GitRef) -> bool {
    o.rig.graph.read_with(o.cx, |g, _| g.is_hidden(branch))
}

#[gpui::test]
fn a_commit_with_two_branches_offers_hide_and_solo_of_each_then_show_all(cx: &mut TestAppContext) {
    let mut o = open(cx);
    right_click_row(o.cx, 0);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        [
            "Hide main",
            "Solo main",
            "Hide origin/main",
            "Solo origin/main",
            "Show all"
        ]
    );
    let lines = menu(&mut o).unwrap();
    assert!(!lines[4].1, "nothing is hidden: Show all is off");
    assert!(o.cx.debug_bounds("context-menu-separator-2").is_some());
    assert!(o.cx.debug_bounds("context-menu-item-icon-0").is_some());
    choose(o.cx, 1);
    assert!(hidden(&mut o, &remote("origin/main", 0)));
    assert!(hidden(&mut o, &local("b1", 2)));
    assert!(!hidden(&mut o, &local("main", 0)), "main alone is shown");
    assert_eq!(words(&mut o), None, "the menu closes on a choice");
    // Show all works now, from any row.
    right_click_row(o.cx, 0);
    let lines = menu(&mut o).unwrap();
    assert!(lines.last().unwrap().1);
    let last = lines.len() - 1;
    choose(o.cx, last);
    assert_eq!(o.rig.graph.read_with(o.cx, |g, _| g.hidden_count()), 0);
}

#[gpui::test]
fn five_branches_open_a_submenu_each(cx: &mut TestAppContext) {
    let mut o = open(cx);
    right_click_row(o.cx, 2);
    let lines = menu(&mut o).expect("a menu is open");
    let names: Vec<_> = lines.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(names, ["b1", "b2", "b3", "b4", "origin/b1", "Show all"]);
    assert!(lines[..5].iter().all(|l| l.2), "each branch has a submenu");
    choose(o.cx, 1);
    assert!(o.cx.debug_bounds("context-menu-submenu").is_some());
    let at = center(o.cx, "context-menu-subitem-0".into());
    o.cx.simulate_click(at, Modifiers::none());
    o.cx.run_until_parked();
    assert!(hidden(&mut o, &local("b2", 2)));
    assert!(!hidden(&mut o, &local("b1", 2)));
    assert_eq!(words(&mut o), None);
}

#[gpui::test]
fn a_commit_with_no_branch_offers_the_same_shape_greyed_out_with_a_note(cx: &mut TestAppContext) {
    let mut o = open(cx);
    right_click_row(o.cx, 7);
    let lines = menu(&mut o).expect("a menu is open");
    assert_eq!(
        lines,
        [
            ("Hide".into(), false, false),
            ("Solo".into(), false, false),
            ("This commit has no branch".into(), false, false),
            ("Show all".into(), false, false),
        ]
    );
    assert!(o.cx.debug_bounds("context-menu-note-2").is_some());
}

#[gpui::test]
fn a_hidden_branch_whose_commit_is_still_shown_is_listed_with_show(cx: &mut TestAppContext) {
    let mut o = open(cx);
    let feature = local("feature/a", 4);
    o.rig.graph.update(o.cx, |g, cx| g.hide(&feature, cx));
    o.cx.run_until_parked();
    // Main reaches commit 4: its row stays, without the label.
    right_click_row(o.cx, 4);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        ["Show feature/a", "Solo feature/a", "Show all"]
    );
    assert!(menu(&mut o).unwrap()[2].1, "something is hidden");
    choose(o.cx, 0);
    assert!(!hidden(&mut o, &feature));
}

#[gpui::test]
fn a_right_click_on_a_branch_label_opens_the_label_s_menu_only(cx: &mut TestAppContext) {
    let mut o = open(cx);
    let at = center(o.cx, "graph-row-4-label-0".into());
    right_click(o.cx, at);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        ["Hide", "Solo", "Show all"]
    );
    assert_eq!(o.asked.get(), 0, "the row asked for no menu");
}

#[gpui::test]
fn a_right_click_on_a_tag_label_opens_the_row_s_menu(cx: &mut TestAppContext) {
    let mut o = open(cx);
    let at = center(o.cx, "graph-row-6-label-0".into());
    right_click(o.cx, at);
    assert_eq!(
        words(&mut o).expect("a menu is open")[2],
        "This commit has no branch"
    );
    assert_eq!(o.asked.get(), 1);
}

#[gpui::test]
fn the_selection_stays_and_escape_gives_the_keyboard_back_to_the_graph(cx: &mut TestAppContext) {
    let mut o = open(cx);
    click(o.cx, "graph-row-3");
    let selected = o.rig.graph.read_with(o.cx, |g, _| g.selected_commit_id());
    assert_eq!(selected, Some(oid(3)));
    right_click_row(o.cx, 0);
    assert!(words(&mut o).is_some());
    assert_eq!(
        o.rig.graph.read_with(o.cx, |g, _| g.selected_commit_id()),
        selected,
        "a right-click does not select"
    );
    o.cx.simulate_keystrokes("escape");
    assert_eq!(words(&mut o), None);
    let focus = o.rig.graph.read_with(o.cx, gpui::Focusable::focus_handle);
    o.cx.update(|window, _| assert!(focus.is_focused(window)));
    assert_eq!(
        o.rig.graph.read_with(o.cx, |g, _| g.selected_commit_id()),
        selected
    );
}

#[gpui::test]
fn a_right_click_on_another_row_moves_the_menu_there(cx: &mut TestAppContext) {
    let mut o = open(cx);
    right_click_row(o.cx, 0);
    assert_eq!(words(&mut o).unwrap()[0], "Hide main");
    right_click_row(o.cx, 4);
    assert_eq!(words(&mut o).unwrap()[0], "Hide feature/a");
}

#[gpui::test]
fn a_right_click_after_a_key_without_moving_the_pointer_opens_the_menu(cx: &mut TestAppContext) {
    let mut o = open(cx);
    click(o.cx, "graph-row-3");
    let bounds = o.cx.debug_bounds("graph-row-4").unwrap();
    let at = point(bounds.right() - px(60.), bounds.center().y);
    o.cx.simulate_mouse_move(at, None, Modifiers::none());
    o.cx.simulate_keystrokes("down");
    right_click(o.cx, at);
    assert_eq!(words(&mut o).unwrap()[0], "Hide feature/a");
}

#[gpui::test]
fn the_row_is_found_in_a_scrolled_list(cx: &mut TestAppContext) {
    let total = 300;
    let mut events = events(total, false);
    // One more branch, far down.
    for event in &mut events {
        if let LoadEvent::RefsKnown(refs) = event {
            refs.push(local("deep", 250));
        }
    }
    let mut o = open_events(cx, events);
    let list = o.cx.debug_bounds("graph-list").unwrap();
    o.cx.simulate_event(ScrollEvent {
        position: list.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-34. * 240.))),
        ..Default::default()
    });
    o.cx.run_until_parked();
    right_click_row(o.cx, 250);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        ["Hide deep", "Solo deep", "Show all"]
    );
}

/// At a fractional scale a row is a whole number of device pixels, so it is not 34 points high
/// (42.5 device pixels at 1.25 are not a whole number): far down the list, rows found from 34
/// points would be rows away from the one under the pointer.
#[gpui::test]
fn the_row_is_found_far_down_the_list_at_fractional_scales(cx: &mut TestAppContext) {
    let total = 300;
    let mut events = events(total, false);
    for event in &mut events {
        if let LoadEvent::RefsKnown(refs) = event {
            refs.push(local("deep", 250));
        }
    }
    let mut o = open_events(cx, events);
    for scale in [1.25, 1.75] {
        o.cx.simulate_scale_factor_change(scale);
        o.cx.run_until_parked();
        o.rig.graph.update(o.cx, |g, cx| g.scroll_to_row(240, cx));
        o.cx.run_until_parked();
        right_click_row(o.cx, 250);
        assert_eq!(
            words(&mut o).expect("a menu is open"),
            ["Hide deep", "Solo deep", "Show all"],
            "at scale {scale}"
        );
        o.cx.simulate_keystrokes("escape");
        assert_eq!(words(&mut o), None);
    }
}

/// Commit 0 is the tip of `side` alone, commit 1 of `main`; both lead into a line. With `side`
/// hidden, commit 0 is not drawn and `main`'s commit is the first row: its menu is `main`'s,
/// found among the rows that are shown.
#[gpui::test]
fn the_row_menu_reads_the_rows_that_are_shown_while_a_branch_is_hidden(cx: &mut TestAppContext) {
    let parents: Vec<Vec<u32>> = (0..10u32)
        .map(|k| match k {
            0 => vec![2],
            9 => vec![],
            k => vec![k + 1],
        })
        .collect();
    let slices: Vec<&[u32]> = parents.iter().map(Vec::as_slice).collect();
    let mut events = history_from(&slices, false);
    events.push(LoadEvent::RefsKnown(vec![
        local("side", 0),
        local("main", 1),
    ]));
    events.push(LoadEvent::Finished {
        total: 10,
        stashes_unresolved: false,
    });
    let mut o = open_events(cx, events);
    let side = local("side", 0);
    o.rig.graph.update(o.cx, |g, cx| g.hide(&side, cx));
    o.cx.run_until_parked();
    assert_eq!(o.rig.graph.read_with(o.cx, |g, _| g.row_count()), 9);
    right_click_row(o.cx, 0);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        ["Hide main", "Solo main", "Show all"]
    );
    choose(o.cx, 0);
    assert!(hidden(&mut o, &local("main", 1)));
}

#[gpui::test]
fn the_uncommitted_row_and_a_stash_row_have_no_row_menu(cx: &mut TestAppContext) {
    // Commit 8 is a stash.
    let mut events = events(12, true);
    for event in &mut events {
        if let LoadEvent::RefsKnown(refs) = event {
            refs.push(git_ref(RefKind::Stash, "stash@{0}", 8));
        }
    }
    let mut o = open_events(cx, events);
    let at = center(o.cx, "wip-row".into());
    right_click(o.cx, at);
    assert_eq!(words(&mut o), None, "the uncommitted row");
    let rows = o.rig.graph.read_with(o.cx, |g, _| g.row_count());
    let stash_row = (0..rows)
        .find(|r| {
            o.cx.debug_bounds(leak(format!("graph-row-{r}-stash-badge")))
                .is_some()
        })
        .expect("the stash has a row");
    right_click_row(o.cx, stash_row);
    assert_eq!(words(&mut o), None, "a stash row");
    assert_eq!(o.asked.get(), 0);
    // A commit row of the same graph has its menu.
    right_click_row(o.cx, 0);
    assert!(words(&mut o).is_some());
}

#[gpui::test]
fn the_wide_layout_has_the_menu_too(cx: &mut TestAppContext) {
    let mut o = open(cx);
    o.cx.simulate_resize(size(px(1800.), px(900.)));
    o.cx.run_until_parked();
    right_click_row(o.cx, 4);
    assert_eq!(words(&mut o).unwrap()[0], "Hide feature/a");
}

#[gpui::test]
fn the_one_column_graph_has_the_menu_too(cx: &mut TestAppContext) {
    let mut o = open(cx);
    o.rig.graph.update(o.cx, |g, cx| g.set_narrow(true, cx));
    o.cx.run_until_parked();
    let at = center(o.cx, "narrow-row-4".into());
    right_click(o.cx, at);
    assert_eq!(
        words(&mut o).expect("a menu is open"),
        ["Hide feature/a", "Solo feature/a", "Show all"]
    );
}

#[gpui::test]
fn a_frozen_graph_opens_no_row_menu(cx: &mut TestAppContext) {
    let mut o = open(cx);
    let feature = local("feature/a", 4);
    o.rig.graph.update(o.cx, |g, cx| g.hide(&feature, cx));
    o.cx.run_until_parked();
    // A rebuild whose refs have not come yet keeps the old rows frozen.
    let (tx, session) = Session::injected();
    for event in events(11, false)
        .into_iter()
        .filter(|e| !matches!(e, LoadEvent::RefsKnown(_) | LoadEvent::Finished { .. }))
    {
        tx.unbounded_send(event).unwrap();
    }
    o.rig.graph.update(o.cx, |g, cx| g.rebuild(session, cx));
    o.cx.run_until_parked();
    assert!(o.rig.graph.read_with(o.cx, |g, _| g.is_frozen()));
    right_click_row(o.cx, 0);
    assert_eq!(words(&mut o), None);
    assert_eq!(o.asked.get(), 0);
    drop(tx);
}

/// A menu left open while a refresh changes the refs: Hide or Solo of a branch the graph no longer
/// lists (by kind and name, as hiding counts branches) does nothing. Solo of it would hide every
/// other branch.
#[gpui::test]
fn a_line_about_a_branch_a_refresh_took_away_does_nothing(cx: &mut TestAppContext) {
    let mut o = open(cx);
    right_click_row(o.cx, 4);
    assert_eq!(
        words(&mut o).unwrap()[..2],
        ["Hide feature/a", "Solo feature/a"]
    );
    // The refresh: the same commits, feature/a deleted.
    let (tx, session) = Session::injected();
    for mut event in events(12, false) {
        if let LoadEvent::RefsKnown(refs) = &mut event {
            refs.retain(|r| r.name != "feature/a");
        }
        tx.unbounded_send(event).unwrap();
    }
    o.rig.graph.update(o.cx, |g, cx| g.rebuild(session, cx));
    o.cx.run_until_parked();
    assert!(!o.rig.graph.read_with(o.cx, |g, _| g.is_frozen()));
    assert!(words(&mut o).is_some(), "the menu is still open");
    choose(o.cx, 1);
    assert_eq!(words(&mut o), None);
    assert_eq!(
        o.rig.graph.read_with(o.cx, |g, _| g.hidden_count()),
        0,
        "nothing is hidden"
    );
    drop(tx);
}

#[gpui::test]
fn the_right_click_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let mut o = open(cx);
    click(o.cx, "graph-row-3");
    let files = o.rig.panel.read_with(o.cx, |p, _| p.files_focus().clone());
    o.cx.update(|window, app| window.focus(&files, app));
    o.cx.run_until_parked();
    right_click_row(o.cx, 0);
    assert!(words(&mut o).is_some());
    o.cx.simulate_keystrokes("escape");
    assert_eq!(words(&mut o), None);
    o.cx.update(|window, _| {
        assert!(
            files.is_focused(window),
            "the keyboard goes back to the file list, not to the graph"
        )
    });
}

/// A right press that opens no menu (the uncommitted row, the space below the last row) does
/// what it did before the row menu: the graph takes the keyboard, as on any press.
#[gpui::test]
fn a_right_press_that_opens_no_menu_still_gives_the_graph_the_keyboard(cx: &mut TestAppContext) {
    let mut o = open_events(cx, events(12, true));
    click(o.cx, "graph-row-3");
    let files = o.rig.panel.read_with(o.cx, |p, _| p.files_focus().clone());
    let graph = o.rig.graph.read_with(o.cx, |g, cx| g.focus_handle(cx));
    for at in [
        center(o.cx, "wip-row".into()),
        o.cx.debug_bounds("graph-list").unwrap().bottom_left() + point(px(200.), px(-4.)),
    ] {
        o.cx.update(|window, app| window.focus(&files, app));
        o.cx.run_until_parked();
        right_click(o.cx, at);
        assert_eq!(words(&mut o), None);
        o.cx.update(|window, _| assert!(graph.is_focused(window), "at {at:?}"));
    }
    assert_eq!(o.asked.get(), 0);
}

/// With the left panel collapsed the graph moves left; the last row has its menu and the space
/// below it has none.
#[gpui::test]
fn with_the_left_panel_collapsed_the_last_row_has_its_menu_and_below_it_nothing(
    cx: &mut TestAppContext,
) {
    let mut o = open(cx);
    o.rig
        .main
        .update(o.cx, |m, cx| m.set_left_panel_open(false, cx));
    o.cx.run_until_parked();
    right_click_row(o.cx, 4);
    assert_eq!(words(&mut o).unwrap()[0], "Hide feature/a");
    o.cx.simulate_keystrokes("escape");
    right_click_row(o.cx, 11);
    assert_eq!(
        words(&mut o).expect("the last row has a menu"),
        ["Hide", "Solo", "This commit has no branch", "Show all"]
    );
    o.cx.simulate_keystrokes("escape");
    let last = o.cx.debug_bounds("graph-row-11").unwrap();
    right_click(o.cx, point(last.right() - px(60.), last.bottom() + px(10.)));
    assert_eq!(words(&mut o), None, "below the last row");
    assert_eq!(o.asked.get(), 2);
}
