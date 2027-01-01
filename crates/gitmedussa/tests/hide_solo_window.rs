//! Hiding and soloing in the main window: what the eye of the left panel, and the other places
//! that offer it, do to the graph, and how the panel follows the graph.

#[path = "common/visual.rs"]
mod visual;
#[path = "diff_wiring_common/mod.rs"]
mod worker;

use crate::visual::VisualTestContext;
use gitmedussa::{GraphView, MainView, PanelView};
use gitmedussa_core::{GitRef, LoadEvent, RefKind};
use gpui::{Entity, Modifiers, MouseButton, Point, TestAppContext};
use worker::*;

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

pub struct Rig {
    pub main: Entity<MainView>,
    pub graph: Entity<GraphView>,
    pub panel: Entity<PanelView>,
    _loads: Loads,
}

type Loads = futures::channel::mpsc::UnboundedSender<LoadEvent<gitmedussa_core::CommitBatch>>;

/// A window on a 12-commit history with main (checked out, commit 0), feature/a (commit 5, a tip
/// only it reaches), origin/main (commit 2) and the tag v1.0 (commit 9).
pub fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_filter_keys);
    cx.update(gitmedussa::bind_text_input_keys);
    cx.update(gitmedussa::bind_main_keys);
    cx.update(gitmedussa::bind_menu_keys);
    cx.update(gitmedussa::bind_overlay_keys);
    let mut events = history_from(
        &[
            &[1],
            &[2],
            &[3],
            &[4],
            &[6],
            &[6],
            &[7],
            &[8],
            &[9],
            &[10],
            &[11],
            &[],
        ],
        false,
    );
    events.push(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 5, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
        git_ref(RefKind::Tag, "v1.0", 9, false),
    ]));
    // A finished load: a refresh can compare with it.
    events.push(LoadEvent::Finished {
        total: 12,
        stashes_unresolved: false,
    });
    let (rig, cx) = worker::open_with(cx, events);
    let panel = rig.main.read_with(cx, |m, _| m.left_panel().unwrap());
    (
        Rig {
            main: rig.main,
            graph: rig.graph,
            panel,
            _loads: rig.loads,
        },
        cx,
    )
}

pub fn row_of(rig: &Rig, cx: &mut VisualTestContext, label: &str) -> usize {
    rig.panel.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    })
}

pub fn bounds(cx: &mut VisualTestContext, selector: String) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(Box::leak(selector.into_boxed_str()))
        .unwrap_or_else(|| panic!("nothing drawn"))
}

#[gpui::test]
fn the_eye_of_a_branch_row_hides_it_in_the_graph_and_the_panel_follows(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let ix = row_of(&rig, cx, "a");
    let at = bounds(cx, format!("lp-row-{ix}")).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    // The closed eye shows again: a click brings the branch back.
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert!(!rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
}

#[gpui::test]
fn a_change_made_in_the_graph_shows_in_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
    let ix = row_of(&rig, cx, "a");
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    rig.graph.update(cx, |g, cx| g.show_all(cx));
    cx.run_until_parked();
    assert!(!rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hidden_count()), 0);
}

#[gpui::test]
fn a_whole_remote_is_hidden_and_shown_from_its_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let origin = row_of(&rig, cx, "REMOTE");
    let at = bounds(cx, format!("lp-row-{origin}")).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let ix = row_of(&rig, cx, "origin");
    let at = bounds(cx, format!("lp-row-{ix}")).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    let remote = git_ref(RefKind::RemoteBranch, "origin/main", 2, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
}

fn right_click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

fn right_click_on(cx: &mut VisualTestContext, selector: String) {
    let at = bounds(cx, selector).center();
    right_click(cx, at);
}

/// The words of the open menu, or none when no menu is open.
fn menu_words(rig: &Rig, cx: &mut VisualTestContext) -> Option<Vec<String>> {
    let menu = rig.main.read_with(cx, |m, _| m.file_menu())?;
    Some(menu.read_with(cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|i| i.label.to_string())
            .collect()
    }))
}

fn choose(cx: &mut VisualTestContext, n: usize) {
    let at = bounds(cx, format!("context-menu-item-{n}")).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_right_click_on_a_branch_row_opens_hide_solo_and_show_all(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let ix = row_of(&rig, cx, "a");
    right_click_on(cx, format!("lp-row-{ix}"));
    assert_eq!(
        menu_words(&rig, cx),
        Some(vec!["Hide".into(), "Solo".into(), "Show all".into()])
    );
    let menu = rig.main.read_with(cx, |m, _| m.file_menu().unwrap());
    assert!(!menu.read_with(cx, |m, _| m.state().items()[2].enabled));
    choose(cx, 0);
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert_eq!(menu_words(&rig, cx), None, "the menu closes on a choice");
    // On the hidden row the first item says Show.
    right_click_on(cx, format!("lp-row-{ix}"));
    assert_eq!(menu_words(&rig, cx).unwrap()[0], "Show");
    choose(cx, 0);
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
}

#[gpui::test]
fn solo_hides_every_other_branch_and_show_all_brings_them_back(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let ix = row_of(&rig, cx, "a");
    right_click_on(cx, format!("lp-row-{ix}"));
    choose(cx, 1);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 2);
    let main = row_of(&rig, cx, "main");
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(main)));
    assert!(!rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    right_click_on(cx, format!("lp-row-{ix}"));
    choose(cx, 2);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
}

#[gpui::test]
fn tags_and_sections_get_no_branch_menu(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    for label in ["LOCAL", "REMOTE", "STASHES", "TAGS"] {
        let ix = row_of(&rig, cx, label);
        right_click_on(cx, format!("lp-row-{ix}"));
        assert_eq!(menu_words(&rig, cx), None, "{label}");
    }
}

#[gpui::test]
fn a_right_click_on_a_branch_label_in_the_graph_opens_the_menu_and_a_tag_label_the_row_s(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    // Row 5 carries feature/a, row 9 the tag v1.0.
    right_click_on(cx, "graph-row-5-label-0".into());
    assert_eq!(
        menu_words(&rig, cx),
        Some(vec!["Hide".into(), "Solo".into(), "Show all".into()])
    );
    choose(cx, 0);
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    // The tag moved up a row when feature/a went. A tag has no menu of its own: the right-click
    // is on the row, whose commit has no branch (DES-0157).
    right_click_on(cx, "graph-row-8-label-0".into());
    assert_eq!(
        menu_words(&rig, cx),
        Some(vec![
            "Hide".into(),
            "Solo".into(),
            "This commit has no branch".into(),
            "Show all".into()
        ])
    );
}

/// The label's menu left open while a refresh deletes its branch: Solo of the branch that is
/// gone does nothing (it would hide every other branch).
#[gpui::test]
fn solo_from_a_label_menu_whose_branch_a_refresh_deleted_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    right_click_on(cx, "graph-row-5-label-0".into());
    assert_eq!(menu_words(&rig, cx).unwrap()[1], "Solo");
    let (tx, session) = gitmedussa::Session::injected();
    let mut events = history_from(
        &[
            &[1],
            &[2],
            &[3],
            &[4],
            &[6],
            &[6],
            &[7],
            &[8],
            &[9],
            &[10],
            &[11],
            &[],
        ],
        false,
    );
    events.push(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
        git_ref(RefKind::Tag, "v1.0", 9, false),
    ]));
    events.push(LoadEvent::Finished {
        total: 12,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    rig.graph.update(cx, |g, cx| g.rebuild(session, cx));
    cx.run_until_parked();
    assert!(menu_words(&rig, cx).is_some(), "the menu is still open");
    choose(cx, 1);
    assert_eq!(menu_words(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
}

#[gpui::test]
fn the_status_bar_says_how_many_branches_are_hidden_while_some_are(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    assert!(cx.debug_bounds("status-hidden").is_none());
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("status-hidden-text:1 branch hidden")
            .is_some()
    );
    let commits = bounds(cx, "status-commits".into());
    let note = bounds(cx, "status-hidden".into());
    assert!(note.left() >= commits.right(), "after the commit count");
    let icon = bounds(cx, "status-hidden-icon".into());
    assert!(icon.right() <= note.right() && icon.left() >= note.left());
    let remote = git_ref(RefKind::RemoteBranch, "origin/main", 2, false);
    rig.graph.update(cx, |g, cx| g.hide(&remote, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("status-hidden-text:2 branches hidden")
            .is_some()
    );
    rig.graph.update(cx, |g, cx| g.show_all(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("status-hidden").is_none());
}

/// Opens the finder, types `text` and takes the first result.
fn jump_by_finder(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_keystrokes("secondary-p");
    cx.simulate_input(text);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn dialog(rig: &Rig, cx: &mut VisualTestContext) -> Option<gitmedussa_core::ObjectId> {
    rig.main.read_with(cx, |m, _| m.hidden_dialog())
}

fn hide_feature(rig: &Rig, cx: &mut VisualTestContext) {
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_jump_to_a_hidden_commit_asks_and_keep_hidden_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert_eq!(dialog(&rig, cx), Some(oid(5)));
    assert!(cx.debug_bounds("hidden-dialog").is_some());
    let at = bounds(cx, "hidden-dialog-keep".into()).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selected_commit_id()), None);
}

#[gpui::test]
fn show_all_in_the_dialog_shows_every_branch_and_performs_the_jump(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    let at = bounds(cx, "hidden-dialog-show-all".into()).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(5))
    );
}

#[gpui::test]
fn escape_keeps_the_branches_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
}

#[gpui::test]
fn a_click_outside_the_card_keeps_the_branches_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    cx.simulate_click(gpui::point(gpui::px(6.), gpui::px(6.)), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selected_commit_id()), None);
}

#[gpui::test]
fn the_keys_that_open_the_finder_do_nothing_behind_the_dialog(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    cx.simulate_keystrokes("secondary-p");
    cx.run_until_parked();
    assert!(
        rig.main.read_with(cx, |m, _| m.finder_view().is_none()),
        "no finder opens behind the dialog"
    );
    assert!(dialog(&rig, cx).is_some(), "the dialog stays");
    cx.simulate_keystrokes("secondary-shift-p");
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.finder_view().is_none()));
    assert!(dialog(&rig, cx).is_some());
}

#[gpui::test]
fn the_about_action_replaces_the_dialog_and_keeps_the_branches_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    cx.update(|window, cx| window.dispatch_action(Box::new(gitmedussa::About), cx));
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.about_card().is_some()));
    assert_eq!(dialog(&rig, cx), None, "one dialog at a time");
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
}

#[gpui::test]
fn switching_tabs_closes_the_dialog_and_it_does_not_wait_for_the_tab(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    let first = rig.main.read_with(cx, |m, _| m.tabs()[0].id);
    cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            let id = main.add_page(std::path::PathBuf::from("/work/other"), cx);
            main.select_page(id, window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None, "the other tab shows no dialog");
    assert!(cx.debug_bounds("hidden-dialog").is_none());
    cx.update(|window, app| {
        rig.main
            .update(app, |main, cx| main.select_page(first, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None, "and it did not wait for the tab");
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
}

#[gpui::test]
fn closing_the_tab_with_the_dialog_open_drops_the_dialog(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "feature/a");
    assert!(dialog(&rig, cx).is_some());
    let first = rig.main.read_with(cx, |m, _| m.tabs()[0].id);
    rig.main.update(cx, |main, cx| {
        main.close_tab(first, cx);
    });
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert!(cx.debug_bounds("hidden-dialog").is_none());
}

#[gpui::test]
fn a_jump_to_a_shown_commit_opens_no_dialog(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    jump_by_finder(cx, "main");
    assert_eq!(dialog(&rig, cx), None);
    assert!(
        rig.graph
            .read_with(cx, |g, _| g.selected_commit_id())
            .is_some()
    );
}

#[gpui::test]
fn a_click_on_a_hidden_branch_row_neither_jumps_nor_asks(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    let ix = row_of(&rig, cx, "a");
    let at = bounds(cx, format!("lp-row-{ix}")).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(dialog(&rig, cx), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selected_commit_id()), None);
}

/// Selects commit `k` as a click would and lets the details panel settle.
fn select(rig: &Rig, cx: &mut VisualTestContext, k: u32) {
    rig.graph
        .update_in(cx, |g, window, cx| g.select_commit_id(&oid(k), window, cx));
    cx.run_until_parked();
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    let details = rig.main.read_with(cx, |m, _| m.details().unwrap());
    details.read_with(cx, |d, _| {
        d.labels()
            .iter()
            .map(|(r, hidden)| (r.name.clone(), *hidden))
            .collect()
    })
}

#[gpui::test]
fn the_details_panel_lists_the_labels_of_the_commit_under_the_message(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 2);
    assert_eq!(labels(&rig, cx), [("origin/main".to_string(), false)]);
    let row = bounds(cx, "details-labels".into());
    let message = bounds(cx, "details-message".into());
    assert!(row.top() >= message.bottom(), "under the message");
    let files = cx.debug_bounds("details-files");
    if let Some(files) = files {
        assert!(row.bottom() <= files.top(), "before the file list");
    }
    // A branch chip carries a hide and a solo icon.
    assert!(cx.debug_bounds("details-label-0").is_some());
    assert!(cx.debug_bounds("details-label-hide-0").is_some());
    assert!(cx.debug_bounds("details-label-solo-0").is_some());
}

#[gpui::test]
fn a_tag_chip_has_no_icons_and_a_commit_without_labels_has_no_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 9);
    assert_eq!(labels(&rig, cx), [("v1.0".to_string(), false)]);
    assert!(cx.debug_bounds("details-label-0").is_some());
    assert!(cx.debug_bounds("details-label-hide-0").is_none());
    assert!(cx.debug_bounds("details-label-solo-0").is_none());
}

#[gpui::test]
fn a_commit_with_no_branch_shows_a_dimmed_eye_and_viewfinder_with_a_tooltip(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 3);
    assert!(labels(&rig, cx).is_empty());
    assert!(cx.debug_bounds("details-label-0").is_none(), "no chip");
    let row = bounds(cx, "details-labels".into());
    let message = bounds(cx, "details-message".into());
    assert!(row.top() >= message.bottom(), "where the chips would be");
    let hide = bounds(cx, "details-no-branch-hide".into());
    let solo = bounds(cx, "details-no-branch-solo".into());
    assert!(hide.right() <= solo.left());
    // Hovering shows the tooltip.
    cx.simulate_mouse_move(hide.center(), None, Modifiers::none());
    cx.advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("text-tip: This commit has no branch")
            .is_some(),
        "the tooltip"
    );
    // Clicking does nothing.
    cx.simulate_click(hide.center(), Modifiers::none());
    cx.simulate_click(solo.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
}

/// The size of the eye and of the viewfinder, the top of each relative to the labels row, and
/// the distance from the eye's left edge to the viewfinder's.
fn icon_geometry(
    cx: &mut VisualTestContext,
    hide: String,
    solo: String,
) -> (
    gpui::Size<gpui::Pixels>,
    gpui::Size<gpui::Pixels>,
    f32,
    f32,
    f32,
) {
    let row = bounds(cx, "details-labels".into());
    let (hide, solo) = (bounds(cx, hide), bounds(cx, solo));
    (
        hide.size,
        solo.size,
        f32::from(hide.top() - row.top()),
        f32::from(solo.top() - row.top()),
        f32::from(solo.left() - hide.left()),
    )
}

#[gpui::test]
fn the_no_branch_icons_are_the_size_height_and_spacing_of_a_chips_icons(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 2);
    let chip = icon_geometry(
        cx,
        "details-label-hide-0".into(),
        "details-label-solo-0".into(),
    );
    let chip_row = bounds(cx, "details-labels".into()).size.height;
    select(&rig, cx, 3);
    let none = icon_geometry(
        cx,
        "details-no-branch-hide".into(),
        "details-no-branch-solo".into(),
    );
    let none_row = bounds(cx, "details-labels".into()).size.height;
    assert_eq!(none.0, chip.0, "the eye's size");
    assert_eq!(none.1, chip.1, "the viewfinder's size");
    assert_eq!(none.2, chip.2, "the eye's top in the row");
    assert_eq!(none.3, chip.3, "the viewfinder's top in the row");
    assert_eq!(none.4, chip.4, "the space between the two");
    assert_eq!(none_row, chip_row, "the row keeps its height");
}

#[gpui::test]
fn a_commit_with_only_a_tag_has_no_branch_either(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 9);
    assert!(cx.debug_bounds("details-label-0").is_some(), "the tag chip");
    assert!(cx.debug_bounds("details-label-hide-0").is_none());
    assert!(cx.debug_bounds("details-no-branch-hide").is_some());
    assert!(cx.debug_bounds("details-no-branch-solo").is_some());
    select(&rig, cx, 2);
    assert!(cx.debug_bounds("details-no-branch-hide").is_none());
    assert!(cx.debug_bounds("details-no-branch-text").is_none());
}

#[gpui::test]
fn the_row_of_a_commit_with_no_branch_starts_with_the_words_no_branch(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    for k in [3, 9] {
        select(&rig, cx, k);
        let text = bounds(cx, "details-no-branch-text".into());
        let hide = bounds(cx, "details-no-branch-hide".into());
        let solo = bounds(cx, "details-no-branch-solo".into());
        assert!(text.right() <= hide.left(), "left of the icons");
        assert!(
            (f32::from(hide.left() - text.right()) - 4.).abs() <= 0.5,
            "4 points between the words and the eye, as in a chip"
        );
        assert!(hide.right() <= solo.left());
        assert!(
            f32::from((text.center().y - hide.center().y).abs()) <= 1.,
            "on their line"
        );
        assert_eq!(
            bounds(cx, "details-labels".into()).size.height,
            gpui::px(24.)
        );
        if k == 9 {
            let chip = bounds(cx, "details-label-0".into());
            assert!(chip.right() <= text.left(), "after the tag chips");
        }
        // Clicking the words does nothing.
        cx.simulate_click(text.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
        // Hovering the words shows the same tooltip.
        cx.simulate_mouse_move(text.center(), None, Modifiers::none());
        cx.advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("text-tip: This commit has no branch")
                .is_some()
        );
    }
    select(&rig, cx, 2);
    assert!(
        cx.debug_bounds("details-no-branch-text").is_none(),
        "a branch"
    );
}

#[gpui::test]
fn no_commit_selected_shows_no_labels_row(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    assert!(cx.debug_bounds("details-labels").is_none());
    assert!(cx.debug_bounds("details-no-branch-hide").is_none());
    assert!(cx.debug_bounds("details-no-branch-text").is_none());
}

#[gpui::test]
fn the_icons_of_a_chip_hide_it_and_solo_it_and_the_chip_shows_it_is_hidden(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 2);
    let at = bounds(cx, "details-label-hide-0".into()).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let remote = git_ref(RefKind::RemoteBranch, "origin/main", 2, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
    assert_eq!(labels(&rig, cx), [("origin/main".to_string(), true)]);
    // The same icon shows it again.
    let at = bounds(cx, "details-label-hide-0".into()).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
    let at = bounds(cx, "details-label-solo-0".into()).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 2);
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
}

#[gpui::test]
fn many_labels_wrap_in_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // Fill the 380 point panel: the chips must not run out of it.
    let many: Vec<_> = (0..12)
        .map(|i| {
            (
                git_ref(RefKind::Tag, &format!("release-candidate-{i}"), 2, false),
                false,
            )
        })
        .collect();
    select(&rig, cx, 3);
    let details = rig.main.read_with(cx, |m, _| m.details().unwrap());
    details.update(cx, |d, cx| d.set_labels(many, cx));
    cx.run_until_parked();
    let row = bounds(cx, "details-labels".into());
    let first = bounds(cx, "details-label-0".into());
    let last = bounds(cx, "details-label-11".into());
    assert!(
        last.top() > first.top(),
        "the chips run on to a second line"
    );
    assert!(last.right() <= row.right());
}

#[gpui::test]
fn the_finder_command_show_all_branches_brings_the_hidden_branches_back(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    hide_feature(&rig, cx);
    cx.simulate_keystrokes("secondary-shift-p");
    cx.simulate_input("show all branches");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
}

#[gpui::test]
fn a_refresh_that_changes_the_refs_of_the_selected_commit_updates_its_chips(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select(&rig, cx, 5);
    assert_eq!(labels(&rig, cx), [("feature/a".to_string(), false)]);
    // The same history, and a new tag on the selected commit: only the labels change.
    let (tx, session) = gitmedussa::Session::injected();
    let mut events = history_from(
        &[
            &[1],
            &[2],
            &[3],
            &[4],
            &[6],
            &[6],
            &[7],
            &[8],
            &[9],
            &[10],
            &[11],
            &[],
        ],
        false,
    );
    events.push(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 5, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
        git_ref(RefKind::Tag, "v1.0", 9, false),
        git_ref(RefKind::Tag, "v2.0", 5, false),
    ]));
    events.push(LoadEvent::Finished {
        total: 12,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    assert!(rig.graph.update(cx, |g, cx| g.check(session, cx)));
    cx.run_until_parked();
    assert_eq!(
        labels(&rig, cx),
        [
            ("feature/a".to_string(), false),
            ("v2.0".to_string(), false)
        ],
        "the chips follow the refresh"
    );
}

#[gpui::test]
fn the_status_count_reads_shown_of_loaded_while_branches_are_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let text = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.main.read_with(cx, |m, _| m.status_text().to_string())
    };
    assert_eq!(text(&rig, cx), "12 commits loaded");
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
    let (shown, all) = rig
        .graph
        .read_with(cx, |g, _| (g.row_count(), g.commit_count()));
    assert!(shown < all);
    assert_eq!(text(&rig, cx), format!("{shown} of {all} commits loaded"));
    let main_branch = git_ref(RefKind::LocalBranch, "main", 0, true);
    rig.graph.update(cx, |g, cx| g.solo(&main_branch, cx));
    cx.run_until_parked();
    let shown = rig.graph.read_with(cx, |g, _| g.row_count());
    assert_eq!(text(&rig, cx), format!("{shown} of 12 commits loaded"));
    rig.graph.update(cx, |g, cx| g.show_all(cx));
    cx.run_until_parked();
    assert_eq!(text(&rig, cx), "12 commits loaded");
}

/// Regression test (the behaviour held when it was written): a refresh that adds a commit while a
/// branch is hidden moves both numbers of the text.
#[gpui::test]
fn a_refresh_that_adds_a_commit_while_a_branch_is_hidden_updates_both_numbers(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
    let text = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.main.read_with(cx, |m, _| m.status_text().to_string())
    };
    let before = text(&rig, cx);
    let shown = rig.graph.read_with(cx, |g, _| g.row_count());
    assert_eq!(before, format!("{shown} of 12 commits loaded"));
    // One more commit on top of main (a new commit 0; the old ones move down a row).
    let (tx, session) = gitmedussa::Session::injected();
    let mut events = history_from(
        &[
            &[1],
            &[2],
            &[3],
            &[4],
            &[5],
            &[7],
            &[7],
            &[8],
            &[9],
            &[10],
            &[11],
            &[12],
            &[],
        ],
        false,
    );
    events.push(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 6, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 3, false),
        git_ref(RefKind::Tag, "v1.0", 10, false),
    ]));
    events.push(LoadEvent::Finished {
        total: 13,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    assert!(rig.graph.update(cx, |g, cx| g.check(session, cx)));
    cx.run_until_parked();
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 1);
    let (shown, all) = rig
        .graph
        .read_with(cx, |g, _| (g.row_count(), g.commit_count()));
    assert_eq!(all, 13);
    assert_eq!(shown, 13 - 1, "feature/a's tip stays hidden");
    assert_eq!(text(&rig, cx), format!("{shown} of 13 commits loaded"));
}
