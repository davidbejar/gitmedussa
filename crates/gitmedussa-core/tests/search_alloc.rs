//! A search allocates a number of times that does not grow with the rows it looks at, and holds
//! about one bit a row. Counting allocations (per thread, `counting/mod.rs`) guards this without
//! depending on the speed of the machine.
mod counting;

use counting::allocations;
use gitmedussa_core::{CommitBatchBuilder, CommitSearch, CommitStore, CommitTable, CommitView};
use gitmedussa_core::{ObjectId, RowIndex};

fn table(rows: u32) -> CommitTable {
    let mut table = CommitTable::new();
    let mut builder = CommitBatchBuilder::new();
    for first in (0..rows).step_by(4096) {
        for i in first..(first + 4096).min(rows) {
            let mut id = [0u8; 20];
            id[..4].copy_from_slice(&i.wrapping_mul(2_654_435_761).to_be_bytes());
            let name = format!("Author {}", i % 40);
            let subject = format!("Fix the parser for case {i} and Zoë's notes");
            builder.push(CommitView {
                id: ObjectId::from_bytes(id),
                parents: &[],
                author_name: &name,
                author_email: "someone@example.com",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: &subject,
            });
        }
        table.append(builder.take_batch());
    }
    table
}

/// The allocations of a whole search of `table` for `query`, in slices of 512 rows.
fn search_allocations(table: &CommitTable, query: &str) -> (usize, CommitSearch) {
    let mut search = CommitSearch::new();
    let before = allocations();
    search.set_query(query);
    while !search.is_caught_up(table) {
        search.advance(table, 512);
    }
    (allocations() - before, search)
}

#[test]
fn a_search_allocates_a_constant_number_of_times_whatever_the_row_count() {
    let small = table(2_000);
    let large = table(40_000);
    for query in [
        "parser",
        "CASE 1999",
        "zoë",
        "e",
        "author 7",
        "deadbeef",
        "nothing like it",
    ] {
        let (few, _) = search_allocations(&small, query);
        let (many, search) = search_allocations(&large, query);
        eprintln!("{query:?}: {few} allocations for 2,000 rows, {many} for 40,000");
        assert!(many <= 40, "{query:?}: {many} allocations for 40,000 rows");
        assert!(
            many <= few + 8,
            "{query:?}: {few} for 2,000 rows but {many} for 40,000"
        );
        assert!(
            search.heap_bytes() < 40_000 / 8 * 2 + 4096,
            "{}",
            search.heap_bytes()
        );
    }
}

#[test]
fn asking_about_rows_and_stepping_allocate_nothing() {
    let table = table(5_000);
    let (_, search) = search_allocations(&table, "case");
    let before = allocations();
    let mut hits: RowIndex = 0;
    let mut at = 0;
    for row in 0..5_000 {
        hits += u32::from(search.is_match(row));
        hits += search.ordinal(row).unwrap_or(0) & 1;
    }
    for _ in 0..2_000 {
        at = search.next_match(at).unwrap();
        at = search.prev_match(at).unwrap();
        at = search.next_match(at).unwrap();
    }
    assert_eq!(allocations(), before);
    assert!(hits > 0);
}
