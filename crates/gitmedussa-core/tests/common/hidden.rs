//! Shared by the tests of hidden branches: a generated history as a commit table with refs on
//! its tips, and an independent oracle of which rows a set of hidden branches hides.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

use gitmedussa_core::{
    CommitBatchBuilder, CommitStore, CommitTable, CommitView, GitRef, HiddenRefs, ObjectId,
    RefKind, RowIndex,
};

use super::{Commit, Rng};

/// The commit table of `history`, appended in batches of `batch` commits, without refs.
pub fn table_of(history: &[Commit], batch: usize) -> CommitTable {
    let mut table = CommitTable::new();
    let mut builder = CommitBatchBuilder::new();
    for part in history.chunks(batch) {
        for (id, parents) in part {
            builder.push(CommitView {
                id: *id,
                parents,
                author_name: "Ada",
                author_email: "ada@example.org",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: "A commit",
            });
        }
        table.append(builder.take_batch());
    }
    table
}

/// Refs as a repository has them: a local branch on every tip (a commit no other commit names as
/// a parent), the newest one checked out, a remote branch beside every third local branch, and
/// `tags` tags on random commits.
pub fn tip_refs(history: &[Commit], tags: usize, rng: &mut Rng) -> Vec<GitRef> {
    let parents: HashSet<ObjectId> = history.iter().flat_map(|(_, ps)| ps.clone()).collect();
    let mut refs = Vec::new();
    for (k, (id, _)) in history
        .iter()
        .filter(|(id, _)| !parents.contains(id))
        .enumerate()
    {
        refs.push(GitRef {
            kind: RefKind::LocalBranch,
            name: format!("branch-{k}"),
            target: *id,
            is_checked_out: k == 0,
        });
        if k % 3 == 0 {
            refs.push(GitRef {
                kind: RefKind::RemoteBranch,
                name: format!("origin/branch-{k}"),
                target: *id,
                is_checked_out: false,
            });
        }
    }
    for t in 0..tags {
        let (id, _) = history[rng.below(history.len())];
        refs.push(GitRef {
            kind: RefKind::Tag,
            name: format!("v{t}"),
            target: id,
            is_checked_out: false,
        });
    }
    refs
}

/// Hides each branch of `refs` with probability `per_mille` / 1000.
pub fn hide_some(refs: &[GitRef], per_mille: usize, rng: &mut Rng) -> HiddenRefs {
    let mut hidden = HiddenRefs::new();
    for r in refs {
        if HiddenRefs::can_hide(r) && rng.chance(per_mille) {
            hidden.insert(r);
        }
    }
    hidden
}

/// A hidden set as a user may leave it: in two cases of three one of `refs` soloed first, a branch
/// or a tag, then each branch and tag hidden with probability `hide` / 1000 and some of them shown
/// again.
pub fn hide_and_solo_some(refs: &[GitRef], hide: usize, rng: &mut Rng) -> HiddenRefs {
    let mut hidden = HiddenRefs::new();
    if rng.chance(667) {
        hidden.solo_ref(refs, &refs[rng.below(refs.len())]);
    }
    for r in refs {
        if rng.chance(hide) {
            hidden.hide(r);
        }
        if rng.chance(200) {
            hidden.show(r);
        }
    }
    hidden
}

/// The rows the rule shows while something is hidden, worked out naively by plain reachability:
/// every row reached from a ref that is not off (the checked-out branch counts as `HEAD`), and no
/// other.
pub fn oracle(history: &[Commit], refs: &[GitRef], hidden: &HiddenRefs) -> Vec<RowIndex> {
    let row_of: HashMap<ObjectId, usize> = history
        .iter()
        .enumerate()
        .map(|(row, (id, _))| (*id, row))
        .collect();
    let mut seen = vec![false; history.len()];
    let mut stack: Vec<usize> = refs
        .iter()
        .filter(|r| !hidden.is_off(r) || r.is_checked_out)
        .filter_map(|r| row_of.get(&r.target).copied())
        .collect();
    while let Some(row) = stack.pop() {
        if std::mem::replace(&mut seen[row], true) {
            continue;
        }
        stack.extend(history[row].1.iter().filter_map(|p| row_of.get(p).copied()));
    }
    (0..history.len())
        .filter(|&row| seen[row])
        .map(|row| row as RowIndex)
        .collect()
}
