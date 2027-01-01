//! The index of shown rows on generated histories of thousands of commits and hundreds of
//! branches: against an independent oracle, closed under parents (so its own lane layout passes
//! the layout checker), the same whether made at once or extended batch by batch, and with a
//! number of allocations that does not grow with the rows.
mod common;
mod counting;

use common::hidden::{hide_some, oracle, table_of, tip_refs};
use common::{Rng, Shape, generate};
use counting::allocations;
use gitmedussa_core::{
    CommitBatchBuilder, CommitRows, CommitStore, CommitTable, CommitView, GraphLayout, LaneLayout,
    RowIndex, ShownRows, VisibleRows, check_layout,
};
use std::collections::HashSet;

fn shape(commits: usize, branches: usize) -> Shape {
    Shape {
        commits,
        branches,
        ..Shape::large()
    }
}

fn shown(index: &VisibleRows) -> Vec<RowIndex> {
    (0..index.len())
        .filter_map(|k| index.table_row(k))
        .collect()
}

#[test]
fn the_index_agrees_with_the_oracle_and_is_closed_under_parents() {
    for (seed, per_mille) in [(3, 100), (4, 500), (5, 900), (6, 1000), (7, 0)] {
        let history = generate(seed, shape(12_000, 120));
        let mut rng = Rng::new(seed);
        let refs = tip_refs(&history, 30, &mut rng);
        let hidden = hide_some(&refs, per_mille, &mut rng);
        let mut table = table_of(&history, 4096);
        table.set_refs(refs.clone());
        let index = VisibleRows::build(&table, &hidden);
        let expected = oracle(&history, &refs, &hidden);
        assert_eq!(shown(&index), expected, "seed {seed}, {per_mille}‰ hidden");

        // Every parent of a shown row is shown, so the layout of the shown rows is whole.
        let rows = ShownRows::new(&table, Some(&index));
        let ids: HashSet<_> = (0..rows.row_count())
            .map(|k| rows.commit(k).unwrap().id)
            .collect();
        let mut layout = LaneLayout::new();
        for k in 0..rows.row_count() {
            let c = rows.commit(k).unwrap();
            assert!(c.parents.iter().all(|p| ids.contains(p)), "seed {seed}");
            layout.push_commit(c.id, c.parents);
        }
        check_layout(&mut layout).expect("the layout of the shown rows");
        assert_eq!(layout.row_count(), index.len());
    }
}

#[test]
fn an_index_extended_batch_by_batch_is_the_index_made_at_once() {
    let history = generate(11, shape(9_000, 90));
    let mut rng = Rng::new(11);
    let refs = tip_refs(&history, 20, &mut rng);
    let hidden = hide_some(&refs, 400, &mut rng);
    let mut whole = table_of(&history, 9_000);
    whole.set_refs(refs.clone());
    let at_once = VisibleRows::build(&whole, &hidden);

    let mut table = CommitTable::new();
    table.set_refs(refs);
    let mut builder = CommitBatchBuilder::new();
    let mut index: Option<VisibleRows> = None;
    for part in history.chunks(777) {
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
        match index.as_mut() {
            None => index = Some(VisibleRows::build(&table, &hidden)),
            Some(index) => {
                index.extend(&table);
            }
        }
    }
    let index = index.unwrap();
    assert_eq!(shown(&index), shown(&at_once));
    for row in 0..index.len() {
        assert_eq!(index.labels(row), at_once.labels(row), "row {row}");
    }
}

/// The allocations of making the index of a generated history of `commits` commits.
fn build_allocations(commits: usize) -> (usize, usize) {
    let history = generate(21, shape(commits, 150));
    let mut rng = Rng::new(21);
    let refs = tip_refs(&history, 0, &mut rng);
    let hidden = hide_some(&refs, 500, &mut rng);
    let mut table = table_of(&history, 4096);
    table.set_refs(refs.clone());
    let before = allocations();
    let index = VisibleRows::build(&table, &hidden);
    let made = allocations() - before;
    assert!(!index.is_empty());
    (made, refs.len())
}

#[test]
fn making_the_index_allocates_with_the_refs_not_the_rows() {
    let (few, refs_few) = build_allocations(10_000);
    let (many, refs_many) = build_allocations(40_000);
    eprintln!(
        "allocations: {few} for 10,000 commits ({refs_few} refs), {many} for 40,000 ({refs_many} refs)"
    );
    // One copy of the name of every label kept, a few dozen growths of the arrays and of the set
    // of open lines; never one per row.
    assert!(few < refs_few + 64, "{few} allocations");
    assert!(many < refs_many + 64, "{many} allocations");
}

/// A random history of `n` commits in display order: commit `i` has up to three parents among
/// the commits after it (merges, criss-crosses, several roots), and now and then a parent that is
/// not loaded (a shallow history).
fn random_history(rng: &mut Rng, n: usize) -> Vec<common::Commit> {
    let ids: Vec<_> = (0..n).map(|_| rng.id()).collect();
    (0..n)
        .map(|i| {
            let mut parents = Vec::new();
            if i + 1 < n {
                let count = [0, 1, 1, 1, 1, 2, 2, 3][rng.below(8)];
                for _ in 0..count {
                    // Mostly near, sometimes far.
                    let span = if rng.chance(800) { 4 } else { n - i - 1 };
                    let p = i + 1 + rng.below(span.min(n - i - 1));
                    if !parents.contains(&ids[p]) {
                        parents.push(ids[p]);
                    }
                }
            }
            if rng.chance(20) {
                parents.push(rng.id());
            }
            (ids[i], parents)
        })
        .collect()
}

/// Refs anywhere: branches, remote branches, tags, stashes and a detached `HEAD` on random
/// commits (tips or not), one ref on a commit that is not loaded, and at most one checked-out
/// branch.
fn random_refs(rng: &mut Rng, history: &[common::Commit]) -> Vec<gitmedussa_core::GitRef> {
    use gitmedussa_core::{GitRef, RefKind};
    let mut refs = Vec::new();
    let count = 1 + rng.below(8);
    let checked_out = rng.below(count + 2); // sometimes none
    for k in 0..count {
        let kind = [
            RefKind::LocalBranch,
            RefKind::LocalBranch,
            RefKind::RemoteBranch,
            RefKind::Tag,
            RefKind::Stash,
            RefKind::Head,
        ][rng.below(6)];
        let kind = if k == checked_out {
            RefKind::LocalBranch
        } else {
            kind
        };
        refs.push(GitRef {
            kind,
            name: format!("ref-{k}"),
            target: history[rng.below(history.len())].0,
            is_checked_out: k == checked_out,
        });
    }
    refs.push(GitRef {
        kind: RefKind::LocalBranch,
        name: "not-loaded".into(),
        target: rng.id(),
        is_checked_out: false,
    });
    refs
}

/// The rows shown, worked out from the rule as written, by plain reachability and without the
/// one-pass algorithm: a row is shown when a ref that is not a hidden branch (the checked-out
/// branch counts as `HEAD`) reaches it, when a row that no ref reaches at all reaches it (such a
/// row keeps its history), or when no hidden branch reaches it.
fn reach_oracle(
    history: &[common::Commit],
    refs: &[gitmedussa_core::GitRef],
    hidden: &gitmedussa_core::HiddenRefs,
) -> Vec<RowIndex> {
    use std::collections::HashMap;
    let row_of: HashMap<_, usize> = history
        .iter()
        .enumerate()
        .map(|(row, (id, _))| (*id, row))
        .collect();
    let reach = |starts: &[usize]| {
        let mut seen = vec![false; history.len()];
        let mut stack = starts.to_vec();
        while let Some(row) = stack.pop() {
            if std::mem::replace(&mut seen[row], true) {
                continue;
            }
            stack.extend(history[row].1.iter().filter_map(|p| row_of.get(p).copied()));
        }
        seen
    };
    let rows_of = |hide: bool| -> Vec<usize> {
        refs.iter()
            .filter(|r| (hidden.contains(r) && !r.is_checked_out) == hide)
            .filter_map(|r| row_of.get(&r.target).copied())
            .collect()
    };
    let all: Vec<usize> = refs
        .iter()
        .filter_map(|r| row_of.get(&r.target).copied())
        .collect();
    let by_any_ref = reach(&all);
    let mut shown_starts = rows_of(false);
    shown_starts.extend((0..history.len()).filter(|&row| !by_any_ref[row]));
    let by_shown = reach(&shown_starts);
    let by_hidden = reach(&rows_of(true));
    (0..history.len())
        .filter(|&row| by_shown[row] || !by_hidden[row])
        .map(|row| row as RowIndex)
        .collect()
}

#[test]
fn random_histories_with_refs_anywhere_agree_with_a_reachability_oracle() {
    use gitmedussa_core::{GitRef, HiddenRefs};
    for seed in 0..400u64 {
        let mut rng = Rng::new(1_000 + seed);
        let n = 1 + rng.below(60);
        let history = random_history(&mut rng, n);
        let refs = random_refs(&mut rng, &history);
        let mut hidden = HiddenRefs::new();
        for r in &refs {
            if rng.chance(600) {
                hidden.insert(r);
            }
        }
        let expected = reach_oracle(&history, &refs, &hidden);

        // At once.
        let mut whole = table_of(&history, n);
        whole.set_refs(refs.clone());
        let at_once = VisibleRows::build(&whole, &hidden);
        assert_eq!(shown(&at_once), expected, "seed {seed}, at once");

        // The refs first, the index made over no rows, then extended batch by batch.
        let cut = 1 + rng.below(n);
        let mut table = CommitTable::new();
        table.set_refs(refs.clone());
        let mut index = VisibleRows::build(&table, &hidden);
        let mut builder = CommitBatchBuilder::new();
        for part in history.chunks(cut) {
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
            let before = index.len();
            let added = index.extend(&table);
            assert_eq!(added, before..index.len(), "seed {seed}");
        }
        assert_eq!(shown(&index), expected, "seed {seed}, cut {cut}");

        // Each shown row reads its own commit and its labels less the hidden branches.
        let rows = ShownRows::new(&table, Some(&index));
        for (k, &row) in expected.iter().enumerate() {
            let k = k as RowIndex;
            assert_eq!(rows.commit(k).map(|c| c.id), Some(history[row as usize].0));
            assert_eq!(rows.shown_row(row), Some(k), "seed {seed}");
            let want: Vec<&GitRef> = whole
                .labels(row)
                .iter()
                .filter(|r| !hidden.contains(r))
                .collect();
            let got: Vec<&GitRef> = rows.labels(k).iter().collect();
            assert_eq!(got, want, "seed {seed}, row {row}");
            assert_eq!(at_once.labels(k), index.labels(k), "seed {seed}, row {row}");
        }
        for row in 0..n as RowIndex {
            assert_eq!(index.contains(row), expected.contains(&row), "seed {seed}");
        }
    }
}

#[test]
fn a_search_while_the_load_and_the_index_grow_matches_the_shown_rows_alone() {
    use gitmedussa_core::{CommitSearch, HiddenRefs};
    for seed in 0..120u64 {
        let mut rng = Rng::new(5_000 + seed);
        // Past one word of 64 rows, so that the shown bits and the search's mask cross words.
        let n = 65 + rng.below(400);
        let history = random_history(&mut rng, n);
        let refs = random_refs(&mut rng, &history);
        let mut hidden = HiddenRefs::new();
        for r in &refs {
            if rng.chance(700) {
                hidden.insert(r);
            }
        }
        let expected = reach_oracle(&history, &refs, &hidden);

        let mut table = CommitTable::new();
        table.set_refs(refs.clone());
        let mut index = VisibleRows::build(&table, &hidden);
        let mut search = CommitSearch::new();
        search.set_query("commit"); // every subject matches
        let mut builder = CommitBatchBuilder::new();
        let cut = 1 + rng.below(100);
        for part in history.chunks(cut) {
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
            index.extend(&table);
            // A slice or two of the search between two batches, as frames would.
            for _ in 0..rng.below(3) {
                search.advance(ShownRows::new(&table, Some(&index)), 1 + rng.below(50));
            }
        }
        let rows = ShownRows::new(&table, Some(&index));
        while !search.is_caught_up(rows) {
            search.advance(rows, 1 + rng.below(50));
        }
        assert_eq!(shown(&index), expected, "seed {seed}");
        assert_eq!(search.match_count() as usize, expected.len(), "seed {seed}");
        for row in 0..n as RowIndex {
            assert_eq!(
                search.is_match(row),
                expected.contains(&row),
                "seed {seed}, row {row}"
            );
        }
        for (k, &row) in expected.iter().enumerate() {
            assert_eq!(search.nth_match(k as u32), Some(row), "seed {seed}");
        }
    }
}
