//! The entries the menu uses to open the file history: "File history" opens the Diff side, "File
//! blame" asks for the File side with blame on. The File view is not built yet, so the screen
//! falls back to the Diff side until one is registered.

mod history_common;

use gitmedussa::ViewKind;
use gpui::{
    AnyView, AppContext as _, Context, InteractiveElement as _, IntoElement, Render,
    TestAppContext, Window,
};
use history_common::*;

/// A stand-in for the File view of the next package.
struct FileSide;

impl Render for FileSide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div().debug_selector(|| "file-side".into())
    }
}

fn blame(
    rig: &Rig,
    cx: &mut gpui::VisualTestContext,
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
    let (rig, cx) = history_common::open(cx);
    arm(&rig, cx);
    let history = open_history(&rig, cx, "src/a.rs", 3, ViewKind::Diff);
    assert!(!history.read_with(cx, |h, _| h.blame_wanted()));
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
}

#[gpui::test]
fn file_blame_opens_the_history_of_the_file_from_that_commit_with_blame_wanted(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = history_common::open(cx);
    let calls = arm(&rig, cx);
    let history = blame(&rig, cx, "src/sync/socket.ts", 3);
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    let calls = calls.borrow();
    assert_eq!(calls.logs.len(), 1);
    assert_eq!(calls.logs[0].0.start, oid(3));
    assert_eq!(calls.logs[0].0.path, b"src/sync/socket.ts");
}

#[gpui::test]
fn without_a_file_view_blame_shows_the_diff_side_and_nothing_empty(cx: &mut TestAppContext) {
    let (rig, cx) = history_common::open(cx);
    arm(&rig, cx);
    let history = blame(&rig, cx, "src/a.rs", 3);
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    assert!(drawn(cx, "history-view"));
    assert!(!drawn(cx, "file-side"));
}

#[gpui::test]
fn with_a_file_view_blame_opens_the_file_side(cx: &mut TestAppContext) {
    let (rig, cx) = history_common::open(cx);
    arm(&rig, cx);
    let history = blame(&rig, cx, "src/a.rs", 3);
    let file_side: AnyView = cx.update(|_, app| app.new(|_| FileSide).into());
    history.update(cx, |h, cx| h.set_file_view(Some(file_side), cx));
    cx.run_until_parked();
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    assert!(drawn(cx, "file-side"));
}

#[gpui::test]
fn an_empty_path_opens_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = history_common::open(cx);
    arm(&rig, cx);
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_blame(b"", oid(3), window, cx)
        })
    });
    assert!(!opened);
    assert!(!rig.main.read_with(cx, |main, _| main.has_history()));
}
