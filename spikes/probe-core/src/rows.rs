//! The row API: the boundary both probes use.
//!
//! Pull-based and toolkit-neutral. A probe asks for the rows it is about to draw
//! ([`Snapshot::rows`]) and gets plain data: text as `&str`, colours as small indices, the graph
//! as lane numbers and edge segments. [`Rows::fill`] reuses the buffers of an existing [`Rows`],
//! so calling it every frame for the visible 30 to 80 rows allocates nothing once warm.

use std::ops::Range;

use crate::layout::{Edge, WindowBuf};
use crate::snapshot::{RefChip, Snapshot};

/// Length of the short SHA shown in rows.
pub const SHORT_SHA_LEN: usize = 7;

/// How dates are formatted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateStyle {
    /// `3 days ago`, measured from [`RowOptions::now`].
    #[default]
    Relative,
    /// `2026-11-27 11:20` in the author's own UTC offset.
    Absolute,
}

/// Options for [`Snapshot::rows`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowOptions {
    /// Date format.
    pub date_style: DateStyle,
    /// "Now" for relative dates, seconds since the Unix epoch. `None` uses
    /// [`Snapshot::reference_time`] (the newest commit), so both probes print the same text.
    pub now: Option<i64>,
}

/// Everything needed to draw one row. All text borrows from the snapshot or from the [`Rows`]
/// buffer it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    /// Absolute row number (0 is the top of the graph).
    pub index: u32,
    /// First [`SHORT_SHA_LEN`] hex digits of the commit id.
    pub short_sha: &'a str,
    /// Subject line.
    pub subject: &'a str,
    /// Author name.
    pub author_name: &'a str,
    /// Author email.
    pub author_email: &'a str,
    /// One or two letters for the avatar placeholder.
    pub author_initials: &'a str,
    /// Avatar colour index, `0..AVATAR_COLORS`, stable per email.
    pub avatar_color: u8,
    /// Formatted date (relative or absolute, see [`RowOptions`]).
    pub date: &'a str,
    /// Ref chips, in display order.
    pub refs: &'a [RefChip<'a>],
    /// Column of the node.
    pub node_lane: u16,
    /// Colour index of the node, `0..LANE_COLORS`.
    pub node_color: u8,
    /// Two or more parents (draw the merge dot instead of an avatar, as in the mockup).
    pub is_merge: bool,
    /// Lanes this row touches.
    pub width: u16,
    /// Edge segments crossing this row.
    pub edges: &'a [Edge],
}

#[derive(Clone, Copy, Debug, Default)]
struct RowText {
    sha: u32,
    date_start: u32,
    date_end: u32,
    chip_start: u32,
    chip_end: u32,
}

/// A window of rows, with reusable buffers.
#[derive(Debug)]
pub struct Rows<'s> {
    snap: &'s Snapshot,
    first: u32,
    window: WindowBuf,
    text: String,
    meta: Vec<RowText>,
    chips: Vec<RefChip<'s>>,
    max_width: u16,
}

impl<'s> Rows<'s> {
    /// An empty window over `snap`.
    pub fn new(snap: &'s Snapshot) -> Rows<'s> {
        Rows {
            snap,
            first: 0,
            window: WindowBuf::default(),
            text: String::new(),
            meta: Vec::new(),
            chips: Vec::new(),
            max_width: 0,
        }
    }

    /// Replaces the contents with the rows in `range` (clamped to the snapshot; an inverted
    /// range is empty), reusing this value's buffers.
    pub fn fill(&mut self, range: Range<u32>, options: &RowOptions) {
        let _ = (range, options);
        todo!("Rows::fill")
    }

    /// Number of rows in the window.
    pub fn len(&self) -> usize {
        self.meta.len()
    }

    /// True when the window holds no rows.
    pub fn is_empty(&self) -> bool {
        self.meta.is_empty()
    }

    /// The absolute row range held (after clamping).
    pub fn range(&self) -> Range<u32> {
        self.first..self.first + self.meta.len() as u32
    }

    /// Widest row in the window, in lanes.
    pub fn max_width(&self) -> u16 {
        self.max_width
    }

    /// Row `i` of the window (`0..len()`), not the absolute row number.
    pub fn get(&self, i: usize) -> Row<'_> {
        let _ = i;
        todo!("Rows::get")
    }

    /// All rows of the window in order.
    pub fn iter(&self) -> impl Iterator<Item = Row<'_>> + '_ {
        (0..self.len()).map(move |i| self.get(i))
    }

    /// Heap bytes reserved by the buffers (for checking that refills do not grow them).
    pub fn capacity_bytes(&self) -> usize {
        self.text.capacity()
            + self.meta.capacity() * std::mem::size_of::<RowText>()
            + self.chips.capacity() * std::mem::size_of::<RefChip<'_>>()
            + self.window.rows.capacity() * std::mem::size_of::<crate::layout::WindowRow>()
            + self.window.edges.capacity() * std::mem::size_of::<Edge>()
    }
}

impl Snapshot {
    /// The rows in `range`, ready to draw. Equivalent to [`Rows::new`] then [`Rows::fill`].
    pub fn rows(&self, range: Range<u32>, options: &RowOptions) -> Rows<'_> {
        let mut rows = Rows::new(self);
        rows.fill(range, options);
        rows
    }

    /// First row (from the top) whose id starts with the hexadecimal `prefix` (either case).
    /// Returns `None` for an empty, too long or non-hex prefix, or when nothing matches.
    /// A linear scan: about a millisecond at 100,000 commits.
    pub fn find_by_sha_prefix(&self, prefix: &str) -> Option<u32> {
        let _ = prefix;
        todo!("find_by_sha_prefix")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LANE_COLORS;
    use crate::snapshot::tests::{id, rec, sample};
    use crate::snapshot::ChipKind;

    #[test]
    fn rows_carry_text_graph_and_chips() {
        let s = sample();
        let rows = s.rows(0..4, &RowOptions::default());
        assert_eq!(rows.len(), 4);
        assert_eq!(rows.range(), 0..4);
        let r0 = rows.get(0);
        assert_eq!(r0.index, 0);
        assert_eq!(r0.short_sha, &id(0).to_hex()[..7]);
        assert_eq!(r0.subject, "Merge branch 'feature' into main");
        assert_eq!(r0.author_name, "Ada Lovelace");
        assert_eq!(r0.author_email, "ada.lovelace@example.com");
        assert_eq!(r0.author_initials, "AL");
        assert_eq!(r0.avatar_color, s.avatar_color(0));
        assert_eq!(r0.date, "just now");
        assert!(r0.is_merge);
        assert_eq!(r0.refs.iter().map(|c| (c.kind, c.name)).collect::<Vec<_>>(), vec![
            (ChipKind::Branch, "main"),
            (ChipKind::Tag, "v2.0")
        ]);
        assert!(r0.refs[0].is_head && r0.refs[0].on_remote);
        let r3 = rows.get(3);
        assert_eq!(r3.date, "3 minutes ago");
        assert_eq!(r3.author_initials, "ZÅ");
        assert_eq!(r3.refs.len(), 2);
        assert_eq!(rows.get(1).refs.len(), 0);

        // Graph data equals the layout window.
        let lay = s.layout().window(s.graph(), 0..4);
        for (i, want) in lay.iter().enumerate() {
            let r = rows.get(i);
            assert_eq!((r.node_lane, r.node_color, r.is_merge, r.width, r.edges), (
                want.node_lane,
                want.node_color,
                want.is_merge,
                want.width,
                &want.edges[..]
            ));
            assert!((r.node_color as u16) < LANE_COLORS);
        }
        assert_eq!(rows.max_width(), 2);
        assert_eq!(rows.iter().count(), 4);
    }

    #[test]
    fn date_styles_and_explicit_now() {
        let s = sample();
        let abs = s.rows(3..4, &RowOptions { date_style: DateStyle::Absolute, now: None });
        // 1_700_000_000 - 180 at +01:00.
        assert_eq!(abs.get(0).date, "2023-11-14 23:10");
        let later = s.rows(0..1, &RowOptions { date_style: DateStyle::Relative, now: Some(1_700_000_000 + 3 * 86_400) });
        assert_eq!(later.get(0).date, "3 days ago");
    }

    #[test]
    fn range_edge_cases() {
        let s = sample();
        let o = RowOptions::default();
        assert!(s.rows(2..2, &o).is_empty());
        #[allow(clippy::reversed_empty_ranges)]
        let inverted = s.rows(3..1, &o);
        assert!(inverted.is_empty());
        let clamped = s.rows(2..100, &o);
        assert_eq!(clamped.range(), 2..4);
        assert_eq!(clamped.get(0).index, 2);
        assert_eq!(clamped.get(1).subject, "Initial commit");
        assert!(s.rows(10..20, &o).is_empty());
        assert_eq!(s.rows(0..u32::MAX, &o).len(), 4);
        assert_eq!(s.rows(3..4, &o).max_width(), 2);
        assert_eq!(s.rows(0..0, &o).max_width(), 0);

        let empty = Snapshot::from_records([]);
        assert!(empty.rows(0..10, &o).is_empty());
        assert_eq!(empty.find_by_sha_prefix("ab"), None);
    }

    #[test]
    fn refill_gives_the_same_rows_and_stops_allocating() {
        let records: Vec<_> = (0..3000u32)
            .map(|i| {
                let mut ps = vec![];
                if i + 1 < 3000 {
                    ps.push(i + 1);
                }
                if i % 5 == 0 && i + 40 < 3000 {
                    ps.push(i + 40);
                }
                rec(i, &ps, ["A B", "C D"][i as usize % 2], "subject")
            })
            .collect();
        let s = Snapshot::from_records(records);
        let o = RowOptions::default();
        let mut reused = Rows::new(&s);
        for start in [0u32, 1500, 1020, 2950, 10, 1024] {
            reused.fill(start..start + 60, &o);
            let fresh = s.rows(start..start + 60, &o);
            assert_eq!(reused.iter().collect::<Vec<_>>(), fresh.iter().collect::<Vec<_>>(), "start {start}");
        }
        let warm = reused.capacity_bytes();
        for start in (0..2900).step_by(37) {
            reused.fill(start..start + 60, &o);
        }
        assert_eq!(reused.capacity_bytes(), warm, "buffers grew after warm-up");
    }

    #[test]
    fn find_by_sha_prefix() {
        let s = sample();
        let full = id(2).to_hex();
        assert_eq!(s.find_by_sha_prefix(&full), Some(2));
        assert_eq!(s.find_by_sha_prefix(&full[..7]), Some(2));
        assert_eq!(s.find_by_sha_prefix(&full[..7].to_uppercase()), Some(2));
        assert_eq!(s.find_by_sha_prefix(&full[..5]), Some(2));
        assert_eq!(s.find_by_sha_prefix("0000000"), Some(0));
        // Ids start with the row number in hex: "00000003...".
        assert_eq!(s.find_by_sha_prefix("00000003"), Some(3));
        assert_eq!(s.find_by_sha_prefix("ffff"), None);
        assert_eq!(s.find_by_sha_prefix(""), None);
        assert_eq!(s.find_by_sha_prefix("xyz"), None);
        assert_eq!(s.find_by_sha_prefix(&format!("{full}0")), None);
    }
}
