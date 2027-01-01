//! One diff at a time, with a stash file and a working file: each lets go of what the other one
//! held. The working side is a real repository; the stash's files are answered by hand.

mod diff_wiring_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use diff_wiring_common::*;
use gitmedussa::{RealWorkTree, StartWorkTree, UncommittedList as List, WorkTreePort};
use gitmedussa_core::{
    CommitBatch, LoadEvent, Result, Stash, StashFiles, UntrackedFolder, WorkTreeDiff,
    WorkTreeFileRequest, WorkTreeStatus, changed_files_from_output,
};
use gpui::TestAppContext;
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

fn shown_path(rig: &Rig, cx: &mut crate::visual::VisualTestContext) -> String {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.path.to_string())
}

#[gpui::test]
fn a_stash_file_takes_the_place_of_a_working_diff_and_the_working_mark_goes(
    cx: &mut TestAppContext,
) {
    let repo = messy("stash-after-wip");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "graph-row-1");
    let uncommitted = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    uncommitted.update(cx, |p, cx| p.choose_file(List::Unstaged, b"edit.txt", cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert!(uncommitted.read_with(cx, |p, _| p.selected().is_some()));
    // The stash's file is chosen: the working diff gives way.
    click(cx, "stash-row-1");
    assert_eq!(shown_path(&rig, cx), "src/b.rs");
    assert!(
        uncommitted.read_with(cx, |p, _| p.selected().is_none()),
        "the working file's row is no longer marked"
    );
}

#[gpui::test]
fn a_working_diff_takes_the_place_of_a_stash_file_and_the_stash_mark_goes(cx: &mut TestAppContext) {
    let repo = messy("wip-after-stash");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    click(cx, "graph-row-1");
    click(cx, "stash-row-0");
    assert_eq!(shown_path(&rig, cx), "a.txt");
    let panel = rig.main.read_with(cx, |m, _| m.stash_panel().unwrap());
    assert_eq!(panel.read_with(cx, |p, _| p.selected_entry()), Some(0));
    let uncommitted = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    uncommitted.update(cx, |p, cx| p.choose_file(List::Staged, b"new.txt", cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "new.txt");
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected_entry()),
        None,
        "the stash file's row is no longer marked"
    );
}
