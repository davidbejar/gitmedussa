//! The details panel showing a comparison of several selected commits (DES-0156): a heading
//! with the count, the two ends in compact lines with an arrow between them, then the changed
//! files; no message and no grid. On GPUI's test platform.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{CommitDetailsPanel, CommitSummary};
use gitmedussa_core::{
    CompareEnd, CompareEnds, DetailsEvent, DetailsReply, FileListing, ObjectId,
    changed_files_from_output,
};
use gpui::{Entity, IntoElement, Render, TestAppContext, div, prelude::*, px};
use std::cell::RefCell;
use std::rc::Rc;

const NOW: i64 = 1_700_000_000 + 2 * 3600;

struct Host(Entity<CommitDetailsPanel>);

impl Render for Host {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(px(380.))
            .h(px(760.))
            .child(self.0.clone())
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<CommitDetailsPanel>, &mut VisualTestContext) {
    let slot = Rc::new(RefCell::new(None));
    let s = Rc::clone(&slot);
    let (_host, cx) = cx.add_visual_window(move |_, cx| {
        let panel = cx.new(CommitDetailsPanel::new);
        *s.borrow_mut() = Some(panel.clone());
        Host(panel)
    });
    let panel = slot.borrow_mut().take().unwrap();
    cx.run_until_parked();
    (panel, cx)
}

fn summary(n: u8, row: u32, is_stash: bool) -> CommitSummary {
    CommitSummary {
        row,
        id: ObjectId::from_bytes([n; 20]),
        parents: Vec::new(),
        author_name: "Maya Okafor".into(),
        author_email: "maya.okafor@example.org".into(),
        author_time: 1_700_000_000,
        author_utc_offset_minutes: 0,
        subject: format!("Subject {n}").into(),
        is_stash,
        lane_color: 1,
        scanned_rows: 0,
    }
}

fn compare(panel: &Entity<CommitDetailsPanel>, cx: &mut VisualTestContext, stash: bool) {
    panel.update(cx, |p, cx| {
        p.show_comparison(summary(2, 2, stash), summary(5, 5, false), 3, 1, NOW, cx)
    });
    cx.run_until_parked();
}

fn apply(panel: &Entity<CommitDetailsPanel>, cx: &mut VisualTestContext, reply: DetailsReply) {
    panel.update(cx, |p, cx| {
        p.apply(
            DetailsEvent {
                generation: 1,
                reply,
            },
            cx,
        )
    });
    cx.run_until_parked();
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn files() -> FileListing {
    let raw = format!(
        ":100644 100644 {} {} M\0src/lib.rs\0",
        "1".repeat(40),
        "2".repeat(40),
    );
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

fn ends(newest_untracked: bool) -> Box<CompareEnds> {
    let end = |n: u8, third: bool| CompareEnd {
        id: ObjectId::from_bytes([n; 20]),
        author: None,
        subject: format!("Subject {n}"),
        third_parent: third.then(|| ObjectId::from_bytes([9; 20])),
    };
    Box::new(CompareEnds {
        oldest: Ok(end(5, false)),
        newest: Ok(end(2, newest_untracked)),
    })
}

#[gpui::test]
fn a_comparison_shows_its_heading_and_both_ends_and_no_message(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    compare(&panel, cx, false);
    assert!(drawn(cx, "details-compare-heading"));
    assert!(drawn(cx, "details-compare-newest"));
    assert!(drawn(cx, "details-compare-arrow"));
    assert!(drawn(cx, "details-compare-oldest"));
    // The newest end is above the arrow, the oldest below.
    let newest = cx.debug_bounds("details-compare-newest").unwrap();
    let oldest = cx.debug_bounds("details-compare-oldest").unwrap();
    assert!(newest.top() < oldest.top());
    assert!(!drawn(cx, "details-message"));
    assert!(!drawn(cx, "details-avatar"));
    let heading = panel.read_with(cx, |p, _| {
        p.shown()
            .and_then(|s| s.comparison.as_ref())
            .map(|c| c.heading())
    });
    assert_eq!(heading.as_deref(), Some("Comparing 3 commits"));
}

#[gpui::test]
fn the_files_of_a_comparison_are_listed_as_a_commit_s(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    compare(&panel, cx, false);
    apply(&panel, cx, DetailsReply::Ends(ends(false)));
    apply(&panel, cx, DetailsReply::FilesFinal(files()));
    assert!(drawn(cx, "details-row-0"));
}

#[gpui::test]
fn identical_trees_say_no_differences(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    compare(&panel, cx, false);
    apply(&panel, cx, DetailsReply::NoDifferences);
    assert!(drawn(cx, "details-files-note"));
    assert!(drawn(cx, "details-compare-heading"));
}

#[gpui::test]
fn a_stash_end_with_untracked_files_has_a_note_under_the_heading(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    compare(&panel, cx, true);
    assert!(!drawn(cx, "details-compare-stash-note"));
    apply(&panel, cx, DetailsReply::Ends(ends(true)));
    assert!(drawn(cx, "details-compare-stash-note"));
}

#[gpui::test]
fn a_stash_end_without_untracked_files_has_no_note(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx);
    compare(&panel, cx, true);
    apply(&panel, cx, DetailsReply::Ends(ends(false)));
    assert!(!drawn(cx, "details-compare-stash-note"));
}
