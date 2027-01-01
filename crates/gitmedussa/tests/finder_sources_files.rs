//! The finder's real source in a window with one repository: the refs (a choice jumps to the
//! commit in the graph, as a click in the left panel does) and the changed files (a choice opens
//! the diff, as a click in the right panel does). The finder is opened by its key, typed into and
//! run with Enter.

mod diff_wiring_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{
    PanelEvent, RealWorkTree, STASH_UNPLACED_NOTE, Selection, StartWorkTree, WorkTreePort,
};
use gitmedussa_core::{
    CommitBatch, DetailsReply, FileListing, GitRef, LoadEvent, RefKind, Result, Stash, StashFiles,
    UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus, changed_files_from_output,
};
use gpui::{Entity, TestAppContext};
use std::rc::Rc;
use std::sync::Arc;
use uncommitted_common::messy;

const MODE_ALL: &str = "secondary-p";

fn git_ref(kind: RefKind, name: &str, target: u32) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: false,
    }
}

/// A chain of `total` commits with these refs.
fn with_refs(total: u32, refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut events = chain(total, total);
    events.push(LoadEvent::RefsKnown(refs));
    events
}

/// Rows 0 to 3, row 1 a stash made on commit 2; refs and the stash on top.
fn with_stash(refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    events.push(LoadEvent::RefsKnown(refs));
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

fn start(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = open_with(cx, events);
    cx.update(|_, cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_text_input_keys(cx);
    });
    (rig, cx)
}

fn draw_once(cx: &mut VisualTestContext) {
    cx.update(|window, app| {
        window.draw(app);
    });
    cx.run_until_parked();
}

fn finder(rig: &Rig, cx: &mut VisualTestContext) -> Entity<gitmedussa::FinderView> {
    rig.main
        .read_with(cx, |m, _| m.finder_view())
        .expect("the finder is open")
}

fn is_open(rig: &Rig, cx: &mut VisualTestContext) -> bool {
    rig.main.read_with(cx, |m, _| m.finder_view().is_some())
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    finder(rig, cx).read_with(cx, |f, _| f.row_labels())
}

fn groups(rig: &Rig, cx: &mut VisualTestContext) -> Vec<(String, usize)> {
    finder(rig, cx).read_with(cx, |f, _| f.group_counts())
}

fn selected(rig: &Rig, cx: &mut VisualTestContext) -> Option<String> {
    finder(rig, cx).read_with(cx, |f, _| f.selected_label())
}

/// Opens the finder, types `text`, checks which row is selected and presses Enter.
fn choose(rig: &Rig, cx: &mut VisualTestContext, text: &str, expect_selected: &str) {
    cx.simulate_keystrokes(MODE_ALL);
    cx.simulate_input(text);
    assert_eq!(selected(rig, cx).as_deref(), Some(expect_selected));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    draw_once(cx);
    draw_once(cx);
    assert!(!is_open(rig, cx));
}

fn selection(rig: &Rig, cx: &mut VisualTestContext) -> Option<Selection> {
    rig.graph.read_with(cx, |g, _| g.selection())
}

// ---- refs ------------------------------------------------------------------------------------

fn the_refs() -> Vec<GitRef> {
    vec![
        GitRef {
            is_checked_out: true,
            ..git_ref(RefKind::LocalBranch, "main", 0)
        },
        git_ref(RefKind::LocalBranch, "feature/offline", 3),
        git_ref(RefKind::RemoteBranch, "origin/main", 0),
        git_ref(RefKind::RemoteBranch, "origin/HEAD", 0),
        git_ref(RefKind::Tag, "v1.4.0", 2),
    ]
}

#[gpui::test]
fn the_finder_lists_branches_and_tags_and_the_stashes_in_their_own_group_of_the_repository_shown(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = start(cx, with_stash(the_refs()));
    cx.simulate_keystrokes(MODE_ALL);
    let all = labels(&rig, cx);
    for wanted in [
        "main",
        "feature/offline",
        "origin/main",
        "v1.4.0",
        "stash@{0}: WIP on main: half done",
    ] {
        assert!(all.iter().any(|l| l == wanted), "{wanted} in {all:?}");
    }
    assert!(!all.iter().any(|l| l == "origin/HEAD"));
    let groups = groups(&rig, cx);
    // The stash has a group of its own, right after the branches and before the commands.
    assert_eq!(groups[0], ("BRANCHES".to_string(), 4), "{groups:?}");
    assert_eq!(groups[1], ("STASHES".to_string(), 1), "{groups:?}");
}

#[gpui::test]
fn choosing_a_branch_selects_its_commit_as_a_click_in_the_left_panel_does(cx: &mut TestAppContext) {
    let (rig, cx) = start(cx, with_stash(the_refs()));
    assert_eq!(selection(&rig, cx), None);
    choose(&rig, cx, "offline", "feature/offline");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(3)));
    let shown = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.summary.id));
    assert_eq!(shown, Some(oid(3)), "the details panel shows the commit");
    // The graph has the keyboard, so the arrows go on from there.
    let handle = rig.graph.read_with(cx, gpui::Focusable::focus_handle);
    assert!(cx.update(|window, _| handle.is_focused(window)));
}

#[gpui::test]
fn the_finder_and_the_left_panel_jump_the_same_way(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "far", 250),
        git_ref(RefKind::LocalBranch, "near", 2),
    ];
    let (rig, cx) = start(cx, with_refs(300, refs));
    let panel = rig.main.read_with(cx, |m, _| m.left_panel().unwrap());
    panel.update(cx, |_, cx| cx.emit(PanelEvent::Jump(oid(250))));
    draw_once(cx);
    draw_once(cx);
    let by_panel = (
        selection(&rig, cx),
        rig.graph.read_with(cx, |g, _| g.scroll_top()),
    );
    assert_eq!(by_panel.0, Some(Selection::Commit(250)));
    assert!(by_panel.1 > 0., "the row was scrolled into view");

    // Back to the top, nothing selected, then the same ref through the finder.
    rig.graph.update(cx, |g, cx| g.scroll_to_row(0, cx));
    draw_once(cx);
    rig.graph.update_in(cx, |g, window, cx| {
        g.select_commit_id(&oid(2), window, cx);
    });
    draw_once(cx);
    choose(&rig, cx, "far", "far");
    let by_finder = (
        selection(&rig, cx),
        rig.graph.read_with(cx, |g, _| g.scroll_top()),
    );
    assert_eq!(by_finder, by_panel, "exactly the same selection and scroll");
    let painted = rig.graph.read_with(cx, |g, _| {
        let p = g.painted_rows();
        (p.first, p.window.len() as u32)
    });
    assert!(
        painted.0 <= 250 && 250 < painted.0 + painted.1,
        "row 250 is on screen: {painted:?}"
    );
}

#[gpui::test]
fn choosing_a_tag_or_a_remote_branch_jumps_to_its_commit(cx: &mut TestAppContext) {
    let (rig, cx) = start(cx, with_stash(the_refs()));
    choose(&rig, cx, "v1.4", "v1.4.0");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(2)));
    choose(&rig, cx, "origin/main", "origin/main");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn choosing_a_stash_selects_its_row_and_shows_the_stash(cx: &mut TestAppContext) {
    let (rig, cx) = start(cx, with_stash(the_refs()));
    choose(&rig, cx, "stash@", "stash@{0}: WIP on main: half done");
    assert_eq!(selection(&rig, cx), Some(Selection::Commit(1)));
    assert!(rig.main.read_with(cx, |m, _| m.stash_shown()));
}

#[gpui::test]
fn a_ref_whose_commit_is_not_loaded_yet_changes_nothing(cx: &mut TestAppContext) {
    let refs = vec![git_ref(RefKind::LocalBranch, "later", 9_999)];
    let (rig, cx) = start(cx, with_refs(50, refs));
    choose(&rig, cx, "later", "later");
    assert_eq!(selection(&rig, cx), None);
    assert!(rig.main.read_with(cx, |m, _| m.status_note().is_none()));
}

#[gpui::test]
fn a_stash_with_no_row_says_so_in_the_status_bar_as_the_left_panel_does(cx: &mut TestAppContext) {
    let mut events = with_refs(50, vec![git_ref(RefKind::LocalBranch, "main", 0)]);
    events.push(LoadEvent::StashesKnown(vec![stash(
        9_000,
        1,
        0,
        "WIP on main: lost",
    )]));
    let (rig, cx) = start(cx, events);
    choose(&rig, cx, "stash@", "stash@{0}: WIP on main: lost");
    assert_eq!(selection(&rig, cx), None);
    assert_eq!(
        rig.main
            .read_with(cx, |m, _| m.status_note().map(str::to_string)),
        Some(STASH_UNPLACED_NOTE.to_string())
    );
}

#[gpui::test]
fn a_ref_that_a_refresh_took_away_behind_the_finder_does_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = start(cx, with_stash(the_refs()));
    cx.simulate_keystrokes(MODE_ALL);
    cx.simulate_input("offline");
    assert_eq!(selected(&rig, cx).as_deref(), Some("feature/offline"));
    let before = rig.graph.read_with(cx, |g, _| g.refs().len());
    assert!(before > 1);
    rig.loads
        .unbounded_send(LoadEvent::RefsKnown(vec![git_ref(
            RefKind::LocalBranch,
            "main",
            0,
        )]))
        .unwrap();
    cx.run_until_parked();
    let after = rig.graph.read_with(cx, |g, _| g.refs().len());
    assert!(
        after < before,
        "the refs were replaced: {before} then {after}"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!is_open(&rig, cx));
    assert_eq!(selection(&rig, cx), None);
}

// ---- files of a commit -----------------------------------------------------------------------

#[gpui::test]
fn with_nothing_selected_there_are_no_file_entries(cx: &mut TestAppContext) {
    let (rig, cx) = start(cx, chain(50, 50));
    cx.simulate_keystrokes(MODE_ALL);
    let groups = groups(&rig, cx);
    assert!(
        groups.iter().all(|(title, _)| title != "FILES"),
        "{groups:?}"
    );
}

#[gpui::test]
fn the_changed_files_of_the_selected_commit_are_listed_and_open_their_diff(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with_keys(cx);
    select_commit(&rig, cx);
    cx.simulate_keystrokes(MODE_ALL);
    let groups = groups(&rig, cx);
    assert!(groups.contains(&("FILES".to_string(), 2)), "{groups:?}");
    let all = labels(&rig, cx);
    assert!(all.iter().any(|l| l == "src/lib.rs") && all.iter().any(|l| l == "src/new.rs"));
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));

    choose(&rig, cx, "new.rs", "src/new.rs");
    assert!(rig.has_diff(cx), "the diff is in the centre");
    assert_eq!(rig.selected_file(cx), Some(1), "marked in the right panel");
    let (_, request) = rig.log().last_file();
    assert_eq!(request.path.as_ref(), b"src/new.rs");
    assert_eq!(request.commit, oid(3));
}

fn open_with_keys(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    start(cx, chain(50, 50))
}

fn one_file() -> FileListing {
    let raw = format!(
        ":100644 100644 {} {} M\0src/lib.rs\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

#[gpui::test]
fn a_file_that_left_the_list_behind_the_finder_opens_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open_with_keys(cx);
    let generation = select_commit(&rig, cx);
    cx.simulate_keystrokes(MODE_ALL);
    cx.simulate_input("new.rs");
    assert_eq!(selected(&rig, cx).as_deref(), Some("src/new.rs"));
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(one_file()));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!is_open(&rig, cx));
    assert!(!rig.has_diff(cx), "index 1 is gone, so nothing opens");
}

// ---- files of a stash ------------------------------------------------------------------------

/// A work tree port that answers the stash read by hand.
struct Hand(gitmedussa_core::StashFiles);

impl WorkTreePort for Hand {
    fn read_status(&self, _: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        Ok(None)
    }
    fn untracked_files(
        &self,
        _: &[u8],
        _: usize,
        _: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }
    fn diff(&self, _: &WorkTreeFileRequest, _: gitmedussa_core::RunOrigin) -> WorkTreeDiff {
        WorkTreeDiff::UsesFilter
    }
    fn stash_files(&self, _: &Stash) -> Result<StashFiles> {
        Ok(self.0.clone())
    }
}

fn list(paths: &[&str]) -> gitmedussa_core::ChangedFiles {
    let blob = "3".repeat(40);
    let raw: String = paths
        .iter()
        .map(|p| format!(":100644 100644 {blob} {} M\0{p}\0", "4".repeat(40)))
        .collect();
    changed_files_from_output(raw.as_bytes(), None).unwrap()
}

#[gpui::test]
fn the_files_of_the_selected_stash_are_listed_and_open_their_diff(cx: &mut TestAppContext) {
    let files = StashFiles {
        tracked: list(&["a.txt", "src/b.rs"]),
        untracked: None,
    };
    let start_port: StartWorkTree =
        Rc::new(move |_| Arc::new(Hand(files.clone())) as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, with_stash(the_refs()), Some(start_port));
    cx.update(|_, cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_text_input_keys(cx);
    });
    click(cx, "graph-row-1");
    assert!(rig.main.read_with(cx, |m, _| m.stash_shown()));
    cx.simulate_keystrokes(MODE_ALL);
    let groups = groups(&rig, cx);
    assert!(groups.contains(&("FILES".to_string(), 2)), "{groups:?}");
    cx.simulate_keystrokes("escape");

    choose(&rig, cx, "src/b", "src/b.rs");
    assert!(rig.has_diff(cx), "the stash file's diff is in the centre");
    let panel = rig.main.read_with(cx, |m, _| m.stash_panel().unwrap());
    assert_eq!(panel.read_with(cx, |p, _| p.selected_entry()), Some(1));
}

// ---- files of the work in progress -----------------------------------------------------------

#[gpui::test]
fn the_changed_files_of_the_work_in_progress_are_listed_by_list_and_open_their_diff(
    cx: &mut TestAppContext,
) {
    let repo = messy("finder-wip");
    let root = repo.root.clone();
    let start_port: StartWorkTree =
        Rc::new(move |_| Arc::new(RealWorkTree::new(&root)) as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, chain(30, 30), Some(start_port));
    cx.update(|_, cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_text_input_keys(cx);
    });
    cx.run_until_parked();
    click(cx, "wip-row");
    assert!(rig.main.read_with(cx, |m, _| m.uncommitted_shown()));
    cx.simulate_keystrokes(MODE_ALL);
    let all = labels(&rig, cx);
    for wanted in [
        "new.txt",
        "staged-gone.txt",
        "edit.txt",
        "gone.txt",
        "loose.txt",
    ] {
        assert!(all.iter().any(|l| l == wanted), "{wanted} in {all:?}");
    }
    assert!(
        !all.iter().any(|l| l == "keep.txt"),
        "a file that did not change is not listed"
    );
    cx.simulate_keystrokes("escape");

    choose(&rig, cx, "edit.txt", "edit.txt");
    assert!(rig.has_diff(cx), "the working file's diff is in the centre");
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    let marked = panel.read_with(cx, |p, _| {
        p.selected().map(|(list, path)| (list, path.to_vec()))
    });
    assert_eq!(
        marked,
        Some((gitmedussa::UncommittedList::Unstaged, b"edit.txt".to_vec()))
    );
}
