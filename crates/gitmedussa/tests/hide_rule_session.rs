//! What a load shows while something is hidden (DES-0161, DES-0162), without a window: commits no
//! ref reaches, tags, a detached `HEAD` and stashes. The rule itself is tested in the core.

mod common;
#[path = "common/visual.rs"]
mod visual;

use common::*;
use gitmedussa::Session;
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitRows, CommitView, GitRef, HiddenRefs, LoadEvent,
    ObjectId, RefKind, check_layout,
};

/// Lines that meet at the root:
///
/// ```text
/// commit 0  feature
/// commit 1  main
/// commit 2  tag v1, a release line
/// commit 3  no ref
/// commit 4  root
/// ```
const LINES: &[&[u32]] = &[&[4], &[4], &[4], &[4], &[]];

fn tag(name: &str, target: u32) -> GitRef {
    GitRef {
        kind: RefKind::Tag,
        ..branch(name, target, false)
    }
}

fn feature() -> GitRef {
    branch("feature", 0, false)
}

fn refs() -> Vec<GitRef> {
    vec![feature(), branch("main", 1, true), tag("v1", 2)]
}

fn session_with(refs: Vec<GitRef>) -> Session {
    let (tx, mut session) = Session::injected();
    let mut events = history_from(LINES, false);
    events.push(LoadEvent::RefsKnown(refs));
    events.push(LoadEvent::Finished {
        total: LINES.len() as u32,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    session
}

fn shown_ids(session: &Session) -> Vec<ObjectId> {
    let rows = session.rows();
    (0..rows.row_count())
        .map(|k| rows.commit(k).unwrap().id)
        .collect()
}

fn ids(numbers: &[u32]) -> Vec<ObjectId> {
    numbers.iter().copied().map(oid).collect()
}

fn soloing(session: &Session, keep: &GitRef) -> HiddenRefs {
    let mut hidden = session.hidden().clone();
    assert!(hidden.solo_ref(session.refs(), keep));
    hidden
}

#[test]
fn a_commit_no_ref_reaches_is_shown_only_while_nothing_is_hidden() {
    let mut session = session_with(refs());
    assert_eq!(shown_ids(&session), ids(&[0, 1, 2, 3, 4]));
    let mut hidden = HiddenRefs::new();
    hidden.insert(&feature());
    assert!(session.set_hidden(hidden));
    assert_eq!(shown_ids(&session), ids(&[1, 2, 4]));
    assert!(session.is_commit_hidden(&oid(3)));
    check_layout(session.layout()).expect("the layout joins up");
    assert!(session.set_hidden(HiddenRefs::new()));
    assert_eq!(shown_ids(&session), ids(&[0, 1, 2, 3, 4]));
}

#[test]
fn a_hidden_tag_stays_hidden_in_the_load() {
    let mut session = session_with(refs());
    let mut hidden = HiddenRefs::new();
    hidden.hide(&tag("v1", 2));
    hidden.hide(&tag("gone", 2));
    assert!(session.set_hidden(hidden));
    assert_eq!(session.hidden().hidden_tags().collect::<Vec<_>>(), ["v1"]);
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]));
    // The tag is deleted: nothing is hidden any more.
    session.set_refs(vec![feature(), branch("main", 1, true)]);
    assert!(session.hidden().is_empty());
    assert_eq!(shown_ids(&session), ids(&[0, 1, 2, 3, 4]));
}

#[test]
fn refs_that_change_while_a_branch_is_soloed_keep_the_tags_off() {
    let mut session = session_with(refs());
    session.set_hidden(soloing(&session, &feature()));
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]));
    let epoch = session.shown_epoch();
    // A fetch brings a tag, on a line of its own.
    let mut more = refs();
    more.push(tag("v2", 3));
    session.set_refs(more);
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]));
    assert_eq!(session.shown_epoch(), epoch);
    // A tag on a shown commit: its label comes.
    let mut more = refs();
    more.push(tag("v3", 0));
    session.set_refs(more);
    let rows = session.rows();
    let names: Vec<_> = rows.labels(0).iter().map(|r| &r.name).collect();
    assert_eq!(names, ["feature", "v3"]);
}

#[test]
fn a_detached_head_stays_while_a_tag_is_soloed() {
    let mut refs = refs();
    refs[1].is_checked_out = false;
    refs.push(GitRef {
        kind: RefKind::Head,
        ..branch("HEAD", 3, false)
    });
    let mut session = session_with(refs);
    session.set_hidden(soloing(&session, &tag("v1", 2)));
    assert_eq!(shown_ids(&session), ids(&[2, 3, 4]));
}

/// The loader announces a stash right after the batch that holds its row: until then the row is
/// one that no ref reaches.
#[test]
fn a_stash_row_is_shown_once_the_stash_is_announced() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::RefsKnown(refs())).unwrap();
    session.drain_now();
    assert!(session.set_hidden(soloing(&session, &feature())));
    // Commit 2 is now a stash made on commit 3, which nothing else shown reaches.
    let lines: &[&[u32]] = &[&[4], &[4], &[3], &[4], &[]];
    let batch: Vec<LoadEvent<CommitBatch>> = history_from(lines, false);
    for event in batch {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]), "not known as one yet");
    let epoch = session.shown_epoch();
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(2, 3, 0, "WIP on main")]))
        .unwrap();
    session.drain_now();
    assert_eq!(
        session.shown_epoch(),
        epoch + 1,
        "the rows shown changed once"
    );
    assert_eq!(shown_ids(&session), ids(&[0, 1, 2, 3, 4]));
    assert_eq!(session.rows().labels(2).last().unwrap().name, "stash@{0}");
    check_layout(session.layout()).expect("the layout joins up");
}

/// As a rebuild does: the new load is given the hidden set before it knows anything, and its refs
/// come after its commits.
#[test]
fn a_solo_given_to_a_new_load_holds_when_its_refs_come_after_its_commits() {
    let before = {
        let mut session = session_with(refs());
        session.set_hidden(soloing(&session, &feature()));
        session.hidden().clone()
    };
    let (tx, mut session) = Session::injected();
    assert!(session.set_hidden(before.clone()));
    for event in history_from(LINES, false) {
        tx.unbounded_send(event).unwrap();
    }
    session.drain_now();
    assert_eq!(shown_ids(&session), ids(&[0, 1, 2, 3, 4]), "no refs yet");
    // The tag moved meanwhile and another was made: both are off.
    let mut later = vec![feature(), branch("main", 1, true)];
    later.extend([tag("v1", 3), tag("v2", 2)]);
    tx.unbounded_send(LoadEvent::RefsKnown(later)).unwrap();
    session.drain_now();
    assert_eq!(session.hidden(), &before);
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]));
    check_layout(session.layout()).expect("the layout joins up");
}

/// A change of the hidden set while the load runs that leaves the rows so far as they are still
/// decides the rows to come.
#[test]
fn a_change_that_moves_no_row_yet_decides_the_rows_that_come() {
    let mut builder = CommitBatchBuilder::new();
    let mut batch = |numbers: std::ops::Range<u32>| {
        for k in numbers {
            let parents: Vec<ObjectId> = ids(LINES[k as usize]);
            builder.push(CommitView {
                id: oid(k),
                parents: &parents,
                author_name: "Ada",
                author_email: "ada@example.org",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: "A commit",
            });
        }
        LoadEvent::Commits(builder.take_batch())
    };
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::RefsKnown(refs())).unwrap();
    tx.unbounded_send(batch(0..2)).unwrap();
    session.drain_now();
    // Main is hidden by hand, but it is HEAD: both rows stay. Then the feature is soloed: both
    // rows stay again, and the tag further down is off.
    let mut hidden = HiddenRefs::new();
    hidden.insert(&branch("main", 1, true));
    assert!(session.set_hidden(hidden));
    let epoch = session.shown_epoch();
    assert!(session.set_hidden(soloing(&session, &feature())));
    assert_eq!(session.shown_epoch(), epoch, "the same rows so far");
    tx.unbounded_send(batch(2..5)).unwrap();
    session.drain_now();
    assert_eq!(shown_ids(&session), ids(&[0, 1, 4]));
}
