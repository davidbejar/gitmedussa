//! A checker for the [`GraphLayout`] contract, usable on any layout's output.
//!
//! The layout's property tests run it over many generated histories; the graph view may run it in
//! debug builds or tests on the rows it paints. It allocates (two small lane lists per window), so
//! it is a test and debugging tool, not something to call every frame in a release build.

use std::fmt;

use crate::commit::RowIndex;
use crate::graph::{Edge, EdgeKind, GraphLayout, RowWindow, MAX_LANE};

/// A broken invariant of the [`GraphLayout`] contract, found by [`check_window`] or
/// [`check_layout`]. Rows are numbered in the whole graph, not in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutViolation {
    /// Row 0 has a line entering at its top edge, in `lane`.
    EntersFirstRow {
        /// The lane of the line.
        lane: u16,
    },
    /// Rows do not join up: a line leaves the bottom of `row` in `lane` and nothing enters the
    /// top of `row + 1` there, or the other way round.
    Gap {
        /// The upper of the two rows.
        row: RowIndex,
        /// The lane present on one side of the boundary only.
        lane: u16,
    },
    /// A `ToNode` edge that does not end in the node's lane, or a `FromNode` edge that does not
    /// start there.
    DetachedEdge {
        /// The row of the edge.
        row: RowIndex,
        /// The edge.
        edge: Edge,
    },
    /// A lane above [`MAX_LANE`].
    LaneTooHigh {
        /// The row where it appears.
        row: RowIndex,
        /// The lane.
        lane: u16,
    },
}

impl fmt::Display for LayoutViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutViolation::EntersFirstRow { lane } => {
                write!(f, "a line enters the top of row 0 in lane {lane}")
            }
            LayoutViolation::Gap { row, lane } => write!(
                f,
                "rows {row} and {} do not join up in lane {lane}",
                row + 1
            ),
            LayoutViolation::DetachedEdge { row, edge } => {
                write!(f, "row {row}: edge {edge:?} does not touch the node")
            }
            LayoutViolation::LaneTooHigh { row, lane } => {
                write!(f, "row {row}: lane {lane} is above MAX_LANE")
            }
        }
    }
}

impl std::error::Error for LayoutViolation {}

/// Checks the rows of `window`, whose first row is row `first_row` of the graph: each row's
/// edges touch its node where they must, no lane is above [`MAX_LANE`], consecutive rows join
/// up, and, when `first_row` is 0, nothing enters the top of row 0. The bottom of the window's
/// last row is not checked (it joins a row outside the window).
pub fn check_window(window: &RowWindow, first_row: RowIndex) -> Result<(), LayoutViolation> {
    let mut above: Vec<u16> = Vec::new();
    let mut below: Vec<u16> = Vec::new();
    for (i, row) in window.iter().enumerate() {
        let index = first_row + i as RowIndex;
        if row.node_lane > MAX_LANE {
            return Err(LayoutViolation::LaneTooHigh {
                row: index,
                lane: row.node_lane,
            });
        }
        below.clear();
        for edge in row.edges {
            for lane in [edge.from_lane, edge.to_lane] {
                if lane > MAX_LANE {
                    return Err(LayoutViolation::LaneTooHigh { row: index, lane });
                }
            }
            let detached = match edge.kind {
                EdgeKind::Through => false,
                EdgeKind::ToNode => edge.to_lane != row.node_lane,
                EdgeKind::FromNode => edge.from_lane != row.node_lane,
            };
            if detached {
                return Err(LayoutViolation::DetachedEdge {
                    row: index,
                    edge: *edge,
                });
            }
            match edge.kind {
                EdgeKind::Through | EdgeKind::ToNode => below.push(edge.from_lane),
                EdgeKind::FromNode => {}
            }
        }
        // `below` holds this row's top lanes; compare them with the bottom of the row above.
        below.sort_unstable();
        below.dedup();
        if i == 0 {
            if index == 0 {
                if let Some(&lane) = below.first() {
                    return Err(LayoutViolation::EntersFirstRow { lane });
                }
            }
        } else if let Some(lane) = first_difference(&above, &below) {
            return Err(LayoutViolation::Gap {
                row: index - 1,
                lane,
            });
        }
        above.clear();
        above.extend(row.edges.iter().filter_map(|e| match e.kind {
            EdgeKind::Through | EdgeKind::FromNode => Some(e.to_lane),
            EdgeKind::ToNode => None,
        }));
        above.sort_unstable();
        above.dedup();
    }
    Ok(())
}

/// The lowest lane in exactly one of two sorted, deduplicated lane lists.
fn first_difference(a: &[u16], b: &[u16]) -> Option<u16> {
    let (mut i, mut j) = (0, 0);
    loop {
        match (a.get(i), b.get(j)) {
            (None, None) => return None,
            (Some(&x), None) => return Some(x),
            (None, Some(&y)) => return Some(y),
            (Some(&x), Some(&y)) if x == y => {
                i += 1;
                j += 1;
            }
            (Some(&x), Some(&y)) => return Some(x.min(y)),
        }
    }
}

/// Rows per window in [`check_layout`].
const CHECK_CHUNK: RowIndex = 512;

/// Checks every row of `layout` with [`check_window`], in windows that overlap by one row so that
/// the boundaries between windows are checked too.
pub fn check_layout<L: GraphLayout + ?Sized>(layout: &mut L) -> Result<(), LayoutViolation> {
    let rows = layout.row_count();
    let mut window = RowWindow::new();
    let mut start = 0;
    while start < rows {
        // One row of overlap with the previous window, so its last boundary is checked here.
        let first = start.saturating_sub(1);
        layout.fill_window(first..start + CHECK_CHUNK, &mut window);
        check_window(&window, first)?;
        start += CHECK_CHUNK;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(rows: &[(u16, &[Edge])]) -> RowWindow {
        let mut w = RowWindow::new();
        for (node, edges) in rows {
            w.push_row(*node, 0, false, edges);
        }
        w
    }

    #[test]
    fn a_linear_history_passes() {
        let w = window(&[
            (0, &[Edge::from_node(0, 0, 0)]),
            (0, &[Edge::to_node(0, 0, 0), Edge::from_node(0, 0, 0)]),
            (0, &[Edge::to_node(0, 0, 0)]),
        ]);
        assert_eq!(check_window(&w, 0), Ok(()));
    }

    #[test]
    fn a_line_entering_row_zero_is_reported_only_for_row_zero() {
        let w = window(&[(0, &[Edge::to_node(0, 0, 0), Edge::through(1, 1, 0)])]);
        assert_eq!(
            check_window(&w, 0),
            Err(LayoutViolation::EntersFirstRow { lane: 0 })
        );
        assert_eq!(check_window(&w, 7), Ok(()));
    }

    #[test]
    fn a_line_that_stops_between_rows_is_a_gap() {
        let w = window(&[
            (0, &[Edge::from_node(0, 0, 0), Edge::from_node(0, 2, 1)]),
            (0, &[Edge::to_node(0, 0, 0)]),
        ]);
        assert_eq!(
            check_window(&w, 10),
            Err(LayoutViolation::Gap { row: 10, lane: 2 })
        );
    }

    #[test]
    fn a_line_that_appears_between_rows_is_a_gap() {
        let w = window(&[
            (1, &[Edge::from_node(1, 1, 0)]),
            (1, &[Edge::to_node(1, 1, 0), Edge::through(3, 3, 0)]),
        ]);
        assert_eq!(
            check_window(&w, 4),
            Err(LayoutViolation::Gap { row: 4, lane: 3 })
        );
    }

    #[test]
    fn two_lines_may_meet_in_one_lane_at_a_boundary() {
        // A merge line joins lane 1, which already waits for the same parent.
        let w = window(&[
            (
                0,
                &[
                    Edge::through(1, 1, 2),
                    Edge::from_node(0, 0, 0),
                    Edge::from_node(0, 1, 2),
                ],
            ),
            (1, &[Edge::through(0, 0, 0), Edge::to_node(1, 1, 2)]),
        ]);
        assert_eq!(check_window(&w, 3), Ok(()));
    }

    #[test]
    fn edges_must_touch_the_node() {
        let bad_in = Edge::to_node(2, 1, 0);
        let w = window(&[(0, &[bad_in])]);
        assert_eq!(
            check_window(&w, 5),
            Err(LayoutViolation::DetachedEdge {
                row: 5,
                edge: bad_in
            })
        );
        let bad_out = Edge::from_node(3, 3, 0);
        let w = window(&[(0, &[bad_out])]);
        assert_eq!(
            check_window(&w, 5),
            Err(LayoutViolation::DetachedEdge {
                row: 5,
                edge: bad_out
            })
        );
    }

    #[test]
    fn lanes_above_max_lane_are_reported() {
        let w = window(&[(0, &[Edge::from_node(0, MAX_LANE + 1, 0)])]);
        assert_eq!(
            check_window(&w, 0),
            Err(LayoutViolation::LaneTooHigh {
                row: 0,
                lane: MAX_LANE + 1
            })
        );
        let w = window(&[(MAX_LANE + 1, &[])]);
        assert_eq!(
            check_window(&w, 0),
            Err(LayoutViolation::LaneTooHigh {
                row: 0,
                lane: MAX_LANE + 1
            })
        );
    }

    /// Serves fixed rows, to test `check_layout` across its internal window boundaries.
    struct Fixed {
        rows: Vec<(u16, Vec<Edge>)>,
    }

    impl GraphLayout for Fixed {
        fn push_commit(&mut self, _: crate::ObjectId, _: &[crate::ObjectId]) -> RowIndex {
            unreachable!()
        }
        fn row_count(&self) -> RowIndex {
            self.rows.len() as RowIndex
        }
        fn max_width(&self) -> u32 {
            1
        }
        fn fill_window(&mut self, range: std::ops::Range<RowIndex>, out: &mut RowWindow) {
            out.clear();
            let end = range.end.min(self.row_count());
            for r in range.start..end {
                let (node, edges) = &self.rows[r as usize];
                out.push_row(*node, 0, false, edges);
            }
        }
    }

    fn linear(n: usize) -> Fixed {
        let mut rows = vec![(0, vec![Edge::to_node(0, 0, 0), Edge::from_node(0, 0, 0)]); n];
        rows[0].1.remove(0);
        Fixed { rows }
    }

    #[test]
    fn a_whole_layout_is_checked_including_window_boundaries() {
        let mut ok = linear(3000);
        assert_eq!(check_layout(&mut ok), Ok(()));
        // Break the join at an arbitrary row far from the start.
        let mut broken = linear(3000);
        broken.rows[1700].1.push(Edge::from_node(0, 1, 0));
        assert_eq!(
            check_layout(&mut broken),
            Err(LayoutViolation::Gap { row: 1700, lane: 1 })
        );
        // Every boundary between the checker's own windows is checked.
        for row in [511, 512, 1023, 1024, 2047] {
            let mut broken = linear(3000);
            broken.rows[row].1.push(Edge::from_node(0, 1, 0));
            assert_eq!(
                check_layout(&mut broken),
                Err(LayoutViolation::Gap {
                    row: row as RowIndex,
                    lane: 1
                }),
                "row {row}"
            );
        }
        let mut bad_top = linear(3);
        bad_top.rows[0].1.push(Edge::through(4, 4, 0));
        assert_eq!(
            check_layout(&mut bad_top),
            Err(LayoutViolation::EntersFirstRow { lane: 4 })
        );
    }
}
