//! Clicking a changed file in the commit details opens its diff in the centre of the window: the
//! request to the worker, the states of the diff view, its controls, and closing. The worker is a
//! hand that records what is asked (see `diff_wiring_common`).

mod diff_wiring_common;

use diff_wiring_common::*;
use gitmedussa::{DiffBody, DiffChoices};
use gitmedussa_core::{DiffOutcome, FileReply, LineCounts};
use gpui::TestAppContext;

fn body_kind(rig: &Rig, cx: &mut gpui::VisualTestContext) -> &'static str {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        None => "none",
        Some(DiffBody::Loading) => "loading",
        Some(DiffBody::Text(_)) => "text",
        Some(DiffBody::Binary(_)) => "binary",
        Some(DiffBody::TooLarge(_)) => "too large",
        Some(DiffBody::Submodule(_)) => "submodule",
        Some(DiffBody::Unchanged(_)) => "unchanged",
        Some(DiffBody::Error(_)) => "error",
        Some(DiffBody::Missing) => "missing",
    })
}

fn shown_path(rig: &Rig, cx: &mut gpui::VisualTestContext) -> String {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.path.to_string())
}

// ---- opening -------------------------------------------------------------------------------------

#[gpui::test]
fn clicking_a_file_opens_its_diff_at_once_loading_with_its_header(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    assert!(!rig.has_diff(cx));
    click(cx, "details-row-0");
    assert!(rig.has_diff(cx), "the diff is in the centre");
    assert_eq!(body_kind(&rig, cx), "loading");
    assert!(drawn(cx, "diff-state-loading"));
    assert!(drawn(cx, "diff-header"));
    assert!(
        !drawn(cx, "graph-row-3"),
        "the diff takes the graph's place"
    );
    assert_eq!(shown_path(&rig, cx), "src/lib.rs");
    let log = rig.log();
    assert_eq!(log.file_count(), 1, "one file request");
    let (_, request) = log.last_file();
    assert_eq!(request.commit, oid(3));
    assert_eq!(request.path.as_ref(), b"src/lib.rs");
    assert_eq!(request.old_blob, Some(blob('1')));
    assert_eq!(request.new_blob, Some(blob('2')));
    assert_eq!(request.counts, LineCounts::Pending);
    assert!(!request.ignore_whitespace);
    assert!(!request.force);
    assert_eq!(rig.selected_file(cx), Some(0));
}

#[gpui::test]
fn the_request_carries_the_ignore_whitespace_choice_and_the_line_counts_of_the_list(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    let generation = select_commit(&rig, cx);
    rig.details_reply(
        cx,
        generation,
        gitmedussa_core::DetailsReply::FilesFinal(files(true)),
    );
    rig.main.read_with(cx, |m, _| {
        m.diff_choices().set(DiffChoices {
            ignore_whitespace: true,
            ..DiffChoices::default()
        })
    });
    click(cx, "details-row-0");
    let (_, request) = rig.log().last_file();
    assert!(request.ignore_whitespace);
    assert_eq!(
        request.counts,
        LineCounts::Text {
            added: 3,
            removed: 1
        }
    );
}

#[gpui::test]
fn a_rename_shows_where_it_came_from(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-3");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().unwrap().generation);
    let raw = format!(
        ":100644 100644 {} {} R090\0src/old.rs\0src/new.rs\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    let listing = gitmedussa_core::FileListing::new(
        gitmedussa_core::changed_files_from_output(raw.as_bytes(), None).unwrap(),
    );
    rig.details_reply(
        cx,
        generation,
        gitmedussa_core::DetailsReply::Files(listing),
    );
    click(cx, "details-row-0");
    let view = rig.diff(cx).unwrap();
    let header = view.read_with(cx, |v, _| v.document().unwrap().header.clone());
    assert_eq!(header.path.as_ref(), "src/new.rs");
    assert_eq!(header.old_path.as_deref(), Some("src/old.rs"));
    assert_eq!(header.status, gitmedussa::ChangeStatus::Renamed);
    assert!(drawn(cx, "diff-old-path"));
}

#[gpui::test]
fn the_reply_becomes_the_document(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\nc\n", "a\nB\nc\n"));
    assert_eq!(body_kind(&rig, cx), "text");
    assert!(drawn(cx, "diff-body"));
    assert!(!drawn(cx, "diff-state-loading"));
}

#[gpui::test]
fn another_file_replaces_the_diff_and_a_late_reply_for_the_first_changes_nothing(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (first, _) = rig.log().last_file();
    click(cx, "details-row-1");
    let (second, request) = rig.log().last_file();
    assert_ne!(first, second);
    assert_eq!(request.path.as_ref(), b"src/new.rs");
    assert_eq!(shown_path(&rig, cx), "src/new.rs");
    assert_eq!(body_kind(&rig, cx), "loading");
    assert_eq!(rig.selected_file(cx), Some(1));
    // The first file's answer arrives late: nothing changes.
    rig.file_reply(cx, first, FileReply::Diff(text("a\n", "b\n")));
    assert_eq!(body_kind(&rig, cx), "loading");
    assert_eq!(shown_path(&rig, cx), "src/new.rs");
    rig.file_reply(cx, second, FileReply::Diff(text("", "x\ny\n")));
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn clicking_the_file_that_is_shown_does_not_load_it_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, "details-row-0");
    assert_eq!(rig.log().file_count(), 1);
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn a_reply_after_the_diff_moved_on_to_another_generation_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (generation, _) = rig.log().last_file();
    rig.file_reply(cx, generation + 100, FileReply::Diff(DiffOutcome::Missing));
    assert_eq!(body_kind(&rig, cx), "loading");
    rig.file_reply(cx, generation, FileReply::Diff(DiffOutcome::Missing));
    assert_eq!(body_kind(&rig, cx), "missing");
}
