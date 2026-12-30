//! The entries the menu uses to open the file history: "File history" opens the Diff side with
//! blame off, "File blame" opens the File side with "Show blame" on. The window registers the File
//! view, so the screen does not fall back to the Diff side.

mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use file_view_common::*;
use gitmedussa::ViewKind;
use gitmedussa_core::blame::BlameOptions;
use gpui::{
    AnyView, AppContext as _, Context, InteractiveElement as _, IntoElement, Render,
    TestAppContext, Window,
};

/// A stand-in for the File view of the next package.
struct FileSide;

impl Render for FileSide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div().debug_selector(|| "file-side".into())
    }
}

fn blame(
    rig: &Rig,
    cx: &mut crate::visual::VisualTestContext,
    path: &str,
    start: u32,
) -> gpui::Entity<gitmedussa::HistoryView> {
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_blame(path.as_bytes(), oid(start), window, cx)
        })
    });
    assert!(opened, "the history opened");
    cx.run_until_parked();
    rig.main
        .read_with(cx, |main, _| main.history_view())
        .expect("the history is open")
}

#[gpui::test]
fn file_history_does_not_ask_for_blame(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    arm(&rig, cx);
    arm_files(&rig, cx);
    let history = open_history(&rig, cx, "src/a.rs", 3, ViewKind::Diff);
    assert!(!history.read_with(cx, |h, _| h.blame_wanted()));
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
}

#[gpui::test]
fn file_blame_opens_the_history_of_the_file_from_that_commit_with_blame_wanted(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    let calls = arm(&rig, cx);
    arm_files(&rig, cx);
    let history = blame(&rig, cx, "src/sync/socket.ts", 3);
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    let calls = calls.borrow();
    assert_eq!(calls.logs.len(), 1);
    assert_eq!(calls.logs[0].0.start, oid(3));
    assert_eq!(calls.logs[0].0.path, b"src/sync/socket.ts");
}

#[gpui::test]
fn file_blame_opens_the_file_side_with_show_blame_on_and_asks_for_blame_after_the_text(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    let calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = blame(&rig, cx, "src/a.rs", 3);
    send_log(&calls, cx, HistoryMessage::Rows(rows(3, 3)));
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    assert!(view.read_with(cx, |v, _| v.side_shown()));
    assert!(view.read_with(cx, |v, _| v.blame_on()), "Show blame is on");
    assert_eq!(files.borrow().loads.len(), 1, "the text is asked for");
    assert!(files.borrow().blames.is_empty(), "blame waits for the text");
    answer(&files, cx, numbered_text(10));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let calls = files.borrow();
    assert_eq!(calls.blames.len(), 1, "blame is asked for after the text");
    assert_eq!(
        calls.blames[0].0.options,
        BlameOptions {
            moved: false,
            copied: false
        },
        "the two switches are off"
    );
}

#[gpui::test]
fn file_history_opens_the_diff_side_with_blame_off_although_a_file_view_is_registered(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "src/a.rs", 3, ViewKind::Diff);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
    assert!(files.borrow().loads.is_empty(), "no text is read");
}

#[gpui::test]
fn blame_on_at_open_is_not_kept_for_the_next_screen(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    arm(&rig, cx);
    arm_files(&rig, cx);
    blame(&rig, cx, "src/a.rs", 3);
    // "File history" on another file: it replaces the open screen.
    open_history(&rig, cx, "src/b.rs", 3, ViewKind::Diff);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
}

#[gpui::test]
fn with_a_file_view_blame_opens_the_file_side(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    arm(&rig, cx);
    arm_files(&rig, cx);
    let history = blame(&rig, cx, "src/a.rs", 3);
    let file_side: AnyView = cx.update(|_, app| app.new(|_| FileSide).into());
    history.update(cx, |h, cx| h.set_file_view(Some(file_side), cx));
    cx.run_until_parked();
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    assert!(drawn(cx, "file-side"));
}

#[gpui::test]
fn an_empty_path_opens_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    arm(&rig, cx);
    arm_files(&rig, cx);
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_blame(b"", oid(3), window, cx)
        })
    });
    assert!(!opened);
    assert!(!rig.main.read_with(cx, |main, _| main.has_history()));
}
