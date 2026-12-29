//! A selection of several commits in the main window asks the details worker for one comparison,
//! from the oldest selected commit to the newest (DES-0137), and the details panel takes its
//! replies by generation. The worker is the hand of the diff wiring tests.

#[path = "common/visual.rs"]
mod visual;
#[path = "diff_wiring_common/mod.rs"]
mod worker;

use crate::visual::VisualTestContext;
use gitmedussa_core::{CompareEnds, CompareRequest, DetailsReply, Error};
use gpui::{Modifiers, TestAppContext};
use worker::*;

fn click_with(cx: &mut VisualTestContext, selector: &'static str, modifiers: Modifiers) {
    let at = cx.debug_bounds(selector).expect("drawn").center();
    cx.simulate_click(at, modifiers);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    click_with(cx, selector, Modifiers::none());
}

fn cmd_click(cx: &mut VisualTestContext, selector: &'static str) {
    let m = cx.update(|_, cx| Modifiers::secondary_key(cx));
    click_with(cx, selector, m);
}

fn compares(rig: &Rig) -> Vec<(u64, CompareRequest)> {
    rig.log().compares.borrow().clone()
}

/// The comparison the panel shows: the count, the oldest end's id and the newest end's id.
fn shown_comparison(
    rig: &Rig,
    cx: &mut VisualTestContext,
) -> Option<(u32, gitmedussa_core::ObjectId, gitmedussa_core::ObjectId)> {
    rig.panel.read_with(cx, |p, _| {
        let shown = p.shown()?;
        let c = shown.comparison.as_ref()?;
        Some((c.count, c.oldest.id, shown.summary.id))
    })
}

fn ends() -> Box<CompareEnds> {
    let failed = || {
        Err(Error::git_failed(
            "git cat-file",
            Some(128),
            "fatal: bad object",
        ))
    };
    Box::new(CompareEnds {
        oldest: failed(),
        newest: failed(),
    })
}

#[gpui::test]
fn two_selected_commits_ask_for_one_comparison_from_the_lower_row_to_the_higher(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let asked = compares(&rig);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].1,
        CompareRequest {
            oldest: oid(5),
            newest: oid(2),
        }
    );
    assert_eq!(shown_comparison(&rig, cx), Some((2, oid(5), oid(2))));
    assert!(
        cx.debug_bounds("right-panel-strip").is_none(),
        "the panel is open"
    );
}

#[gpui::test]
fn a_commit_added_between_the_ends_changes_the_count_and_asks_nothing_again(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    cmd_click(cx, "graph-row-3");
    assert_eq!(compares(&rig).len(), 1);
    assert_eq!(shown_comparison(&rig, cx), Some((3, oid(5), oid(2))));
    // A new end asks again.
    cmd_click(cx, "graph-row-7");
    assert_eq!(compares(&rig).len(), 2);
    assert_eq!(shown_comparison(&rig, cx), Some((4, oid(7), oid(2))));
}

#[gpui::test]
fn the_replies_of_an_earlier_comparison_are_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    assert_eq!(
        compares(&rig).len(),
        1,
        "the first comparison was asked for"
    );
    let (first, _) = compares(&rig)[0];
    cmd_click(cx, "graph-row-7");
    let (second, _) = compares(&rig)[1];
    rig.details_reply(cx, first, DetailsReply::NoDifferences);
    assert!(cx.debug_bounds("details-files-note").is_none());
    rig.details_reply(cx, second, DetailsReply::Ends(ends()));
    rig.details_reply(cx, second, DetailsReply::NoDifferences);
    let files = rig.panel.read_with(cx, |p, _| {
        matches!(
            p.shown().map(|s| &s.files),
            Some(gitmedussa::Files::NoDifferences)
        )
    });
    assert!(files);
}

#[gpui::test]
fn back_to_one_commit_asks_for_its_details_as_before(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let commits_before = rig.log().commits.borrow().len();
    cmd_click(cx, "graph-row-5");
    let commits = rig.log().commits.borrow().clone();
    assert_eq!(commits.len(), commits_before + 1);
    assert_eq!(
        commits
            .last()
            .and_then(|(_, r)| r.as_ref())
            .map(|r| r.commit),
        Some(oid(2))
    );
    assert_eq!(shown_comparison(&rig, cx), None);
}

#[gpui::test]
fn a_file_of_a_comparison_opens_at_the_newest_end_compared_with_the_oldest(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let (generation, _) = compares(&rig)[0];
    let selected = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = selected.clone();
    cx.update(|_, cx| {
        cx.subscribe(&rig.panel, move |_, e: &gitmedussa::FileSelected, _| {
            seen.borrow_mut().push((e.commit, e.first_parent));
        })
        .detach();
    });
    rig.details_reply(cx, generation, DetailsReply::Ends(ends()));
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    click(cx, "details-row-0");
    assert_eq!(selected.borrow().clone(), vec![(oid(2), Some(oid(5)))]);
    assert_eq!(rig.log().last_file().1.commit, oid(2));
}

#[gpui::test]
fn every_selected_commit_is_washed_in_the_one_column_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let (generation, _) = compares(&rig)[0];
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
    assert!(rig.has_diff(cx));
    assert!(cx.debug_bounds("narrow-row-2-selected").is_some());
    assert!(cx.debug_bounds("narrow-row-5-selected").is_some());
    assert!(cx.debug_bounds("narrow-row-3-selected").is_none());
}

#[gpui::test]
fn the_one_column_graph_asks_for_the_comparison_from_the_lower_row_to_the_higher(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    // A diff open puts the graph in its one column.
    click(cx, "graph-row-2");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .expect("a commit is shown");
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
    assert!(drawn(cx, "graph-narrow"), "the one-column graph is shown");
    cmd_click(cx, "narrow-row-7");
    assert_eq!(
        compares(&rig).last().map(|(_, r)| *r),
        Some(CompareRequest {
            oldest: oid(7),
            newest: oid(2),
        })
    );
    // An end above the newest moves the newest end, wherever it is clicked from.
    cmd_click(cx, "narrow-row-0");
    assert_eq!(
        compares(&rig).last().map(|(_, r)| *r),
        Some(CompareRequest {
            oldest: oid(7),
            newest: oid(0),
        })
    );
}

/// Twelve commits: `main` is the even ones and every one from 6 on, `feature` the odd commits
/// 1, 3 and 5, forking from commit 6. Hiding `feature` leaves main's commits 0, 2, 4 at rows 0,
/// 1, 2 and commit `k >= 6` at row `k - 3`. A work tree, so the uncommitted row is shown too.
fn forked() -> Vec<gitmedussa_core::LoadEvent<gitmedussa_core::CommitBatch>> {
    use gitmedussa_core::{CommitBatchBuilder, CommitGraph, CommitView, LoadEvent};
    const TOTAL: u32 = 12;
    let feature = |k: u32| k % 2 == 1 && k < 6;
    let mut b = CommitBatchBuilder::new();
    for k in 0..TOTAL {
        let parent = match k {
            k if k + 1 >= TOTAL => None,
            k if feature(k) => Some((k + 2).min(6)),
            k if feature(k + 1) => Some(k + 2),
            k => Some(k + 1),
        };
        let parents: Vec<_> = parent.map(oid).into_iter().collect();
        let subject = format!("Commit number {k}");
        b.push(CommitView {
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
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(b.take_batch()),
        LoadEvent::RefsKnown(vec![branch("main", 0, true), branch("feature", 1, false)]),
        LoadEvent::Finished {
            total: TOTAL,
            stashes_unresolved: false,
        },
    ]
}

#[gpui::test]
fn with_a_branch_hidden_the_ends_are_the_commits_of_the_rows_shown(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, forked());
    assert!(drawn(cx, "wip-row"), "the uncommitted row shifts the list");
    let hidden = rig
        .graph
        .update(cx, |g, cx| g.hide(&branch("feature", 1, false), cx));
    assert!(hidden);
    cx.run_until_parked();
    // Shown rows 1 and 4 are commits 2 and 7.
    click(cx, "graph-row-1");
    cmd_click(cx, "graph-row-4");
    assert_eq!(
        compares(&rig).last().map(|(_, r)| *r),
        Some(CompareRequest {
            oldest: oid(7),
            newest: oid(2),
        })
    );
    assert_eq!(shown_comparison(&rig, cx), Some((2, oid(7), oid(2))));
}

#[gpui::test]
fn a_file_of_a_comparison_is_read_from_the_blobs_its_list_gives(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let (generation, _) = compares(&rig)[0];
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    // The modified file: the oldest end's blob, then the newest end's.
    click(cx, "details-row-0");
    let request = rig.log().last_file().1;
    assert_eq!(
        (request.old_blob, request.new_blob),
        (Some(blob('1')), Some(blob('2')))
    );
    // The added file: nothing on the old side.
    click(cx, "details-row-1");
    let request = rig.log().last_file().1;
    assert_eq!(
        (request.old_blob, request.new_blob),
        (None, Some(blob('3')))
    );
}

#[gpui::test]
fn with_the_labels_column_open_every_selected_row_is_washed_across_the_whole_width(
    cx: &mut TestAppContext,
) {
    use gpui::{point, px, MouseButton};
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .expect("a commit is shown");
    rig.details_reply(cx, generation, DetailsReply::FilesFinal(files(true)));
    click(cx, "details-row-0");
    rig.answer(cx, text("a\nb\n", "a\nB\n"));
    // The edge of the one-column graph dragged 200 px to the right: a labels column opens.
    let narrow = cx
        .debug_bounds("graph-narrow")
        .expect("the one-column graph");
    let edge = cx.debug_bounds("graph-narrow-edge").expect("its edge");
    let from = point(edge.center().x, edge.center().y);
    let to = point(narrow.left() + px(200.), from.y);
    let none = Modifiers::none();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    cx.run_until_parked();
    let narrow = cx
        .debug_bounds("graph-narrow")
        .expect("the one-column graph");
    assert!(
        narrow.size.width > px(150.),
        "the graph is wider: {narrow:?}"
    );
    cmd_click(cx, "narrow-row-5");
    for selected in ["narrow-row-2-selected", "narrow-row-5-selected"] {
        let wash = cx.debug_bounds(selected).expect("washed");
        let row = cx
            .debug_bounds(if selected.contains("-2-") {
                "narrow-row-2"
            } else {
                "narrow-row-5"
            })
            .expect("the row");
        assert_eq!(
            (wash.left(), wash.size.width),
            (row.left(), row.size.width),
            "{selected} covers its row, labels column included"
        );
        assert!(wash.size.width > px(150.), "{selected}: {wash:?}");
    }
    assert!(cx.debug_bounds("narrow-row-3-selected").is_none());
}

#[gpui::test]
fn a_comparisons_late_answer_changes_nothing_once_one_commit_is_selected_again(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let (compared, _) = compares(&rig)[0];
    click(cx, "graph-row-3");
    rig.details_reply(cx, compared, DetailsReply::Ends(ends()));
    rig.details_reply(cx, compared, DetailsReply::NoDifferences);
    rig.details_reply(cx, compared, DetailsReply::FilesFinal(files(true)));
    let (id, comparison, loading) = rig.panel.read_with(cx, |p, _| {
        let shown = p.shown().expect("a commit is shown");
        (
            shown.summary.id,
            shown.comparison.is_some(),
            matches!(shown.files, gitmedussa::Files::Loading),
        )
    });
    assert_eq!(id, oid(3));
    assert!(!comparison);
    assert!(loading, "the commit's own list is still awaited");
}

#[gpui::test]
fn the_same_ends_with_another_count_before_the_first_answer_keep_waiting_for_that_answer(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    click(cx, "graph-row-2");
    cmd_click(cx, "graph-row-5");
    let (first, _) = compares(&rig)[0];
    cmd_click(cx, "graph-row-4");
    assert_eq!(compares(&rig).len(), 1, "nothing asked again");
    rig.details_reply(cx, first, DetailsReply::NoDifferences);
    let (count, none) = rig.panel.read_with(cx, |p, _| {
        let shown = p.shown().expect("a comparison is shown");
        (
            shown.comparison.as_ref().map(|c| c.count),
            matches!(shown.files, gitmedussa::Files::NoDifferences),
        )
    });
    assert_eq!(count, Some(3));
    assert!(none, "the first answer is the one shown");
}

#[gpui::test]
fn a_comparison_shows_no_label_chips(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, forked());
    // Commit 0 carries `main`: its chips are shown.
    click(cx, "graph-row-0");
    assert!(drawn(cx, "details-labels"), "one commit shows its chips");
    // With commit 1 (`feature`) added, the panel compares two commits: no chips, of either end.
    cmd_click(cx, "graph-row-1");
    assert!(shown_comparison(&rig, cx).is_some());
    assert!(!drawn(cx, "details-labels"));
    assert!(rig.panel.read_with(cx, |p, _| p.labels().is_empty()));
}
