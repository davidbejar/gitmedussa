//! What the screen does for the owner of the extra row ("Uncommitted changes"): the row goes
//! away while it is selected, its strip, and "Show in graph" on it. A hand stands in for Git.

mod history_common;

use gitmedussa::{HistoryEvent, HistoryMessage, HistorySelection, HistoryView, ViewKind};
use gpui::{Entity, TestAppContext, VisualTestContext};
use history_common::*;
use std::cell::RefCell;
use std::rc::Rc;

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = history_common::open(cx);
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    (rig, cx)
}

fn with_rows(rig: &Rig, cx: &mut VisualTestContext) -> (Entity<HistoryView>, Rc<RefCell<Calls>>) {
    let calls = arm(rig, cx);
    let history = open_history(rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, 3)));
    (history, calls)
}

fn listen(
    history: &Entity<HistoryView>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<HistoryEvent>>> {
    let seen: Rc<RefCell<Vec<HistoryEvent>>> = Rc::default();
    let log = Rc::clone(&seen);
    let subscription = cx.update(|_, app| {
        app.subscribe(history, move |_, event: &HistoryEvent, _| {
            log.borrow_mut().push(event.clone())
        })
    });
    std::mem::forget(subscription);
    seen
}

fn set_extra(history: &Entity<HistoryView>, cx: &mut VisualTestContext, on: bool) {
    history.update(cx, |h, cx| {
        h.set_extra_row(on.then(|| "Uncommitted changes".to_string()), None, cx)
    });
    cx.run_until_parked();
}

fn select_extra(history: &Entity<HistoryView>, cx: &mut VisualTestContext) {
    cx.update(|window, app| history.update(app, |h, cx| h.select_extra(window, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn taking_the_extra_row_away_while_selected_selects_the_first_commit_and_says_so(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    let (history, calls) = with_rows(&rig, cx);
    set_extra(&history, cx, true);
    select_extra(&history, cx);
    assert!(
        !drawn(cx, "history-strip"),
        "the extra row has its own strip"
    );
    let sides_before = calls.borrow().sides.len();
    let seen = listen(&history, cx);
    set_extra(&history, cx, false);
    let HistorySelection::Commit(first) = seen
        .borrow()
        .iter()
        .rev()
        .find_map(|event| match event {
            HistoryEvent::SelectionChanged(selection) => Some(selection.clone()),
            _ => None,
        })
        .expect("the selection moved and the screen said so")
    else {
        panic!("a commit is selected now");
    };
    assert_eq!(first.id, oid(30));
    assert_eq!(
        history
            .read_with(cx, |h, _| h.selected_commit())
            .map(|c| c.id),
        Some(oid(30))
    );
    assert!(drawn(cx, "history-strip"), "the commit's strip is back");
    assert_eq!(
        calls.borrow().sides.len(),
        sides_before + 1,
        "its diff is asked for again"
    );
}

#[gpui::test]
fn the_extra_row_has_a_strip_with_its_title_and_show_in_graph(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx);
    set_extra(&history, cx, true);
    assert!(
        !drawn(cx, "history-extra-strip"),
        "not while a commit is selected"
    );
    select_extra(&history, cx);
    assert!(drawn(cx, "history-extra-strip"));
    assert!(!drawn(cx, "history-strip"));
    assert!(drawn(cx, "history-show-in-graph"));
    let seen = listen(&history, cx);
    click(cx, "history-show-in-graph");
    assert!(seen
        .borrow()
        .contains(&HistoryEvent::ShowUncommittedInGraph));
    assert!(
        !seen
            .borrow()
            .iter()
            .any(|event| matches!(event, HistoryEvent::ShowInGraph(_))),
        "no commit is meant"
    );
}
