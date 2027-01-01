//! The right panel for a selected stash in the main window: what a click on a stash row shows
//! (message, date, branch and every file the stash holds), the diff of a file in the centre, and
//! what changes when another row is selected. The stash's files come from a port that answers by
//! hand; `real_repository` below reads a real stash with plain `git`.

mod diff_wiring_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{DiffBody, FileLayout, StartWorkTree, StashPanel, UncommittedList, WorkTreePort};
use gitmedussa_core::{
    ChangedFiles, CommitBatch, DetailsReply, Error, LoadEvent, ObjectId, Result, Stash, StashFiles,
    UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus, changed_files_from_output,
};
use gpui::{Entity, TestAppContext};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A port that answers the stash read by hand and counts what it was asked.
struct Hand {
    files: Mutex<Option<StashFiles>>,
    reads: AtomicUsize,
}

impl WorkTreePort for Hand {
    fn read_status(&self, _origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        Ok(None)
    }
    fn untracked_files(
        &self,
        _: &[u8],
        _: usize,
        _origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }
    fn diff(&self, _: &WorkTreeFileRequest, _origin: gitmedussa_core::RunOrigin) -> WorkTreeDiff {
        unreachable!("no working file is opened here")
    }
    fn stash_files(&self, _: &Stash) -> Result<StashFiles> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        match &*self.files.lock().unwrap() {
            Some(files) => Ok(files.clone()),
            None => Err(Error::malformed_output("git diff-tree", "no files")),
        }
    }
}

fn list(paths: &[&str], status: char) -> ChangedFiles {
    let zero = "0".repeat(40);
    let blob = "3".repeat(40);
    let raw: String = paths
        .iter()
        .map(|p| match status {
            'A' => format!(":000000 100644 {zero} {blob} A\0{p}\0"),
            _ => format!(":100644 100644 {blob} {} M\0{p}\0", "4".repeat(40)),
        })
        .collect();
    changed_files_from_output(raw.as_bytes(), None).unwrap()
}

/// Row 1 is a stash made on commit 2, with `a.txt` and `src/b.rs` changed and `loose.txt` saved.
fn stash_events() -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    let mut made = stash(1, 2, 0, "WIP on main: half done");
    made.untracked_commit = Some(oid(8001));
    events.push(LoadEvent::StashesKnown(vec![made]));
    events
}

fn the_files() -> StashFiles {
    StashFiles {
        tracked: list(&["a.txt", "src/b.rs"], 'M'),
        untracked: Some(list(&["loose.txt"], 'A')),
    }
}

struct Stage {
    rig: Rig,
    hand: Arc<Hand>,
}

impl Stage {
    fn panel(&self, cx: &mut VisualTestContext) -> Entity<StashPanel> {
        self.rig.main.read_with(cx, |m, _| m.stash_panel().unwrap())
    }

    fn shown(&self, cx: &mut VisualTestContext) -> bool {
        self.rig.main.read_with(cx, |m, _| m.stash_shown())
    }
}

fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
    files: Option<StashFiles>,
) -> (Stage, &mut VisualTestContext) {
    let hand = Arc::new(Hand {
        files: Mutex::new(files),
        reads: AtomicUsize::new(0),
    });
    let made = Arc::clone(&hand);
    let start: StartWorkTree = Rc::new(move |_| made.clone() as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, events, Some(start));
    (Stage { rig, hand }, cx)
}

fn row(n: usize) -> &'static str {
    leak(format!("stash-row-{n}"))
}

#[gpui::test]
fn a_click_on_a_stash_row_shows_its_message_date_and_branch_in_place_of_the_commit_details(
    cx: &mut TestAppContext,
) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    assert!(!stage.shown(cx));
    click(cx, "graph-row-1");
    assert!(stage.shown(cx));
    assert!(drawn(cx, "stash-panel"));
    for part in ["message", "date", "branch"] {
        assert!(drawn(cx, leak(format!("stash-{part}"))), "{part}");
    }
    let header = stage
        .panel(cx)
        .read_with(cx, |p, _| p.header_text().expect("a header"));
    assert_eq!(header.0, "WIP on main: half done");
    assert!(header.1.contains("Nov 14, 2023"), "{}", header.1);
    assert_eq!(header.2, "main");
    // The commit details worker was not asked about the stash commit.
    assert!(
        stage
            .rig
            .log()
            .commits
            .borrow()
            .iter()
            .all(|(_, request)| request.is_none())
    );
}

#[gpui::test]
fn the_files_are_read_once_and_listed_tracked_first_then_untracked(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    assert_eq!(stage.hand.reads.load(Ordering::SeqCst), 1);
    assert!(drawn(cx, row(0)) && drawn(cx, row(1)) && drawn(cx, row(2)));
    assert!(!drawn(cx, row(3)));
    let (total, paths) = stage
        .panel(cx)
        .read_with(cx, |p, _| (p.total_text(), p.entry_paths()));
    assert_eq!(total, "3 files");
    assert_eq!(paths, ["a.txt", "src/b.rs", "loose.txt"]);
}

#[gpui::test]
fn a_stash_that_changes_nothing_but_saved_untracked_files_lists_them(cx: &mut TestAppContext) {
    let files = StashFiles {
        tracked: list(&[], 'M'),
        untracked: Some(list(&["only.txt"], 'A')),
    };
    let (stage, cx) = open(cx, stash_events(), Some(files));
    click(cx, "graph-row-1");
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.entry_paths()),
        ["only.txt"]
    );
}

#[gpui::test]
fn while_the_files_are_read_the_panel_says_so_and_a_failed_read_says_that(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), None);
    click(cx, "graph-row-1");
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.files_note()),
        Some("The files of this stash could not be listed.")
    );
    assert!(drawn(cx, "stash-files-note"));
}

#[gpui::test]
fn a_list_of_many_files_is_cut_at_a_thousand_with_a_row_for_the_rest(cx: &mut TestAppContext) {
    let names: Vec<String> = (0..1500).map(|i| format!("dir/f{i:04}.txt")).collect();
    let paths: Vec<&str> = names.iter().map(String::as_str).collect();
    let files = StashFiles {
        tracked: list(&paths, 'M'),
        untracked: None,
    };
    let (stage, cx) = open(cx, stash_events(), Some(files));
    click(cx, "graph-row-1");
    let (total, kept, more) = stage.panel(cx).read_with(cx, |p, _| {
        (p.total_text(), p.entry_paths().len(), p.more_text())
    });
    assert_eq!((total.as_str(), kept), ("1500 files", 1000));
    assert_eq!(more.as_deref(), Some("and 500 more"));
    // Only the rows in view are drawn.
    let drawn_rows = (0..1001).filter(|&n| drawn(cx, row(n))).count();
    assert!((3..60).contains(&drawn_rows), "{drawn_rows}");
}

/// The core read keeps a capped list and counts the rest (`omitted`); the panel's total and its
/// "and N more" row come from those counts, not from what was kept. A real stash of 12 tracked
/// files and 8 saved ones, read with a cap of 5 per list: 10 are kept, 20 are held.
#[gpui::test]
fn the_total_and_the_rest_of_a_capped_core_read_reach_the_panel(cx: &mut TestAppContext) {
    use gitmedussa_core::{Git, list_stashes, stash_files_capped};
    let repo = uncommitted_common::Repo::new("stash-capped");
    for n in 0..12 {
        repo.write(&format!("f{n:02}.txt"), "one\n");
    }
    repo.commit_all("files");
    for n in 0..12 {
        repo.write(&format!("f{n:02}.txt"), "two\n");
    }
    for n in 0..8 {
        repo.write(&format!("u{n:02}.txt"), "loose\n");
    }
    repo.git(&["stash", "push", "-q", "-u"]);
    let opened = Git::start(None).unwrap().open(&repo.root).unwrap();
    let stash = list_stashes(&opened).unwrap().remove(0);
    let files = stash_files_capped(&opened, &stash, 5).unwrap();
    assert_eq!(files.tracked.omitted(), 7);

    let (stage, cx) = open(cx, stash_events(), Some(files));
    click(cx, "graph-row-1");
    let (total, kept, more) = stage.panel(cx).read_with(cx, |p, _| {
        (p.total_text(), p.entry_paths().len(), p.more_text())
    });
    assert_eq!((total.as_str(), kept), ("20 files", 10));
    assert_eq!(more.as_deref(), Some("and 10 more"));
}

#[gpui::test]
fn a_click_on_a_file_opens_its_diff_against_the_stash(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, row(1));
    let (generation, request) = stage.rig.log().last_file();
    assert_eq!(
        request.commit,
        oid(1),
        "the stash commit holds the work tree"
    );
    assert_eq!(&*request.path, b"src/b.rs");
    assert!(stage.rig.has_diff(cx));
    stage.rig.file_reply(
        cx,
        generation,
        gitmedussa_core::FileReply::Diff(text("a\nb\n", "a\nB\n")),
    );
    let kind = stage.rig.diff(cx).unwrap().read_with(cx, |v, _| {
        matches!(v.document().map(|d| &d.body), Some(DiffBody::Text(_)))
    });
    assert!(kind);
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.selected_entry()),
        Some(1)
    );
}

#[gpui::test]
fn a_saved_untracked_file_is_asked_of_the_untracked_commit_as_an_added_file(
    cx: &mut TestAppContext,
) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, row(2));
    let (_, request) = stage.rig.log().last_file();
    assert_eq!(request.commit, oid(8001));
    assert_eq!(&*request.path, b"loose.txt");
    assert_eq!(request.status, gitmedussa_core::ChangeStatus::Added);
    assert_eq!(request.old_blob, None);
}

#[gpui::test]
fn selecting_a_commit_brings_the_commit_details_back_and_closes_the_stash_diff(
    cx: &mut TestAppContext,
) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, row(0));
    assert!(stage.rig.has_diff(cx));
    // The one-column graph is drawn beside the diff: its row for commit 3 is clicked.
    click(cx, "narrow-row-3");
    assert!(!stage.shown(cx));
    assert!(
        !stage.rig.has_diff(cx),
        "the diff of a stash file does not wait for a commit"
    );
    assert!(
        stage
            .rig
            .log()
            .commits
            .borrow()
            .iter()
            .any(|(_, r)| r.is_some())
    );
    assert_eq!(
        stage
            .panel(cx)
            .read_with(cx, |p, _| p.shown_stash().map(|s| s.id)),
        None
    );
}

#[gpui::test]
fn a_commit_diff_is_closed_when_a_stash_is_selected(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-3");
    let generation = stage
        .rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .unwrap();
    stage
        .rig
        .details_reply(cx, generation, DetailsReply::Files(files(false)));
    click(cx, "details-row-0");
    assert!(stage.rig.has_diff(cx));
    click(cx, "narrow-row-1");
    assert!(stage.shown(cx));
    assert!(!stage.rig.has_diff(cx));
}

#[gpui::test]
fn closing_the_diff_clears_the_mark_and_another_stash_file_replaces_the_diff(
    cx: &mut TestAppContext,
) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, row(0));
    click(cx, row(1));
    assert_eq!(stage.rig.log().file_count(), 2);
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.selected_entry()),
        Some(1)
    );
    // The same file again is not asked for twice.
    click(cx, row(1));
    assert_eq!(stage.rig.log().file_count(), 2);
    stage
        .rig
        .main
        .update_in(cx, |main, window, cx| main.clear_diff(window, cx));
    assert!(!stage.rig.has_diff(cx));
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.selected_entry()),
        None
    );
}

#[gpui::test]
fn the_layout_switch_makes_directory_rows(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    let before = stage.panel(cx).read_with(cx, |p, _| p.row_count());
    click(cx, "stash-layout-tree");
    let (after, layout) = stage
        .panel(cx)
        .read_with(cx, |p, _| (p.row_count(), p.layout()));
    assert_eq!(layout, FileLayout::Tree);
    assert!(after > before);
}

#[gpui::test]
fn a_late_answer_for_a_stash_that_is_no_longer_selected_is_dropped(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, "graph-row-0");
    assert!(!stage.shown(cx));
    cx.run_until_parked();
    assert_eq!(
        stage.panel(cx).read_with(cx, |p, _| p.entry_paths().len()),
        0
    );
}

#[gpui::test]
fn the_stash_row_is_drawn_in_the_one_column_graph_beside_its_diff(cx: &mut TestAppContext) {
    let (stage, cx) = open(cx, stash_events(), Some(the_files()));
    click(cx, "graph-row-1");
    click(cx, row(0));
    assert!(stage.rig.has_diff(cx));
    assert!(drawn(cx, "narrow-row-1-stash"));
    assert!(drawn(cx, "narrow-row-1-selected"));
}

#[allow(dead_code)]
fn unused(_: UncommittedList, _: ObjectId) {}

/// A real stash made with plain `git`, read through the real port: its files, the requests the
/// window makes for them, and a diff computed by the core from those requests.
#[gpui::test]
fn real_repository(cx: &mut TestAppContext) {
    use gitmedussa_core::{
        CommitBatchBuilder, CommitGraph, CommitView, FileReply, Git, ObjectReader, list_stashes,
        stash_file_diff,
    };
    let repo = uncommitted_common::Repo::new("stash-real");
    repo.write("a.txt", "one\ntwo\n");
    repo.write("keep.txt", "keep\n");
    repo.commit_all("first");
    repo.write("a.txt", "one\nTWO\n");
    repo.write("loose.txt", "loose\n");
    repo.git(&["stash", "push", "-q", "-u", "-m", "real one"]);
    let opened = Git::start(None).unwrap().open(&repo.root).unwrap();
    let stashes = list_stashes(&opened).unwrap();
    assert_eq!(stashes.len(), 1);
    let (made, base) = (stashes[0].clone(), stashes[0].base);

    let mut builder = CommitBatchBuilder::new();
    for (id, parents, subject) in [
        (made.id, vec![base], "On main: real one"),
        (base, vec![], "first"),
    ] {
        builder.push(CommitView {
            id,
            parents: &parents,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: made.time,
            author_utc_offset_minutes: 0,
            subject,
        });
    }
    let events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::StashesKnown(stashes),
        LoadEvent::Commits(builder.take_batch()),
    ];
    let port = Arc::new(gitmedussa::RealWorkTree::new(&repo.root));
    let start: StartWorkTree = Rc::new(move |_| port.clone() as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, events, Some(start));
    click(cx, "graph-row-0");
    let panel = rig.main.read_with(cx, |m, _| m.stash_panel().unwrap());
    assert_eq!(
        panel.read_with(cx, |p, _| p.entry_paths()),
        ["a.txt", "loose.txt"]
    );
    click(cx, row(0));
    let (generation, request) = rig.log().last_file();
    assert_eq!(request.commit, made.id);
    let mut reader = ObjectReader::new(&opened);
    let outcome = stash_file_diff(&mut reader, &request);
    rig.file_reply(cx, generation, FileReply::Diff(outcome));
    let is_text = rig.diff(cx).unwrap().read_with(cx, |v, _| {
        matches!(v.document().map(|d| &d.body), Some(DiffBody::Text(_)))
    });
    assert!(is_text);
    // The saved untracked file is asked of the untracked commit.
    click(cx, row(1));
    let (_, request) = rig.log().last_file();
    assert_eq!(Some(request.commit), made.untracked_commit);
    assert_eq!(&*request.path, b"loose.txt");
}
