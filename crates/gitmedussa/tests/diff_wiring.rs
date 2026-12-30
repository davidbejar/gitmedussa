//! Clicking a changed file in the commit details opens its diff in the centre of the window: the
//! request to the worker, the states of the diff view, its controls, and closing. The worker is a
//! hand that records what is asked (see `diff_wiring_common`).

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use diff_wiring_common::*;
use gitmedussa::{DiffBody, DiffChoices, MainView, Md5State};
use gitmedussa_core::{DiffOutcome, FileReply, LineCounts};
use gpui::TestAppContext;

fn body_kind(rig: &Rig, cx: &mut crate::visual::VisualTestContext) -> &'static str {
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
        Some(DiffBody::Unavailable(_)) => "unavailable",
    })
}

fn shown_path(rig: &Rig, cx: &mut crate::visual::VisualTestContext) -> String {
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

// ---- controls ------------------------------------------------------------------------------------

fn too_large(forcible: bool) -> DiffOutcome {
    DiffOutcome::TooLarge {
        old_size: Some(3_000_000),
        new_size: Some(4_000_000),
        lines: None,
        forcible,
    }
}

fn binary() -> DiffOutcome {
    DiffOutcome::Binary {
        old_size: Some(10),
        new_size: Some(12),
    }
}

fn md5_of(
    rig: &Rig,
    cx: &mut crate::visual::VisualTestContext,
    side: gitmedussa::Side,
) -> Md5State {
    let view = rig.diff(cx).unwrap();
    view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Binary(binary) => binary.side(side).unwrap().md5.clone(),
        other => panic!("not binary: {other:?}"),
    })
}

#[gpui::test]
fn load_anyway_asks_for_the_same_file_with_force_and_shows_loading(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, too_large(true));
    assert_eq!(body_kind(&rig, cx), "too large");
    click(cx, "diff-load-anyway");
    let log = rig.log();
    assert_eq!(log.file_count(), 2);
    let (_, request) = log.last_file();
    assert!(request.force);
    assert_eq!(request.path.as_ref(), b"src/lib.rs");
    assert_eq!(body_kind(&rig, cx), "loading");
    rig.answer(cx, text("a\n", "b\n"));
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn ignore_whitespace_asks_again_and_keeps_load_anyway(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, too_large(true));
    click(cx, "diff-load-anyway");
    rig.answer(cx, text("a b\nx\n", "a  b\ny\n"));
    click(cx, "diff-ignore-whitespace");
    let log = rig.log();
    assert_eq!(log.file_count(), 3);
    let (_, request) = log.last_file();
    assert!(request.ignore_whitespace);
    assert!(request.force, "a file loaded anyway stays loaded anyway");
    rig.answer(cx, text_with("a b\nx\n", "a  b\ny\n", true));
    let view = rig.diff(cx).unwrap();
    let ignored = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => t.options().ignore_whitespace,
        _ => panic!(),
    });
    assert!(ignored);
    // And back.
    click(cx, "diff-ignore-whitespace");
    assert!(!rig.log().last_file().1.ignore_whitespace);
}

#[gpui::test]
fn ignore_whitespace_keeps_the_reading_position(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let old = numbered(400);
    let new: String = old
        .lines()
        .enumerate()
        .map(|(i, line)| {
            if i % 5 == 0 {
                format!("changed {i}\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    rig.answer(cx, text(&old, &new));
    let view = rig.diff(cx).unwrap();
    view.update(cx, |v, cx| v.scroll_to_row(40, cx));
    cx.run_until_parked();
    let before = view.read_with(cx, |v, _| v.scroll_top());
    assert!(before > 0.);
    click(cx, "diff-ignore-whitespace");
    assert_eq!(rig.log().file_count(), 2, "asked again");
    rig.answer(cx, text_with(&old, &new, true));
    cx.run_until_parked();
    let after = view.read_with(cx, |v, _| v.scroll_top());
    assert_eq!(after, before);
}

#[gpui::test]
fn whole_file_layout_and_word_diff_ask_the_worker_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\nc\n", "a\nB\nc\n"));
    click(cx, "diff-span-whole");
    click(cx, "diff-mode-split");
    click(cx, "diff-word-diff");
    click(cx, "diff-span-hunks");
    assert_eq!(rig.log().file_count(), 1);
    assert_eq!(body_kind(&rig, cx), "text");
}

#[gpui::test]
fn compute_md5_asks_for_that_sides_blob_and_shows_the_answer(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, binary());
    assert!(drawn(cx, "diff-md5-old"));
    click(cx, "diff-md5-old");
    let (generation, _) = rig.log().last_file();
    assert_eq!(
        rig.log().md5.borrow().last().cloned(),
        Some((Some(generation), blob('1')))
    );
    assert_eq!(md5_of(&rig, cx, gitmedussa::Side::Old), Md5State::Computing);
    let digest = gitmedussa_core::diff::md5_of_reader(&b"abc"[..]).unwrap();
    rig.file_reply(
        cx,
        generation,
        FileReply::Md5 {
            blob: blob('1'),
            digest: Ok(Some(digest)),
        },
    );
    assert_eq!(
        md5_of(&rig, cx, gitmedussa::Side::Old),
        Md5State::Digest(digest)
    );
    click(cx, "diff-md5-new");
    assert_eq!(rig.log().md5.borrow().last().unwrap().1, blob('2'));
    rig.file_reply(
        cx,
        generation,
        FileReply::Md5 {
            blob: blob('2'),
            digest: Ok(None),
        },
    );
    assert!(matches!(
        md5_of(&rig, cx, gitmedussa::Side::New),
        Md5State::Failed(_)
    ));
    assert_eq!(rig.log().file_count(), 1);
}

#[gpui::test]
fn an_md5_the_worker_would_not_take_is_never_left_spinning(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, binary());
    rig.log().refuse_md5.set(true);
    click(cx, "diff-md5-old");
    assert!(matches!(
        md5_of(&rig, cx, gitmedussa::Side::Old),
        Md5State::Failed(_)
    ));
    // The button is back ("Try again").
    rig.log().refuse_md5.set(false);
    click(cx, "diff-md5-old");
    assert_eq!(md5_of(&rig, cx, gitmedussa::Side::Old), Md5State::Computing);
}

#[gpui::test]
fn a_late_md5_of_another_file_or_another_blob_is_ignored(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, binary());
    click(cx, "diff-md5-old");
    let (first, _) = rig.log().last_file();
    let digest = gitmedussa_core::diff::md5_of_reader(&b"abc"[..]).unwrap();
    // Another blob under the current generation changes nothing.
    rig.file_reply(
        cx,
        first,
        FileReply::Md5 {
            blob: blob('9'),
            digest: Ok(Some(digest)),
        },
    );
    assert_eq!(md5_of(&rig, cx, gitmedussa::Side::Old), Md5State::Computing);
    // Another file is opened, binary too; the first file's MD5 arrives late.
    click(cx, "details-row-1");
    let (second, _) = rig.log().last_file();
    rig.file_reply(
        cx,
        second,
        FileReply::Diff(DiffOutcome::Binary {
            old_size: Some(10),
            new_size: Some(12),
        }),
    );
    rig.file_reply(
        cx,
        first,
        FileReply::Md5 {
            blob: blob('1'),
            digest: Ok(Some(digest)),
        },
    );
    assert_eq!(
        md5_of(&rig, cx, gitmedussa::Side::Old),
        Md5State::NotComputed
    );
}

#[gpui::test]
fn an_md5_reaches_only_a_side_that_is_computing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, binary());
    let (generation, _) = rig.log().last_file();
    let first = gitmedussa_core::diff::md5_of_reader(&b"abc"[..]).unwrap();
    let second = gitmedussa_core::diff::md5_of_reader(&b"xyz"[..]).unwrap();
    // The new side was never asked: an MD5 of its blob leaves it as it is.
    rig.file_reply(
        cx,
        generation,
        FileReply::Md5 {
            blob: blob('2'),
            digest: Ok(Some(first)),
        },
    );
    assert_eq!(
        md5_of(&rig, cx, gitmedussa::Side::New),
        Md5State::NotComputed
    );
    // The old side shows its digest; a second answer for its blob does not replace it.
    click(cx, "diff-md5-old");
    let md5 = |digest| FileReply::Md5 {
        blob: blob('1'),
        digest: Ok(Some(digest)),
    };
    rig.file_reply(cx, generation, md5(first));
    rig.file_reply(cx, generation, md5(second));
    assert_eq!(
        md5_of(&rig, cx, gitmedussa::Side::Old),
        Md5State::Digest(first)
    );
}

#[gpui::test]
fn compute_md5_on_a_side_without_a_git_object_says_so_and_asks_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    // The added file: its old side has no blob (mode 000000).
    click(cx, "details-row-1");
    rig.answer(
        cx,
        DiffOutcome::Binary {
            old_size: Some(0),
            new_size: Some(12),
        },
    );
    click(cx, "diff-md5-old");
    assert!(rig.log().md5.borrow().is_empty(), "no MD5 was asked for");
    assert_eq!(
        md5_of(&rig, cx, gitmedussa::Side::Old),
        Md5State::Failed("This side has no Git object to read.".into())
    );
}

// ---- closing -------------------------------------------------------------------------------------

/// The diff is gone, the worker was told, the panel has no file marked and the graph is back with
/// the keys (the down arrow selects the next commit).
fn assert_closed_to_the_graph(
    rig: &Rig,
    cx: &mut crate::visual::VisualTestContext,
    releases: usize,
) {
    assert!(!rig.has_diff(cx), "the diff is closed");
    assert_eq!(
        rig.log().releases.get(),
        releases,
        "release_file was called"
    );
    assert_eq!(rig.selected_file(cx), None, "no file is marked");
    assert!(drawn(cx, "graph-row-3"), "the graph is back in the centre");
    let shown = |cx: &mut crate::visual::VisualTestContext| {
        rig.panel
            .read_with(cx, |p, _| p.shown().map(|s| s.summary.id))
    };
    let before = shown(cx).expect("a commit is shown");
    cx.simulate_keystrokes("down");
    let after = shown(cx).expect("a commit is shown");
    assert_ne!(before, after, "the graph has the keys");
}

#[gpui::test]
fn the_close_button_closes_the_diff_and_returns_to_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, "diff-close");
    assert_closed_to_the_graph(&rig, cx, 1);
}

#[gpui::test]
fn escape_closes_the_diff_and_returns_to_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    cx.simulate_keystrokes("escape");
    assert_closed_to_the_graph(&rig, cx, 1);
}

#[gpui::test]
fn escape_still_closes_after_another_click_in_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    // The same file again (no reload) and the layout switch: the panel took the mouse.
    click(cx, "details-row-0");
    cx.simulate_keystrokes("escape");
    assert!(
        !rig.has_diff(cx),
        "Escape reached the diff after clicking the file again"
    );
    click(cx, "details-row-0");
    click(cx, "details-layout-tree");
    cx.simulate_keystrokes("escape");
    assert!(
        !rig.has_diff(cx),
        "Escape reached the diff after the layout switch"
    );
}

#[gpui::test]
fn a_reply_after_the_diff_closed_changes_nothing_and_the_file_opens_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (generation, _) = rig.log().last_file();
    click(cx, "diff-close");
    rig.file_reply(cx, generation, FileReply::Diff(text("a\n", "b\n")));
    assert!(!rig.has_diff(cx));
    click(cx, "details-row-0");
    assert!(rig.has_diff(cx));
    assert_eq!(rig.log().file_count(), 2, "opened again, asked again");
    assert_eq!(body_kind(&rig, cx), "loading");
}

#[gpui::test]
fn selecting_another_commit_keeps_the_diff_until_its_list_arrives_and_closes_it_without_the_file(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (generation, _) = rig.log().last_file();
    click(cx, "details-parent-0");
    assert_eq!(
        rig.panel
            .read_with(cx, |p, _| p.shown().map(|s| s.summary.id)),
        Some(oid(4))
    );
    assert!(rig.has_diff(cx), "the diff waits for the new commit's list");
    assert_eq!(body_kind(&rig, cx), "loading");
    // The reply of the old commit's file is not shown under the new selection.
    rig.file_reply(cx, generation, FileReply::Diff(text("a\n", "b\n")));
    assert_eq!(body_kind(&rig, cx), "loading");
    // The new commit does not change the file: the diff closes as it did before.
    let new_generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().unwrap().generation);
    let raw = format!(
        ":000000 100644 {} {} A\0other.rs\0",
        "0".repeat(40),
        "3".repeat(40)
    );
    let listing = gitmedussa_core::FileListing::new(
        gitmedussa_core::changed_files_from_output(raw.as_bytes(), None).unwrap(),
    );
    rig.details_reply(
        cx,
        new_generation,
        gitmedussa_core::DetailsReply::Files(listing),
    );
    assert_closed_to_the_graph(&rig, cx, 1);
    rig.file_reply(cx, generation, FileReply::Diff(text("a\n", "b\n")));
    assert!(!rig.has_diff(cx));
}

#[gpui::test]
fn the_work_tree_row_or_no_selection_leaves_no_diff(cx: &mut TestAppContext) {
    for selection in [Some(gitmedussa::Selection::Wip), None] {
        let mut app = cx.clone();
        // The window of the round before leaves work queued; let it finish, so the open below is
        // the next task to run (GPUI opens a window in a task of its own).
        app.run_until_parked();
        let (rig, cx) = open(&mut app);
        select_commit(&rig, cx);
        click(cx, "details-row-0");
        rig.graph
            .update(cx, |_, cx| cx.emit(gitmedussa::SelectionChanged(selection)));
        cx.run_until_parked();
        assert!(!rig.has_diff(cx), "{selection:?}");
        assert_eq!(rig.log().releases.get(), 1);
    }
}

#[gpui::test]
fn closing_the_repository_closes_the_diff_and_drops_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (generation, _) = rig.log().last_file();
    rig.answer(cx, text("a\n", "b\n"));
    let view = rig.diff(cx).unwrap().downgrade();
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert!(!rig.has_diff(cx));
    assert!(view.upgrade().is_none(), "nothing of the diff is kept");
    // What the old worker still sends goes nowhere: the receiver is gone with the repository.
    let sender = rig.files.borrow().last().cloned().unwrap();
    let sent = sender.unbounded_send(gitmedussa_core::FileEvent {
        generation,
        reply: FileReply::Diff(text("a\n", "b\n")),
    });
    assert!(sent.is_err(), "the file replies' receiver is dropped");
    cx.run_until_parked();
    assert!(!rig.has_diff(cx));
}

#[gpui::test]
fn opening_another_repository_closes_the_diff_and_drops_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let view = rig.diff(cx).unwrap().downgrade();
    rig.main.update(cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("projects").join("other"), cx)
    });
    cx.run_until_parked();
    // The new tab has no diff; the first tab keeps its own until it closes.
    assert!(!rig.has_diff(cx));
    rig.main.update(cx, |m, cx| {
        let id = m.tabs()[0].id;
        m.close_tab(id, cx);
    });
    cx.run_until_parked();
    assert!(view.upgrade().is_none(), "nothing of the diff is kept");
    assert_eq!(
        rig.logs.borrow().len(),
        2,
        "a new worker for the new repository"
    );
}

// ---- memory --------------------------------------------------------------------------------------

/// A text over a megabyte in a few lines (cheap to diff in a debug build).
fn large_text() -> DiffOutcome {
    let line = "x".repeat(40_000);
    let old: String = (0..20).map(|i| format!("{i} {line}\n")).collect();
    let new = old.replace("7 x", "seven x");
    text(&old, &new)
}

fn old_buffer(rig: &Rig, cx: &mut crate::visual::VisualTestContext) -> std::sync::Weak<Vec<u8>> {
    let view = rig.diff(cx).unwrap();
    view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => std::sync::Arc::downgrade(&t.old_shared()),
        other => panic!("{other:?}"),
    })
}

fn close_now(rig: &Rig, cx: &mut crate::visual::VisualTestContext) {
    let main = rig.main.clone();
    cx.update(|window, app| main.update(app, |m, cx| m.clear_diff(window, cx)));
}

#[gpui::test]
fn a_large_text_is_freed_off_the_ui_thread_when_the_diff_closes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, large_text());
    let buffer = old_buffer(&rig, cx);
    close_now(&rig, cx);
    assert!(!rig.has_diff(cx));
    assert!(
        buffer.upgrade().is_some(),
        "the text waits for a background task, not freed in the UI update"
    );
    cx.run_until_parked();
    assert!(buffer.upgrade().is_none(), "and is freed by it");
}

#[gpui::test]
fn a_small_text_is_freed_at_once(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    let buffer = old_buffer(&rig, cx);
    close_now(&rig, cx);
    assert!(buffer.upgrade().is_none());
}

#[gpui::test]
fn a_large_text_replaced_by_another_file_is_freed_off_the_ui_thread(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, large_text());
    let buffer = old_buffer(&rig, cx);
    rig.panel.update(cx, |p, cx| p.select_file_at(1, cx));
    assert_eq!(rig.log().last_file().1.path.as_ref(), b"src/new.rs");
    assert!(buffer.upgrade().is_some());
    cx.run_until_parked();
    assert!(buffer.upgrade().is_none());
    assert_eq!(body_kind(&rig, cx), "loading");
}

#[gpui::test]
fn a_large_text_asked_for_again_is_freed_off_the_ui_thread(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, large_text());
    let buffer = old_buffer(&rig, cx);
    let view = rig.diff(cx).unwrap();
    view.update(cx, |v, cx| v.set_ignore_whitespace(true, cx));
    assert_eq!(rig.log().file_count(), 2);
    assert!(buffer.upgrade().is_some());
    cx.run_until_parked();
    assert!(buffer.upgrade().is_none());
}

/// Runs `act` on the window in one update, without letting background tasks run.
fn act_now(
    rig: &Rig,
    cx: &mut crate::visual::VisualTestContext,
    act: impl FnOnce(&mut MainView, &mut gpui::Context<MainView>),
) {
    let main = rig.main.clone();
    cx.update(|_, app| main.update(app, act));
}

#[gpui::test]
fn a_large_text_is_freed_off_the_ui_thread_when_the_repository_closes(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, large_text());
    let buffer = old_buffer(&rig, cx);
    act_now(&rig, cx, |m, cx| m.close_repository(cx));
    assert!(!rig.has_diff(cx));
    assert!(
        buffer.upgrade().is_some(),
        "the text waits for a background task, not freed in the UI update"
    );
    cx.run_until_parked();
    assert!(buffer.upgrade().is_none(), "and is freed by it");
}

#[gpui::test]
fn a_large_text_is_freed_off_the_ui_thread_when_another_repository_opens(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, large_text());
    let buffer = old_buffer(&rig, cx);
    act_now(&rig, cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("projects").join("other"), cx)
    });
    assert!(!rig.has_diff(cx));
    assert!(buffer.upgrade().is_some());
    cx.run_until_parked();
    // The first repository stays in its tab, and so does its diff text: it is freed (off the
    // UI thread) when that tab closes.
    act_now(&rig, cx, |m, cx| {
        let id = m.tabs()[0].id;
        m.close_tab(id, cx);
    });
    cx.run_until_parked();
    assert!(buffer.upgrade().is_none());
}
