//! The commit graph's row geometry: what the layout emits and the view paints.
//!
//! # Coordinates
//!
//! A row is one commit. Geometry is row-local: the node sits on the row's centre line in
//! [`GraphRow::node_lane`]; lines enter at the top edge of the row and leave at the bottom edge,
//! each in a lane. The view turns a lane into an x position and a colour index into a colour;
//! nothing here knows pixels or palettes.
//!
//! * **Lanes** are `u16` numbers, `0..=`[`MAX_LANE`] (65,534), so more than 255 lanes work and a
//!   width in lanes always fits a `u16`. A layout must never emit a lane above [`MAX_LANE`]; one
//!   that runs out of lanes must fold extra lines into the last lane rather than panic.
//! * **Colour indices** are `u8` and unbounded in meaning: the layout picks any number, the view
//!   reduces it modulo the size of its palette. The layout never needs to know the palette size.
//!
//! # Memory at 100,000 rows
//!
//! The *read* shape ([`GraphRow`], [`Edge`]) is for the visible window only (30 to 80 rows), so
//! its cost is a few hundred bytes per frame, held in a reusable [`RowWindow`]. What matters at
//! 100,000 rows is what the layout *keeps*. The contract does not fix that, but the budget is:
//!
//! * [`Edge`] is 6 bytes. A row typically has 1 to 4 edges (about 6 to 24 bytes) and in a wide
//!   graph tens of pass-through edges; storing every edge of every row would cost 100,000 rows
//!   times 100 lanes times 6 bytes = 60 MB at 100 lanes, which is too much.
//! * So the layout keeps a few bytes per row and recomputes a window's edges by replaying from a
//!   nearby checkpoint of its internal lane state (the iteration 0 probe: 46 KB of checkpoints at
//!   100,000 rows, one every 1,024 rows).
//! * Replay has no access to the commit store, so the layout keeps the per-row input replay needs
//!   itself: the node lane and the lane changes the row makes (which lanes end at the node, which
//!   lanes open for extra parents, whether the first parent continues). It does not keep a copy of
//!   the parent ids (24 bytes or more per row). Target: about 4 to 10 bytes per row on average,
//!   under 1 MB at 100,000 rows, plus the checkpoints. The layout package owns the encoding and may
//!   refine it as long as it keeps this read shape.
//! * A window costs one replay from the checkpoint at or before its first row, so a scrollbar jump
//!   to any position costs the same as a small scroll: at most one checkpoint interval plus the
//!   visible rows. Keep a window fill well under a millisecond at 100,000 rows.
//!
//! [`RowWindow`] itself costs 8 bytes of row header plus 6 bytes per edge.

use std::ops::Range;

use crate::commit::RowIndex;
use crate::oid::ObjectId;

/// Colour index of a lane or node. The view reduces it modulo its palette size.
pub type ColorIndex = u8;

/// The highest lane number a layout may emit. Lane numbers are `u16`; keeping the top value free
/// means a width in lanes (`lane + 1`) always fits a `u16`.
pub const MAX_LANE: u16 = u16::MAX - 1;

/// What an [`Edge`] does inside one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EdgeKind {
    /// A line that passes the row without touching the node: from `from_lane` at the top edge to
    /// `to_lane` at the bottom edge. Straight when the lanes are equal; otherwise the line moves
    /// sideways inside this row (an elbow or diagonal, the view's choice).
    Through,
    /// A line that ends at the node: from `from_lane` at the top edge to the node. `to_lane` is
    /// the node's lane. Straight when `from_lane == to_lane`, otherwise an elbow into the node
    /// (a child's line from another lane ends here).
    ToNode,
    /// A line that starts at the node: from the node (`from_lane` is the node's lane) to `to_lane`
    /// at the bottom edge. Straight when the lanes are equal, otherwise an elbow out of the node
    /// (the line to a parent that lives in another lane starts here).
    FromNode,
}

/// One line segment inside one row. 6 bytes.
///
/// Both lanes are explicit, so a segment can run between two lanes neither of which is the node's
/// (a layout that compacts or shifts lines needs that).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    /// Lane at the start of the segment (the top edge, or the node for [`EdgeKind::FromNode`]).
    pub from_lane: u16,
    /// Lane at the end of the segment (the bottom edge, or the node for [`EdgeKind::ToNode`]).
    pub to_lane: u16,
    /// What the segment does.
    pub kind: EdgeKind,
    /// Colour index of the line.
    pub color: ColorIndex,
}

impl Edge {
    /// A pass-through line from `from_lane` (top) to `to_lane` (bottom).
    pub fn through(from_lane: u16, to_lane: u16, color: ColorIndex) -> Edge {
        Edge {
            from_lane,
            to_lane,
            kind: EdgeKind::Through,
            color,
        }
    }

    /// A line from `from_lane` (top) ending at the node in `node_lane`.
    pub fn to_node(from_lane: u16, node_lane: u16, color: ColorIndex) -> Edge {
        Edge {
            from_lane,
            to_lane: node_lane,
            kind: EdgeKind::ToNode,
            color,
        }
    }

    /// A line starting at the node in `node_lane` and reaching `to_lane` (bottom).
    pub fn from_node(node_lane: u16, to_lane: u16, color: ColorIndex) -> Edge {
        Edge {
            from_lane: node_lane,
            to_lane,
            kind: EdgeKind::FromNode,
            color,
        }
    }

    /// True when the segment stays in one lane (no elbow).
    pub fn is_straight(&self) -> bool {
        self.from_lane == self.to_lane
    }
}

/// Everything the view needs to paint the graph part of one row. Borrows from a [`RowWindow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphRow<'a> {
    /// The lane of the commit's node.
    pub node_lane: u16,
    /// The colour index of the node.
    pub node_color: ColorIndex,
    /// True for a commit with two or more parents (the view draws a merge dot, not an avatar).
    pub is_merge: bool,
    /// The segments crossing or touching this row, in paint order (first is painted first).
    pub edges: &'a [Edge],
}

impl GraphRow<'_> {
    /// The number of lanes this row uses: the highest lane touched, plus one.
    pub fn width(&self) -> u32 {
        let highest = self
            .edges
            .iter()
            .flat_map(|e| [e.from_lane, e.to_lane])
            .fold(self.node_lane, u16::max);
        u32::from(highest) + 1
    }
}

/// Row header inside a [`RowWindow`]: 8 bytes.
#[derive(Clone, Copy, Debug)]
struct RowHeader {
    node_lane: u16,
    node_color: ColorIndex,
    is_merge: bool,
    edge_start: u32,
}

/// A reusable window of consecutive graph rows: the buffer a layout fills and the view reads.
///
/// Filled by [`GraphLayout::fill_window`] every frame for the visible rows; `clear` keeps the
/// allocations, so nothing is allocated once it has warmed up. Row `0` is the first row of the
/// requested range, not the first row of the graph.
#[derive(Debug, Default)]
pub struct RowWindow {
    headers: Vec<RowHeader>,
    edges: Vec<Edge>,
}

impl RowWindow {
    /// An empty window.
    pub fn new() -> RowWindow {
        RowWindow::default()
    }

    /// Removes all rows, keeping the allocations.
    pub fn clear(&mut self) {
        self.headers.clear();
        self.edges.clear();
    }

    /// Appends one row (the layout side).
    pub fn push_row(
        &mut self,
        node_lane: u16,
        node_color: ColorIndex,
        is_merge: bool,
        edges: &[Edge],
    ) {
        self.headers.push(RowHeader {
            node_lane,
            node_color,
            is_merge,
            edge_start: self.edges.len() as u32,
        });
        self.edges.extend_from_slice(edges);
    }

    /// Number of rows in the window.
    pub fn len(&self) -> usize {
        self.headers.len()
    }

    /// True when the window has no rows.
    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }

    /// The `index`th row of the window, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<GraphRow<'_>> {
        let header = self.headers.get(index)?;
        let start = header.edge_start as usize;
        let end = self
            .headers
            .get(index + 1)
            .map_or(self.edges.len(), |next| next.edge_start as usize);
        Some(GraphRow {
            node_lane: header.node_lane,
            node_color: header.node_color,
            is_merge: header.is_merge,
            edges: &self.edges[start..end],
        })
    }

    /// The rows in order.
    pub fn iter(&self) -> impl Iterator<Item = GraphRow<'_>> + '_ {
        (0..self.len()).filter_map(|i| self.get(i))
    }

    /// The widest row of the window, in lanes (0 when empty).
    pub fn max_width(&self) -> u32 {
        self.iter().map(|row| row.width()).max().unwrap_or(0)
    }
}

/// The incremental lane layout: commits go in one at a time in display order, rows come out for
/// any window.
///
/// Implemented by the layout package. Owned by the graph view's model on the main thread, next to
/// the commit store: the model calls `push_commit` once per commit of each batch that arrives
/// (see [`LoadEvent`](crate::LoadEvent)), and the view calls `fill_window` for the visible rows
/// when it paints, on the same thread, with no lock. It is object safe, so it can sit behind
/// `Box<dyn GraphLayout>`.
///
/// # Input order
///
/// Commits arrive in display order, which is Git's `--date-order` or `--topo-order`: every child
/// comes before all of its parents. The commits keep arriving while the user already scrolls the
/// part that is loaded, so the layout must work with a prefix of the history: a parent that has
/// not arrived yet is simply a line that is still open at the bottom of the last row.
///
/// # Contract
///
/// * **Rows never change.** Once a row has been emitted, later pushes do not alter it. The view
///   may cache and paint it without asking again. With children before parents, a row's geometry
///   depends only on the commits above it, so an online layout can meet this; what it gives up
///   is look-ahead compaction (moving a line left because of commits further down). A layout
///   that wants that must say so to the maintainer first.
/// * **Rows join up.** The set of lanes where lines leave the bottom of row `r` (the `to_lane` of
///   its [`EdgeKind::Through`] and [`EdgeKind::FromNode`] edges) equals the set of lanes where
///   lines enter the top of row `r + 1` (the `from_lane` of its `Through` and
///   [`EdgeKind::ToNode`] edges). Two segments may meet in one lane at a row boundary (a merge
///   line joining a lane that already waits for the same parent). This is what lets the view
///   paint each row in isolation. Row 0 has no edge entering at its top. The last row may leave
///   lines open at its bottom (parents that have not arrived).
/// * **Same rows as the store.** The model pushes every row the store appended, so after it has
///   handled the queued events `row_count()` equals the store's. A view that paints between two
///   events asks for no row at or past `row_count()` (a `fill_window` range is clamped anyway).
/// * **A parent that never arrives** (a shallow clone, or a parent outside the walk) leaves its
///   line open down to the last row. Nothing is retracted and nothing fails.
/// * **Bad input never panics.** A parent that arrived before its child, a duplicated id, or
///   a duplicated parent is treated as a new line; the layout stays consistent, the picture may
///   be odd.
/// * **Lanes** stay within [`MAX_LANE`]; see the module documentation.
pub trait GraphLayout {
    /// Adds the next commit in display order, with its parents (first parent first). Returns the
    /// row index it got, which equals [`row_count`](GraphLayout::row_count) before the call.
    fn push_commit(&mut self, id: ObjectId, parents: &[ObjectId]) -> RowIndex;

    /// The number of rows laid out so far.
    fn row_count(&self) -> RowIndex;

    /// The widest row so far, in lanes (0 when empty). Never decreases while commits are added.
    fn max_width(&self) -> u32;

    /// Clears `out`, then fills it with the rows of `range`, clamped to `0..row_count()`. An
    /// empty or inverted range, or one past the end, leaves `out` empty.
    ///
    /// Takes `&mut self` on purpose: replaying from a checkpoint needs scratch lane state, and
    /// the layout can keep that in itself and reuse it every frame, with no per-frame allocation
    /// and no interior mutability. Both calls happen on the main thread (see above), so this
    /// costs nothing.
    fn fill_window(&mut self, range: Range<RowIndex>, out: &mut RowWindow);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_is_six_bytes_and_a_window_row_header_eight() {
        assert_eq!(std::mem::size_of::<Edge>(), 6);
        assert_eq!(std::mem::size_of::<RowHeader>(), 8);
    }

    #[test]
    fn edge_constructors_set_kind_lanes_and_colour() {
        let e = Edge::through(3, 5, 2);
        assert_eq!(
            (e.kind, e.from_lane, e.to_lane, e.color),
            (EdgeKind::Through, 3, 5, 2)
        );
        let e = Edge::to_node(7, 4, 1);
        assert_eq!(
            (e.kind, e.from_lane, e.to_lane, e.color),
            (EdgeKind::ToNode, 7, 4, 1)
        );
        let e = Edge::from_node(4, 9, 6);
        assert_eq!(
            (e.kind, e.from_lane, e.to_lane, e.color),
            (EdgeKind::FromNode, 4, 9, 6)
        );
    }

    #[test]
    fn straight_means_one_lane() {
        assert!(Edge::through(2, 2, 0).is_straight());
        assert!(!Edge::through(2, 3, 0).is_straight());
        assert!(Edge::to_node(4, 4, 0).is_straight());
        assert!(!Edge::from_node(4, 1, 0).is_straight());
    }

    #[test]
    fn lanes_beyond_255_are_kept() {
        let e = Edge::through(300, 1000, 0);
        assert_eq!((e.from_lane, e.to_lane), (300, 1000));
        assert_eq!(MAX_LANE, 65_534);
    }

    #[test]
    fn a_row_is_as_wide_as_its_highest_lane_plus_one() {
        let edges = [Edge::through(0, 0, 0), Edge::from_node(2, 300, 1)];
        let row = GraphRow {
            node_lane: 2,
            node_color: 1,
            is_merge: true,
            edges: &edges,
        };
        assert_eq!(row.width(), 301);
        let lone = GraphRow {
            node_lane: 0,
            node_color: 0,
            is_merge: false,
            edges: &[],
        };
        assert_eq!(lone.width(), 1);
    }

    #[test]
    fn a_window_returns_rows_in_order_with_their_own_edges() {
        let mut w = RowWindow::new();
        assert!(w.is_empty());
        assert_eq!(w.max_width(), 0);
        w.push_row(0, 0, false, &[Edge::from_node(0, 0, 0)]);
        w.push_row(1, 3, true, &[]);
        w.push_row(
            2,
            5,
            false,
            &[Edge::through(0, 0, 0), Edge::to_node(4, 2, 4)],
        );
        assert_eq!(w.len(), 3);
        assert_eq!(w.get(0).unwrap().edges.len(), 1);
        let second = w.get(1).unwrap();
        assert_eq!(
            (second.node_lane, second.node_color, second.is_merge),
            (1, 3, true)
        );
        assert!(second.edges.is_empty());
        let third = w.get(2).unwrap();
        assert_eq!(third.edges[1], Edge::to_node(4, 2, 4));
        assert!(w.get(3).is_none());
        assert_eq!(w.iter().count(), 3);
        assert_eq!(w.max_width(), 5);
    }

    #[test]
    fn clear_empties_the_window_and_it_can_be_refilled() {
        let mut w = RowWindow::new();
        w.push_row(0, 0, false, &[Edge::through(0, 0, 0)]);
        w.clear();
        assert!(w.is_empty());
        assert!(w.get(0).is_none());
        w.push_row(4, 1, false, &[]);
        assert_eq!(w.len(), 1);
        assert_eq!(w.get(0).unwrap().node_lane, 4);
        assert!(w.get(0).unwrap().edges.is_empty());
    }

    /// A trivial layout for the contract tests: every commit in lane 0, no merge handling.
    #[derive(Default)]
    struct OneLane {
        rows: u32,
    }

    impl GraphLayout for OneLane {
        fn push_commit(&mut self, _id: ObjectId, _parents: &[ObjectId]) -> RowIndex {
            self.rows += 1;
            self.rows - 1
        }
        fn row_count(&self) -> RowIndex {
            self.rows
        }
        fn max_width(&self) -> u32 {
            u32::from(self.rows > 0)
        }
        fn fill_window(&mut self, range: Range<RowIndex>, out: &mut RowWindow) {
            out.clear();
            for _ in range.start..range.end.min(self.rows) {
                out.push_row(0, 0, false, &[Edge::through(0, 0, 0)]);
            }
        }
    }

    fn oid(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    #[test]
    fn a_layout_is_driven_through_a_trait_object_while_commits_stream_in() {
        let mut layout: Box<dyn GraphLayout> = Box::<OneLane>::default();
        assert_eq!(layout.row_count(), 0);
        assert_eq!(layout.push_commit(oid(3), &[oid(2)]), 0);
        assert_eq!(layout.push_commit(oid(2), &[oid(1)]), 1);
        let mut window = RowWindow::new();
        layout.fill_window(0..10, &mut window);
        assert_eq!(window.len(), 2);
        // More commits arrive; the rows already seen are still available and unchanged.
        assert_eq!(layout.push_commit(oid(1), &[]), 2);
        layout.fill_window(1..3, &mut window);
        assert_eq!(window.len(), 2);
        layout.fill_window(5..9, &mut window);
        assert!(window.is_empty());
        assert_eq!(layout.max_width(), 1);
    }
}
