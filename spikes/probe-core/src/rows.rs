//! The row API: the boundary both probes use.
//!
//! Pull-based and toolkit-neutral. A probe asks for the rows it is about to draw
//! ([`Snapshot::rows`]) and gets plain data: text as `&str`, colours as small indices, the graph
//! as lane numbers and edge segments. [`Rows::fill`] reuses the buffers of an existing [`Rows`],
//! so calling it every frame for the visible 30 to 80 rows allocates nothing once warm.

use std::ops::Range;

use crate::date::{format_absolute, format_relative};
use crate::history::{nibble, push_hex};
use crate::layout::{Edge, WindowBuf};
use crate::snapshot::{RefChip, Snapshot};

/// Length of the short SHA shown in rows.
pub const SHORT_SHA_LEN: usize = 7;

/// Lane colours as `0xRRGGBB`, indexed by `node_color` and `Edge::color` (from the approved
/// main-window mockup, `docs/design/mockup/Main.dc.html`).
pub const LANE_PALETTE: [u32; crate::layout::LANE_COLORS as usize] = [
    0x2BC4E0, 0x4C8DFF, 0xA56BFF, 0xF062B5, 0xFF5D5D, 0xFF9A3D, 0xF2C94C, 0x4CD964,
];

/// Avatar background colours as `0xRRGGBB`, indexed by `avatar_color`. The first six are the
/// mockup's author colours; the last two are added in the same muted style.
pub const AVATAR_PALETTE: [u32; crate::snapshot::AVATAR_COLORS as usize] = [
    0x4F46A8, 0x36639F, 0xA63D5F, 0x2B7566, 0x995317, 0x7A4A9E, 0x3D6E2F, 0x8A3B2E,
];

/// Reference row geometry in logical pixels, from the mockup's graph code. A lane's centre is
/// `pad + lane * lane_width + lane_width / 2`; the node centre is at half the row height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    /// Row height.
    pub row_height: u16,
    /// Width of one lane column.
    pub lane_width: u16,
    /// Diameter of the avatar node (ordinary commits).
    pub node_diameter: u16,
    /// Diameter of the merge dot (merge commits).
    pub merge_dot_diameter: u16,
    /// Radius of the rounded elbow of `CurveIn` and `CurveOut`.
    pub elbow_radius: u16,
    /// Padding left and right of the lanes.
    pub pad: u16,
    /// Stroke width of edges.
    pub stroke: u16,
}

/// The mockup's default (comfortable) row geometry.
pub const GEOMETRY: Geometry = Geometry {
    row_height: 34,
    lane_width: 30,
    node_diameter: 26,
    merge_dot_diameter: 10,
    elbow_radius: 8,
    pad: 6,
    stroke: 2,
};

/// The mockup's compact row geometry.
pub const GEOMETRY_COMPACT: Geometry = Geometry {
    row_height: 28,
    lane_width: 26,
    node_diameter: 22,
    merge_dot_diameter: 8,
    elbow_radius: 7,
    pad: 5,
    stroke: 2,
};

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
        let snap = self.snap;
        let end = range.end.min(snap.row_count());
        let start = range.start.min(end);
        self.first = start;
        self.text.clear();
        self.meta.clear();
        self.chips.clear();
        snap.layout
            .window_into(&snap.graph, start..end, &mut self.window);
        self.max_width = self.window.rows.iter().map(|r| r.width).max().unwrap_or(0);
        let now = options.now.unwrap_or(snap.reference_time);
        for row in start..end {
            let sha = self.text.len();
            push_hex(&mut self.text, &snap.id(row)[..SHORT_SHA_LEN.div_ceil(2)]);
            self.text.truncate(sha + SHORT_SHA_LEN);
            let date_start = self.text.len();
            match options.date_style {
                DateStyle::Relative => format_relative(&mut self.text, snap.author_time(row), now),
                DateStyle::Absolute => format_absolute(
                    &mut self.text,
                    snap.author_time(row),
                    snap.author_tz_minutes(row),
                ),
            }
            let date_end = self.text.len();
            let chip_start = self.chips.len();
            for i in snap.chip_range(row) {
                self.chips.push(snap.chip(i));
            }
            self.meta.push(RowText {
                sha: sha as u32,
                date_start: date_start as u32,
                date_end: date_end as u32,
                chip_start: chip_start as u32,
                chip_end: self.chips.len() as u32,
            });
        }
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
        let m = self.meta[i];
        let w = self.window.rows[i];
        let row = self.first + i as u32;
        let snap = self.snap;
        let author = snap.author_of(row);
        Row {
            index: row,
            short_sha: &self.text[m.sha as usize..m.sha as usize + SHORT_SHA_LEN],
            subject: snap.subject(row),
            author_name: snap.author_name(author),
            author_email: snap.author_email(author),
            author_initials: snap.author_initials(author),
            avatar_color: snap.avatar_color(author),
            date: &self.text[m.date_start as usize..m.date_end as usize],
            refs: &self.chips[m.chip_start as usize..m.chip_end as usize],
            node_lane: w.node_lane,
            node_color: w.node_color,
            is_merge: w.is_merge,
            width: w.width,
            edges: self.window.edges_of(i),
        }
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
        let p = prefix.as_bytes();
        if p.is_empty() || p.len() > self.hash_len() * 2 {
            return None;
        }
        let full = p.len() / 2;
        let mut bytes = [0u8; 32];
        for (i, pair) in p.chunks_exact(2).enumerate() {
            bytes[i] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        let half = if p.len() % 2 == 1 {
            Some(nibble(p[p.len() - 1])?)
        } else {
            None
        };
        (0..self.row_count()).find(|&row| {
            let id = self.id(row);
            id[..full] == bytes[..full] && half.is_none_or(|h| id[full] >> 4 == h)
        })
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
        assert_eq!(
            r0.refs.iter().map(|c| (c.kind, c.name)).collect::<Vec<_>>(),
            vec![(ChipKind::Branch, "main"), (ChipKind::Tag, "v2.0")]
        );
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
            assert_eq!(
                (r.node_lane, r.node_color, r.is_merge, r.width, r.edges),
                (
                    want.node_lane,
                    want.node_color,
                    want.is_merge,
                    want.width,
                    &want.edges[..]
                )
            );
            assert!((r.node_color as u16) < LANE_COLORS);
        }
        assert_eq!(rows.max_width(), 2);
        assert_eq!(rows.iter().count(), 4);
    }

    #[test]
    fn date_styles_and_explicit_now() {
        let s = sample();
        let abs = s.rows(
            3..4,
            &RowOptions {
                date_style: DateStyle::Absolute,
                now: None,
            },
        );
        // 1_700_000_000 - 180 at +01:00.
        assert_eq!(abs.get(0).date, "2023-11-14 23:10");
        let later = s.rows(
            0..1,
            &RowOptions {
                date_style: DateStyle::Relative,
                now: Some(1_700_000_000 + 3 * 86_400),
            },
        );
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
            assert_eq!(
                reused.iter().collect::<Vec<_>>(),
                fresh.iter().collect::<Vec<_>>(),
                "start {start}"
            );
        }
        let warm = reused.capacity_bytes();
        for start in (0..2900).step_by(37) {
            reused.fill(start..start + 60, &o);
        }
        assert_eq!(reused.capacity_bytes(), warm, "buffers grew after warm-up");
    }

    #[test]
    fn palettes_and_geometry_are_consistent() {
        assert_eq!(LANE_PALETTE.len(), LANE_COLORS as usize);
        assert_eq!(
            AVATAR_PALETTE.len(),
            crate::snapshot::AVATAR_COLORS as usize
        );
        for g in [GEOMETRY, GEOMETRY_COMPACT] {
            assert!(g.node_diameter <= g.lane_width && g.node_diameter <= g.row_height);
            assert!(g.elbow_radius * 2 <= g.lane_width && g.elbow_radius * 2 <= g.row_height);
            assert!(g.merge_dot_diameter < g.node_diameter);
        }
    }

    #[test]
    fn find_by_sha_prefix() {
        let s = sample();
        let full = id(2).to_hex();
        assert_eq!(s.find_by_sha_prefix(&full), Some(2));
        // The test ids are "0000000<row>" followed by more digits, so 8 digits are unique.
        assert_eq!(s.find_by_sha_prefix(&full[..8]), Some(2));
        assert_eq!(s.find_by_sha_prefix(&full[..9]), Some(2)); // odd length
        assert_eq!(s.find_by_sha_prefix(&full.to_uppercase()), Some(2));
        // An ambiguous prefix gives the topmost match.
        assert_eq!(s.find_by_sha_prefix("0000000"), Some(0));
        // Ids start with the row number in hex: "00000003...".
        assert_eq!(s.find_by_sha_prefix("00000003"), Some(3));
        assert_eq!(s.find_by_sha_prefix("ffff"), None);
        assert_eq!(s.find_by_sha_prefix(""), None);
        assert_eq!(s.find_by_sha_prefix("xyz"), None);
        assert_eq!(s.find_by_sha_prefix(&format!("{full}0")), None);
    }
}
