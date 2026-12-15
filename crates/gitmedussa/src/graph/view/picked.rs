//! The commit rows picked with Cmd-click (Ctrl-click on Windows) and Shift-click: the rows of a
//! selection of several commits.
//!
//! They are kept as sorted, disjoint, non-touching ranges of rows of the graph as shown, so that
//! "is this row picked" is a binary search over the ranges (cheap enough for every drawn row of
//! every frame) and a Shift range of 50,000 rows is one entry, not 50,000. Converting rows to
//! commit ids happens only for a rebuild or a compare request, never per frame.

use gitmedussa_core::RowIndex;
use std::ops::Range;

/// A set of rows, as sorted disjoint ranges that never touch (two touching ranges are merged).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowSet {
    ranges: Vec<Range<RowIndex>>,
    count: u64,
}

impl RowSet {
    /// Whether `row` is in the set: a binary search over the ranges.
    pub(crate) fn contains(&self, row: RowIndex) -> bool {
        // The first range that ends after `row` is the only one that can hold it.
        let at = self.ranges.partition_point(|r| r.end <= row);
        self.ranges.get(at).is_some_and(|r| r.start <= row)
    }

    /// How many rows are in the set.
    pub(crate) fn len(&self) -> u64 {
        self.count
    }

    /// Whether the set has no row.
    pub(crate) fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// The lowest row index (the top-most row, the newest end).
    pub(crate) fn first(&self) -> Option<RowIndex> {
        self.ranges.first().map(|r| r.start)
    }

    /// The highest row index (the bottom-most row, the oldest end).
    pub(crate) fn last(&self) -> Option<RowIndex> {
        self.ranges.last().map(|r| r.end - 1)
    }

    /// Adds the rows of `range`.
    pub(crate) fn insert_range(&mut self, range: Range<RowIndex>) {
        if range.is_empty() {
            return;
        }
        // Every range that overlaps or touches `range` is merged into it.
        let from = self.ranges.partition_point(|r| r.end < range.start);
        let to = self.ranges.partition_point(|r| r.start <= range.end);
        let mut merged = range;
        for r in &self.ranges[from..to] {
            merged.start = merged.start.min(r.start);
            merged.end = merged.end.max(r.end);
            self.count -= u64::from(r.end - r.start);
        }
        self.count += u64::from(merged.end - merged.start);
        self.ranges.splice(from..to, std::iter::once(merged));
    }

    /// Adds `row`.
    pub(crate) fn insert(&mut self, row: RowIndex) {
        self.insert_range(row..row + 1);
    }

    /// Takes `row` out.
    pub(crate) fn remove(&mut self, row: RowIndex) {
        let at = self.ranges.partition_point(|r| r.end <= row);
        let Some(r) = self.ranges.get(at).cloned().filter(|r| r.start <= row) else {
            return;
        };
        self.count -= 1;
        let pieces = [r.start..row, row + 1..r.end];
        let kept = pieces.into_iter().filter(|p| !p.is_empty());
        self.ranges.splice(at..at + 1, kept);
    }

    /// Empties the set.
    pub(crate) fn clear(&mut self) {
        self.ranges.clear();
        self.count = 0;
    }

    /// The rows of the set, in order.
    pub(crate) fn rows(&self) -> impl Iterator<Item = RowIndex> + '_ {
        self.ranges.iter().flat_map(Clone::clone)
    }

    /// The set of `f(row)` for every row of this set that `f` maps to a row, rows that `f` leaves
    /// out dropped. Consecutive results are added as one range, so a long range that `f` maps to
    /// consecutive rows stays one entry. A one-off, for a change of the rows shown: it calls `f`
    /// once per row.
    pub(crate) fn map(&self, f: impl Fn(RowIndex) -> Option<RowIndex>) -> RowSet {
        let mut mapped = RowSet::default();
        let mut run: Option<Range<RowIndex>> = None;
        for row in self.ranges.iter().flat_map(Clone::clone) {
            let Some(to) = f(row) else {
                continue;
            };
            run = match run {
                Some(r) if r.end == to => Some(r.start..to + 1),
                Some(r) => {
                    mapped.insert_range(r);
                    Some(to..to + 1)
                }
                None => Some(to..to + 1),
            };
        }
        if let Some(r) = run {
            mapped.insert_range(r);
        }
        mapped
    }

    /// The ranges, sorted, disjoint and not touching.
    #[cfg(test)]
    pub(crate) fn ranges(&self) -> &[Range<RowIndex>] {
        &self.ranges
    }
}

#[cfg(test)]
mod tests {
    use super::RowSet;
    use std::collections::BTreeSet;

    /// A set of the ranges `(start, end)`, end excluded, added in that order.
    fn set(ranges: &[(u32, u32)]) -> RowSet {
        let mut s = RowSet::default();
        for &(start, end) in ranges {
            s.insert_range(start..end);
        }
        s
    }

    #[test]
    fn an_empty_set_holds_nothing() {
        let s = RowSet::default();
        assert!(s.is_empty());
        assert_eq!(s.len(), 0);
        assert!(!s.contains(0));
        assert_eq!((s.first(), s.last()), (None, None));
    }

    #[test]
    fn single_rows_are_found_and_counted() {
        let mut s = RowSet::default();
        s.insert(7);
        s.insert(3);
        s.insert(7);
        assert_eq!(s.len(), 2);
        assert!(s.contains(3) && s.contains(7));
        assert!(!s.contains(4) && !s.contains(8) && !s.contains(2));
        assert_eq!((s.first(), s.last()), (Some(3), Some(7)));
    }

    #[test]
    fn a_range_of_fifty_thousand_rows_is_one_entry() {
        let s = set(&[(10, 50_010)]);
        assert_eq!(s.ranges().len(), 1);
        assert_eq!(s.len(), 50_000);
        assert!(s.contains(10) && s.contains(50_009));
        assert!(!s.contains(9) && !s.contains(50_010));
    }

    #[test]
    fn touching_and_overlapping_ranges_merge() {
        let s = set(&[(5, 10), (10, 12), (20, 25), (8, 21), (30, 31)]);
        assert_eq!(s.ranges(), &[5..25, 30..31]);
        assert_eq!(s.len(), 21);
        let s = set(&[(4, 5), (6, 7), (5, 6)]);
        assert_eq!((s.ranges().len(), s.ranges()[0].clone()), (1, 4..7));
        assert_eq!(s.len(), 3);
    }

    #[test]
    fn removing_a_row_splits_its_range_and_keeps_the_count() {
        let mut s = set(&[(5, 10)]);
        s.remove(7);
        assert_eq!(s.ranges(), &[5..7, 8..10]);
        assert_eq!(s.len(), 4);
        s.remove(5);
        s.remove(9);
        s.remove(100);
        assert_eq!(s.ranges(), &[6..7, 8..9]);
        assert_eq!(s.len(), 2);
        s.remove(6);
        s.remove(8);
        assert!(s.is_empty());
        assert_eq!(s.len(), 0);
    }

    /// A small deterministic generator (xorshift), so the run is the same every time.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % u64::from(n)) as u32
        }
    }

    /// The set agrees with the plain model `model` on every row up to `top`, on the count, on
    /// both ends, and keeps its ranges sorted, disjoint, not touching and not empty.
    fn agrees(s: &RowSet, model: &BTreeSet<u32>, top: u32, step: &str) {
        for row in 0..top {
            assert_eq!(
                s.contains(row),
                model.contains(&row),
                "row {row} after {step}"
            );
        }
        assert_eq!(s.len(), model.len() as u64, "the count after {step}");
        assert_eq!(s.is_empty(), model.is_empty(), "empty after {step}");
        assert_eq!(s.first(), model.first().copied(), "first after {step}");
        assert_eq!(s.last(), model.last().copied(), "last after {step}");
        assert!(
            s.rows().eq(model.iter().copied()),
            "the rows in order after {step}"
        );
        for r in s.ranges() {
            assert!(r.start < r.end, "an empty range after {step}");
        }
        for pair in s.ranges().windows(2) {
            assert!(
                pair[0].end < pair[1].start,
                "ranges {:?} and {:?} touch or overlap after {step}",
                pair[0],
                pair[1]
            );
        }
    }

    /// Against a `BTreeSet` model: thousands of random inserts of rows and of ranges (touching,
    /// overlapping, inside, around), removals, toggles and clears, on rows packed close enough
    /// to make ranges meet; the set agrees with the model after every step.
    #[test]
    fn every_step_agrees_with_a_plain_set_of_rows() {
        const TOP: u32 = 96;
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for _round in 0..40 {
            let (mut s, mut model) = (RowSet::default(), BTreeSet::new());
            for _ in 0..150 {
                let step = match rng.below(10) {
                    0..=2 => {
                        let start = rng.below(TOP);
                        let end = (start + rng.below(12)).min(TOP);
                        s.insert_range(start..end);
                        model.extend(start..end);
                        format!("insert_range({start}..{end})")
                    }
                    3 | 4 => {
                        let row = rng.below(TOP);
                        s.insert(row);
                        model.insert(row);
                        format!("insert({row})")
                    }
                    5..=7 => {
                        let row = rng.below(TOP);
                        s.remove(row);
                        model.remove(&row);
                        format!("remove({row})")
                    }
                    8 => {
                        // The toggle of a Cmd-click.
                        let row = rng.below(TOP);
                        if s.contains(row) {
                            s.remove(row);
                            model.remove(&row);
                        } else {
                            s.insert(row);
                            model.insert(row);
                        }
                        format!("toggle({row})")
                    }
                    _ if rng.below(8) == 0 => {
                        s.clear();
                        model.clear();
                        "clear".to_string()
                    }
                    _ => "nothing".to_string(),
                };
                agrees(&s, &model, TOP + 2, &step);
            }
        }
    }

    /// `map` against the model mapped row by row: a shift, a hide (rows dropped, the rest moved
    /// up), and a map that drops everything.
    #[test]
    fn map_agrees_with_the_model_mapped_row_by_row() {
        const TOP: u32 = 96;
        let mut rng = Rng(0xD1B5_4A32_D192_ED03);
        type Map = fn(u32) -> Option<u32>;
        let maps: [(&str, Map); 4] = [
            ("shift by three", |r| Some(r + 3)),
            ("drop every third, close up", |r| {
                (r % 3 != 1).then_some(r - r / 3 - u32::from(r % 3 == 2))
            }),
            ("drop the upper half", |r| (r < 48).then_some(r)),
            ("drop all", |_| None),
        ];
        for _round in 0..60 {
            let (mut s, mut model) = (RowSet::default(), BTreeSet::new());
            for _ in 0..rng.below(30) {
                let start = rng.below(TOP);
                let end = (start + rng.below(10)).min(TOP);
                s.insert_range(start..end);
                model.extend(start..end);
                let row = rng.below(TOP);
                s.remove(row);
                model.remove(&row);
            }
            for (name, f) in maps {
                let mapped = s.map(f);
                let expected: BTreeSet<u32> = model.iter().filter_map(|&r| f(r)).collect();
                agrees(&mapped, &expected, TOP + 4, name);
            }
        }
    }

    #[test]
    fn many_ranges_are_searched_not_scanned() {
        let mut s = RowSet::default();
        for k in 0..1000 {
            s.insert(k * 2);
        }
        assert_eq!(s.ranges().len(), 1000);
        assert!(s.contains(1998) && !s.contains(1999) && s.contains(0) && !s.contains(1));
        assert_eq!((s.first(), s.last()), (Some(0), Some(1998)));
    }
}
