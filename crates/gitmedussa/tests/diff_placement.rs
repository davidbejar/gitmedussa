//! Where the diff view sits in the main window: in the centre, in place of the commit graph, and
//! how it goes away again.

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_common::*;
use gitmedussa::{
    DiffChoices, DiffMode, DiffView, MainView, Session, StartState, bind_diff_keys,
    bind_graph_keys, open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{AppContext, Entity, Focusable, TestAppContext, WindowHandle};
use std::path::PathBuf;
use std::rc::Rc;

mod common;

use common::*;

fn open_window(cx: &mut TestAppContext) -> (WindowHandle<MainView>, &mut VisualTestContext) {
    cx.update(|cx| {
        bind_graph_keys(cx);
        bind_diff_keys(cx);
    });
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)))
        .unwrap();
    std::mem::forget(tx);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let visual = VisualTestContext::from_window(window.into(), cx).into_mut();
    visual.run_until_parked();
    (window, visual)
}

fn show_diff(window: WindowHandle<MainView>, cx: &mut VisualTestContext) -> Entity<DiffView> {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    let view = window
        .update(cx, |main, window, cx| {
            let choices = main.diff_choices();
            let view = cx.new(|cx| DiffView::new(choices, cx));
            view.update(cx, |view, cx| {
                view.set_document(document(&old, &new, hunks()), cx)
            });
            main.set_diff(view.clone(), window, cx);
            view
        })
        .unwrap();
    cx.run_until_parked();
    view
}

#[gpui::test]
fn the_diff_takes_the_place_of_the_graph_in_the_centre_slot_leaving_the_one_column_graph(
    cx: &mut TestAppContext,
) {
    let (window, cx) = open_window(cx);
    assert!(present(cx, "graph-view"));
    assert!(!present(cx, "diff-view"));
    let slot = bounds(cx, "centre-slot");
    show_diff(window, cx);
    assert!(present(cx, "diff-view"));
    assert!(!present(cx, "graph-view"));
    let narrow = bounds(cx, "graph-narrow");
    let diff = bounds(cx, "diff-view");
    assert_eq!(
        diff.right(),
        slot.right(),
        "the diff reaches the slot's edge"
    );
    assert_eq!(
        diff.left(),
        narrow.right(),
        "the diff starts where the column ends"
    );
    assert_eq!(diff.size.height, slot.size.height);
    assert!(window.read_with(cx, |main, _| main.has_diff()).unwrap());
}

#[gpui::test]
fn clearing_the_diff_brings_the_graph_back_with_the_keyboard(cx: &mut TestAppContext) {
    let (window, cx) = open_window(cx);
    show_diff(window, cx);
    window
        .update(cx, |main, window, cx| main.clear_diff(window, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(present(cx, "graph-view"));
    assert!(!present(cx, "diff-view"));
    let graph = window
        .read_with(cx, |main, _| main.graph())
        .unwrap()
        .unwrap();
    let focused = cx.update(|window, cx| graph.focus_handle(cx).is_focused(window));
    assert!(focused, "the graph has the keyboard again");
}

#[gpui::test]
fn escape_and_the_close_button_close_the_diff(cx: &mut TestAppContext) {
    let (window, cx) = open_window(cx);
    show_diff(window, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!present(cx, "diff-view"), "Escape closes it");
    assert!(present(cx, "graph-view"));
    show_diff(window, cx);
    click(cx, "diff-close");
    assert!(!present(cx, "diff-view"), "the close button closes it");
    assert!(!window.read_with(cx, |main, _| main.has_diff()).unwrap());
}

#[gpui::test]
fn the_diff_has_the_keyboard_when_it_is_shown(cx: &mut TestAppContext) {
    let (window, cx) = open_window(cx);
    let view = show_diff(window, cx);
    let focused = cx.update(|window, cx| view.focus_handle(cx).is_focused(window));
    assert!(focused);
}

#[gpui::test]
fn the_choices_outlive_the_diff_view_and_the_repository(cx: &mut TestAppContext) {
    let (window, cx) = open_window(cx);
    let view = show_diff(window, cx);
    click(cx, "diff-mode-split");
    click(cx, "diff-ignore-whitespace");
    let wanted = DiffChoices {
        mode: DiffMode::Split,
        ignore_whitespace: true,
        ..DiffChoices::default()
    };
    assert_eq!(
        window
            .read_with(cx, |main, _| main.diff_choices().get())
            .unwrap(),
        wanted
    );
    drop(view);
    // Close the diff, then the repository, then open the next diff in a new view.
    window
        .update(cx, |main, window, cx| main.clear_diff(window, cx))
        .unwrap();
    window
        .update(cx, |main, _, cx| main.show_welcome(cx))
        .unwrap();
    cx.run_until_parked();
    let next = window
        .update(cx, |main, _, cx| {
            let choices = main.diff_choices();
            cx.new(|cx| DiffView::new(choices, cx))
        })
        .unwrap();
    assert_eq!(next.read_with(cx, |v, _| v.choices()), wanted);
}

#[gpui::test]
fn another_repository_or_the_welcome_screen_takes_the_diff_away(cx: &mut TestAppContext) {
    let (window, cx) = open_window(cx);
    show_diff(window, cx);
    window
        .update(cx, |main, _, cx| main.show_welcome(cx))
        .unwrap();
    cx.run_until_parked();
    assert!(!present(cx, "diff-view"));
    assert!(!window.read_with(cx, |main, _| main.has_diff()).unwrap());

    let (window, cx2) = (window, cx);
    window
        .update(cx2, |main, _, cx| {
            main.open_repository(PathBuf::from("projects").join("other"), cx)
        })
        .unwrap();
    show_diff_no_check(window, cx2);
    window
        .update(cx2, |main, _, cx| {
            main.open_repository(PathBuf::from("projects").join("third"), cx)
        })
        .unwrap();
    cx2.run_until_parked();
    assert!(!window.read_with(cx2, |main, _| main.has_diff()).unwrap());
}

fn show_diff_no_check(window: WindowHandle<MainView>, cx: &mut VisualTestContext) {
    show_diff(window, cx);
}

#[gpui::test]
fn an_error_takes_precedence_over_the_diff(cx: &mut TestAppContext) {
    use gitmedussa_core::Error;
    let (window, cx) = open_window(cx);
    show_diff(window, cx);
    window
        .update(cx, |main, _, cx| {
            main.show_error(
                Error::NotARepository {
                    path: PathBuf::from("x"),
                },
                cx,
            )
        })
        .unwrap();
    cx.run_until_parked();
    assert!(!present(cx, "diff-view"));
}
