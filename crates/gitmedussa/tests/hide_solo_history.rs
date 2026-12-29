//! The file history screen's "Show in graph" for a commit that hidden branches keep out of the
//! graph: it asks through the hidden-commit dialog, as every other jump does. The history's source
//! is a hand (see `history_common`).

mod history_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{HistoryMessage, ViewKind};
use gitmedussa_core::{GitRef, LoadEvent, RefKind};
use gpui::{Modifiers, TestAppContext};
use history_common::*;

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

/// Main (checked out, commit 0) reaches 0 to 4 and 6; feature/a (commit 5) alone reaches 5.
fn open_hiding(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[6], &[6], &[7], &[]], false);
    events.push(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 5, false),
    ]));
    let (rig, cx) = open_with(cx, events);
    cx.update(|_, app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_main_keys(app);
        gitmedussa::bind_overlay_keys(app);
    });
    (rig, cx)
}

/// Opens the history from commit 6 (rows 6 and 5), selects commit 5 and presses "Show in graph".
fn show_five_in_graph(rig: &Rig, cx: &mut VisualTestContext) {
    let calls = arm(rig, cx);
    open_history(rig, cx, "a.rs", 6, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(6, 2)));
    click(cx, leak(row_selector(5)));
    click(cx, "history-show-in-graph");
}

fn feature(rig: &Rig, cx: &mut VisualTestContext) {
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn show_in_graph_for_a_hidden_commit_closes_the_history_and_asks(cx: &mut TestAppContext) {
    let (rig, cx) = open_hiding(cx);
    feature(&rig, cx);
    show_five_in_graph(&rig, cx);
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(
        rig.main.read_with(cx, |m, _| m.hidden_dialog()),
        Some(oid(5)),
        "the dialog opens for the commit"
    );
    assert_eq!(rig.graph.read_with(cx, |g, _| g.selected_commit_id()), None);
    // "Show all" shows everything and performs the jump.
    let at = cx
        .debug_bounds("hidden-dialog-show-all")
        .expect("the dialog's Show all")
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(rig.main.read_with(cx, |m, _| m.hidden_dialog()), None);
    assert_eq!(rig.graph.read_with(cx, |g, _| g.hidden_count()), 0);
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(5))
    );
}

#[gpui::test]
fn show_in_graph_for_a_shown_commit_opens_no_dialog(cx: &mut TestAppContext) {
    let (rig, cx) = open_hiding(cx);
    show_five_in_graph(&rig, cx);
    assert_eq!(rig.main.read_with(cx, |m, _| m.hidden_dialog()), None);
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(5))
    );
}
