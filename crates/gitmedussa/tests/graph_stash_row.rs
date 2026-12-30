//! A stash is one row of the graph, drawn with a dashed square instead of an avatar, with no
//! chip for its stash entry, and counted apart from the commits.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use diff_wiring_common::*;
use gitmedussa_core::LoadEvent;
use gpui::TestAppContext;

/// Commit 1 is a stash made on commit 2; 0 and 3 are ordinary commits.
fn with_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

fn selector(row: u32, what: &str) -> &'static str {
    leak(format!("graph-row-{row}-{what}"))
}

#[gpui::test]
fn a_stash_row_has_a_dashed_square_where_a_commit_has_an_avatar(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(drawn(cx, selector(1, "stash")));
    assert!(!drawn(cx, selector(1, "avatar")));
    assert!(drawn(cx, selector(0, "avatar")));
    assert!(!drawn(cx, selector(0, "stash")));
    assert!(drawn(cx, selector(2, "avatar")));
}

#[gpui::test]
fn a_stash_row_has_no_label_chip(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(!drawn(cx, selector(1, "label-0")));
}

#[gpui::test]
fn the_commit_count_leaves_the_stash_rows_out(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash());
    let (rows, commits) = rig
        .graph
        .read_with(cx, |g, _| (g.row_count(), g.commit_count()));
    assert_eq!((rows, commits), (4, 3));
}

#[gpui::test]
fn the_shown_commit_count_is_on_the_basis_of_the_commit_count(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash());
    let (shown, commits) = rig
        .graph
        .read_with(cx, |g, _| (g.shown_commit_count(), g.commit_count()));
    assert_eq!((shown, commits), (3, 3));
}

/// Commit 1 is a stash made on commit 2; commit 3 is reachable from no other branch than `side`.
fn with_stash_and_a_side_branch() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![
        gitmedussa_core::GitRef {
            kind: gitmedussa_core::RefKind::LocalBranch,
            name: "main".to_string(),
            target: oid(0),
            is_checked_out: true,
        },
        gitmedussa_core::GitRef {
            kind: gitmedussa_core::RefKind::LocalBranch,
            name: "side".to_string(),
            target: oid(3),
            is_checked_out: false,
        },
    ]));
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

/// Regression test (the behaviour held when it was written): a stash row is never hidden, so
/// hiding a branch leaves the stash row out of both counts.
#[gpui::test]
fn hiding_a_branch_counts_the_shown_commits_without_the_stash_row(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash_and_a_side_branch());
    let side = gitmedussa_core::GitRef {
        kind: gitmedussa_core::RefKind::LocalBranch,
        name: "side".to_string(),
        target: oid(3),
        is_checked_out: false,
    };
    let counts = |rig: &Rig, cx: &mut crate::visual::VisualTestContext| {
        rig.graph
            .read_with(cx, |g, _| (g.shown_commit_count(), g.commit_count()))
    };
    assert_eq!(counts(&rig, cx), (3, 3));
    rig.graph.update(cx, |g, cx| g.hide(&side, cx));
    cx.run_until_parked();
    assert_eq!(counts(&rig, cx), (2, 3));
    let rows = rig.graph.read_with(cx, |g, _| g.row_count());
    assert_eq!(rows, 3, "the stash row is among the rows shown");
}
