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

/// The rows the rule shows, worked out naively: every row reached from a ref that is not hidden
/// (the checked-out branch counts as `HEAD`), and every row no hidden branch reaches. Valid when
/// every row is reached by some ref, as with [`tip_refs`].
pub fn oracle(history: &[Commit], refs: &[GitRef], hidden: &HiddenRefs) -> Vec<RowIndex> {
    let row_of: HashMap<ObjectId, usize> = history
        .iter()
        .enumerate()
        .map(|(row, (id, _))| (*id, row))
        .collect();
    let reach = |starts: Vec<ObjectId>| {
        let mut seen = vec![false; history.len()];
        let mut stack: Vec<usize> = starts
            .iter()
            .filter_map(|id| row_of.get(id).copied())
            .collect();
        while let Some(row) = stack.pop() {
            if std::mem::replace(&mut seen[row], true) {
                continue;
            }
            stack.extend(history[row].1.iter().filter_map(|p| row_of.get(p).copied()));
        }
        seen
    };
    let is_hidden = |r: &GitRef| hidden.contains(r) && !r.is_checked_out;
    let by_shown = reach(
        refs.iter()
            .filter(|r| !is_hidden(r))
            .map(|r| r.target)
            .collect(),
    );
    let by_hidden = reach(
        refs.iter()
            .filter(|r| is_hidden(r))
            .map(|r| r.target)
            .collect(),
    );
    (0..history.len())
        .filter(|&row| by_shown[row] || !by_hidden[row])
        .map(|row| row as RowIndex)
        .collect()
}
