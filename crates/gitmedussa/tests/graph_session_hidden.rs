//! Hidden branches in one load, without a window: the rows shown, their own lane layout, refs
//! that come late or change, and commits that arrive after the branches were hidden.

mod common;
#[path = "common/visual.rs"]
mod visual;

use common::*;
use gitmedussa::Session;
use gitmedussa_core::{
    check_layout, CommitBatch, CommitBatchBuilder, CommitRows, CommitView, GitRef, GraphLayout,
    HiddenRefs, LoadEvent, ObjectId,
};

/// A feature branch beside main:
///
/// ```text
/// commit 0  feature
/// commit 1  main (checked out)
/// commit 2  the feature's first commit
/// commit 3  base
/// commit 4  root
/// ```
const FORK: &[&[u32]] = &[&[2], &[3], &[3], &[4], &[]];

fn feature() -> GitRef {
    branch("feature", 0, false)
}

fn fork_refs() -> Vec<GitRef> {
    vec![feature(), branch("main", 1, true)]
}

fn hiding(refs: &[GitRef]) -> HiddenRefs {
    let mut hidden = HiddenRefs::new();
    for r in refs {
        hidden.insert(r);
    }
    hidden
}

fn session_with(events: Vec<LoadEvent<CommitBatch>>) -> Session {
    let (tx, mut session) = Session::injected();
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    session
}

fn fork_session() -> Session {
    let mut events = history_from(FORK, false);
    events.push(LoadEvent::RefsKnown(fork_refs()));
    events.push(LoadEvent::Finished {
        total: 5,
        stashes_unresolved: false,
    });
    session_with(events)
}

fn shown_ids(session: &Session) -> Vec<ObjectId> {
    let rows = session.rows();
    (0..rows.row_count())
        .map(|k| rows.commit(k).unwrap().id)
        .collect()
}

#[test]
fn hiding_a_branch_shows_the_rows_left_and_lays_them_out_alone() {
    let mut session = fork_session();
    let epoch = session.shown_epoch();
    let version = session.hidden_version();
    assert!(session.set_hidden(hiding(&[feature()])));
    assert_ne!(session.shown_epoch(), epoch);
    assert_ne!(session.hidden_version(), version);
    assert_eq!(session.hidden().len(), 1);
    assert_eq!(shown_ids(&session), [oid(1), oid(3), oid(4)]);
    assert_eq!(session.store().row_count(), 5, "the store stays whole");
    assert_eq!(session.layout().row_count(), 3);
    assert_eq!(
        session.max_width(),
        1,
        "no lane is left where the feature was"
    );
    check_layout(session.layout()).expect("the layout of the shown rows joins up");
    let (rows, layout) = session.parts();
    assert_eq!(rows.row_count(), layout.row_count());
    assert!(!session.is_commit_visible(&oid(0)));
    assert!(session.is_commit_hidden(&oid(0)));
    assert!(session.is_commit_visible(&oid(3)));
    assert!(!session.is_commit_hidden(&oid(3)));
    assert!(!session.is_commit_visible(&oid(9)), "not loaded");
    assert!(!session.is_commit_hidden(&oid(9)), "not loaded");

    assert!(
        !session.set_hidden(hiding(&[feature()])),
        "the same set again"
    );
    let epoch = session.shown_epoch();
    assert!(session.set_hidden(HiddenRefs::new()));
    assert_ne!(session.shown_epoch(), epoch);
    assert_eq!(session.rows().row_count(), 5);
    assert_eq!(session.layout().row_count(), 5);
    assert_eq!(session.max_width(), 2);
    assert!(session.is_commit_visible(&oid(0)));
}

#[test]
fn branches_hidden_before_the_refs_are_known_are_hidden_when_they_come() {
    let (tx, mut session) = Session::injected();
    for event in history_from(FORK, false) {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    assert!(session.set_hidden(hiding(&[feature()])));
    assert_eq!(session.rows().row_count(), 5, "nothing to go by yet");
    let epoch = session.shown_epoch();
    tx.unbounded_send(LoadEvent::RefsKnown(fork_refs()))
        .unwrap();
    session.drain_now();
    assert_eq!(shown_ids(&session), [oid(1), oid(3), oid(4)]);
    assert_ne!(session.shown_epoch(), epoch);
    assert_eq!(session.layout().row_count(), 3);
}

/// A batch of the commits `numbers` of `FORK`.
fn fork_batch(builder: &mut CommitBatchBuilder, numbers: std::ops::Range<u32>) -> CommitBatch {
    for k in numbers {
        let parents: Vec<ObjectId> = FORK[k as usize].iter().map(|&p| oid(p)).collect();
        builder.push(CommitView {
            id: oid(k),
            parents: &parents,
            author_name: "Ada",
            author_email: "ada@example.org",
            author_time: 1_700_000_000 - i64::from(k),
            author_utc_offset_minutes: 0,
            subject: "A commit",
        });
    }
    builder.take_batch()
}

#[test]
fn commits_that_arrive_after_the_hiding_are_shown_or_hidden_as_they_come() {
    let (tx, mut session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::RefsKnown(fork_refs()))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(fork_batch(&mut builder, 0..2)))
        .unwrap();
    session.drain_now();
    session.set_hidden(hiding(&[feature()]));
    assert_eq!(shown_ids(&session), [oid(1)]);
    let epoch = session.shown_epoch();
    tx.unbounded_send(LoadEvent::Commits(fork_batch(&mut builder, 2..5)))
        .unwrap();
    session.drain_now();
    assert_eq!(shown_ids(&session), [oid(1), oid(3), oid(4)]);
    assert_eq!(
        session.shown_epoch(),
        epoch,
        "appended rows keep the rows before"
    );
    assert_eq!(session.layout().row_count(), 3);
    check_layout(session.layout()).expect("the layout joins up");
}

#[test]
fn a_hidden_branch_that_was_deleted_drops_out_of_the_set() {
    let mut session = fork_session();
    // A branch that is not among the refs is not kept.
    assert!(session.set_hidden(hiding(&[feature(), branch("gone", 3, false)])));
    assert_eq!(session.hidden().len(), 1);
    let version = session.hidden_version();
    session.set_refs(vec![branch("main", 1, true)]);
    assert!(session.hidden().is_empty());
    assert_ne!(session.hidden_version(), version);
    assert_eq!(session.rows().row_count(), 5, "nothing hidden any more");
    assert_eq!(session.layout().row_count(), 5);
}

#[test]
fn refs_that_move_while_a_branch_is_hidden_move_the_shown_rows() {
    let mut session = fork_session();
    session.set_hidden(hiding(&[feature()]));
    let epoch = session.shown_epoch();
    // A tag now keeps the feature's first commit.
    let mut refs = fork_refs();
    refs.push(GitRef {
        kind: gitmedussa_core::RefKind::Tag,
        name: "v1".into(),
        target: oid(2),
        is_checked_out: false,
    });
    session.set_refs(refs);
    assert_eq!(shown_ids(&session), [oid(1), oid(2), oid(3), oid(4)]);
    assert_ne!(session.shown_epoch(), epoch);
    assert_eq!(session.hidden().len(), 1);
}

#[test]
fn refs_that_leave_the_shown_rows_as_they_are_keep_them() {
    let mut session = fork_session();
    session.set_hidden(hiding(&[feature()]));
    let epoch = session.shown_epoch();
    // A tag on a shown commit, the base: the rows stay, a label comes.
    let mut refs = fork_refs();
    refs.push(GitRef {
        kind: gitmedussa_core::RefKind::Tag,
        name: "v1".into(),
        target: oid(3),
        is_checked_out: false,
    });
    session.set_refs(refs);
    assert_eq!(shown_ids(&session), [oid(1), oid(3), oid(4)]);
    assert_eq!(session.shown_epoch(), epoch);
    assert_eq!(session.rows().labels(1)[0].name, "v1");
}

#[test]
fn labels_of_hidden_branches_are_not_on_the_rows() {
    let mut session = fork_session();
    session.set_hidden(hiding(&[branch("main", 1, true)]));
    assert_eq!(session.rows().row_count(), 5, "main is HEAD: nothing goes");
    assert!(session.rows().labels(1).is_empty());
    assert_eq!(session.rows().labels(0)[0].name, "feature");
    assert_eq!(
        session.store().labels(1)[0].name,
        "main",
        "the store keeps them"
    );
    assert_eq!(
        session.refs().len(),
        2,
        "the left panel still has every ref"
    );
}
