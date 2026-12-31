//! A measurement, not a test: what a late or longer `StashesKnown` costs the UI thread at 100,000
//! rows. `Session` handles the event by setting the refs again (the labels are resolved again
//! over every loaded chunk), so the cost grows with the rows, not with the stashes. The ids are
//! scrambled over all their bytes, as real object ids are.
//!
//! ```text
//! cargo test -p gitmedussa --release --test late_stashes_bench -- --ignored --nocapture
//! ```

mod common;
#[path = "common/visual.rs"]
mod visual;

use std::time::{Duration, Instant};

use common::info;
use gitmedussa::Session;
use gitmedussa_core::{
    CommitBatchBuilder, CommitGraph, CommitRows, CommitView, GitRef, LoadEvent, ObjectId, RefKind,
    Stash,
};

/// The id of commit `n`: a mix of the number in every byte.
fn rid(n: u32) -> ObjectId {
    let mut bytes = [0u8; 20];
    let mut x = u64::from(n).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for chunk in bytes.chunks_mut(8) {
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        let part = x.to_le_bytes();
        chunk.copy_from_slice(&part[..chunk.len()]);
    }
    ObjectId::from_bytes(bytes)
}

fn branch(n: u32) -> GitRef {
    GitRef {
        kind: RefKind::LocalBranch,
        name: format!("branch-{n}"),
        target: rid(n * 60),
        is_checked_out: n == 0,
    }
}

fn stash(n: u32) -> Stash {
    Stash {
        id: rid(n * 30 + 1),
        index: n as usize,
        message: b"WIP on main: x"[..].into(),
        time: 1_700_000_000,
        branch: Some(b"main"[..].into()),
        base: rid(n * 30 + 2),
        index_commit: rid(900_000 + n),
        untracked_commit: None,
    }
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
#[ignore = "a measurement, not a test; see the module documentation"]
fn a_second_stash_announcement_at_100000_rows() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    let total = 100_000;
    let mut builder = CommitBatchBuilder::new();
    for first in (0..total).step_by(4096) {
        for k in first..(first + 4096).min(total) {
            let parents = if k + 1 < total {
                vec![rid(k + 1)]
            } else {
                vec![]
            };
            builder.push(CommitView {
                id: rid(k),
                parents: &parents,
                author_name: "Ada Lovelace",
                author_email: "someone@example.org",
                author_time: 1_700_000_000 - i64::from(k) * 3600,
                author_utc_offset_minutes: 60,
                subject: "Commit",
            });
        }
        tx.unbounded_send(LoadEvent::Commits(builder.take_batch()))
            .unwrap();
    }
    // 1,500 refs, as the benchmark repository has.
    tx.unbounded_send(LoadEvent::RefsKnown((0..1_500).map(branch).collect()))
        .unwrap();
    assert!(session.drain_now());
    assert_eq!(session.store().row_count(), total);
    let mut announce = Vec::new();
    for round in 0..21 {
        let list: Vec<Stash> = (0..30 + round % 2).map(stash).collect();
        tx.unbounded_send(LoadEvent::StashesKnown(list)).unwrap();
        let started = Instant::now();
        assert!(session.drain_now());
        announce.push(started.elapsed());
    }
    println!(
        "StashesKnown at 100,000 rows and 1,500 refs: median {:?}, longest {:?}",
        median(announce.clone()),
        announce.iter().max().unwrap()
    );
}
