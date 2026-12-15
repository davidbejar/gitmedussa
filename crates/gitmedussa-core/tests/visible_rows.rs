//! The index of shown rows on generated histories of thousands of commits and hundreds of
//! branches: against an independent oracle, closed under parents (so its own lane layout passes
//! the layout checker), the same whether made at once or extended batch by batch, and with a
//! number of allocations that does not grow with the rows.
mod common;
mod counting;

use common::hidden::{hide_some, oracle, table_of, tip_refs};
use common::{generate, Rng, Shape};
use counting::allocations;
use gitmedussa_core::{
    check_layout, CommitBatchBuilder, CommitRows, CommitStore, CommitTable, CommitView,
    GraphLayout, LaneLayout, RowIndex, ShownRows, VisibleRows,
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
    eprintln!("allocations: {few} for 10,000 commits ({refs_few} refs), {many} for 40,000 ({refs_many} refs)");
    // One copy of the name of every label kept, a few dozen growths of the arrays and of the set
    // of open lines; never one per row.
    assert!(few < refs_few + 64, "{few} allocations");
    assert!(many < refs_many + 64, "{many} allocations");
}
