//! The set of matching rows: one bit a row, with a running count for every block of rows.
//!
//! At 100,000 rows the bits take 12.5 KB and the counts 0.8 KB; at 1,000,000 rows 125 KB and
//! 7.8 KB, whatever the query matches. Rows are added in order, so the count before a row never
//! changes once it is known: the ordinal of a match ("12 of 340") is stable while results grow.

use crate::commit::RowIndex;

/// Rows in one counted block (eight 64-bit words).
pub(super) const BLOCK_ROWS: u32 = 512;

/// The matching rows. See the [module documentation](self).
#[derive(Debug, Default)]
pub(super) struct MatchSet {
    words: Vec<u64>,
    /// For each block with a known count, the matches in the blocks before it.
    before: Vec<u32>,
    count: u32,
}

impl MatchSet {
    /// Forgets every match; keeps the allocation.
    pub(super) fn clear(&mut self) {
        self.words.clear();
        self.before.clear();
        self.count = 0;
    }

    /// Forgets every match and frees the allocation.
    pub(super) fn release(&mut self) {
        *self = MatchSet::default();
    }

    /// Makes room for rows below `rows`.
    pub(super) fn reserve_rows(&mut self, rows: RowIndex) {
        let _ = rows;
    }

    /// Marks `row` as a match. The counts are right again after [`MatchSet::seal`].
    pub(super) fn insert(&mut self, row: RowIndex) {
        let _ = row;
    }

    /// Recomputes the counts for the rows `from..to`, which were just added (rows before `from`
    /// are sealed already, and no row at or after `to` is set).
    pub(super) fn seal(&mut self, from: RowIndex, to: RowIndex) {
        let _ = (from, to);
    }

    /// How many rows match.
    pub(super) fn len(&self) -> u32 {
        self.count
    }

    /// True when `row` matches.
    pub(super) fn contains(&self, row: RowIndex) -> bool {
        let _ = row;
        false
    }

    /// The matches before `row`.
    pub(super) fn rank(&self, row: RowIndex) -> u32 {
        let _ = row;
        0
    }

    /// The `k`th match (from 0), as a row.
    pub(super) fn select(&self, k: u32) -> Option<RowIndex> {
        let _ = k;
        None
    }

    /// The first match after `row`, or the first match when there is none after it.
    pub(super) fn next_wrapping(&self, row: RowIndex) -> Option<RowIndex> {
        let _ = row;
        None
    }

    /// The last match before `row`, or the last match when there is none before it.
    pub(super) fn prev_wrapping(&self, row: RowIndex) -> Option<RowIndex> {
        let _ = row;
        None
    }

    /// The heap bytes held (allocated).
    pub(super) fn heap_bytes(&self) -> usize {
        self.words.capacity() * 8 + self.before.capacity() * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a set the way the search does: slices of `slice` rows, each sealed.
    fn build(rows: u32, slice: u32, is_match: impl Fn(u32) -> bool) -> (MatchSet, Vec<u32>) {
        let mut set = MatchSet::default();
        let mut expected = Vec::new();
        let mut from = 0;
        while from < rows {
            let to = (from + slice).min(rows);
            set.reserve_rows(to);
            for r in from..to {
                if is_match(r) {
                    set.insert(r);
                    expected.push(r);
                }
            }
            set.seal(from, to);
            from = to;
        }
        (set, expected)
    }

    #[test]
    fn an_empty_set_has_nothing() {
        let set = MatchSet::default();
        assert_eq!(set.len(), 0);
        assert!(!set.contains(0));
        assert_eq!(set.rank(10), 0);
        assert_eq!(set.select(0), None);
        assert_eq!(set.next_wrapping(0), None);
        assert_eq!(set.prev_wrapping(0), None);
    }

    #[test]
    fn membership_rank_and_select_agree_with_a_list() {
        for slice in [1, 7, 63, 64, 65, 511, 512, 513, 5000] {
            for modulus in [1u32, 2, 3, 97, 1500] {
                let rows = 3000;
                let (set, expected) = build(rows, slice, |r| r % modulus == 0);
                assert_eq!(set.len() as usize, expected.len(), "slice {slice} mod {modulus}");
                for r in (0..rows + 70).step_by(1) {
                    assert_eq!(set.contains(r), expected.binary_search(&r).is_ok());
                    let below = expected.partition_point(|&x| x < r);
                    assert_eq!(set.rank(r) as usize, below, "rank {r} slice {slice}");
                }
                for (k, &r) in expected.iter().enumerate() {
                    assert_eq!(set.select(k as u32), Some(r));
                }
                assert_eq!(set.select(expected.len() as u32), None);
            }
        }
    }

    #[test]
    fn next_and_previous_wrap_around() {
        let (set, expected) = build(2000, 300, |r| r % 400 == 7);
        assert_eq!(expected, [7, 407, 807, 1207, 1607]);
        assert_eq!(set.next_wrapping(0), Some(7));
        assert_eq!(set.next_wrapping(7), Some(407));
        assert_eq!(set.next_wrapping(406), Some(407));
        assert_eq!(set.next_wrapping(1607), Some(7));
        assert_eq!(set.next_wrapping(u32::MAX), Some(7));
        assert_eq!(set.prev_wrapping(7), Some(1607));
        assert_eq!(set.prev_wrapping(8), Some(7));
        assert_eq!(set.prev_wrapping(407), Some(7));
        assert_eq!(set.prev_wrapping(1999), Some(1607));
        assert_eq!(set.prev_wrapping(u32::MAX), Some(1607));
    }

    #[test]
    fn a_match_keeps_its_place_while_results_grow() {
        let mut set = MatchSet::default();
        let mut seen = Vec::new();
        for from in (0..4000).step_by(100) {
            set.reserve_rows(from + 100);
            for r in from..from + 100 {
                if r % 13 == 0 {
                    set.insert(r);
                }
            }
            set.seal(from, from + 100);
            for (k, &r) in seen.iter().enumerate() {
                assert_eq!(set.rank(r), k as u32);
            }
            seen = (0..from + 100).filter(|r| r % 13 == 0).collect();
        }
    }

    #[test]
    fn clearing_keeps_the_room_and_releasing_frees_it() {
        let (mut set, _) = build(10_000, 1000, |r| r % 2 == 0);
        let held = set.heap_bytes();
        assert!(held >= 10_000 / 8);
        set.clear();
        assert_eq!((set.len(), set.heap_bytes()), (0, held));
        assert!(!set.contains(0));
        set.release();
        assert_eq!(set.heap_bytes(), 0);
    }

    #[test]
    fn the_memory_is_one_bit_a_row_and_a_count_a_block() {
        let (set, _) = build(100_000, 1024, |_| true);
        assert!(set.heap_bytes() < 100_000 / 8 * 2 + 4096, "{}", set.heap_bytes());
        let (set, _) = build(100_000, 1024, |_| false);
        assert!(set.heap_bytes() < 100_000 / 8 * 2 + 4096);
    }
}
