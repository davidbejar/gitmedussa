//! The tooltip of the one-column graph beside a diff: the node is the avatar, and one tooltip
//! shows the authors and then the labels. The history is a chain of 5 commits; commit 1 carries
//! three branches.

mod diff_wiring_common;
mod peek_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa_core::{GitRef, LoadEvent};
use gpui::{Modifiers, MouseButton, Pixels, Point, point, px};
use peek_common::peek;
use std::time::Duration;

const DELAY: Duration = Duration::from_millis(500);

fn refs() -> Vec<GitRef> {
    vec![
        branch("main", 1, true),
        branch("feature/search-index", 1, false),
        branch("release/2.0", 1, false),
    ]
}

fn load() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[]], true);
    events.push(LoadEvent::RefsKnown(refs()));
    events
}

fn centre(cx: &mut VisualTestContext, selector: &str) -> Point<Pixels> {
    cx.debug_bounds(leak(selector.to_string()))
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center()
}

fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

fn wait(cx: &mut VisualTestContext) {
    cx.advance_clock(DELAY);
    cx.run_until_parked();
}

/// Presses on the edge of the strip and drags it to `to_x` from the window's left.
fn drag_edge(cx: &mut VisualTestContext, to_x: f32) {
    let edge = cx.debug_bounds("graph-narrow-edge").expect("the edge");
    let from = point(
        edge.center().x,
        cx.debug_bounds("narrow-row-3").unwrap().center().y,
    );
    let none = Modifiers::none();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(to_x), from.y), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(to_x), from.y), MouseButton::Left, none);
    cx.run_until_parked();
}

/// A diff open beside the one-column graph, the labels column dragged open.
fn open_narrow(
    cx: &mut gpui::TestAppContext,
    open_labels: bool,
) -> (Rig, peek_common::Peek, &mut VisualTestContext) {
    let peek = peek();
    let (rig, cx) = open_with_peek(cx, load(), peek.start.clone());
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
    assert!(drawn(cx, "graph-narrow"));
    if open_labels {
        let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().left());
        drag_edge(cx, left + 200.);
    }
    (rig, peek, cx)
}

fn lines(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rig.graph.read_with(cx, |g, _| g.tooltip_lines())
}

#[gpui::test]
fn the_node_shows_the_author_and_then_the_labels_in_one_tooltip(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_narrow(cx, true);
    let at = centre(cx, "narrow-row-1-avatar");
    move_to(cx, at);
    assert!(!drawn(cx, "graph-tip"));
    wait(cx);
    assert!(drawn(cx, "graph-tip"));
    assert_eq!(
        lines(&rig, cx),
        [
            "Author: Ada Lovelace",
            "Labels: main, feature/search-index, release/2.0"
        ]
    );
    // The commit selected (3) is asked for first, for the details panel; the hover follows.
    assert_eq!(peek.log.commits(), [oid(3)]);
    peek.answer_last(cx, &[]);
    assert_eq!(peek.log.commits(), [oid(3), oid(1)]);
    peek.answer_last(cx, &["Claude Opus 5.5"]);
    assert_eq!(
        lines(&rig, cx),
        [
            "Author: Ada Lovelace",
            "Co-authors: Claude Opus 5.5",
            "Labels: main, feature/search-index, release/2.0"
        ]
    );
    let tips = (0..3)
        .filter(|i| drawn(cx, leak(format!("graph-tip-label-{i}"))))
        .count();
    assert_eq!(tips, 3, "every label is drawn as a chip");
}

#[gpui::test]
fn the_more_chip_of_the_labels_column_shows_the_same_one_tooltip(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_narrow(cx, true);
    let at = centre(cx, "graph-row-1-more");
    move_to(cx, at);
    wait(cx);
    assert_eq!(
        lines(&rig, cx),
        [
            "Author: Ada Lovelace",
            "Labels: main, feature/search-index, release/2.0"
        ]
    );
    assert_eq!(
        peek.log.commits(),
        [oid(3)],
        "the details panel's read first"
    );
    peek.answer_last(cx, &[]);
    assert_eq!(peek.log.commits(), [oid(3), oid(1)]);
}

#[gpui::test]
fn a_node_without_labels_shows_the_author_alone(cx: &mut gpui::TestAppContext) {
    let (rig, _peek, cx) = open_narrow(cx, false);
    let at = centre(cx, "narrow-row-2-avatar");
    move_to(cx, at);
    wait(cx);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
}

#[gpui::test]
fn nothing_shows_beside_the_node_or_over_the_diff(cx: &mut gpui::TestAppContext) {
    let (_rig, _peek, cx) = open_narrow(cx, false);
    let node = cx.debug_bounds("narrow-row-2-avatar").unwrap();
    for at in [
        point(node.right() + px(6.), node.center().y),
        point(node.center().x, node.bottom() + px(7.)),
        centre(cx, "diff-view"),
    ] {
        move_to(cx, at);
        wait(cx);
        assert!(!drawn(cx, "graph-tip"), "{at:?}");
    }
}

#[gpui::test]
fn nothing_shows_left_of_the_node_in_the_strip(cx: &mut gpui::TestAppContext) {
    let (_rig, _peek, cx) = open_narrow(cx, false);
    let node = cx.debug_bounds("narrow-row-2-avatar").unwrap();
    let strip = cx.debug_bounds("graph-narrow").unwrap();
    let at = point(node.left() - px(5.), node.center().y);
    assert!(at.x > strip.left(), "{at:?} is inside the strip");
    move_to(cx, at);
    wait(cx);
    assert!(!drawn(cx, "graph-tip"), "{at:?}");
}

#[gpui::test]
fn the_more_chip_is_its_height_and_no_more(cx: &mut gpui::TestAppContext) {
    let (rig, _peek, cx) = open_narrow(cx, true);
    let chip = cx.debug_bounds("graph-row-1-more").expect("the chip");
    for at in [
        point(chip.center().x, chip.top() - px(3.)),
        point(chip.center().x, chip.bottom() + px(3.)),
    ] {
        move_to(cx, point(px(2.), px(2.)));
        move_to(cx, at);
        wait(cx);
        assert!(!drawn(cx, "graph-tip"), "{at:?} is beside the chip");
    }
    move_to(cx, chip.center());
    wait(cx);
    assert!(!lines(&rig, cx).is_empty());
}

#[gpui::test]
fn the_zone_of_the_node_is_the_node(cx: &mut gpui::TestAppContext) {
    let (rig, _peek, cx) = open_narrow(cx, false);
    let node = cx.debug_bounds("narrow-row-2-avatar").unwrap();
    for at in [
        point(node.left() + px(2.), node.center().y),
        point(node.right() - px(2.), node.center().y),
        point(node.center().x, node.top() + px(2.)),
        point(node.center().x, node.bottom() - px(2.)),
    ] {
        move_to(cx, point(px(2.), px(2.)));
        move_to(cx, at);
        wait(cx);
        assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"], "{at:?}");
    }
}

#[gpui::test]
fn a_merge_dot_has_no_tooltip(cx: &mut gpui::TestAppContext) {
    // Commit 0 merges 1 and 2; both continue to 3.
    let peek = peek();
    let events = history_from(&[&[1, 2], &[3], &[3], &[]], true);
    let (rig, cx) = open_with_peek(cx, events, peek.start.clone());
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
    let at = centre(cx, "narrow-row-0-merge");
    move_to(cx, at);
    wait(cx);
    assert!(!drawn(cx, "graph-tip"));
}
