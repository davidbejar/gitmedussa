//! Lane layout: one greedy pass that gives every commit a column (lane) and every row the edge
//! segments a renderer needs to draw that row on its own.
//!
//! # Model
//!
//! Rows are commits in a children-before-parents order (Git's `--topo-order` or
//! `--date-order`). The pass keeps a vector of *slots*. A slot is one lane; while occupied it
//! holds the row of the parent commit that the line in that lane is travelling to. For each row:
//!
//! 1. The node takes the leftmost slot that awaits this row. If none does (a branch tip), it
//!    takes the leftmost free slot.
//! 2. Every other slot that awaits this row ends here: its line bends into the node (an elbow at
//!    the parent row, [`EdgeKind::CurveIn`]).
//! 3. The first parent continues in the node's lane ([`EdgeKind::NodeToBottom`]).
//! 4. Each further parent (a merge) joins the slot that already awaits that parent, or else takes
//!    the leftmost slot that was free *before* this row; the line leaves the node sideways and
//!    bends down into that lane (an elbow at the child row, [`EdgeKind::CurveOut`]).
//! 5. Slots that ended at this row become free; trailing free slots are dropped.
//!
//! Lines never change column between their two elbows, so a lane's colour (`lane % 8`) is stable
//! along a line. Slots freed in step 5 are reused by later rows, never by the same row, so a
//! curve that ends in a column and a curve that starts in it never meet at the same node.
//!
//! The whole state between two rows is the slot vector, so the layout is resumable: a copy of the
//! slots is stored every `interval` rows (a *checkpoint*), and any window of rows is laid out by
//! replaying from the nearest checkpoint at or before its start.

use std::ops::Range;

/// Number of lane colours. A lane's colour index is `lane % LANE_COLORS`.
pub const LANE_COLORS: u16 = 8;

/// Default distance in rows between two layout checkpoints.
pub const DEFAULT_CHECKPOINT_INTERVAL: u32 = 1024;

/// Marks a free slot in the slot vector.
const FREE: u32 = u32::MAX;

/// Parent links of a history, as row indices in compressed sparse row form.
///
/// Row `r`'s parents are `parents[start[r]..start[r + 1]]`, first parent first. Every parent row
/// must be greater than its child's row (children before parents).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Graph {
    start: Vec<u32>,
    parents: Vec<u32>,
}

/// Why a [`Graph`] is not usable for layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// A parent row is not below its child, or not inside the graph.
    BadParent { row: u32, parent: u32 },
    /// The offset table is not monotonic or does not match the parent list.
    BadOffsets,
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GraphError::BadParent { row, parent } => {
                write!(
                    f,
                    "row {row} has parent row {parent}, which is not below it"
                )
            }
            GraphError::BadOffsets => write!(f, "parent offset table is inconsistent"),
        }
    }
}

impl std::error::Error for GraphError {}

impl Graph {
    /// Builds a graph from one parent list per row. Duplicate parents of one row are removed
    /// (the first occurrence is kept).
    pub fn from_lists(lists: &[Vec<u32>]) -> Graph {
        let mut g = Graph {
            start: Vec::with_capacity(lists.len() + 1),
            parents: Vec::new(),
        };
        g.start.push(0);
        for list in lists {
            g.push_row(list);
        }
        g
    }

    /// Builds a graph from raw CSR arrays and checks it.
    pub fn from_parts(start: Vec<u32>, parents: Vec<u32>) -> Result<Graph, GraphError> {
        let g = Graph { start, parents };
        g.validate()?;
        Ok(g)
    }

    /// Appends one row's parents (duplicates removed).
    pub fn push_row(&mut self, parents: &[u32]) {
        if self.start.is_empty() {
            self.start.push(0);
        }
        let begin = self.parents.len();
        for &p in parents {
            if !self.parents[begin..].contains(&p) {
                self.parents.push(p);
            }
        }
        self.start.push(self.parents.len() as u32);
    }

    /// Checks offsets and that every parent lies below its child and inside the graph.
    pub fn validate(&self) -> Result<(), GraphError> {
        if self.start.is_empty() {
            return if self.parents.is_empty() {
                Ok(())
            } else {
                Err(GraphError::BadOffsets)
            };
        }
        if self.start[0] != 0 || *self.start.last().unwrap() as usize != self.parents.len() {
            return Err(GraphError::BadOffsets);
        }
        if self.start.windows(2).any(|w| w[0] > w[1]) {
            return Err(GraphError::BadOffsets);
        }
        let n = self.len() as u32;
        for row in 0..n {
            for &p in self.parents(row) {
                if p <= row || p >= n {
                    return Err(GraphError::BadParent { row, parent: p });
                }
            }
        }
        Ok(())
    }

    /// Number of rows.
    pub fn len(&self) -> usize {
        self.start.len().saturating_sub(1)
    }

    /// True when the graph has no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Parent rows of `row`, first parent first.
    pub fn parents(&self, row: u32) -> &[u32] {
        let r = row as usize;
        &self.parents[self.start[r] as usize..self.start[r + 1] as usize]
    }

    /// The raw offset table (`len() + 1` entries).
    pub fn offsets(&self) -> &[u32] {
        &self.start
    }

    /// The raw flat parent list.
    pub fn parent_rows(&self) -> &[u32] {
        &self.parents
    }
}

/// What an edge segment does inside one row. Coordinates are row-local: the top of the row, the
/// node's centre line, and the bottom of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EdgeKind {
    /// Straight line from top to bottom in `lane` (a line passing this row).
    Vertical,
    /// Straight line from the top of the node's lane down to the node (`lane` is the node lane).
    TopToNode,
    /// Straight line from the node down to the bottom of the node's lane (`lane` is the node
    /// lane): the first parent continues in the same lane.
    NodeToBottom,
    /// From the top of `lane`, down to the centre line, a rounded elbow, then sideways into the
    /// node: a line from a child in another lane ends here.
    CurveIn,
    /// From the node sideways to `lane`, a rounded elbow, then down to the bottom of `lane`: a line
    /// to a parent that lives in another lane starts here.
    CurveOut,
}

/// One edge segment inside one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    /// What the segment does.
    pub kind: EdgeKind,
    /// The lane the segment runs in (for curves: the lane that is not the node's).
    pub lane: u16,
    /// Colour index, `0..LANE_COLORS` (always `lane % LANE_COLORS`).
    pub color: u8,
}

impl Edge {
    fn new(kind: EdgeKind, lane: u16) -> Edge {
        Edge {
            kind,
            lane,
            color: (lane % LANE_COLORS) as u8,
        }
    }
}

/// Everything needed to draw the graph part of one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowLayout {
    /// Column of the commit's node.
    pub node_lane: u16,
    /// Colour index of the node (`node_lane % LANE_COLORS`).
    pub node_color: u8,
    /// True when the commit has two or more parents.
    pub is_merge: bool,
    /// Number of lanes this row touches (highest lane used plus one).
    pub width: u16,
    /// Edge segments in this row, ordered: top-side segments by lane, then the first-parent
    /// segment, then curves to further parents in parent order.
    pub edges: Vec<Edge>,
}

/// Per-row geometry for a window, stored in flat reusable buffers (see [`Layout::window_into`]).
#[derive(Clone, Debug, Default)]
pub struct WindowBuf {
    /// One entry per row in the window.
    pub rows: Vec<WindowRow>,
    /// All edges of the window; each row refers to a sub-range.
    pub edges: Vec<Edge>,
    slots: Vec<u32>,
}

/// One row inside a [`WindowBuf`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowRow {
    /// Column of the node.
    pub node_lane: u16,
    /// Colour index of the node.
    pub node_color: u8,
    /// Two or more parents.
    pub is_merge: bool,
    /// Lanes touched by this row.
    pub width: u16,
    /// Start of this row's edges in [`WindowBuf::edges`].
    pub edge_start: u32,
    /// End (exclusive) of this row's edges in [`WindowBuf::edges`].
    pub edge_end: u32,
}

impl WindowBuf {
    /// The edges of row `i` of the window.
    pub fn edges_of(&self, i: usize) -> &[Edge] {
        let r = &self.rows[i];
        &self.edges[r.edge_start as usize..r.edge_end as usize]
    }
}

/// The result of the layout pass: node lane per row plus checkpoints for resuming.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    lanes: Vec<u16>,
    interval: u32,
    /// Checkpoint `k` holds the slots before row `k * interval`, in
    /// `cp_slots[cp_start[k]..cp_start[k + 1]]`.
    cp_start: Vec<u32>,
    cp_slots: Vec<u32>,
    width: u16,
    width_sum: u64,
}

impl Layout {
    /// Lays out the whole graph, storing a checkpoint every `interval` rows (`interval` > 0).
    pub fn compute(graph: &Graph, interval: u32) -> Layout {
        assert!(interval > 0, "checkpoint interval must be positive");
        let n = graph.len();
        let mut layout = Layout {
            lanes: Vec::with_capacity(n),
            interval,
            cp_start: Vec::with_capacity(n / interval as usize + 2),
            cp_slots: Vec::new(),
            width: 0,
            width_sum: 0,
        };
        layout.cp_start.push(0);
        let mut slots: Vec<u32> = Vec::new();
        for row in 0..n as u32 {
            if row % interval == 0 {
                layout.cp_slots.extend_from_slice(&slots);
                layout.cp_start.push(layout.cp_slots.len() as u32);
            }
            let (node, width) = step(&mut slots, row, graph.parents(row), None);
            layout.lanes.push(node);
            layout.width = layout.width.max(width);
            layout.width_sum += width as u64;
        }
        layout
    }

    /// Lays out every row in one pass from the top, without using checkpoints. Meant for tests
    /// and for checking [`Layout::window_into`]; it allocates per row.
    pub fn full_rows(graph: &Graph) -> Vec<RowLayout> {
        let mut slots: Vec<u32> = Vec::new();
        (0..graph.len() as u32)
            .map(|row| {
                let parents = graph.parents(row);
                let mut edges = Vec::new();
                let (node, width) = step(&mut slots, row, parents, Some(&mut edges));
                RowLayout {
                    node_lane: node,
                    node_color: (node % LANE_COLORS) as u8,
                    is_merge: parents.len() > 1,
                    width,
                    edges,
                }
            })
            .collect()
    }

    /// Lays out the rows in `range` into `buf`, replaying from the nearest checkpoint. Reuses the
    /// buffer's allocations. `range` is clamped to the graph.
    pub fn window_into(&self, graph: &Graph, range: Range<u32>, buf: &mut WindowBuf) {
        buf.rows.clear();
        buf.edges.clear();
        let n = self.lanes.len().min(graph.len()) as u32;
        let end = range.end.min(n);
        let start = range.start.min(end);
        if start == end {
            return;
        }
        let k = (start / self.interval) as usize;
        let cp = &self.cp_slots[self.cp_start[k] as usize..self.cp_start[k + 1] as usize];
        buf.slots.clear();
        buf.slots.extend_from_slice(cp);
        for row in k as u32 * self.interval..start {
            step(&mut buf.slots, row, graph.parents(row), None);
        }
        for row in start..end {
            let parents = graph.parents(row);
            let edge_start = buf.edges.len() as u32;
            let (node, width) = step(&mut buf.slots, row, parents, Some(&mut buf.edges));
            buf.rows.push(WindowRow {
                node_lane: node,
                node_color: (node % LANE_COLORS) as u8,
                is_merge: parents.len() > 1,
                width,
                edge_start,
                edge_end: buf.edges.len() as u32,
            });
        }
    }

    /// Convenience form of [`Layout::window_into`] that returns owned rows.
    pub fn window(&self, graph: &Graph, range: Range<u32>) -> Vec<RowLayout> {
        let mut buf = WindowBuf::default();
        self.window_into(graph, range, &mut buf);
        (0..buf.rows.len())
            .map(|i| {
                let r = buf.rows[i];
                RowLayout {
                    node_lane: r.node_lane,
                    node_color: r.node_color,
                    is_merge: r.is_merge,
                    width: r.width,
                    edges: buf.edges_of(i).to_vec(),
                }
            })
            .collect()
    }

    /// Number of rows laid out.
    pub fn len(&self) -> usize {
        self.lanes.len()
    }

    /// True when there are no rows.
    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    /// Column of row `row`'s node.
    pub fn node_lane(&self, row: u32) -> u16 {
        self.lanes[row as usize]
    }

    /// Node lane of every row.
    pub fn lanes(&self) -> &[u16] {
        &self.lanes
    }

    /// The widest row: the number of lane columns a renderer must reserve for the whole graph.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Mean row width over all rows.
    pub fn mean_width(&self) -> f64 {
        if self.lanes.is_empty() {
            0.0
        } else {
            self.width_sum as f64 / self.lanes.len() as f64
        }
    }

    /// Sum of all row widths (for the mean width).
    pub fn width_sum(&self) -> u64 {
        self.width_sum
    }

    /// Checkpoint interval in rows.
    pub fn interval(&self) -> u32 {
        self.interval
    }

    /// Raw checkpoint data `(offsets, slots)` for serialisation.
    pub fn checkpoint_parts(&self) -> (&[u32], &[u32]) {
        (&self.cp_start, &self.cp_slots)
    }

    /// Rebuilds a layout from serialised parts. Checks the parts are consistent with each other;
    /// the caller is responsible for them matching the graph.
    pub fn from_parts(
        lanes: Vec<u16>,
        interval: u32,
        cp_start: Vec<u32>,
        cp_slots: Vec<u32>,
        width: u16,
        width_sum: u64,
    ) -> Option<Layout> {
        let rows = lanes.len() as u64;
        let expected = if interval == 0 {
            return None;
        } else {
            rows.div_ceil(interval as u64)
        };
        if cp_start.len() as u64 != expected + 1
            || cp_start.first() != Some(&0)
            || *cp_start.last().unwrap() as usize != cp_slots.len()
            || cp_start.windows(2).any(|w| w[0] > w[1])
        {
            return None;
        }
        Some(Layout {
            lanes,
            interval,
            cp_start,
            cp_slots,
            width,
            width_sum,
        })
    }

    /// Bytes of heap memory held by this layout.
    pub fn heap_bytes(&self) -> usize {
        self.lanes.capacity() * 2 + self.cp_start.capacity() * 4 + self.cp_slots.capacity() * 4
    }
}

/// Lays out one row: updates `slots` (the state between rows) and, when `out` is given, appends
/// the row's edge segments. Returns the node lane and the row width. This is the only place the
/// layout rules live; the full pass, the checkpointing pass and window replay all call it, which
/// is what makes resumed windows identical to a full pass.
fn step(
    slots: &mut Vec<u32>,
    row: u32,
    parents: &[u32],
    mut out: Option<&mut Vec<Edge>>,
) -> (u16, u16) {
    // 1. Node lane: leftmost slot awaiting this row, else leftmost free slot, else a new one.
    let node = match slots.iter().position(|&s| s == row) {
        Some(i) => i,
        None => slots.iter().position(|&s| s == FREE).unwrap_or(slots.len()),
    };
    // 2. Top-side segments, left to right.
    if let Some(out) = out.as_deref_mut() {
        for (i, &s) in slots.iter().enumerate() {
            if s == row {
                out.push(Edge::new(
                    if i == node {
                        EdgeKind::TopToNode
                    } else {
                        EdgeKind::CurveIn
                    },
                    i as u16,
                ));
            } else if s != FREE {
                out.push(Edge::new(EdgeKind::Vertical, i as u16));
            }
        }
    }
    if node == slots.len() {
        slots.push(FREE);
    }
    // 3. First parent continues in the node's lane; a root frees it.
    match parents.first() {
        Some(&p0) => {
            slots[node] = p0;
            if let Some(out) = out.as_deref_mut() {
                out.push(Edge::new(EdgeKind::NodeToBottom, node as u16));
            }
        }
        None => slots[node] = FREE,
    }
    // 4. Further parents join the lane already awaiting them, else the leftmost slot that was
    //    free before this row (slots ending here still hold `row`, so they are not taken).
    for &p in parents.iter().skip(1) {
        let lane = match slots.iter().position(|&s| s == p) {
            Some(j) => j,
            None => {
                let j = slots.iter().position(|&s| s == FREE).unwrap_or(slots.len());
                if j == slots.len() {
                    slots.push(p);
                } else {
                    slots[j] = p;
                }
                j
            }
        };
        if let Some(out) = out.as_deref_mut() {
            out.push(Edge::new(EdgeKind::CurveOut, lane as u16));
        }
    }
    // 5. Lines that ended here free their slots; the vector is kept without trailing free slots.
    let width = slots.len() as u16;
    for s in slots.iter_mut() {
        if *s == row {
            *s = FREE;
        }
    }
    while slots.last() == Some(&FREE) {
        slots.pop();
    }
    (node as u16, width)
}

#[cfg(test)]
mod tests {
    use super::EdgeKind::*;
    use super::*;
    use crate::rng::Rng;

    fn e(kind: EdgeKind, lane: u16) -> Edge {
        Edge::new(kind, lane)
    }

    fn graph(lists: &[&[u32]]) -> Graph {
        Graph::from_lists(&lists.iter().map(|l| l.to_vec()).collect::<Vec<_>>())
    }

    fn row(node: u16, merge: bool, width: u16, edges: &[Edge]) -> RowLayout {
        RowLayout {
            node_lane: node,
            node_color: (node % LANE_COLORS) as u8,
            is_merge: merge,
            width,
            edges: edges.to_vec(),
        }
    }

    #[test]
    fn linear_history_stays_in_lane_zero() {
        let g = graph(&[&[1], &[2], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows,
            vec![
                row(0, false, 1, &[e(NodeToBottom, 0)]),
                row(0, false, 1, &[e(TopToNode, 0), e(NodeToBottom, 0)]),
                row(0, false, 1, &[e(TopToNode, 0)]),
            ]
        );
    }

    #[test]
    fn branch_and_merge() {
        // 0: merge of 1 (first parent, main) and 2 (feature); both fork from 3.
        let g = graph(&[&[1, 2], &[3], &[3], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows,
            vec![
                row(0, true, 2, &[e(NodeToBottom, 0), e(CurveOut, 1)]),
                row(
                    0,
                    false,
                    2,
                    &[e(TopToNode, 0), e(Vertical, 1), e(NodeToBottom, 0)]
                ),
                row(
                    1,
                    false,
                    2,
                    &[e(Vertical, 0), e(TopToNode, 1), e(NodeToBottom, 1)]
                ),
                row(0, false, 2, &[e(TopToNode, 0), e(CurveIn, 1)]),
            ]
        );
    }

    #[test]
    fn octopus_merge_opens_one_lane_per_extra_parent() {
        let g = graph(&[&[1, 2, 3], &[4], &[4], &[4], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows,
            vec![
                row(
                    0,
                    true,
                    3,
                    &[e(NodeToBottom, 0), e(CurveOut, 1), e(CurveOut, 2)]
                ),
                row(
                    0,
                    false,
                    3,
                    &[
                        e(TopToNode, 0),
                        e(Vertical, 1),
                        e(Vertical, 2),
                        e(NodeToBottom, 0)
                    ]
                ),
                row(
                    1,
                    false,
                    3,
                    &[
                        e(Vertical, 0),
                        e(TopToNode, 1),
                        e(Vertical, 2),
                        e(NodeToBottom, 1)
                    ]
                ),
                row(
                    2,
                    false,
                    3,
                    &[
                        e(Vertical, 0),
                        e(Vertical, 1),
                        e(TopToNode, 2),
                        e(NodeToBottom, 2)
                    ]
                ),
                row(
                    0,
                    false,
                    3,
                    &[e(TopToNode, 0), e(CurveIn, 1), e(CurveIn, 2)]
                ),
            ]
        );
    }

    #[test]
    fn criss_cross_merge_joins_existing_lanes() {
        // 0 merges (2, 3); 1 merges (3, 2); 2 and 3 fork from 4.
        let g = graph(&[&[2, 3], &[3, 2], &[4], &[4], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows,
            vec![
                row(0, true, 2, &[e(NodeToBottom, 0), e(CurveOut, 1)]),
                row(
                    2,
                    true,
                    3,
                    &[
                        e(Vertical, 0),
                        e(Vertical, 1),
                        e(NodeToBottom, 2),
                        e(CurveOut, 0)
                    ]
                ),
                row(
                    0,
                    false,
                    3,
                    &[
                        e(TopToNode, 0),
                        e(Vertical, 1),
                        e(Vertical, 2),
                        e(NodeToBottom, 0)
                    ]
                ),
                row(
                    1,
                    false,
                    3,
                    &[
                        e(Vertical, 0),
                        e(TopToNode, 1),
                        e(CurveIn, 2),
                        e(NodeToBottom, 1)
                    ]
                ),
                row(0, false, 2, &[e(TopToNode, 0), e(CurveIn, 1)]),
            ]
        );
    }

    #[test]
    fn several_roots_free_their_lanes() {
        // Two unrelated histories, the second starts after the first ended: lane 0 is reused.
        let g = graph(&[&[1], &[], &[3], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows.iter().map(|r| r.node_lane).collect::<Vec<_>>(),
            vec![0, 0, 0, 0]
        );
        assert_eq!(rows[1].edges, vec![e(TopToNode, 0)]);
        assert_eq!(rows[2].edges, vec![e(NodeToBottom, 0)]);

        // Two interleaved histories: the free lane 0 below row 2 is kept as a hole.
        let g = graph(&[&[2], &[3], &[], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows.iter().map(|r| r.node_lane).collect::<Vec<_>>(),
            vec![0, 1, 0, 1]
        );
        assert_eq!(rows[2].edges, vec![e(TopToNode, 0), e(Vertical, 1)]);
        assert_eq!(rows[3], row(1, false, 2, &[e(TopToNode, 1)]));
    }

    #[test]
    fn freed_lanes_are_reused_by_later_tips() {
        // Lane 1 frees at row 3 (a root); the tip at row 4 takes it rather than opening lane 3.
        let g = graph(&[&[5], &[3], &[5], &[], &[5], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows.iter().map(|r| r.node_lane).collect::<Vec<_>>(),
            vec![0, 1, 2, 1, 1, 0]
        );
        assert_eq!(
            rows[4].edges,
            vec![e(Vertical, 0), e(Vertical, 2), e(NodeToBottom, 1)]
        );
        assert_eq!(
            rows[5].edges,
            vec![e(TopToNode, 0), e(CurveIn, 1), e(CurveIn, 2)]
        );
    }

    #[test]
    fn merge_parent_does_not_reuse_a_lane_freed_in_the_same_row() {
        // Row 2 ends lane 1 (CurveIn) and opens a lane for parent 4: it must be lane 2, not 1.
        let g = graph(&[&[2], &[2], &[3, 4], &[4], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows[2],
            row(
                0,
                true,
                3,
                &[
                    e(TopToNode, 0),
                    e(CurveIn, 1),
                    e(NodeToBottom, 0),
                    e(CurveOut, 2)
                ]
            )
        );
        assert_eq!(
            rows[3],
            row(
                0,
                false,
                3,
                &[e(TopToNode, 0), e(Vertical, 2), e(NodeToBottom, 0)]
            )
        );
        assert_eq!(rows[4], row(0, false, 3, &[e(TopToNode, 0), e(CurveIn, 2)]));
    }

    #[test]
    fn merge_into_a_parent_already_awaited_joins_that_lane() {
        let g = graph(&[&[2], &[3, 2], &[3], &[]]);
        let rows = Layout::full_rows(&g);
        assert_eq!(
            rows[1],
            row(
                1,
                true,
                2,
                &[e(Vertical, 0), e(NodeToBottom, 1), e(CurveOut, 0)]
            )
        );
    }

    #[test]
    fn colours_follow_lanes_and_wrap_after_eight() {
        // An octopus with 11 parents uses lanes 0..=10.
        let mut lists: Vec<Vec<u32>> = vec![(1..=11).collect()];
        for _ in 1..=11 {
            lists.push(vec![12]);
        }
        lists.push(vec![]);
        let rows = Layout::full_rows(&Graph::from_lists(&lists));
        for r in &rows {
            assert_eq!(r.node_color as u16, r.node_lane % LANE_COLORS);
            for edge in &r.edges {
                assert_eq!(edge.color as u16, edge.lane % LANE_COLORS);
            }
        }
        assert_eq!(rows[10].node_lane, 9);
        assert_eq!(rows[10].node_color, 1);
        // Along one line (a commit and its first parent in the same lane) the colour is constant.
        assert_eq!(rows[3].node_color, Edge::new(CurveOut, 2).color);
    }

    #[test]
    fn duplicate_parents_are_dropped() {
        let g = graph(&[&[1, 1], &[]]);
        assert_eq!(g.parents(0), &[1]);
        let rows = Layout::full_rows(&g);
        assert!(!rows[0].is_merge);
    }

    #[test]
    fn graph_validation_rejects_parents_above_children() {
        let g = Graph {
            start: vec![0, 1, 1],
            parents: vec![0],
        };
        assert_eq!(
            g.validate(),
            Err(GraphError::BadParent { row: 0, parent: 0 })
        );
        let g = Graph {
            start: vec![0, 1, 1],
            parents: vec![5],
        };
        assert!(g.validate().is_err());
        let g = Graph {
            start: vec![0, 2, 1],
            parents: vec![1],
        };
        assert_eq!(g.validate(), Err(GraphError::BadOffsets));
    }

    #[test]
    fn compute_records_node_lanes_and_width() {
        let g = graph(&[&[1, 2, 3], &[4], &[4], &[4], &[]]);
        let layout = Layout::compute(&g, 2);
        assert_eq!(layout.lanes(), &[0, 0, 1, 2, 0]);
        assert_eq!(layout.width(), 3);
        assert!((layout.mean_width() - 3.0).abs() < 1e-9);
        let (starts, _) = layout.checkpoint_parts();
        assert_eq!(starts.len(), 3 + 1); // checkpoints before rows 0, 2 and 4
    }

    #[test]
    fn window_matches_full_pass_on_a_small_graph() {
        let g = graph(&[&[2, 3], &[3, 2], &[4], &[4], &[]]);
        let full = Layout::full_rows(&g);
        let layout = Layout::compute(&g, 2);
        for a in 0..=5u32 {
            for b in a..=5u32 {
                assert_eq!(
                    layout.window(&g, a..b),
                    full[a as usize..b as usize].to_vec(),
                    "{a}..{b}"
                );
            }
        }
        // Out-of-range windows are clamped.
        assert_eq!(layout.window(&g, 3..99), full[3..].to_vec());
        assert!(layout.window(&g, 7..9).is_empty());
    }

    /// Random graph in children-before-parents order: mostly first-parent chains, some merges and
    /// octopus merges, some far-away parents, several roots.
    fn random_graph(rng: &mut Rng, n: u32) -> Graph {
        let mut lists = Vec::with_capacity(n as usize);
        for r in 0..n {
            let mut ps = Vec::new();
            if r + 1 < n && !rng.chance(0.03) {
                let k = if rng.chance(0.8) {
                    1
                } else if rng.chance(0.8) {
                    2
                } else {
                    rng.range(3, 5)
                };
                for _ in 0..k {
                    let max_gap = if rng.chance(0.9) { 6 } else { 300 };
                    let gap = rng.range(1, max_gap) as u32;
                    ps.push((r + gap).min(n - 1));
                }
            }
            lists.push(ps);
        }
        Graph::from_lists(&lists)
    }

    /// Top-side and bottom-side lanes of a row: what must line up with the rows above and below.
    fn sides(r: &RowLayout) -> (Vec<u16>, Vec<u16>) {
        let mut top: Vec<u16> = r
            .edges
            .iter()
            .filter(|e| matches!(e.kind, Vertical | TopToNode | CurveIn))
            .map(|e| e.lane)
            .collect();
        let mut bottom: Vec<u16> = r
            .edges
            .iter()
            .filter(|e| matches!(e.kind, Vertical | NodeToBottom | CurveOut))
            .map(|e| e.lane)
            .collect();
        top.sort_unstable();
        top.dedup();
        bottom.sort_unstable();
        bottom.dedup();
        (top, bottom)
    }

    #[test]
    fn property_lines_are_continuous_between_rows() {
        let mut rng = Rng::new(0x5EED);
        for _ in 0..40 {
            let n = rng.range(1, 400) as u32;
            let g = random_graph(&mut rng, n);
            let rows = Layout::full_rows(&g);
            assert_eq!(rows.len(), n as usize);
            let mut prev_bottom: Vec<u16> = Vec::new();
            for (i, r) in rows.iter().enumerate() {
                let (top, bottom) = sides(r);
                assert_eq!(
                    top, prev_bottom,
                    "row {i}: top side does not continue the row above"
                );
                assert!(
                    r.edges.iter().all(|e| e.lane < r.width),
                    "row {i}: edge outside width"
                );
                assert!(r.node_lane < r.width);
                prev_bottom = bottom;
            }
            assert!(prev_bottom.is_empty(), "lines leave the last row");
        }
    }

    #[test]
    fn property_checkpoint_resume_is_identical_to_full_pass() {
        let mut rng = Rng::new(0xC0FFEE);
        for round in 0..60 {
            let n = rng.range(1, 700) as u32;
            let g = random_graph(&mut rng, n);
            let full = Layout::full_rows(&g);
            let interval = *rng.pick(&[1u32, 2, 7, 64, 1024]);
            let layout = Layout::compute(&g, interval);
            assert_eq!(
                layout.lanes(),
                full.iter().map(|r| r.node_lane).collect::<Vec<_>>()
            );
            assert_eq!(
                layout.width(),
                full.iter().map(|r| r.width).max().unwrap_or(0)
            );
            let mut buf = WindowBuf::default();
            for _ in 0..25 {
                let a = rng.below(n as u64 + 1) as u32;
                let b = (a + rng.below(90) as u32).min(n);
                layout.window_into(&g, a..b, &mut buf);
                assert_eq!(buf.rows.len(), (b - a) as usize);
                for (i, want) in full[a as usize..b as usize].iter().enumerate() {
                    let got = buf.rows[i];
                    assert_eq!(
                        (
                            got.node_lane,
                            got.node_color,
                            got.is_merge,
                            got.width,
                            buf.edges_of(i)
                        ),
                        (
                            want.node_lane,
                            want.node_color,
                            want.is_merge,
                            want.width,
                            &want.edges[..]
                        ),
                        "round {round}, interval {interval}, window {a}..{b}, row {}",
                        a as usize + i
                    );
                }
            }
        }
    }
}
