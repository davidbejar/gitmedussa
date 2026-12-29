//! The "Uncommitted changes" row of a file's history, in the window, with a real repository, real
//! `git` and the work tree read as the application reads it: when the row exists, what its diff
//! shows and does, how it follows the automatic refresh, and what it costs.
//!
//! The refresh is the panel's own: a read of the status that ends in `StatusApplied`, which is
//! what every automatic refresh of the work tree ends in (see `refresh_window.rs`).

mod history_uncommitted_window;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{DiffBody, HistoryItem, HistoryView, Selection};
use gpui::{Entity, TestAppContext};
use history_uncommitted_window::*;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

const HEAD_TEXT: &str = "version 4\n";

fn rig<'a>(
    cx: &'a mut TestAppContext,
    name: &str,
    setup: impl FnOnce(&Path),
) -> (Rig, &'a mut VisualTestContext) {
    open_with_work_tree(cx, name, "pass", Head::Branch(0), setup)
}

fn has_row(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> bool {
    history.read_with(cx, |h, _| h.model().extra().is_some())
}

/// The kind of the diff view's body, and the two texts of a text diff.
fn body(
    history: &Entity<HistoryView>,
    cx: &mut VisualTestContext,
) -> (&'static str, String, String) {
    let view = history.read_with(cx, |h, _| h.diff_view());
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        None => ("none", String::new(), String::new()),
        Some(DiffBody::Loading) => ("loading", String::new(), String::new()),
        Some(DiffBody::Text(text)) => (
            "text",
            String::from_utf8_lossy(text.old()).into_owned(),
            String::from_utf8_lossy(text.new_bytes()).into_owned(),
        ),
        Some(DiffBody::Binary(_)) => ("binary", String::new(), String::new()),
        Some(DiffBody::TooLarge(_)) => ("too-large", String::new(), String::new()),
        Some(DiffBody::Unchanged(_)) => ("unchanged", String::new(), String::new()),
        Some(DiffBody::Unavailable(_)) => ("unavailable", String::new(), String::new()),
        Some(_) => ("other", String::new(), String::new()),
    })
}

fn select_row(history: &Entity<HistoryView>, cx: &mut VisualTestContext) {
    click(cx, "history-extra");
    until(cx, "the row selected", |cx| {
        history.read_with(cx, |h, _| h.selected_commit().is_none())
    });
}

fn shown(
    history: &Entity<HistoryView>,
    cx: &mut VisualTestContext,
    kind: &'static str,
) -> (String, String) {
    until(cx, "the diff", |cx| body(history, cx).0 == kind);
    let (_, old, new) = body(history, cx);
    (old, new)
}

fn first_item_is_the_row(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> bool {
    history.read_with(cx, |h, _| h.model().item(0) == Some(HistoryItem::Extra))
}

// ---- When the row exists --------------------------------------------------------------------

#[gpui::test]
fn an_unstaged_edit_makes_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "unstaged", |dir| write(dir, "notes.txt", "edited\n"));
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    assert!(first_item_is_the_row(&history, cx));
    assert!(drawn(cx, "history-extra"));
}

#[gpui::test]
fn a_staged_edit_makes_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "staged", |dir| {
        write(dir, "notes.txt", "staged\n");
        git(dir, &["add", "notes.txt"]);
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!((old.as_str(), new.as_str()), (HEAD_TEXT, "staged\n"));
}

#[gpui::test]
fn staged_and_unstaged_edits_are_one_row_and_one_diff_against_head(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "both", |dir| {
        write(dir, "notes.txt", "staged\n");
        git(dir, &["add", "notes.txt"]);
        write(dir, "notes.txt", "staged\nand more\n");
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    let extras = history.read_with(cx, |h, _| {
        (0..h.model().item_count())
            .filter(|ix| h.model().item(*ix) == Some(HistoryItem::Extra))
            .count()
    });
    assert_eq!(extras, 1);
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(old, HEAD_TEXT, "HEAD, not the index");
    assert_eq!(new, "staged\nand more\n", "the disk, not the index");
}

#[gpui::test]
fn a_file_deleted_on_disk_makes_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "deleted", |dir| {
        std::fs::remove_file(dir.join("notes.txt")).unwrap();
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!((old.as_str(), new.as_str()), (HEAD_TEXT, ""));
}

#[gpui::test]
fn a_file_staged_for_deletion_makes_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "staged-deleted", |dir| {
        git(dir, &["rm", "-q", "notes.txt"]);
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!((old.as_str(), new.as_str()), (HEAD_TEXT, ""));
}

#[gpui::test]
fn a_file_renamed_in_the_index_says_where_it_went_and_is_read_there(cx: &mut TestAppContext) {
    // Not committed yet: under the old name `HEAD` has the file, and the disk has it as `moved.txt`.
    let (rig, cx) = rig(cx, "staged-rename", |dir| {
        git(dir, &["mv", "notes.txt", "moved.txt"]);
        write(dir, "moved.txt", "moved and edited\n");
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(
        (old.as_str(), new.as_str()),
        (HEAD_TEXT, "moved and edited\n")
    );
    assert_eq!(
        history.read_with(cx, |h, _| h.extra_detail()).as_ref(),
        "Renamed to moved.txt"
    );
}

#[gpui::test]
fn the_strip_goes_back_to_its_usual_words_when_the_row_stops_being_a_rename(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = rig(cx, "rename-undone", |dir| {
        git(dir, &["mv", "notes.txt", "moved.txt"]);
    });
    let history = open_row(&rig, cx);
    let detail = |cx: &mut VisualTestContext| history.read_with(cx, |h, _| h.extra_detail());
    assert_eq!(detail(cx).as_ref(), "Renamed to moved.txt");
    // Unstaged again: the file is deleted on disk under this name, not renamed.
    git(&rig.folder(), &["reset", "-q"]);
    rig.refresh(cx);
    until(cx, "the usual words", |cx| {
        detail(cx).as_ref() == "The file on disk against HEAD"
    });
    assert!(
        has_row(&history, cx),
        "the row stays: the file is gone from disk"
    );
    // Renamed again, then undone: the row goes, and its words are the usual ones.
    git(&rig.folder(), &["add", "-A"]);
    rig.refresh(cx);
    until(cx, "the rename", |cx| {
        detail(cx).as_ref() == "Renamed to moved.txt"
    });
    git(&rig.folder(), &["mv", "moved.txt", "notes.txt"]);
    rig.refresh(cx);
    until(cx, "the row gone", |cx| !has_row(&history, cx));
    assert_eq!(detail(cx).as_ref(), "The file on disk against HEAD");
}

#[gpui::test]
fn a_file_renamed_without_a_change_says_so_and_shows_nothing_differs(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "staged-rename-same", |dir| {
        git(dir, &["mv", "notes.txt", "moved.txt"]);
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "unchanged");
    assert_eq!(
        history.read_with(cx, |h, _| h.extra_detail()).as_ref(),
        "Renamed to moved.txt"
    );
}

#[gpui::test]
fn a_file_staged_for_deletion_and_back_in_an_untracked_folder_is_not_deleted(
    cx: &mut TestAppContext,
) {
    // `docs/guide.txt` is the only file of its folder: once it leaves the index the status lists
    // `docs/` as one untracked item.
    let (rig, cx) = open_with_work_tree(cx, "folder", "pass", Head::Branch(0), |dir| {
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        write(dir, "docs/guide.txt", "guide\n");
        git(dir, &["add", "docs/guide.txt"]);
        git(dir, &["commit", "-q", "-m", "guide"]);
        git(dir, &["rm", "-q", "--cached", "docs/guide.txt"]);
    });
    let history = rig.show_path(cx, "docs/guide.txt");
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "unchanged");
    let _ = (old, new);
}

#[gpui::test]
fn a_conflicted_file_makes_the_row_against_head(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "conflict", |dir| {
        // `side` changed notes.txt from the oldest commit: the merge stops on a conflict.
        let output = std::process::Command::new(real_git())
            .current_dir(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["merge", "side"])
            .output()
            .unwrap();
        assert!(!output.status.success(), "a conflict");
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(old, HEAD_TEXT);
    assert!(new.contains("<<<<<<<"), "the file with its markers: {new}");
    let head_blob = git(&rig.folder(), &["rev-parse", "HEAD:notes.txt"]);
    let asked = rig.spy.diffs();
    assert_eq!(
        asked.last().unwrap().old_blob.unwrap().to_string(),
        head_blob,
        "the old side is HEAD's blob"
    );
}

#[gpui::test]
fn a_clean_file_has_no_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "clean", |_| {});
    let history = rig.show_notes(cx, 0);
    settle(cx, 200);
    assert!(!has_row(&history, cx));
    assert!(!drawn(cx, "history-extra"));
}

#[gpui::test]
fn another_dirty_file_or_an_untracked_name_has_no_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "untracked", |dir| {
        write(dir, "fresh.txt", "new\n");
        write(dir, "other.txt", "x\n");
        git(dir, &["add", "other.txt"]);
    });
    rig.wait_for_status(cx);
    // The history of a name that is untracked and has nothing at HEAD.
    let start = rig.world.commits.main[0];
    cx.update(|window, app| {
        rig.world.main.update(app, |main, cx| {
            main.open_file_history(b"fresh.txt", start, gitmedussa::ViewKind::Diff, window, cx)
        })
    });
    settle(cx, 300);
    let history = rig.history(cx).unwrap();
    assert!(!has_row(&history, cx), "untracked, nothing at HEAD");
    // And a history of notes.txt does not get the row of another file's change.
    let history = rig.show_notes(cx, 0);
    settle(cx, 200);
    assert!(!has_row(&history, cx), "notes.txt is clean");
}

#[gpui::test]
fn a_file_renamed_after_the_start_commit_has_no_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "renamed", |dir| {
        git(dir, &["mv", "notes.txt", "moved.txt"]);
        git(dir, &["commit", "-q", "-m", "Move"]);
        write(dir, "moved.txt", "edited under the new name\n");
    });
    let history = rig.show_notes(cx, 0);
    settle(cx, 300);
    assert!(
        !has_row(&history, cx),
        "names are not followed forward: notes.txt is not at HEAD or on disk"
    );
}

// ---- Where the row is in the list -----------------------------------------------------------

#[gpui::test]
fn the_row_is_above_the_later_commits_line(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "order", |dir| write(dir, "notes.txt", "edited\n"));
    // Started on the second newest commit of the checked-out branch: one later commit.
    let history = rig.show_notes(cx, 1);
    until(cx, "the row and the line", |cx| {
        has_row(&history, cx) && history.read_with(cx, |h, _| h.model().later_offered().is_some())
    });
    let items: Vec<HistoryItem> = history.read_with(cx, |h, _| {
        (0..3).filter_map(|ix| h.model().item(ix)).collect()
    });
    assert_eq!(items[0], HistoryItem::Extra);
    assert!(matches!(items[1], HistoryItem::LaterLine(1)), "{items:?}");
}

// ---- The diff and its controls --------------------------------------------------------------

#[gpui::test]
fn the_strip_names_the_row_and_show_in_graph_selects_the_graphs_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "graph", |dir| write(dir, "notes.txt", "edited\n"));
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    assert!(drawn(cx, "history-extra-strip"));
    click(cx, "history-show-in-graph");
    until(cx, "the history closed", |cx| {
        !rig.world.main.read_with(cx, |m, _| m.has_history())
    });
    let graph = rig.world.main.read_with(cx, |m, _| m.graph().unwrap());
    assert_eq!(
        graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Wip)
    );
}

#[gpui::test]
fn a_large_file_waits_for_load_anyway(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "large", |dir| {
        write(dir, "notes.txt", &"a line of text\n".repeat(30_000));
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "too-large");
    assert!(!rig.spy.diffs().last().unwrap().force);
    until(cx, "the control", |cx| drawn(cx, "diff-load-anyway"));
    click(cx, "diff-load-anyway");
    let (_, new) = shown(&history, cx, "text");
    assert_eq!(new.lines().count(), 30_000);
    assert!(rig.spy.diffs().last().unwrap().force);
}

#[gpui::test]
fn a_binary_file_is_refused_as_the_diff_view_refuses_it(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "binary", |dir| {
        std::fs::write(dir.join("notes.txt"), b"bin\0ary\n").unwrap();
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "binary");
}

#[gpui::test]
fn ignore_whitespace_reads_the_diff_again(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "whitespace", |dir| {
        write(dir, "notes.txt", "version  4\n");
    });
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "text");
    until(cx, "the control", |cx| drawn(cx, "diff-ignore-whitespace"));
    click(cx, "diff-ignore-whitespace");
    until(cx, "a second read", |_| rig.spy.diffs().len() >= 2);
    assert!(rig.spy.diffs().last().unwrap().ignore_whitespace);
    shown(&history, cx, "unchanged");
}

// ---- Kinds of files and of changes ----------------------------------------------------------

/// What the diff view says in place of a diff.
fn unavailable_line(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> String {
    let view = history.read_with(cx, |h, _| h.diff_view());
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        Some(DiffBody::Unavailable(line)) => line.to_string(),
        _ => String::new(),
    })
}

fn open_row(rig: &Rig, cx: &mut VisualTestContext) -> Entity<HistoryView> {
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    history
}

#[cfg(unix)]
#[gpui::test]
fn a_change_of_mode_only_makes_a_row_and_its_diff_says_nothing_differs_in_content(
    cx: &mut TestAppContext,
) {
    use std::os::unix::fs::PermissionsExt;
    let (rig, cx) = rig(cx, "mode", |dir| {
        let path = dir.join("notes.txt");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    });
    let history = open_row(&rig, cx);
    shown(&history, cx, "unchanged");
}

#[cfg(unix)]
#[gpui::test]
fn a_file_replaced_by_a_symlink_makes_a_row_and_the_link_is_not_followed(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "symlink", |dir| {
        std::fs::remove_file(dir.join("notes.txt")).unwrap();
        let target = dir.join("elsewhere.txt");
        std::fs::write(&target, "outside the repository\n").unwrap();
        std::os::unix::fs::symlink(&target, dir.join("notes.txt")).unwrap();
    });
    let history = open_row(&rig, cx);
    // As Git has a link: the text of the link, which is where it points, not the file there.
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(old, HEAD_TEXT);
    assert!(new.ends_with("elsewhere.txt"), "{new:?}");
    assert!(
        !new.contains("outside the repository"),
        "the link was followed"
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_file_with_a_clean_filter_says_so_and_the_filter_program_never_runs(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let marker = std::cell::RefCell::new(std::path::PathBuf::new());
    let (rig, cx) = rig(cx, "filter", |dir| {
        write(dir, ".gitattributes", "notes.txt filter=trap\n");
        git(
            dir,
            &[
                "-c",
                "filter.trap.clean=cat",
                "add",
                ".gitattributes",
                "notes.txt",
            ],
        );
        git(
            dir,
            &[
                "-c",
                "filter.trap.clean=cat",
                "commit",
                "-q",
                "-m",
                "attributes",
            ],
        );
        let trap = dir.join(".git").join("trap");
        std::fs::create_dir_all(&trap).unwrap();
        *marker.borrow_mut() = trap.join("marker");
        let program = trap.join("trap.sh");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\ncat > /dev/null\ntouch '{}'\n",
                marker.borrow().display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let program = program.display().to_string();
        git(dir, &["config", "filter.trap.clean", &program]);
        git(dir, &["config", "filter.trap.smudge", &program]);
        git(dir, &["config", "filter.trap.required", "true"]);
        write(
            dir,
            "notes.txt",
            "edited, and then much longer than before\n",
        );
    });
    let marker = marker.into_inner();
    let history = open_row(&rig, cx);
    until(cx, "a diff", |cx| body(&history, cx).0 != "loading");
    assert_eq!(body(&history, cx).0, "unavailable");
    assert_eq!(
        unavailable_line(&history, cx),
        "This diff is not available because the file uses a filter."
    );
    rig.refresh(cx);
    settle(cx, 300);
    assert!(!marker.exists(), "the filter program ran");
    // The control: Git itself runs the program for this file, so the trap is armed.
    git(&rig.folder(), &["add", "notes.txt"]);
    assert!(
        marker.exists(),
        "the trap is not armed, so this proves nothing"
    );
}

#[gpui::test]
fn a_file_with_a_custom_encoding_says_so(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "encoding", |dir| {
        write(
            dir,
            ".gitattributes",
            "notes.txt working-tree-encoding=UTF-16\n",
        );
        write(dir, "notes.txt", "changed\n");
    });
    let history = open_row(&rig, cx);
    until(cx, "a diff", |cx| body(&history, cx).0 != "loading");
    assert_eq!(body(&history, cx).0, "unavailable");
    assert_eq!(
        unavailable_line(&history, cx),
        "This diff is not available because the file uses a custom encoding."
    );
}

#[gpui::test]
fn a_file_with_windows_line_ends_shows_only_the_lines_that_changed(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "crlf", |dir| {
        git(dir, &["config", "core.autocrlf", "true"]);
        write(dir, "notes.txt", "version 4\r\nand a line\r\n");
    });
    let history = open_row(&rig, cx);
    // With `core.autocrlf` the disk's line ends are Git's to convert: the diff is of the lines, as
    // `git diff` shows them, not of every line for its line end.
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(
        (old.as_str(), new.as_str()),
        (HEAD_TEXT, "version 4\nand a line\n")
    );
}

#[gpui::test]
fn a_tracked_file_that_the_ignore_rules_name_still_makes_a_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "ignored", |dir| {
        write(dir, ".gitignore", "notes.txt\n");
        git(dir, &["add", ".gitignore"]);
        git(dir, &["commit", "-q", "-m", "ignore"]);
        write(dir, "notes.txt", "edited\n");
    });
    let history = open_row(&rig, cx);
    let (old, new) = shown(&history, cx, "text");
    assert_eq!((old.as_str(), new.as_str()), (HEAD_TEXT, "edited\n"));
}

// ---- The automatic refresh ------------------------------------------------------------------

#[gpui::test]
fn the_row_appears_without_moving_the_list_or_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "appears", |_| {});
    let history = rig.show_notes(cx, 1);
    settle(cx, 200);
    assert!(!has_row(&history, cx));
    let before = history.read_with(cx, |h, _| {
        (h.selected_commit().map(|c| c.id), h.scroll_top())
    });
    write(&rig.folder(), "notes.txt", "edited\n");
    rig.refresh(cx);
    until(cx, "the row", |cx| has_row(&history, cx));
    let after = history.read_with(cx, |h, _| {
        (h.selected_commit().map(|c| c.id), h.scroll_top())
    });
    assert_eq!(before, after, "the selection and the scroll position stay");
}

#[gpui::test]
fn the_row_appearing_over_a_scrolled_list_moves_nothing_that_is_in_view(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "appears-scrolled", |_| {});
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(300.)));
    let history = rig.show_notes(cx, 0);
    for _ in 0..4 {
        cx.simulate_keystrokes("down");
    }
    cx.run_until_parked();
    settle(cx, 100);
    let selected = history
        .read_with(cx, |h, _| h.selected_commit())
        .expect("a commit is selected")
        .id;
    let selector = format!("history-row-{selected}");
    let scroll_before = history.read_with(cx, |h, _| h.scroll_top());
    assert!(scroll_before > 0., "the list is scrolled: {scroll_before}");
    let before = cx
        .debug_bounds(Box::leak(selector.clone().into_boxed_str()))
        .expect("in view")
        .origin
        .y;
    write(&rig.folder(), "notes.txt", "edited\n");
    rig.refresh(cx);
    until(cx, "the row", |cx| has_row(&history, cx));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let after = cx
        .debug_bounds(Box::leak(selector.into_boxed_str()))
        .expect("still in view")
        .origin
        .y;
    assert_eq!(before, after, "the row in view did not move on the screen");
    assert_eq!(
        history
            .read_with(cx, |h, _| h.selected_commit())
            .map(|c| c.id),
        Some(selected)
    );
}

#[gpui::test]
fn with_the_file_side_shown_one_refresh_moves_nothing_in_the_row_or_the_file_view(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = rig(cx, "file-side", |dir| {
        write(dir, "notes.txt", "edited\nline two\nline three\n")
    });
    let history = rig.show_path_as(cx, "notes.txt", gitmedussa::ViewKind::File);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let file_view = rig
        .world
        .main
        .read_with(cx, |m, _| m.history_file_view())
        .expect("the File view of the screen");
    file_view.update(cx, |v, _| v.record_painted(true));
    let lines = |cx: &mut VisualTestContext| -> Vec<String> {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        file_view.read_with(cx, |v, _| {
            v.painted().iter().map(|l| l.text.to_string()).collect()
        })
    };
    until(cx, "the file on disk", |cx| {
        lines(cx) == ["edited", "line two", "line three"]
    });
    assert!(file_view.read_with(cx, |v, _| v.side_shown()));
    // The diff behind it is the row's, read by the row's owner.
    let (old, new) = shown(&history, cx, "text");
    assert_eq!(
        (old.as_str(), new.as_str()),
        (HEAD_TEXT, "edited\nline two\nline three\n")
    );

    let state = |cx: &mut VisualTestContext| {
        let focused = cx.update(|window, app| window.focused(app));
        (
            history.read_with(cx, |h, _| {
                (h.selected_commit().map(|c| c.id), h.scroll_top())
            }),
            file_view.read_with(cx, |v, _| (v.scroll_top(), v.top_line())),
            focused,
            has_row(&history, cx),
        )
    };
    let before = state(cx);
    let diffs = rig.spy.diffs().len();
    write(
        &rig.folder(),
        "notes.txt",
        "edited\nline two\nline three\nline four\n",
    );
    rig.refresh(cx);
    until(cx, "the file view to read the file again", |cx| {
        lines(cx) == ["edited", "line two", "line three", "line four"]
    });
    until(cx, "the row's diff to be read again", |cx| {
        body(&history, cx).2 == "edited\nline two\nline three\nline four\n"
    });
    settle(cx, 300);
    assert_eq!(
        state(cx),
        before,
        "selection, scroll, focus and the row stay"
    );
    assert_eq!(
        rig.spy.diffs().len(),
        diffs + 1,
        "the owner read once for the one refresh"
    );
    assert!(
        file_view.read_with(cx, |v, _| v.side_shown()),
        "the File side is still shown"
    );
}

#[gpui::test]
fn the_row_disappears_and_a_selection_of_it_moves_to_the_first_commit(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "disappears", |dir| write(dir, "notes.txt", "edited\n"));
    let history = rig.show_notes(cx, 2);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "text");
    git(&rig.folder(), &["checkout", "--", "notes.txt"]);
    rig.refresh(cx);
    until(cx, "the row gone", |cx| !has_row(&history, cx));
    let first = history
        .read_with(cx, |h, _| h.selected_commit())
        .map(|c| c.id);
    let top = history.read_with(cx, |h, _| h.model().row(0).map(|row| row.id()));
    assert_eq!(first, top, "the first commit row is selected");
    assert_eq!(
        first,
        Some(rig.world.commits.main[2]),
        "the start, the newest row here"
    );
    assert!(drawn(cx, "history-strip"), "with its own strip");
}

#[gpui::test]
fn a_change_of_the_file_reloads_the_diff_of_the_selected_row(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "reloads", |dir| write(dir, "notes.txt", "edited\n"));
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    let (_, new) = shown(&history, cx, "text");
    assert_eq!(new, "edited\n");
    write(&rig.folder(), "notes.txt", "edited again\n");
    rig.refresh(cx);
    until(cx, "the new text", |cx| {
        body(&history, cx).2 == "edited again\n"
    });
}

#[gpui::test]
fn a_refresh_that_changes_nothing_keeps_the_row_and_its_diff(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "quiet", |dir| write(dir, "notes.txt", "edited\n"));
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "text");
    // The diff view is told whenever its document is set: count that.
    let view = history.read_with(cx, |h, _| h.diff_view());
    let notified = Rc::new(Cell::new(0usize));
    let count = Rc::clone(&notified);
    let subscription =
        cx.update(|_, app| app.observe(&view, move |_, _| count.set(count.get() + 1)));
    let reads = rig.spy.diffs().len();
    rig.refresh(cx);
    until(cx, "the diff to be read again", |_| {
        rig.spy.diffs().len() > reads
    });
    settle(cx, 300);
    assert!(has_row(&history, cx));
    assert_eq!(body(&history, cx).2, "edited\n");
    assert_eq!(
        notified.get(),
        0,
        "the same diff is not set again, so the reading position stays"
    );
    drop(subscription);
}

// ---- What it costs --------------------------------------------------------------------------

#[gpui::test]
fn the_row_asks_for_no_status_of_its_own(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, "cost", |dir| write(dir, "notes.txt", "edited\n"));
    rig.wait_for_status(cx);
    let reads = rig.spy.statuses();
    let history = rig.show_notes(cx, 0);
    until(cx, "the row", |cx| has_row(&history, cx));
    select_row(&history, cx);
    shown(&history, cx, "text");
    let first = rig.world.commits.main[0];
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(first, window, cx)));
    settle(cx, 100);
    assert_eq!(
        rig.spy.statuses(),
        reads,
        "the row reads the state the panel holds"
    );
}
