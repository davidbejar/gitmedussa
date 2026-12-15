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

/// Words in one counted block.
const BLOCK_WORDS: usize = (BLOCK_ROWS / 64) as usize;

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

    /// Makes room for rows below `rows`. Whole blocks are added, so the counts can be read for
    /// any row below `rows` after [`MatchSet::seal`].
    pub(super) fn reserve_rows(&mut self, rows: RowIndex) {
        let blocks = rows.div_ceil(BLOCK_ROWS) as usize;
        if self.words.len() < blocks * BLOCK_WORDS {
            self.words.resize(blocks * BLOCK_WORDS, 0);
            self.before
                .reserve(blocks.saturating_sub(self.before.len()));
        }
    }

    /// Marks `row` as a match. The counts are right again after [`MatchSet::seal`]. The row must
    /// be below the `rows` of the last [`MatchSet::reserve_rows`].
    pub(super) fn insert(&mut self, row: RowIndex) {
        if let Some(word) = self.words.get_mut((row / 64) as usize) {
            *word |= 1 << (row % 64);
        }
    }

    /// Keeps only the matches among the rows `from..to` whose bit is set in `keep(word)`, the
    /// bits of word `word` (rows `64 * word ..`). Call it before [`MatchSet::seal`] for the rows.
    pub(super) fn mask(&mut self, from: RowIndex, to: RowIndex, keep: impl Fn(usize) -> u64) {
        if to <= from {
            return;
        }
        for word in (from / 64) as usize..=((to - 1) / 64) as usize {
            if let Some(bits) = self.words.get_mut(word) {
                *bits &= keep(word);
            }
        }
    }

    /// Recomputes the counts for the rows `from..to`, which were just added (rows before `from`
    /// are sealed already, and no row at or after `to` is set).
    pub(super) fn seal(&mut self, from: RowIndex, to: RowIndex) {
        if to <= from {
            return;
        }
        let first = (from / BLOCK_ROWS) as usize;
        let last = ((to - 1) / BLOCK_ROWS) as usize;
        // The block `first` either has a known count, or is new and everything before it is
        // counted already.
        let mut running = self.before.get(first).copied().unwrap_or(self.count);
        for block in first..=last {
            match self.before.get_mut(block) {
                Some(slot) => *slot = running,
                None => self.before.push(running),
            }
            running += self
                .block(block)
                .iter()
                .map(|w| w.count_ones())
                .sum::<u32>();
        }
        self.count = running;
    }

    /// The words of one block.
    fn block(&self, block: usize) -> &[u64] {
        let start = (block * BLOCK_WORDS).min(self.words.len());
        let end = (start + BLOCK_WORDS).min(self.words.len());
        self.words.get(start..end).unwrap_or_default()
    }

    /// How many rows match.
    pub(super) fn len(&self) -> u32 {
        self.count
    }

    /// True when `row` matches.
    pub(super) fn contains(&self, row: RowIndex) -> bool {
        self.words
            .get((row / 64) as usize)
            .is_some_and(|w| w >> (row % 64) & 1 == 1)
    }

    /// The matches before `row`.
    pub(super) fn rank(&self, row: RowIndex) -> u32 {
        let block = (row / BLOCK_ROWS) as usize;
        let Some(&before) = self.before.get(block) else {
            return self.count;
        };
        let word = (row / 64) as usize;
        let whole: u32 = self
            .words
            .get(block * BLOCK_WORDS..word.min(self.words.len()))
            .unwrap_or_default()
            .iter()
            .map(|w| w.count_ones())
            .sum();
        let part = self
            .words
            .get(word)
            .map_or(0, |w| (w & ((1u64 << (row % 64)) - 1)).count_ones());
        before + whole + part
    }

    /// The `k`th match (from 0), as a row.
    pub(super) fn select(&self, k: u32) -> Option<RowIndex> {
        if k >= self.count {
            return None;
        }
        let block = self.before.partition_point(|&b| b <= k).checked_sub(1)?;
        let mut left = k - self.before[block];
        for (i, &w) in self.block(block).iter().enumerate() {
            let ones = w.count_ones();
            if left < ones {
                let mut w = w;
                for _ in 0..left {
                    w &= w - 1;
                }
                let row = (block * BLOCK_WORDS + i) * 64 + w.trailing_zeros() as usize;
                return RowIndex::try_from(row).ok();
            }
            left -= ones;
        }
        None
    }

    /// The first match after `row`, or the first match when there is none after it.
    pub(super) fn next_wrapping(&self, row: RowIndex) -> Option<RowIndex> {
        let through = match row.checked_add(1) {
            Some(next) => self.rank(next),
            None => self.count,
        };
        self.select(through).or_else(|| self.select(0))
    }

    /// The last match before `row`, or the last match when there is none before it.
    pub(super) fn prev_wrapping(&self, row: RowIndex) -> Option<RowIndex> {
        match self.rank(row).checked_sub(1) {
            Some(k) => self.select(k),
            None => self.select(self.count.checked_sub(1)?),
        }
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
                assert_eq!(
                    set.len() as usize,
                    expected.len(),
                    "slice {slice} mod {modulus}"
                );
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

    /// A small fixed-seed generator for the randomised tests.
    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn random_sets_agree_with_a_list_of_flags() {
        let mut seed = 0x5eed_1234_abcd_ef01u64;
        for round in 0..300 {
            let rows = (xorshift(&mut seed) % 3000) as u32;
            // From no match to every row, and sometimes matches only in the last partial block.
            let density = xorshift(&mut seed) % 5;
            let tail_only = round % 7 == 0;
            let mut flags = vec![false; rows as usize];
            for (r, flag) in flags.iter_mut().enumerate() {
                let in_tail = (r as u32) >= rows / BLOCK_ROWS * BLOCK_ROWS;
                *flag = match density {
                    0 => false,
                    4 => true,
                    d => xorshift(&mut seed).is_multiple_of(d * 9),
                } && (!tail_only || in_tail);
            }
            let mut set = MatchSet::default();
            let mut from = 0;
            while from < rows {
                let to = (from + 1 + (xorshift(&mut seed) % 700) as u32).min(rows);
                set.reserve_rows(to);
                for r in from..to {
                    if flags[r as usize] {
                        set.insert(r);
                    }
                }
                set.seal(from, to);
                from = to;
            }
            let list: Vec<u32> = (0..rows).filter(|&r| flags[r as usize]).collect();
            let n = list.len();
            assert_eq!(set.len() as usize, n, "round {round}");
            for r in 0..rows + 600 {
                let below = list.partition_point(|&x| x < r);
                let at = list.binary_search(&r).is_ok();
                assert_eq!(set.contains(r), at, "round {round} row {r}");
                assert_eq!(set.rank(r) as usize, below, "round {round} row {r}");
                let after = list.partition_point(|&x| x <= r);
                let next = list.get(after).or(list.first()).copied();
                let prev = below
                    .checked_sub(1)
                    .map(|k| list[k])
                    .or(list.last().copied());
                assert_eq!(set.next_wrapping(r), next, "round {round} row {r}");
                assert_eq!(set.prev_wrapping(r), prev, "round {round} row {r}");
            }
            for (k, &r) in list.iter().enumerate() {
                assert_eq!(set.select(k as u32), Some(r));
            }
            assert_eq!(set.select(n as u32), None);
            assert_eq!(set.next_wrapping(u32::MAX), list.first().copied());
            assert_eq!(set.prev_wrapping(u32::MAX), list.last().copied());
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
        assert!(
            set.heap_bytes() < 100_000 / 8 * 2 + 4096,
            "{}",
            set.heap_bytes()
        );
        let (set, _) = build(100_000, 1024, |_| false);
        assert!(set.heap_bytes() < 100_000 / 8 * 2 + 4096);
    }
}
