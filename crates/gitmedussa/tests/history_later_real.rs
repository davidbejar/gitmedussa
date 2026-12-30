//! The later commits through the real source, on real small repositories: a start that is an
//! ancestor of `HEAD`, one that is not, an unknown `HEAD` (unborn branch or refs not read), a
//! detached `HEAD`, and a start that is `HEAD`. The stand-in `git` only records what was run.

mod history_window;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::HistoryView;
use gpui::{Entity, TestAppContext};
use history_window::*;

fn history(world: &World, cx: &mut VisualTestContext) -> Entity<HistoryView> {
    world.main.read_with(cx, |m, _| m.history_view()).unwrap()
}

fn rows(h: &Entity<HistoryView>, cx: &mut VisualTestContext) -> usize {
    h.read_with(cx, |h, _| h.model().row_count())
}

fn offered(h: &Entity<HistoryView>, cx: &mut VisualTestContext) -> Option<usize> {
    h.read_with(cx, |h, _| h.model().later_offered())
}

fn earlier_ended(h: &Entity<HistoryView>, cx: &mut VisualTestContext) -> bool {
    h.read_with(cx, |h, _| {
        *h.model().status() != gitmedussa::HistoryStatus::Loading
    })
}

#[gpui::test]
fn a_start_that_is_an_ancestor_of_head_offers_the_later_commits(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "later-ancestor", "pass", Head::Branch(0));
    show(&world, cx, world.commits.main[2]);
    let h = history(&world, cx);
    poll(cx, "the later line", |cx| offered(&h, cx).is_some());
    assert_eq!(
        offered(&h, cx),
        Some(2),
        "two later commits changed the file"
    );
    assert_eq!(rows(&h, cx), 2, "the start and one before it");
    assert!(drawn(cx, "history-later"));
    click(cx, "history-later");
    assert_eq!(rows(&h, cx), 4);
    let first = h.read_with(cx, |h, _| h.model().row(0).map(|row| row.id()));
    assert_eq!(
        first,
        Some(world.commits.main[0]),
        "the newest commit is on top"
    );
    assert_eq!(
        h.read_with(cx, |h, _| h.selected_commit().map(|c| c.id)),
        Some(world.commits.main[2]),
        "the start is still selected"
    );
}

#[gpui::test]
fn a_detached_head_offers_the_later_commits_too(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "later-detached", "pass", Head::Detached(0));
    show(&world, cx, world.commits.main[2]);
    let h = history(&world, cx);
    poll(cx, "the later line", |cx| offered(&h, cx).is_some());
    assert_eq!(offered(&h, cx), Some(2));
}

#[gpui::test]
fn a_start_that_is_not_an_ancestor_of_head_offers_nothing(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "later-side", "pass", Head::Branch(0));
    show(&world, cx, world.commits.side);
    let h = history(&world, cx);
    poll(cx, "the ancestor check", |_| {
        runs(&world).contains("merge-base")
    });
    poll(cx, "the earlier run", |cx| earlier_ended(&h, cx));
    settle(cx, 500);
    assert_eq!(offered(&h, cx), None);
    assert!(!drawn(cx, "history-later"));
    assert!(rows(&h, cx) >= 1, "the earlier history is there");
}

#[gpui::test]
fn an_unknown_head_asks_nothing_about_later_commits(cx: &mut TestAppContext) {
    // An unborn branch, or refs that are not read: no ref names HEAD.
    let (world, cx) = open(cx, "later-unborn", "pass", Head::Unknown);
    show(&world, cx, world.commits.main[2]);
    let h = history(&world, cx);
    poll(cx, "the earlier run", |cx| earlier_ended(&h, cx));
    settle(cx, 500);
    assert!(!runs(&world).contains("merge-base"), "{}", runs(&world));
    assert_eq!(offered(&h, cx), None);
}

#[gpui::test]
fn a_start_that_is_head_asks_nothing_either(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "later-head", "pass", Head::Branch(0));
    show(&world, cx, world.commits.main[0]);
    let h = history(&world, cx);
    poll(cx, "the earlier run", |cx| earlier_ended(&h, cx));
    settle(cx, 500);
    assert!(!runs(&world).contains("merge-base"));
    assert_eq!(offered(&h, cx), None);
}

#[gpui::test]
fn refs_that_arrive_after_the_screen_opened_start_the_later_run(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "later-refs-late", "pass", Head::Unknown);
    show(&world, cx, world.commits.main[2]);
    let h = history(&world, cx);
    poll(cx, "the earlier run", |cx| earlier_ended(&h, cx));
    assert_eq!(offered(&h, cx), None);
    let refs = refs_of(&world.commits, Head::Branch(0));
    world
        .loads
        .unbounded_send(gitmedussa_core::LoadEvent::RefsKnown(refs))
        .unwrap();
    poll(cx, "the later line", |cx| offered(&h, cx).is_some());
    assert_eq!(offered(&h, cx), Some(2));
}
