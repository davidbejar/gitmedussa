//! The bands of the blame gutter take the colour of the commit's lane in the graph: the lane the
//! graph draws the commit's row in, followed through hiding, showing and a graph that loads late.
//! A commit with no lane (not loaded, hidden, unreachable) gets the neutral grey band.

mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{GraphView, ViewKind};
use gitmedussa_core::{CommitBatch, GitRef, LoadEvent};
use gpui::Entity;

/// The lane colours of the graph, by colour index.
const PALETTE: [u32; 8] = [
    0x2bc4e0, 0x4c8dff, 0xa56bff, 0xf062b5, 0xff5d5d, 0xff9a3d, 0xf2c94c, 0x4cd964,
];
/// The band of a commit without a lane.
const GREY: u32 = 0x9aa3b2;

/// A feature branch beside main:
/// commit 0 feature, commit 1 main, commit 2 the feature's first commit, 3 base, 4 root.
const FORK: &[&[u32]] = &[&[2], &[3], &[3], &[4], &[]];

fn feature() -> GitRef {
    branch("feature", 0, false)
}

fn fork_events() -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(FORK, false);
    events.push(LoadEvent::RefsKnown(vec![
        feature(),
        branch("main", 1, true),
    ]));
    events.push(LoadEvent::Finished {
        total: 5,
        stashes_unresolved: false,
    });
    events
}

/// The screen on the fork's graph, the File side shown, 15 lines blamed: lines 0 to 4 on commit 0,
/// 5 to 9 on commit 1, 10 to 14 on commit 99, which the graph does not have.
fn blamed(
    cx: &mut gpui::TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Fv, &mut VisualTestContext) {
    let (rig, cx) = open_with(cx, events);
    let history_calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 2, ViewKind::File);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    send_log(&history_calls, cx, HistoryMessage::Rows(rows(2, 3)));
    let fv = Fv {
        rig,
        history,
        view,
        history_calls,
        files,
    };
    fv.view.update(cx, |v, cx| {
        v.record_painted(true);
        cx.notify()
    });
    answer(&fv.files, cx, numbered_text(15));
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(0, "Ada", "a.rs", &[(0, 5)]));
    send_blame(&fv.files, cx, feed.commit(1, "Bob", "a.rs", &[(5, 5)]));
    send_blame(&fv.files, cx, feed.commit(99, "Cy", "a.rs", &[(10, 5)]));
    (fv, cx)
}

/// The bands of lines 0, 5 and 10, as the last frame drew them.
fn bands(fv: &Fv, cx: &mut VisualTestContext) -> [Option<u32>; 3] {
    fv.view.read_with(cx, |v, _| {
        let at = |line: u32| {
            v.painted()
                .iter()
                .find(|l| l.line == line)
                .and_then(|l| l.band)
        };
        [at(0), at(5), at(10)]
    })
}

/// The colour the graph gives commit `n`'s row.
fn lane_of(graph: &Entity<GraphView>, cx: &mut VisualTestContext, row: u32) -> u32 {
    let colour = graph.update(cx, |g, _| g.commit_summary(row).expect("a row").lane_color);
    PALETTE[usize::from(colour) % PALETTE.len()]
}

#[gpui::test]
fn a_band_has_the_colour_of_its_commits_lane_and_a_commit_without_a_lane_is_grey(
    cx: &mut gpui::TestAppContext,
) {
    let (fv, cx) = blamed(cx, fork_events());
    let graph = fv.rig.graph.clone();
    let (feature_lane, main_lane) = (lane_of(&graph, cx, 0), lane_of(&graph, cx, 1));
    assert_ne!(feature_lane, main_lane, "two lanes, two colours");
    assert_eq!(
        bands(&fv, cx),
        [Some(feature_lane), Some(main_lane), Some(GREY)]
    );
}

#[gpui::test]
fn hiding_a_branch_greys_its_commits_and_showing_it_again_brings_the_colour_back(
    cx: &mut gpui::TestAppContext,
) {
    let (fv, cx) = blamed(cx, fork_events());
    let graph = fv.rig.graph.clone();
    let (feature_lane, main_lane) = (lane_of(&graph, cx, 0), lane_of(&graph, cx, 1));
    graph.update(cx, |g, cx| g.hide(&feature(), cx));
    cx.run_until_parked();
    let [first, second, _] = bands(&fv, cx);
    assert_eq!(first, Some(GREY), "commit 0 left the graph");
    assert_eq!(
        second,
        Some(lane_of(&graph, cx, 0)),
        "main's lane as the graph shows it now"
    );
    graph.update(cx, |g, cx| g.unhide(&feature(), cx));
    cx.run_until_parked();
    assert_eq!(
        bands(&fv, cx),
        [Some(feature_lane), Some(main_lane), Some(GREY)]
    );
}

#[gpui::test]
fn bands_are_grey_while_the_graph_loads_and_take_their_colour_when_the_commits_arrive(
    cx: &mut gpui::TestAppContext,
) {
    // The graph is open but has no commit yet.
    let opened = vec![fork_events().remove(0)];
    let (fv, cx) = blamed(cx, opened);
    assert_eq!(bands(&fv, cx), [Some(GREY), Some(GREY), Some(GREY)]);
    for event in fork_events().into_iter().skip(1) {
        fv.rig.loads.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    let graph = fv.rig.graph.clone();
    let (feature_lane, main_lane) = (lane_of(&graph, cx, 0), lane_of(&graph, cx, 1));
    assert_eq!(
        bands(&fv, cx),
        [Some(feature_lane), Some(main_lane), Some(GREY)]
    );
}

#[gpui::test]
fn results_that_arrive_ask_only_for_their_new_commits_and_a_graph_change_asks_for_all(
    cx: &mut gpui::TestAppContext,
) {
    let (fv, cx) = blamed(cx, fork_events());
    let asked: std::rc::Rc<std::cell::RefCell<Vec<usize>>> = Default::default();
    let log = std::rc::Rc::clone(&asked);
    fv.view.update(cx, |v, cx| {
        v.set_lane_lookup(
            Some(std::rc::Rc::new(move |wanted, _| {
                log.borrow_mut().push(wanted.len());
                Default::default()
            })),
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(
        *asked.borrow(),
        [3],
        "a new lookup asks for every blamed commit"
    );
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(2, "Dee", "a.rs", &[(0, 1)]));
    assert_eq!(*asked.borrow(), [3, 1], "only the commit that arrived");
    fv.view.update(cx, |v, cx| v.graph_changed(cx));
    cx.run_until_parked();
    assert_eq!(
        *asked.borrow(),
        [3, 1, 4],
        "after a graph change, all of them again"
    );
    cx.run_until_parked();
    assert_eq!(asked.borrow().len(), 3, "nothing changed: nothing asked");
}

/// A straight history of 15 commits, still loading: the first 5 are in, no `Finished` yet. The
/// builder serves the whole load.
fn loading() -> (
    gitmedussa_core::CommitBatchBuilder,
    Vec<LoadEvent<CommitBatch>>,
) {
    let mut builder = gitmedussa_core::CommitBatchBuilder::new();
    let events = vec![
        LoadEvent::Opened(info(false, gitmedussa_core::CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 5, 15)),
        LoadEvent::RefsKnown(vec![branch("main", 0, true)]),
    ];
    (builder, events)
}

/// Sends commits `first..first + count` of the 15 to the loading graph.
fn more_commits(
    fv: &Fv,
    cx: &mut VisualTestContext,
    builder: &mut gitmedussa_core::CommitBatchBuilder,
    first: u32,
    count: u32,
) {
    let batch = chain_batch(builder, first, count, 15);
    fv.rig
        .loads
        .unbounded_send(LoadEvent::Commits(batch))
        .unwrap();
    cx.run_until_parked();
    let rows = fv.rig.graph.read_with(cx, |g, _| g.row_count());
    assert_eq!(rows, first + count, "the rows were loaded");
}

type Asked = std::rc::Rc<std::cell::RefCell<Vec<usize>>>;

/// Replaces the lookup by one that counts what it is asked and answers `answer` for all of it.
fn counting(fv: &Fv, cx: &mut VisualTestContext, answer: Option<u32>) -> Asked {
    let asked: Asked = Default::default();
    let log = std::rc::Rc::clone(&asked);
    fv.view.update(cx, |v, cx| {
        v.set_lane_lookup(
            Some(std::rc::Rc::new(move |wanted, _| {
                log.borrow_mut().push(wanted.len());
                answer
                    .map(|colour| wanted.iter().map(|id| (*id, colour)).collect())
                    .unwrap_or_default()
            })),
            cx,
        )
    });
    cx.run_until_parked();
    asked
}

#[gpui::test]
fn rows_that_load_cost_nothing_when_every_band_has_its_lane(cx: &mut gpui::TestAppContext) {
    let (mut builder, events) = loading();
    let (fv, cx) = blamed(cx, events);
    let asked = counting(&fv, cx, Some(0x112233));
    assert_eq!(*asked.borrow(), [3]);
    more_commits(&fv, cx, &mut builder, 5, 5);
    more_commits(&fv, cx, &mut builder, 10, 5);
    assert_eq!(
        *asked.borrow(),
        [3],
        "an appended row cannot change the lane of a row above it"
    );
}

#[gpui::test]
fn while_the_graph_loads_commits_without_a_lane_are_asked_again_rarely_and_once_it_is_done(
    cx: &mut gpui::TestAppContext,
) {
    let (mut builder, events) = loading();
    let (fv, cx) = blamed(cx, events);
    let asked = counting(&fv, cx, None);
    assert_eq!(*asked.borrow(), [3]);
    more_commits(&fv, cx, &mut builder, 5, 5);
    more_commits(&fv, cx, &mut builder, 10, 5);
    assert_eq!(
        *asked.borrow(),
        [3],
        "a few rows: not worth a scan of the table"
    );
    fv.rig
        .loads
        .unbounded_send(LoadEvent::Finished {
            total: 15,
            stashes_unresolved: false,
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [3, 3], "the load is done: one more try");
}

#[gpui::test]
fn a_replaced_graph_asks_for_every_commit_again(cx: &mut gpui::TestAppContext) {
    let (fv, cx) = blamed(cx, fork_events());
    let asked = counting(&fv, cx, Some(0x112233));
    let graph = fv.rig.graph.clone();
    let (tx, session) = gitmedussa::Session::injected();
    for event in fork_events() {
        tx.unbounded_send(event).unwrap();
    }
    graph.update(cx, |g, cx| g.rebuild(session, cx));
    cx.run_until_parked();
    assert_eq!(asked.borrow().first(), Some(&3));
    assert!(asked.borrow().len() >= 2, "{:?}", asked.borrow());
}

/// The cost of the lookup at the benchmark's scale: 100,000 commits, 2,040 of them blamed.
/// Run by hand: `cargo test -p gitmedussa --release --test file_view_lanes -- --ignored --nocapture`.
#[gpui::test]
#[ignore = "timing, run by hand"]
fn the_lookup_of_two_thousand_commits_in_a_hundred_thousand_costs_a_few_milliseconds(
    cx: &mut gpui::TestAppContext,
) {
    let (rig, cx) = open_with(cx, chain(100_000, 100_000));
    let wanted: gitmedussa_core::IdSet = (0..2_040).map(|n| oid(n * 49)).collect();
    let started = std::time::Instant::now();
    let found = rig
        .graph
        .update(cx, |graph, _| graph.lane_colours_of(&wanted));
    let spent = started.elapsed();
    println!(
        "lane colours of {} commits in 100,000 rows: {spent:?}",
        found.len()
    );
    assert_eq!(found.len(), wanted.len());
}

#[gpui::test]
fn a_rebuilt_graph_recolours_the_bands_to_what_it_shows_now(cx: &mut gpui::TestAppContext) {
    let (fv, cx) = blamed(cx, fork_events());
    let graph = fv.rig.graph.clone();
    let main_before = lane_of(&graph, cx, 1);
    // The refresh finds a straight history: commits 0 and 1 are now on one lane.
    let (tx, session) = gitmedussa::Session::injected();
    let mut events = history_from(&[&[1], &[2], &[]], false);
    events.push(LoadEvent::RefsKnown(vec![branch("main", 0, true)]));
    events.push(LoadEvent::Finished {
        total: 3,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    graph.update(cx, |g, cx| g.rebuild(session, cx));
    cx.run_until_parked();
    let (first, second) = (lane_of(&graph, cx, 0), lane_of(&graph, cx, 1));
    assert_eq!(first, second, "one lane now");
    assert_ne!(second, main_before, "the old colour of commit 1 is gone");
    assert_eq!(bands(&fv, cx), [Some(first), Some(second), Some(GREY)]);
}
