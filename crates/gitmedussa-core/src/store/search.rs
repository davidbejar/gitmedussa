//! Searching the commits of a [`CommitTable`]: see [`CommitSearch`].

use std::time::Duration;

use crate::commit::RowIndex;
use crate::store::table::CommitTable;

/// What one call to [`CommitSearch::advance`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    /// Rows looked at in this call.
    pub rows: u32,
    /// Matches found in this call.
    pub new_matches: u32,
}

/// A search over the commits of one [`CommitTable`], run in slices.
#[derive(Debug, Default)]
pub struct CommitSearch {
    query: String,
}

impl CommitSearch {
    /// A search with no query.
    pub fn new() -> CommitSearch {
        CommitSearch::default()
    }

    /// Sets the query. Returns true when it changed (the results start again).
    pub fn set_query(&mut self, query: &str) -> bool {
        let _ = query;
        false
    }

    /// The query as searched: trimmed, and cut when too long. Empty when there is no search.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// True when there is a query.
    pub fn is_active(&self) -> bool {
        false
    }

    /// Drops the results and starts again with the same query: call it when the table is
    /// replaced by a reload.
    pub fn restart(&mut self) {}

    /// Looks at up to `max_rows` more rows of `table`.
    pub fn advance(&mut self, table: &CommitTable, max_rows: usize) -> Advance {
        let _ = (table, max_rows);
        Advance::default()
    }

    /// Looks at more rows until `budget` has passed or the search has caught up.
    pub fn advance_within(&mut self, table: &CommitTable, budget: Duration) -> Advance {
        let _ = (table, budget);
        Advance::default()
    }

    /// True when every row of `table` has been looked at (or there is no query).
    pub fn is_caught_up(&self, table: &CommitTable) -> bool {
        let _ = table;
        true
    }

    /// The rows looked at so far.
    pub fn scanned_rows(&self) -> RowIndex {
        0
    }

    /// The matches so far.
    pub fn match_count(&self) -> u32 {
        0
    }

    /// True when `row` is a match.
    pub fn is_match(&self, row: RowIndex) -> bool {
        let _ = row;
        false
    }

    /// The place of `row` among the matches, from 1, when it is one.
    pub fn ordinal(&self, row: RowIndex) -> Option<u32> {
        let _ = row;
        None
    }

    /// The `k`th match (from 0).
    pub fn nth_match(&self, k: u32) -> Option<RowIndex> {
        let _ = k;
        None
    }

    /// The first match after `row`, or the first one when there is none after it.
    pub fn next_match(&self, row: RowIndex) -> Option<RowIndex> {
        let _ = row;
        None
    }

    /// The last match before `row`, or the last one when there is none before it.
    pub fn prev_match(&self, row: RowIndex) -> Option<RowIndex> {
        let _ = row;
        None
    }

    /// The heap bytes the search holds.
    pub fn heap_bytes(&self) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitRows, CommitStore, CommitView};
    use crate::oid::ObjectId;
    use crate::store::batch::CommitBatchBuilder;

    const NAMES: [(&str, &str); 5] = [
        ("Ada Lovelace", "ada@example.com"),
        ("Zoë Müller", "zoe.mueller@Example.org"),
        ("Иван Петров", "ivan@example.ru"),
        ("Grace Hopper", "grace@navy.example"),
        ("林 太郎", "taro@example.jp"),
    ];

    const SUBJECTS: [&str; 9] = [
        "Fix parser crash on empty input",
        "Add École de Paris theme",
        "Refactor graph layout",
        "",
        "Bump version to 1.2.3",
        "added cafe feed deadbeef notes",
        "Исправить ошибку разбора",
        "fix typo in README",
        "Merge branch 'feature/search'",
    ];

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        let mut x = u64::from(n).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        for chunk in a.chunks_mut(8) {
            x ^= x >> 29;
            x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x ^= x >> 32;
            let bytes = x.to_be_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
        ObjectId::from_bytes(a)
    }

    fn subject_of(n: u32) -> String {
        let base = SUBJECTS[(n.wrapping_mul(7) % 9) as usize];
        if n % 5 == 0 {
            format!("{base} #{n}")
        } else {
            base.to_string()
        }
    }

    /// A table of `rows` commits built from batches of the given sizes (repeating the last).
    fn table(rows: u32, sizes: &[u32]) -> CommitTable {
        let mut table = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        let mut n = 0;
        let mut k = 0;
        while n < rows {
            let size = sizes[k.min(sizes.len() - 1)];
            k += 1;
            for i in n..(n + size).min(rows) {
                let (name, email) = NAMES[(i.wrapping_mul(3) % 5) as usize];
                let subject = subject_of(i);
                builder.push(CommitView {
                    id: oid(i),
                    parents: &[],
                    author_name: name,
                    author_email: email,
                    author_time: 1_700_000_000,
                    author_utc_offset_minutes: 0,
                    subject: &subject,
                });
            }
            n = (n + size).min(rows);
            table.append(builder.take_batch());
        }
        table
    }

    /// The simple way: read each commit and compare lower-cased text.
    fn oracle(table: &CommitTable, query: &str) -> Vec<RowIndex> {
        let fold = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii() {
                        c.to_ascii_lowercase()
                    } else {
                        let l: Vec<char> = c.to_lowercase().collect();
                        if l.len() == 1 && !l[0].is_ascii() {
                            l[0]
                        } else {
                            c
                        }
                    }
                })
                .collect()
        };
        let q = fold(query.trim());
        if q.is_empty() {
            return Vec::new();
        }
        let hex = (4..=40).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_hexdigit());
        (0..table.row_count())
            .filter(|&r| {
                let c = table.commit(r).unwrap();
                fold(c.subject).contains(&q)
                    || fold(c.author_name).contains(&q)
                    || fold(c.author_email).contains(&q)
                    || (hex && c.id.to_hex().as_str().starts_with(&q))
            })
            .collect()
    }

    fn found(search: &CommitSearch) -> Vec<RowIndex> {
        (0..search.match_count())
            .map(|k| search.nth_match(k).unwrap())
            .collect()
    }

    fn run(search: &mut CommitSearch, table: &CommitTable, slice: usize) {
        let mut guard = 0;
        while !search.is_caught_up(table) {
            let step = search.advance(table, slice);
            assert!(step.rows > 0, "no progress");
            guard += 1;
            assert!(guard < 1_000_000);
        }
    }

    const QUERIES: [&str; 20] = [
        "fix", "FIX", "e", "é", "école", "ÉCOLE de", "zoë", "müller", "мир", "исправить", "ИВАН",
        "ada@", "example.org", "taro", "dead", "added", "1.2.3", "#10", "branch 'f", "nothing",
    ];

    #[test]
    fn it_finds_what_the_simple_way_finds() {
        for sizes in [&[64][..], &[3, 17, 100][..], &[1000][..], &[1][..]] {
            let table = table(700, sizes);
            for slice in [1, 7, 100, 1 << 20] {
                for query in QUERIES {
                    let mut search = CommitSearch::new();
                    assert!(search.set_query(query));
                    run(&mut search, &table, slice);
                    assert_eq!(
                        found(&search),
                        oracle(&table, query),
                        "{query:?} batches {sizes:?} slice {slice}"
                    );
                    assert_eq!(search.scanned_rows(), table.row_count());
                }
            }
        }
    }

    #[test]
    fn every_field_counts_and_the_text_around_does_not() {
        let table = table(60, &[16]);
        let mut s = CommitSearch::new();
        s.set_query("crash on empty");
        run(&mut s, &table, 64);
        assert!(s.match_count() > 0);
        for r in 0..60 {
            assert_eq!(
                s.is_match(r),
                table.commit(r).unwrap().subject.contains("crash on empty")
            );
        }
        // An author's name and email, in any case.
        s.set_query("GRACE HOPPER");
        run(&mut s, &table, 64);
        assert!(s.is_match(1)); // row 1 has author number (1 * 3) % 5 = 3, Grace Hopper
        assert_eq!(found(&s), oracle(&table, "GRACE HOPPER"));
        s.set_query("NAVY.example");
        run(&mut s, &table, 64);
        assert_eq!(found(&s), oracle(&table, "navy.example"));
        assert!(s.match_count() > 0);
    }

    #[test]
    fn a_hit_never_runs_across_two_subjects() {
        let mut builder = CommitBatchBuilder::new();
        for (i, subject) in ["ab", "cd", "", "c", "bc"].iter().enumerate() {
            builder.push(CommitView {
                id: oid(i as u32),
                parents: &[],
                author_name: "n",
                author_email: "m",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject,
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("bc");
        run(&mut s, &table, 100);
        assert_eq!(found(&s), [4]);
        s.set_query("abcd");
        run(&mut s, &table, 100);
        assert_eq!(s.match_count(), 0);
    }

    #[test]
    fn a_word_that_is_also_hex_matches_the_text_and_the_hash() {
        let table = table(300, &[64]);
        // "dead" and "cafe" are subject words; some ids start with them only by luck, so build
        // the query from a real id too.
        let id = table.commit(123).unwrap().id.to_hex();
        let prefix = &id.as_str()[..6];
        for q in ["dead", "cafe", "added", prefix] {
            let mut s = CommitSearch::new();
            s.set_query(q);
            run(&mut s, &table, 50);
            assert_eq!(found(&s), oracle(&table, q), "{q}");
        }
        let mut s = CommitSearch::new();
        s.set_query(prefix);
        run(&mut s, &table, 50);
        assert!(s.is_match(123));
        // Fewer than four digits is not a hash.
        s.set_query(&id.as_str()[..3]);
        run(&mut s, &table, 50);
        assert_eq!(found(&s), oracle(&table, &id.as_str()[..3]));
    }

    #[test]
    fn rows_that_arrive_later_are_searched_without_starting_again() {
        let mut table = CommitTable::new();
        let full = self::table(500, &[100]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        // Append the batches of `full` one at a time by rebuilding with growing sizes.
        let mut grown = 0;
        for upto in [100u32, 250, 251, 500] {
            table = self::table(upto, &[100]);
            let before = s.scanned_rows();
            assert!(before <= grown);
            s.advance(&table, 17);
            assert!(s.scanned_rows() >= before);
            run(&mut s, &table, 33);
            assert_eq!(found(&s), oracle(&table, "fix"), "{upto} rows");
            grown = upto;
        }
        assert_eq!(table.row_count(), full.row_count());
    }

    #[test]
    fn the_same_query_keeps_the_results_and_another_one_starts_again() {
        let table = table(300, &[64]);
        let mut s = CommitSearch::new();
        assert!(s.set_query("fix"));
        run(&mut s, &table, 1000);
        let count = s.match_count();
        assert!(count > 0);
        assert!(!s.set_query("fix"));
        assert!(!s.set_query("  fix  "));
        assert_eq!(s.match_count(), count);
        assert_eq!(s.query(), "fix");
        assert!(s.set_query("typo"));
        assert_eq!((s.match_count(), s.scanned_rows()), (0, 0));
        assert!(!s.is_caught_up(&table));
        run(&mut s, &table, 1000);
        assert_eq!(found(&s), oracle(&table, "typo"));
    }

    #[test]
    fn an_empty_query_is_no_search_and_holds_nothing() {
        let table = table(300, &[64]);
        let mut s = CommitSearch::new();
        assert!(!s.is_active());
        assert!(s.is_caught_up(&table));
        assert_eq!(s.advance(&table, 100), Advance::default());
        s.set_query("fix");
        assert!(s.is_active());
        run(&mut s, &table, 1000);
        assert!(s.heap_bytes() > 0);
        assert!(s.set_query("   "));
        assert!(!s.is_active());
        assert_eq!(s.query(), "");
        assert_eq!((s.match_count(), s.scanned_rows(), s.heap_bytes()), (0, 0, 0));
        assert!(!s.is_match(0));
        assert!(s.is_caught_up(&table));
        assert_eq!(s.advance(&table, 100), Advance::default());
        assert_eq!(s.next_match(0), None);
    }

    #[test]
    fn a_new_table_starts_the_results_again() {
        let one = table(300, &[64]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        run(&mut s, &one, 1000);
        // A reload makes a new table; it is noticed even if it is as long as the old one.
        let two = table(300, &[50]);
        assert!(!s.is_caught_up(&two));
        run(&mut s, &two, 1000);
        assert_eq!(found(&s), oracle(&two, "fix"));
        s.restart();
        assert_eq!((s.match_count(), s.scanned_rows()), (0, 0));
        assert_eq!(s.query(), "fix");
        run(&mut s, &two, 1000);
        assert_eq!(found(&s), oracle(&two, "fix"));
    }

    #[test]
    fn matches_are_numbered_and_stepped_through() {
        let table = table(400, &[64]);
        let mut s = CommitSearch::new();
        s.set_query("typo");
        run(&mut s, &table, 1000);
        let rows = oracle(&table, "typo");
        assert!(rows.len() > 3);
        for (k, &r) in rows.iter().enumerate() {
            assert_eq!(s.ordinal(r), Some(k as u32 + 1));
            assert_eq!(s.nth_match(k as u32), Some(r));
            let next = rows[(k + 1) % rows.len()];
            let prev = rows[(k + rows.len() - 1) % rows.len()];
            assert_eq!(s.next_match(r), Some(next));
            assert_eq!(s.prev_match(r), Some(prev));
        }
        let non_match = (0..400).find(|r| !s.is_match(*r)).unwrap();
        assert_eq!(s.ordinal(non_match), None);
        let after = rows.iter().copied().find(|&r| r > non_match).or(Some(rows[0]));
        assert_eq!(s.next_match(non_match), after);
        assert_eq!(s.next_match(u32::MAX), Some(rows[0]));
        assert_eq!(s.prev_match(0), rows.last().copied());
    }

    #[test]
    fn the_numbers_of_the_matches_found_so_far_do_not_change_as_more_come() {
        let table = table(2000, &[100]);
        let mut s = CommitSearch::new();
        s.set_query("e");
        let mut known: Vec<RowIndex> = Vec::new();
        while !s.is_caught_up(&table) {
            s.advance(&table, 150);
            for (k, &r) in known.iter().enumerate() {
                assert_eq!(s.nth_match(k as u32), Some(r));
            }
            known = found(&s);
            assert!(s.scanned_rows() <= table.row_count());
        }
    }

    #[test]
    fn a_time_budget_always_makes_progress_and_a_row_budget_is_kept() {
        let table = table(5000, &[500]);
        let mut s = CommitSearch::new();
        s.set_query("fix");
        let step = s.advance(&table, 10);
        assert_eq!(step.rows, 10);
        let step = s.advance_within(&table, Duration::ZERO);
        assert!(step.rows > 0);
        while !s.is_caught_up(&table) {
            s.advance_within(&table, Duration::from_millis(1));
        }
        assert_eq!(found(&s), oracle(&table, "fix"));
        assert_eq!(s.advance(&table, 10), Advance::default());
    }

    #[test]
    fn a_huge_subject_is_not_scanned_whole_in_one_small_slice() {
        let mut builder = CommitBatchBuilder::new();
        let huge = "x".repeat(4 << 20);
        for i in 0..40u32 {
            builder.push(CommitView {
                id: oid(i),
                parents: &[],
                author_name: "n",
                author_email: "m",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: if i % 10 == 3 { &huge } else { "small" },
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("needle");
        let mut slices = 0;
        while !s.is_caught_up(&table) {
            let step = s.advance(&table, 40);
            assert!(step.rows >= 1);
            slices += 1;
        }
        assert!(slices >= 4, "{slices} slices");
        assert_eq!(s.match_count(), 0);
    }

    #[test]
    fn many_authors_are_checked_a_slice_at_a_time() {
        let mut builder = CommitBatchBuilder::new();
        for i in 0..3000u32 {
            let name = format!("Person {i}");
            builder.push(CommitView {
                id: oid(i),
                parents: &[],
                author_name: &name,
                author_email: "p@example.com",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: "s",
            });
        }
        let mut table = CommitTable::new();
        table.append(builder.take_batch());
        let mut s = CommitSearch::new();
        s.set_query("person 2999");
        let first = s.advance(&table, 100);
        assert!(first.rows <= 100);
        run(&mut s, &table, 100);
        assert_eq!(found(&s), [2999]);
        s.set_query("PERSON 29");
        run(&mut s, &table, 100);
        assert_eq!(found(&s), oracle(&table, "person 29"));
        assert_eq!(s.match_count(), 11);
    }
}
