//! A refresh's history load in a session: compared with the rows shown instead of filling a new
//! store, and turned into the new graph's load when it differs from its first batch.

mod common;
#[path = "common/visual.rs"]
mod visual;

use common::*;
use gitmedussa::{Checked, LoadStatus, Session};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, CommitRows, Error, GraphLayout, LoadEvent};

/// A session that has loaded the straight history `first..total`, with `main` on its top.
fn shown(first: u32, total: u32) -> Session {
    let (tx, mut s) = Session::injected();
    let mut b = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut b,
        first,
        total - first,
        total,
    )))
    .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", first, true)]))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: total - first,
        stashes_unresolved: false,
    })
    .unwrap();
    s.drain_now();
    s
}

/// Sends a whole load of `first..total`, cut every `cut` rows, with `refs` before the end.
fn send_load(
    tx: &futures::channel::mpsc::UnboundedSender<LoadEvent<gitmedussa_core::CommitBatch>>,
    first: u32,
    total: u32,
    cut: u32,
    refs: Vec<gitmedussa_core::GitRef>,
) {
    let mut b = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    let mut at = first;
    while at < total {
        let n = cut.min(total - at);
        tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, at, n, total)))
            .unwrap();
        at += n;
    }
    tx.unbounded_send(LoadEvent::RefsKnown(refs)).unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: total - first,
        stashes_unresolved: false,
    })
    .unwrap();
}

#[test]
fn the_same_history_gives_the_new_refs_and_keeps_no_rows() {
    let live = shown(0, 200);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    send_load(
        &tx,
        0,
        200,
        64,
        vec![branch("main", 0, true), branch("new", 5, false)],
    );
    match check.drain_check_now(live.store()) {
        Checked::Labels { refs, .. } => assert_eq!(refs.len(), 2),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        check.store().row_count(),
        0,
        "the compared rows are not kept"
    );
}

#[test]
fn nothing_ends_while_the_load_goes_on() {
    let live = shown(0, 200);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    let mut b = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 0, 64, 200)))
        .unwrap();
    assert!(matches!(
        check.drain_check_now(live.store()),
        Checked::Pending
    ));
}

#[test]
fn new_commits_on_top_turn_the_same_load_into_the_new_graph() {
    let live = shown(2, 200);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    send_load(&tx, 0, 200, 64, vec![branch("main", 0, true)]);
    assert!(matches!(
        check.drain_check_now(live.store()),
        Checked::Rebuild
    ));
    // It is an ordinary load now, with every row and the refs.
    check.drain_now();
    assert_eq!(check.store().row_count(), 200);
    assert_eq!(check.layout().row_count(), 200);
    assert_eq!(check.status(), &LoadStatus::Finished { total: 200 });
    assert_eq!(check.head_label(), Some("main"));
}

#[test]
fn a_difference_after_the_first_batch_asks_for_a_new_load_and_stops_this_one() {
    let live = shown(0, 200);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    // Longer: row 199 has a parent now.
    send_load(&tx, 0, 300, 64, vec![branch("main", 0, true)]);
    assert!(matches!(
        check.drain_check_now(live.store()),
        Checked::Restart
    ));
    assert!(!check.is_open());
}

#[test]
fn a_failed_load_is_reported_and_the_rows_shown_stay() {
    let live = shown(0, 50);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    let error = Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    };
    tx.unbounded_send(LoadEvent::Failed(error.clone())).unwrap();
    match check.drain_check_now(live.store()) {
        Checked::Failed(e) => assert_eq!(e, error),
        other => panic!("{other:?}"),
    }
    assert_eq!(live.store().row_count(), 50);
}

#[test]
fn a_load_that_ends_without_saying_so_is_a_failure() {
    let live = shown(0, 50);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    drop(tx);
    assert!(matches!(
        check.drain_check_now(live.store()),
        Checked::Failed(_)
    ));
}

#[test]
fn new_refs_can_be_put_on_the_rows_shown() {
    let mut live = shown(0, 50);
    let version = live.refs_version();
    live.set_refs(vec![branch("main", 0, true), branch("other", 3, false)]);
    assert_eq!(live.refs().len(), 2);
    assert_eq!(live.refs_version(), version + 1);
    assert_eq!(live.store().labels(3)[0].name, "other");
}

#[test]
fn a_stash_list_announced_before_the_rows_is_kept_in_the_new_graph() {
    let live = shown(2, 200);
    let (tx, mut check) = Session::injected();
    check.begin_check();
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(
        0,
        1,
        0,
        "WIP on main: top",
    )]))
    .unwrap();
    send_load(&tx, 0, 200, 64, vec![branch("main", 1, true)]);
    assert!(matches!(
        check.drain_check_now(live.store()),
        Checked::Rebuild
    ));
    check.drain_now();
    assert_eq!(check.stashes().len(), 1);
    assert!(
        check
            .store()
            .labels(0)
            .iter()
            .any(|l| l.kind == gitmedussa_core::RefKind::Stash)
    );
}
