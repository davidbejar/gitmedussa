//! The per-load struct without any window: events in, store and layout out.

mod common;
#[path = "common/visual.rs"]
mod visual;

use common::*;
use gitmedussa::{LoadStatus, Session};
use gitmedussa_core::{
    CommitBatchBuilder, CommitGraph, CommitRows, Error, GraphLayout, LoadEvent, check_layout,
};

#[test]
fn a_new_session_is_loading_and_empty() {
    let (_tx, session) = Session::injected();
    assert_eq!(session.status(), &LoadStatus::Loading);
    assert_eq!(session.store().row_count(), 0);
    assert!(session.info().is_none());
}

#[test]
fn draining_with_nothing_queued_changes_nothing() {
    let (_tx, mut session) = Session::injected();
    assert!(!session.drain_now());
}

#[test]
fn every_queued_batch_is_appended_and_pushed_in_one_drain() {
    let (tx, mut session) = Session::injected();
    for event in whole_load(10_000, 4096, true) {
        tx.unbounded_send(event).unwrap();
    }
    assert!(session.drain_now());
    assert_eq!(session.store().row_count(), 10_000);
    assert_eq!(session.layout().row_count(), 10_000);
    assert_eq!(session.status(), &LoadStatus::Finished { total: 10_000 });
    check_layout(session.layout()).expect("the layout joins up");
}

#[test]
fn store_and_layout_have_the_same_row_count_after_each_drain() {
    let (tx, mut session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    let total = 300;
    for (first, count) in [(0, 64), (64, 100), (164, 136)] {
        tx.unbounded_send(LoadEvent::Commits(chain_batch(
            &mut builder,
            first,
            count,
            total,
        )))
        .unwrap();
        assert!(session.drain_now());
        assert_eq!(session.store().row_count(), session.layout().row_count());
    }
    assert_eq!(session.layout().row_count(), 300);
}

#[test]
fn an_empty_batch_adds_nothing_and_does_not_break_the_drain() {
    let (tx, mut session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(builder.take_batch()))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 5, 5)))
        .unwrap();
    session.drain_now();
    assert_eq!(session.layout().row_count(), 5);
    assert_eq!(session.store().row_count(), 5);
}

#[test]
fn opened_is_kept_and_refs_label_the_rows() {
    let (tx, mut session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 5, 5)))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", 2, true)]))
        .unwrap();
    session.drain_now();
    let info = session.info().expect("opened");
    assert_eq!(info.commit_graph, CommitGraph::Missing);
    assert_eq!(session.store().labels(2).len(), 1);
    assert_eq!(session.store().labels(2)[0].name, "main");
    assert!(session.store().labels(1).is_empty());
}

#[test]
fn every_refs_event_bumps_the_refs_version_so_cached_labels_can_be_dropped() {
    let (tx, mut session) = Session::injected();
    assert_eq!(session.refs_version(), 0);
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", 0, true)]))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![])).unwrap();
    session.drain_now();
    assert_eq!(session.refs_version(), 2);
}

fn head_ref(n: u32) -> gitmedussa_core::GitRef {
    gitmedussa_core::GitRef {
        kind: gitmedussa_core::RefKind::Head,
        name: "HEAD".to_string(),
        target: oid(n),
        is_checked_out: false,
    }
}

#[test]
fn the_head_label_is_the_checked_out_branch() {
    let (tx, mut session) = Session::injected();
    assert_eq!(
        session.head_label(),
        None,
        "nothing is known before the refs"
    );
    tx.unbounded_send(LoadEvent::RefsKnown(vec![
        branch("develop", 1, false),
        branch("feature/x", 2, true),
    ]))
    .unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), Some("feature/x"));
}

#[test]
fn a_detached_head_is_labelled_with_its_short_id() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![
        branch("main", 1, false),
        head_ref(0x0123_4567),
    ]))
    .unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), Some("HEAD detached at 0123456"));
}

#[test]
fn refs_with_no_checked_out_branch_and_no_head_give_no_label() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", 1, false)]))
        .unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), None);
}

#[test]
fn a_later_refs_event_replaces_the_head_label() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", 1, true)]))
        .unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), Some("main"));
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("topic", 1, true)]))
        .unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), Some("topic"));
    tx.unbounded_send(LoadEvent::RefsKnown(vec![])).unwrap();
    session.drain_now();
    assert_eq!(session.head_label(), None);
}

#[test]
fn failed_ends_the_load_with_its_error() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::Failed(Error::GitNotFound))
        .unwrap();
    session.drain_now();
    assert_eq!(session.status(), &LoadStatus::Failed(Error::GitNotFound));
}

#[test]
fn a_closed_channel_without_a_final_event_is_a_failure() {
    let (tx, mut session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 3, 10)))
        .unwrap();
    drop(tx);
    assert!(session.drain_now());
    assert!(
        matches!(session.status(), LoadStatus::Failed(_)),
        "{:?}",
        session.status()
    );
    assert_eq!(
        session.store().row_count(),
        3,
        "rows received before stay valid"
    );
}

#[test]
fn a_closed_channel_after_finished_is_not_a_failure() {
    let (tx, mut session) = Session::injected();
    for event in whole_load(5, 5, true) {
        tx.unbounded_send(event).unwrap();
    }
    drop(tx);
    session.drain_now();
    assert_eq!(session.status(), &LoadStatus::Finished { total: 5 });
}

#[test]
fn a_load_we_stopped_ourselves_is_stopped_not_failed() {
    let (tx, mut session) = Session::injected();
    session.stop();
    drop(tx);
    session.drain_now();
    assert_eq!(session.status(), &LoadStatus::Stopped);
}

#[test]
fn events_after_the_final_one_are_ignored() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::Finished {
        total: 0,
        stashes_unresolved: false,
    })
    .unwrap();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 3, 3)))
        .unwrap();
    session.drain_now();
    assert_eq!(session.store().row_count(), 0);
}

#[test]
fn dropping_a_session_closes_its_channel_so_the_sink_learns_to_stop() {
    let (tx, session) = Session::injected();
    drop(session);
    assert!(
        tx.unbounded_send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false
        })
        .is_err()
    );
}

#[test]
fn a_real_small_repository_loads_through_the_session() {
    let dir = tempdir("session-real");
    let summary = gitmedussa_testrepo::make_small_repo(&dir, 300, 7).expect("a repository");
    let mut session = Session::start(&dir, gitmedussa_core::LoadOptions::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while *session.status() == LoadStatus::Loading {
        session.drain_now();
        assert!(
            std::time::Instant::now() < deadline,
            "the load did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        matches!(session.status(), LoadStatus::Finished { .. }),
        "{:?}",
        session.status()
    );
    assert_eq!(session.store().row_count(), summary.commits);
    assert_eq!(session.layout().row_count(), summary.commits);
    assert!(session.info().expect("opened").work_tree.is_some());
    check_layout(session.layout()).expect("the layout joins up");
}

#[test]
fn a_folder_that_is_not_a_repository_fails_the_session() {
    let dir = tempdir("session-not-a-repo");
    let mut session = Session::start(&dir, gitmedussa_core::LoadOptions::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while *session.status() == LoadStatus::Loading {
        session.drain_now();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        matches!(session.status(), LoadStatus::Failed(_)),
        "{:?}",
        session.status()
    );
}

#[test]
fn dropping_a_real_session_stops_its_loader() {
    let dir = tempdir("session-drop");
    gitmedussa_testrepo::make_small_repo(&dir, 300, 7).expect("a repository");
    let session = Session::start(&dir, gitmedussa_core::LoadOptions::default());
    drop(session); // must neither hang nor panic
}

fn tempdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gitmedussa-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Commits 0 (a stash on commit 2), 1 and 2 (main), as one batch.
fn stash_history() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[2], &[2], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![branch("main", 1, true)]));
    events
}

fn stash_label(session: &Session, row: u32) -> Option<String> {
    session
        .store()
        .labels(row)
        .iter()
        .find(|l| l.kind == gitmedussa_core::RefKind::Stash)
        .map(|l| l.name.clone())
}

#[test]
fn a_stash_row_carries_a_stash_label_whichever_event_comes_first() {
    for stashes_first in [true, false] {
        let (tx, mut session) = Session::injected();
        let mut events = stash_history();
        let known = LoadEvent::StashesKnown(vec![stash(0, 2, 0, "WIP on main: x")]);
        if stashes_first {
            events.insert(1, known);
        } else {
            events.push(known);
        }
        for event in events {
            tx.unbounded_send(event).unwrap();
        }
        assert!(session.drain_now());
        assert_eq!(stash_label(&session, 0).as_deref(), Some("stash@{0}"));
        assert_eq!(stash_label(&session, 1), None);
        // The branch label is still there.
        assert_eq!(session.store().labels(1)[0].name, "main");
        assert_eq!(session.stashes().len(), 1);
    }
}

#[test]
fn refs_sent_again_keep_the_stash_labels() {
    let (tx, mut session) = Session::injected();
    for event in stash_history() {
        tx.unbounded_send(event).unwrap();
    }
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(0, 2, 0, "On main: y")]))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![branch("main", 2, true)]))
        .unwrap();
    session.drain_now();
    assert_eq!(stash_label(&session, 0).as_deref(), Some("stash@{0}"));
    assert_eq!(session.store().labels(2)[0].name, "main");
}

#[test]
fn the_stash_list_arriving_counts_as_a_change_of_refs() {
    let (tx, mut session) = Session::injected();
    for event in stash_history() {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    let before = (session.refs_version(), session.stashes_version());
    assert!(session.stashes().is_empty());
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(0, 2, 0, "On main: y")]))
        .unwrap();
    assert!(session.drain_now());
    assert!(session.refs_version() > before.0, "labels must be redrawn");
    assert!(session.stashes_version() > before.1);
}

#[test]
fn a_stash_label_names_the_stashs_own_number() {
    let (tx, mut session) = Session::injected();
    // Rows 0 and 1 are stashes: stash@{0} on commit 3 and stash@{3} on commit 2.
    let mut events = history_from(&[&[3], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![
        stash(0, 3, 0, "WIP on main: newest"),
        stash(1, 2, 3, "On main: older"),
    ]));
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    assert_eq!(stash_label(&session, 0).as_deref(), Some("stash@{0}"));
    assert_eq!(stash_label(&session, 1).as_deref(), Some("stash@{3}"));
}
