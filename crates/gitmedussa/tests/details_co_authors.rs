//! The "Co-authors" line of the details panel, and the one co-author reader the panel and the
//! graph's tooltip share. A hand stands in for the reader (see `peek_common`) and for the
//! details worker (see `diff_wiring_common`). The history is a chain of 50 commits.

mod diff_wiring_common;
mod peek_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa_core::{CoAuthors, PeekAnswer};
use gpui::Modifiers;
use peek_common::{co_authors, peek, Peek};
use std::time::Duration;

fn open_peek(cx: &mut gpui::TestAppContext) -> (Rig, Peek, &mut VisualTestContext) {
    let peek = peek();
    let (rig, cx) = open_with_peek(cx, chain(50, 50), peek.start.clone());
    (rig, peek, cx)
}

fn names(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rig.panel.read_with(cx, |p, _| p.co_authors().to_vec())
}

#[gpui::test]
fn selecting_a_commit_asks_for_its_co_authors_and_shows_them_under_the_author(
    cx: &mut gpui::TestAppContext,
) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    assert_eq!(peek.log.commits(), [oid(3)]);
    assert!(
        !drawn(cx, "details-co-authors"),
        "nothing before the answer"
    );
    peek.answer_last(cx, &["Claude Opus 5.5", "Grace Hopper"]);
    assert_eq!(names(&rig, cx), ["Claude Opus 5.5", "Grace Hopper"]);
    let author = cx.debug_bounds("details-author").expect("the author line");
    let line = cx
        .debug_bounds("details-co-authors")
        .expect("the co-authors line");
    assert!(line.top() >= author.bottom(), "{line:?} under {author:?}");
    assert_eq!(line.left(), author.left(), "laid out as the author is");
}

#[gpui::test]
fn the_co_authors_label_stays_on_one_line_like_its_neighbours(cx: &mut gpui::TestAppContext) {
    let (_rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    peek.answer_last(cx, &["Claude Opus 5.5"]);
    let author = cx
        .debug_bounds("details-grid-label-Author")
        .expect("Author");
    let label = cx
        .debug_bounds("details-grid-label-Co-authors")
        .expect("the label");
    assert_eq!(label.size.height, author.size.height, "one line, not two");
    let value = cx.debug_bounds("details-co-authors").expect("the names");
    assert!(label.right() <= value.left(), "{label:?} before {value:?}");
    let date = cx.debug_bounds("details-grid-label-Date").expect("Date");
    assert_eq!(label.right(), date.right(), "labels stay aligned");
    let author_value = cx.debug_bounds("details-author").expect("the author");
    assert_eq!(
        value.left(),
        author_value.left(),
        "values start in one column"
    );
}

#[gpui::test]
fn a_very_long_list_is_cut_to_what_one_line_can_use(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    let many: Vec<String> = (0..100).map(|n| format!("Contributor {n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    peek.answer_last(cx, &many);
    assert_eq!(names(&rig, cx).len(), 30, "the first thirty are kept");
    let line = rig
        .panel
        .read_with(cx, |p, _| p.co_authors_text().map(str::to_owned));
    let line = line.expect("a line");
    assert!(line.starts_with("Contributor 0, Contributor 1, "), "{line}");
    assert!(line.ends_with("Contributor 29, and 70 more"), "{line}");
}

#[gpui::test]
fn a_commit_without_co_authors_has_no_line(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    peek.answer_last(cx, &[]);
    assert!(names(&rig, cx).is_empty());
    assert!(!drawn(cx, "details-co-authors"));
}

#[gpui::test]
fn an_absent_answer_and_a_cut_message_leave_no_line(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    let (generation, commit) = peek.log.requests.borrow()[0];
    peek.answer(cx, generation, commit, PeekAnswer::Absent);
    assert!(!drawn(cx, "details-co-authors"));
    click(cx, "graph-row-4");
    let (generation, commit) = peek.log.requests.borrow()[1];
    let cut = PeekAnswer::CoAuthors(CoAuthors::MessageTruncated);
    peek.answer(cx, generation, commit, cut);
    assert!(!drawn(cx, "details-co-authors"));
    assert!(names(&rig, cx).is_empty());
}

#[gpui::test]
fn another_commit_takes_the_line_away_and_a_late_answer_is_dropped(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    let (generation, commit) = peek.log.requests.borrow()[0];
    click(cx, "graph-row-4");
    peek.answer(cx, generation, commit, co_authors(&["Late"]));
    assert!(names(&rig, cx).is_empty(), "the answer was for commit 3");
    assert!(!drawn(cx, "details-co-authors"));
    peek.answer_last(cx, &["Right"]);
    assert_eq!(names(&rig, cx), ["Right"]);
    click(cx, "graph-row-5");
    assert!(names(&rig, cx).is_empty(), "gone with the commit");
}

#[gpui::test]
fn a_comparison_shows_no_co_authors_line_and_asks_nobody(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    peek.answer_last(cx, &["Somebody"]);
    assert!(drawn(cx, "details-co-authors"));
    let at = cx.debug_bounds("graph-row-6").unwrap().center();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(at, secondary);
    cx.run_until_parked();
    assert!(!drawn(cx, "details-co-authors"));
    assert!(names(&rig, cx).is_empty());
    assert_eq!(peek.log.commits().len(), 1, "nothing asked for the pair");
}

#[gpui::test]
fn the_selection_going_away_forgets_what_was_wanted(cx: &mut gpui::TestAppContext) {
    let (_rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    click(cx, "graph-row-3"); // a second press on the selected row ends the selection
    assert_eq!(peek.log.supersedes.borrow().len(), 1);
}

// ---- the graph's tooltip and the panel share the reader ---------------------------------------

const DELAY: Duration = Duration::from_millis(500);

fn rest_on_avatar(cx: &mut VisualTestContext, row: u32) {
    let at = cx
        .debug_bounds(leak(format!("graph-row-{row}-avatar")))
        .unwrap()
        .center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    cx.advance_clock(DELAY);
    cx.run_until_parked();
}

#[gpui::test]
fn a_hover_while_the_panels_read_is_pending_cancels_nothing(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    // The panel's read of commit 3 is out. The pointer rests on commit 5's avatar.
    rest_on_avatar(cx, 5);
    assert_eq!(peek.log.commits(), [oid(3)], "the hover waits its turn");
    assert!(peek.log.supersedes.borrow().is_empty());
    // The panel's answer arrives: the panel has it, and the hover's request goes out.
    peek.answer_last(cx, &["Panel person"]);
    assert_eq!(names(&rig, cx), ["Panel person"]);
    assert_eq!(peek.log.commits(), [oid(3), oid(5)]);
    peek.answer_last(cx, &["Hover person"]);
    let lines = rig.graph.read_with(cx, |g, _| g.tooltip_lines());
    assert_eq!(
        lines,
        [
            "Author: Ada Lovelace".replace("Ada Lovelace", author_of(5)),
            "Co-authors: Hover person".into()
        ]
    );
    assert_eq!(names(&rig, cx), ["Panel person"], "the panel is untouched");
}

fn author_of(row: u32) -> &'static str {
    ["Ada Lovelace", "Grace Hopper", "Linus Torvalds"][row as usize % 3]
}

#[gpui::test]
fn hovering_the_selected_commit_is_answered_once_for_both(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    click(cx, "graph-row-3");
    rest_on_avatar(cx, 3);
    assert_eq!(peek.log.commits(), [oid(3)], "one request serves both");
    peek.answer_last(cx, &["Both"]);
    assert_eq!(names(&rig, cx), ["Both"]);
    let lines = rig.graph.read_with(cx, |g, _| g.tooltip_lines());
    assert_eq!(lines, ["Author: Ada Lovelace", "Co-authors: Both"]);
}

// ---- the tab closing ends the reader ----------------------------------------------------------

#[gpui::test]
fn closing_the_tab_ends_the_reader(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    assert_eq!(peek.log.made.get(), 1, "one reader for the one tab");
    assert_eq!(peek.log.dropped.get(), 0);
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert_eq!(peek.log.dropped.get(), 1);
}

// ---- a tooltip does not wait in a tab that goes to the background -----------------------------

#[gpui::test]
fn the_tooltip_goes_when_another_tab_is_shown(cx: &mut gpui::TestAppContext) {
    let (rig, peek, cx) = open_peek(cx);
    rest_on_avatar(cx, 5);
    assert!(rig.graph.read_with(cx, |g, _| g.tooltip_shown()));
    peek.answer_last(cx, &[]);
    rig.main.update(cx, |m, cx| {
        m.open_repository(std::path::PathBuf::from("/work/other"), cx)
    });
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.tooltip_shown()));
}
