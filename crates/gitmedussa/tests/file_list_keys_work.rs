//! The keys of the file lists of a stash and of the uncommitted changes (DES-0141): the same
//! moves as the commit details' list (`file_list_keys.rs`), on their panels. The working side is
//! a real repository.

mod diff_wiring_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{RealWorkTree, StartWorkTree, UncommittedList as List, WorkTreePort};
use gitmedussa_core::{
    CommitBatch, LoadEvent, Result, Stash, StashFiles, UntrackedFolder, WorkTreeDiff,
    WorkTreeFileRequest, WorkTreeStatus, changed_files_from_output,
};
use gpui::{FocusHandle, TestAppContext, Window};
use std::rc::Rc;
use std::sync::Arc;
use uncommitted_common::*;

/// The real work tree for the uncommitted state, and two stash files answered by hand.
struct Mixed {
    real: RealWorkTree,
}

impl WorkTreePort for Mixed {
    fn read_status(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.real.read_status(origin)
    }
    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.real.untracked_files(folder, limit, origin)
    }
    fn diff(
        &self,
        request: &WorkTreeFileRequest,
        origin: gitmedussa_core::RunOrigin,
    ) -> WorkTreeDiff {
        self.real.diff(request, origin)
    }
    fn stash_files(&self, _: &Stash) -> Result<StashFiles> {
        let blob = "3".repeat(40);
        let raw = format!(
            ":100644 100644 {blob} {} M\0a.txt\0:100644 100644 {blob} {} M\0src/b.rs\0",
            "4".repeat(40),
            "4".repeat(40)
        );
        Ok(StashFiles {
            tracked: changed_files_from_output(raw.as_bytes(), None).unwrap(),
            untracked: None,
        })
    }
}

fn start(repo: &Repo) -> StartWorkTree {
    let root = repo.root.clone();
    Rc::new(move |_| {
        Arc::new(Mixed {
            real: RealWorkTree::new(&root),
        }) as Arc<dyn WorkTreePort>
    })
}

fn events() -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

fn shown_path(rig: &Rig, cx: &mut VisualTestContext) -> String {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.path.to_string())
}

fn has_keys(handle: &FocusHandle, cx: &mut VisualTestContext) -> bool {
    cx.update(|window: &mut Window, _| handle.is_focused(window))
}

fn give_keys(handle: &FocusHandle, cx: &mut VisualTestContext) {
    cx.update(|window: &mut Window, app| window.focus(handle, app));
    cx.run_until_parked();
}

// ---- the stash ----------------------------------------------------------------------------------

#[gpui::test]
fn the_stash_list_moves_opens_and_follows(cx: &mut TestAppContext) {
    let repo = messy("keys-stash");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "graph-row-1");
    let panel = rig.main.read_with(cx, |m, _| m.stash_panel().unwrap());
    let focus = panel.read_with(cx, |p, _| p.files_focus().clone());
    give_keys(&focus, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(panel.read_with(cx, |p, _| p.selected_entry()), Some(0));
    assert!(!rig.has_diff(cx), "moving alone opens nothing");
    cx.simulate_keystrokes("enter");
    assert_eq!(shown_path(&rig, cx), "a.txt");
    assert!(has_keys(&focus, cx), "the list keeps the keys");
    cx.simulate_keystrokes("j");
    assert_eq!(shown_path(&rig, cx), "src/b.rs", "the diff follows");
    cx.simulate_keystrokes("k");
    assert_eq!(shown_path(&rig, cx), "a.txt");
    cx.simulate_keystrokes("right");
    assert!(!has_keys(&focus, cx));
    cx.simulate_keystrokes("left");
    assert!(has_keys(&focus, cx));
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
}

#[gpui::test]
fn a_click_on_a_stash_file_gives_its_list_the_keys(cx: &mut TestAppContext) {
    let repo = messy("keys-stash-click");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "graph-row-1");
    click(cx, "stash-row-0");
    let panel = rig.main.read_with(cx, |m, _| m.stash_panel().unwrap());
    let focus = panel.read_with(cx, |p, _| p.files_focus().clone());
    assert!(has_keys(&focus, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(shown_path(&rig, cx), "src/b.rs");
}

// ---- the uncommitted changes --------------------------------------------------------------------

#[gpui::test]
fn the_uncommitted_lists_move_through_the_files_of_the_three_lists(cx: &mut TestAppContext) {
    let repo = messy("keys-wip");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "wip-row");
    cx.run_until_parked();
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    let focus = panel.read_with(cx, |p, _| p.files_focus().clone());
    give_keys(&focus, cx);
    let at = |cx: &mut VisualTestContext| {
        panel.read_with(cx, |p, _| {
            p.selected()
                .map(|(list, path)| (list, String::from_utf8_lossy(path).into_owned()))
        })
    };
    cx.simulate_keystrokes("down");
    assert_eq!(at(cx), Some((List::Staged, "new.txt".to_string())));
    assert!(!rig.has_diff(cx), "moving alone opens nothing");
    cx.simulate_keystrokes("j");
    assert_eq!(at(cx), Some((List::Staged, "staged-gone.txt".to_string())));
    cx.simulate_keystrokes("j");
    assert_eq!(
        at(cx),
        Some((List::Unstaged, "edit.txt".to_string())),
        "the next list goes on from the last file of the one before"
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert!(has_keys(&focus, cx), "the list keeps the keys");
    cx.simulate_keystrokes("down");
    assert_eq!(shown_path(&rig, cx), "gone.txt", "the diff follows");
    cx.simulate_keystrokes("down");
    assert_eq!(
        at(cx),
        Some((List::Untracked, "loose.txt".to_string())),
        "a folder of untracked files has no diff and is passed over"
    );
    cx.simulate_keystrokes("down");
    assert_eq!(at(cx), Some((List::Untracked, "loose.txt".to_string())));
    cx.simulate_keystrokes("up up up up");
    assert_eq!(at(cx), Some((List::Staged, "new.txt".to_string())));
    cx.simulate_keystrokes("up");
    assert_eq!(at(cx), Some((List::Staged, "new.txt".to_string())));
    cx.simulate_keystrokes("right");
    assert!(!has_keys(&focus, cx));
    cx.simulate_keystrokes("left");
    assert!(has_keys(&focus, cx));
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
}

#[gpui::test]
fn the_uncommitted_list_scrolls_the_open_diff_with_the_page_keys(cx: &mut TestAppContext) {
    let repo = messy("keys-wip-pages");
    let long: String = (1..=400).map(|i| format!("edited line {i}\n")).collect();
    repo.write("edit.txt", &long);
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "wip-row");
    cx.run_until_parked();
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    let focus = panel.read_with(cx, |p, _| p.files_focus().clone());
    give_keys(&focus, cx);
    cx.simulate_keystrokes("pagedown");
    assert!(!rig.has_diff(cx), "no diff: nothing happens");
    cx.simulate_keystrokes("j j j enter");
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    let view = rig.diff(cx).unwrap();
    // The rows come from a real `git`: the limit is a safety net only (500 looks of 10 ms,
    // once, were about 5 s, which a busy machine can take).
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while std::time::Instant::now() < end {
        cx.run_until_parked();
        if view.read_with(cx, |v, _| v.row_count()) > 100 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(view.read_with(cx, |v, _| v.row_count()) > 100, "the rows");
    cx.simulate_keystrokes("pagedown");
    assert!(view.read_with(cx, |v, _| v.scroll_top()) > 0.);
    cx.simulate_keystrokes("end");
    assert!(view.read_with(cx, |v, _| v.scroll_top()) > 1_000.);
    cx.simulate_keystrokes("pageup home");
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
    assert!(has_keys(&focus, cx), "the list keeps the keys");
}
