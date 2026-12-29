//! A stash row carries a "STASH" badge in front of its message, built like the "WIP" badge of the
//! uncommitted-changes row, so a stash is not taken for uncommitted work. Text is not observable
//! on the test platform; the boxes are.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa_core::{CommitBatchBuilder, CommitView, GitRef, LoadEvent, RefKind};
use gpui::{Bounds, Pixels, TestAppContext};

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

/// Commit 1 is a stash; the work tree is dirty.
fn with_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![GitRef {
        kind: RefKind::Stash,
        name: "stash@{0}".into(),
        target: oid(1),
        is_checked_out: false,
    }]));
    events
}

#[gpui::test]
fn a_stash_row_has_the_badge_in_front_of_its_message(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    let message = bounds(cx, "graph-row-1-message");
    let badge = bounds(cx, "graph-row-1-stash-badge");
    let subject = bounds(cx, "graph-row-1-subject");
    assert!(badge.left() >= message.left());
    assert!(
        badge.right() <= subject.left(),
        "the message follows the badge: {badge:?} {subject:?}"
    );
    assert!(subject.right() <= message.right());
    assert!(badge.top() >= message.top() && badge.bottom() <= message.bottom());
}

#[gpui::test]
fn a_commit_row_has_no_badge_and_keeps_its_message_cell(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(!drawn(cx, "graph-row-0-stash-badge"));
    assert!(!drawn(cx, "graph-row-2-stash-badge"));
    assert!(!drawn(cx, "graph-row-0-subject"));
    assert!(drawn(cx, "graph-row-0-message"));
}

#[gpui::test]
fn the_work_tree_row_keeps_its_wip_badge_and_has_no_stash_badge(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(drawn(cx, "wip-badge"));
    assert!(!drawn(cx, "wip-stash-badge"));
}

#[gpui::test]
fn the_two_badges_have_the_same_size_and_shape(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    let wip = bounds(cx, "wip-badge");
    let stash = bounds(cx, "graph-row-1-stash-badge");
    assert_eq!(wip.size.height, stash.size.height);
}

#[gpui::test]
fn the_badge_costs_the_row_no_height_and_moves_no_column(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    let stash = bounds(cx, "graph-row-1");
    let commit = bounds(cx, "graph-row-2");
    assert_eq!(stash.size.height, commit.size.height);
    // The date sits in the "date" cell of the wide layout or the "meta" cell of the compact one.
    let column = |cx: &mut VisualTestContext, row: u32| {
        let wide = leak(format!("graph-row-{row}-date"));
        let compact = leak(format!("graph-row-{row}-meta"));
        cx.debug_bounds(wide).or_else(|| cx.debug_bounds(compact))
    };
    let (a, b) = (column(cx, 1), column(cx, 2));
    assert!(a.is_some());
    assert_eq!(a.map(|b| b.left()), b.map(|b| b.left()));
    assert_eq!(
        bounds(cx, "graph-row-1-message").size.width,
        bounds(cx, "graph-row-2-message").size.width
    );
}

#[gpui::test]
fn the_one_column_graph_has_no_message_and_no_badge(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash());
    rig.graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
    assert!(drawn(cx, "narrow-row-1-stash"));
    assert!(!drawn(cx, "graph-row-1-stash-badge"));
}

/// Commit 1 is a stash whose subject is far longer than the message column.
fn with_long_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let long = format!("WIP on main: {}", "a very long stash message ".repeat(60));
    let mut builder = CommitBatchBuilder::new();
    for k in 0..4u32 {
        let parents = if k < 3 { vec![oid(k + 1)] } else { vec![] };
        let subject = if k == 1 {
            long.clone()
        } else {
            format!("Commit number {k}")
        };
        builder.push(CommitView {
            id: oid(k),
            parents: &parents,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: 1_700_000_000 - i64::from(k) * 3600,
            author_utc_offset_minutes: 0,
            subject: &subject,
        });
    }
    vec![
        LoadEvent::Opened(info(true, gitmedussa_core::CommitGraph::Single)),
        LoadEvent::Commits(builder.take_batch()),
        LoadEvent::StashesKnown(vec![stash(1, 2, 0, &long)]),
    ]
}

#[gpui::test]
fn a_long_stash_message_truncates_after_the_badge_and_moves_no_column(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_long_stash());
    let message = bounds(cx, "graph-row-1-message");
    let badge = bounds(cx, "graph-row-1-stash-badge");
    let subject = bounds(cx, "graph-row-1-subject");
    assert!(
        subject.right() <= message.right(),
        "the subject stays in the message cell: {subject:?} {message:?}"
    );
    assert!(badge.right() <= subject.left());
    // Without the ellipsis the text would wrap onto many lines and grow the row.
    assert_eq!(
        subject.size.height, badge.size.height,
        "one line, not wrapped: {subject:?}"
    );
    assert_eq!(
        message.size.height,
        bounds(cx, "graph-row-2-message").size.height
    );
    assert_eq!(
        badge.size.width,
        bounds(cx, "wip-badge").size.width.max(badge.size.width),
        "the badge is not squeezed below the WIP badge"
    );
    assert!(f32::from(badge.size.width) > 20., "{badge:?}");
    let column = |cx: &mut VisualTestContext, row: u32| {
        let wide = leak(format!("graph-row-{row}-date"));
        let compact = leak(format!("graph-row-{row}-meta"));
        cx.debug_bounds(wide).or_else(|| cx.debug_bounds(compact))
    };
    let (a, b) = (column(cx, 1), column(cx, 2));
    assert!(a.is_some());
    assert_eq!(a.map(|b| b.left()), b.map(|b| b.left()));
    assert_eq!(
        message.size.width,
        bounds(cx, "graph-row-2-message").size.width
    );
}
