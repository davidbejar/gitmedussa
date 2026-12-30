//! One diff at a time: a working file's diff and a commit file's diff take the centre in turn,
//! and each lets go of what the other one held. The commit side is the hand of the diff wiring
//! tests; the working side is a real repository.

mod diff_wiring_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use diff_wiring_common::*;
use gitmedussa::{RealWorkTree, StartWorkTree, UncommittedList as List, WorkTreePort};
use gpui::TestAppContext;
use std::rc::Rc;
use std::sync::Arc;
use uncommitted_common::*;

fn start(repo: &Repo) -> StartWorkTree {
    let root = repo.root.clone();
    Rc::new(move |_| Arc::new(RealWorkTree::new(&root)) as Arc<dyn WorkTreePort>)
}

fn shown_path(rig: &Rig, cx: &mut crate::visual::VisualTestContext) -> String {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.path.to_string())
}

#[gpui::test]
fn a_working_diff_takes_the_place_of_a_commit_files_diff_and_the_worker_lets_go(
    cx: &mut TestAppContext,
) {
    let repo = messy("switch-to-wip");
    let (rig, cx) = open_full(cx, chain(50, 50), Some(start(&repo)));
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    assert_eq!(shown_path(&rig, cx), "src/lib.rs");
    assert_eq!(rig.log().releases.get(), 0);
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    panel.update(cx, |p, cx| p.choose_file(List::Staged, b"new.txt", cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "new.txt");
    assert_eq!(rig.log().releases.get(), 1, "the commit file was let go");
    assert_eq!(
        rig.selected_file(cx),
        None,
        "and its row is no longer marked"
    );
}

#[gpui::test]
fn a_commit_files_diff_takes_the_place_of_a_working_diff_and_the_mark_goes(
    cx: &mut TestAppContext,
) {
    let repo = messy("switch-to-commit");
    let (rig, cx) = open_full(cx, chain(50, 50), Some(start(&repo)));
    select_commit(&rig, cx);
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    panel.update(cx, |p, cx| p.choose_file(List::Unstaged, b"edit.txt", cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    let wip_view = rig.diff(cx).unwrap();
    rig.panel.update(cx, |p, cx| p.select_file_at(0, cx));
    cx.run_until_parked();
    let emptied = wip_view.read_with(cx, |v, _| {
        matches!(
            v.document().map(|d| &d.body),
            Some(gitmedussa::DiffBody::Loading)
        )
    });
    assert!(
        emptied,
        "the working diff's view is emptied when a commit file opens"
    );
    assert_eq!(shown_path(&rig, cx), "src/lib.rs");
    assert!(panel.read_with(cx, |p, _| p.selected().is_none()));
}
