//! The graph's geometry as pure functions of numbers: where lanes sit, which quads and curves a
//! row needs, how wide the graph column is, which labels fit. No GPUI: the view paints what these
//! return, and the tests check them without a window.
//!
//! Lengths are logical pixels, row-local: x from the left of the graph cell, y from the top of
//! the row. Every rectangle is made of whole device pixels at the scale it is asked for (GPUI
//! rule P10), so a two-pixel line is as thick at 1.25 or 1.5 as at 2.

use gitmedussa_core::{EdgeKind, GraphRow, RowIndex};
use std::ops::Range;

/// The height of every row.
pub const ROW_H: f32 = 34.;
/// The distance between two lanes.
pub const LANE_W: f32 = 30.;
/// The space left of lane 0 and, with it, right of the last lane.
pub const PAD: f32 = 6.;
/// The thickness of a lane line.
pub const LINE_W: f32 = 2.;
/// The diameter of the avatar of a commit.
pub const NODE: f32 = 26.;
/// The diameter of a merge dot.
pub const DOT: f32 = 10.;
/// The ring of background colour around a merge dot, on each side.
pub const DOT_RING: f32 = 2.5;
/// The radius of the elbow of a line that changes lane.
pub const ELBOW: f32 = 8.;

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// How a curve runs, from its two lane positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveKind {
    /// From the top edge in the first lane, down and bending into the node's lane at mid-height.
    Into,
    /// From the node at mid-height, bending into the second lane and down to the bottom edge.
    Out,
    /// From the top edge in the first lane to the bottom edge in the second.
    Slant,
}

/// One thing to paint for a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// A straight lane segment, a filled rectangle.
    Line {
        /// Where.
        rect: Rect,
        /// The lane colour index as the layout gave it (the view reduces it).
        color: u8,
    },
    /// A curved segment, drawn as a path.
    Curve {
        /// How it runs.
        kind: CurveKind,
        /// The x of the lane it starts in.
        from_x: f32,
        /// The x of the lane it ends in.
        to_x: f32,
        /// The colour index.
        color: u8,
    },
}

/// The x of the centre of `lane`.
pub fn lane_center(lane: u16) -> f32 {
    PAD + f32::from(lane) * LANE_W + LANE_W / 2.
}

/// The width a graph with `lanes` lanes needs to show them all.
pub fn natural_width(lanes: u32) -> f32 {
    2. * PAD + lanes as f32 * LANE_W
}

/// `value` logical pixels as whole device pixels at `scale`.
pub(super) fn device(value: f32, scale: f32) -> i32 {
    (value * scale).round() as i32
}

/// Calls `emit` for everything `row` needs, in the layout's paint order (its edges in order).
/// Lanes that start at or beyond `width` are skipped: the cell clips them anyway.
#[cfg(test)]
pub fn row_ops(row: &GraphRow<'_>, scale: f32, width: f32, emit: impl FnMut(Op)) {
    row_ops_from(row, scale, width, None, emit);
}

/// [`row_ops`] for a stash row, whose own lane line starts at the row-local y `stash_top` (the
/// root of the tiny snake's body) instead of the middle of the row.
pub fn row_ops_from(
    row: &GraphRow<'_>,
    scale: f32,
    width: f32,
    stash_top: Option<f32>,
    mut emit: impl FnMut(Op),
) {
    let mid = ROW_H / 2.;
    for edge in row.edges {
        let straight = edge.from_lane == edge.to_lane;
        if straight {
            let (top, bottom, overlap) = match edge.kind {
                EdgeKind::Through => (0., ROW_H, true),
                EdgeKind::ToNode => (0., mid, false),
                EdgeKind::FromNode => (stash_top.unwrap_or(mid), ROW_H, true),
            };
            let rect = vertical_line(edge.from_lane, top, bottom, overlap, scale);
            if rect.x < width {
                emit(Op::Line {
                    rect,
                    color: edge.color,
                });
            }
        } else {
            let (from_x, to_x) = (lane_center(edge.from_lane), lane_center(edge.to_lane));
            // The curve reaches half a line left of its leftmost lane.
            if from_x.min(to_x) - LINE_W / 2. < width {
                let color = edge.color;
                let dir = if to_x >= from_x { 1. } else { -1. };
                let line = |rect| Op::Line { rect, color };
                match edge.kind {
                    EdgeKind::Through => emit(Op::Curve {
                        kind: CurveKind::Slant,
                        from_x,
                        to_x,
                        color,
                    }),
                    EdgeKind::ToNode => {
                        // Down the old lane, bend, then along the middle to the node.
                        emit(line(vertical_line(
                            edge.from_lane,
                            0.,
                            mid - ELBOW,
                            false,
                            scale,
                        )));
                        emit(Op::Curve {
                            kind: CurveKind::Into,
                            from_x,
                            to_x,
                            color,
                        });
                        emit(line(horizontal_line(from_x + dir * ELBOW, to_x, scale)));
                    }
                    EdgeKind::FromNode => {
                        // A stash's elbow leaves the lane at the middle of the row, above the
                        // root of the snake's body: a short piece of the lane joins the two.
                        if let Some(top) = stash_top {
                            emit(line(vertical_line(
                                edge.from_lane,
                                mid - LINE_W / 2.,
                                top + LINE_W,
                                false,
                                scale,
                            )));
                        }
                        // Along the middle from the node, bend, then down the new lane.
                        emit(line(horizontal_line(from_x, to_x - dir * ELBOW, scale)));
                        emit(Op::Curve {
                            kind: CurveKind::Out,
                            from_x,
                            to_x,
                            color,
                        });
                        emit(line(vertical_line(
                            edge.to_lane,
                            mid + ELBOW,
                            ROW_H,
                            true,
                            scale,
                        )));
                    }
                }
            }
        }
    }
}

/// The rectangle of a vertical line of `lane`, from `top` to `bottom` (row-local), made of whole
/// device pixels at `scale`. `overlap` adds one device pixel at the bottom, so rows meet without
/// a seam.
pub fn vertical_line(lane: u16, top: f32, bottom: f32, overlap: bool, scale: f32) -> Rect {
    let thickness = device(LINE_W, scale).max(1);
    let left = (lane_center(lane) * scale - thickness as f32 / 2.).round() as i32;
    let top = device(top, scale);
    let bottom = device(bottom, scale) + i32::from(overlap);
    Rect {
        x: left as f32 / scale,
        y: top as f32 / scale,
        w: thickness as f32 / scale,
        h: (bottom - top) as f32 / scale,
    }
}

/// The rectangle of a horizontal run of a line between the x positions `a` and `b` (either way
/// round) at the middle of the row, made of whole device pixels at `scale`.
pub fn horizontal_line(a: f32, b: f32, scale: f32) -> Rect {
    let thickness = device(LINE_W, scale).max(1);
    let top = (ROW_H / 2. * scale - thickness as f32 / 2.).round() as i32;
    let (left, right) = (device(a.min(b), scale), device(a.max(b), scale));
    Rect {
        x: left as f32 / scale,
        y: top as f32 / scale,
        w: (right - left) as f32 / scale,
        h: thickness as f32 / scale,
    }
}

/// The square of side `size` (a dot, a ring, an avatar) centred on the node of `lane`.
pub fn node_square(lane: u16, size: f32, scale: f32) -> Rect {
    let side = device(size, scale).max(1);
    let left = (lane_center(lane) * scale - side as f32 / 2.).round() as i32;
    let top = (ROW_H / 2. * scale - side as f32 / 2.).round() as i32;
    Rect {
        x: left as f32 / scale,
        y: top as f32 / scale,
        w: side as f32 / scale,
        h: side as f32 / scale,
    }
}

/// The line that joins a row's labels to its node: from the left edge of the graph cell to just
/// before the node's avatar (or merge dot and its ring), as thick as a lane line, on the middle
/// of the row. `None` when the node is too near the left edge to leave a line, or the line would
/// start outside the cell. `width` is the cell's width: the line is cut there.
pub fn connector(lane: u16, is_merge: bool, width: f32, scale: f32) -> Option<Rect> {
    let reach = if is_merge {
        DOT / 2. + DOT_RING
    } else {
        NODE / 2.
    };
    let end = (lane_center(lane) - reach - 1.).min(width);
    let thickness = device(LINE_W, scale).max(1);
    let end_device = device(end, scale);
    if end_device <= 0 {
        return None;
    }
    let top = (ROW_H / 2. * scale - thickness as f32 / 2.).round() as i32;
    Some(Rect {
        x: 0.,
        y: top as f32 / scale,
        w: end_device as f32 / scale,
        h: thickness as f32 / scale,
    })
}

/// What the list shows at a list index: the placeholder work-tree row, or a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// The "work in progress" row, drawn only.
    Wip,
    /// The commit at this row.
    Commit(RowIndex),
}

/// The mapping between list indices and rows: the work-tree row, when there is one, is the first
/// list row and shifts every commit down by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListMap {
    /// Whether the placeholder row is shown.
    pub has_wip: bool,
}

impl ListMap {
    /// The number of list rows for `commits` commits.
    pub fn len(&self, commits: RowIndex) -> usize {
        commits as usize + usize::from(self.has_wip)
    }

    /// What is at list index `index`.
    pub fn item(&self, index: usize) -> Item {
        if self.has_wip {
            match index.checked_sub(1) {
                None => Item::Wip,
                Some(row) => Item::Commit(row as RowIndex),
            }
        } else {
            Item::Commit(index as RowIndex)
        }
    }

    /// The commit rows among the list rows `range`, clamped to the `loaded` rows. Empty (starting
    /// where the commits would) when the range holds only the work-tree row.
    pub fn commit_rows(&self, range: Range<usize>, loaded: RowIndex) -> Range<RowIndex> {
        let skip = usize::from(self.has_wip);
        let start = range.start.saturating_sub(skip) as RowIndex;
        let end = range.end.saturating_sub(skip) as RowIndex;
        start.min(loaded)..end.min(loaded)
    }

    /// The list index of the commit at `row`.
    pub fn index_of(&self, row: RowIndex) -> usize {
        row as usize + usize::from(self.has_wip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::Edge;

    const SCALES: [f32; 7] = [1., 1.25, 1.5, 1.75, 2., 2.25, 3.];

    fn whole_device_pixels(value: f32, scale: f32) -> bool {
        let device = value * scale;
        (device - device.round()).abs() < 0.002
    }

    fn ops_of(row: &GraphRow<'_>, scale: f32, width: f32) -> Vec<Op> {
        let mut ops = Vec::new();
        row_ops(row, scale, width, |op| ops.push(op));
        ops
    }

    fn row<'a>(node_lane: u16, edges: &'a [Edge]) -> GraphRow<'a> {
        GraphRow {
            node_lane,
            node_color: 0,
            is_merge: false,
            edges,
        }
    }

    #[test]
    fn a_stash_whose_parent_is_in_another_lane_joins_its_elbow_to_the_root_of_the_body() {
        // The elbow leaves the lane at the middle of the row, above the root of the snake's body
        // (`stash_top`): a short piece of the stash's own lane must bridge the two.
        let edges = [Edge {
            from_lane: 0,
            to_lane: 1,
            kind: EdgeKind::FromNode,
            color: 0,
        }];
        let stash_top = 22.;
        for scale in SCALES {
            let mut ops = Vec::new();
            row_ops_from(&row(0, &edges), scale, 1000., Some(stash_top), |op| {
                ops.push(op)
            });
            let axis = vertical_line(0, 0., 1., false, scale).x;
            let bridge = ops.iter().any(|op| {
                matches!(op, Op::Line { rect, .. }
                    if (rect.x - axis).abs() < 0.001
                        && rect.y <= ROW_H / 2.
                        && rect.y + rect.h >= stash_top + 1.)
            });
            assert!(bridge, "scale {scale}: {ops:?}");
        }
    }

    #[test]
    fn lanes_are_30_pixels_apart_and_the_first_centre_is_21() {
        assert_eq!(lane_center(0), 21.);
        assert_eq!(lane_center(1), 51.);
        assert_eq!(natural_width(3), 12. + 90.);
    }

    #[test]
    fn a_vertical_line_at_scale_one_is_two_pixels_wide_around_the_lane_centre() {
        let line = vertical_line(0, 0., 34., false, 1.);
        assert_eq!(
            line,
            Rect {
                x: 20.,
                y: 0.,
                w: 2.,
                h: 34.
            }
        );
    }

    #[test]
    fn the_overlap_adds_one_device_pixel_at_the_bottom() {
        let line = vertical_line(0, 0., 34., true, 2.);
        assert_eq!(
            line,
            Rect {
                x: 20.,
                y: 0.,
                w: 2.,
                h: 34.5
            }
        );
    }

    #[test]
    fn every_line_is_whole_device_pixels_and_as_thick_as_two_logical_pixels_round_to() {
        for scale in SCALES {
            for lane in [0u16, 1, 2, 7, 40, 84] {
                for overlap in [false, true] {
                    let r = vertical_line(lane, 0., ROW_H, overlap, scale);
                    for (name, v) in [("x", r.x), ("y", r.y), ("w", r.w), ("h", r.h)] {
                        assert!(
                            whole_device_pixels(v, scale),
                            "{name}={v} at {scale}, lane {lane}"
                        );
                    }
                    let thickness = (r.w * scale).round() as i32;
                    assert_eq!(
                        thickness,
                        ((LINE_W * scale).round() as i32).max(1),
                        "{scale}"
                    );
                    let centre = r.x + r.w / 2.;
                    assert!(
                        (centre - lane_center(lane)).abs() <= 0.5 / scale + 0.01,
                        "{scale}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_node_square_is_centred_on_its_lane_and_the_middle_of_the_row() {
        for scale in SCALES {
            let r = node_square(3, NODE, scale);
            assert!(whole_device_pixels(r.x, scale) && whole_device_pixels(r.w, scale));
            assert!(whole_device_pixels(r.y, scale) && whole_device_pixels(r.h, scale));
            assert!((r.x + r.w / 2. - lane_center(3)).abs() <= 1. / scale + 0.01);
            assert!((r.y + r.h / 2. - ROW_H / 2.).abs() <= 1. / scale + 0.01);
            assert!((r.w - NODE).abs() <= 1. / scale + 0.01);
        }
    }

    #[test]
    fn a_pass_through_line_is_one_full_height_line() {
        let edges = [Edge::through(2, 2, 5)];
        let ops = ops_of(&row(0, &edges), 1., 500.);
        assert_eq!(
            ops,
            vec![Op::Line {
                rect: vertical_line(2, 0., ROW_H, true, 1.),
                color: 5
            }]
        );
    }

    #[test]
    fn a_straight_line_into_the_node_stops_at_the_middle_and_one_out_starts_there() {
        let edges = [Edge::to_node(1, 1, 3), Edge::from_node(1, 1, 3)];
        let ops = ops_of(&row(1, &edges), 1., 500.);
        assert_eq!(
            ops,
            vec![
                Op::Line {
                    rect: vertical_line(1, 0., ROW_H / 2., false, 1.),
                    color: 3
                },
                Op::Line {
                    rect: vertical_line(1, ROW_H / 2., ROW_H, true, 1.),
                    color: 3
                },
            ]
        );
    }

    #[test]
    fn a_line_that_changes_lane_is_an_arc_between_two_straight_runs() {
        let mid = ROW_H / 2.;
        let edges = [
            Edge::to_node(3, 1, 2),
            Edge::from_node(1, 4, 6),
            Edge::through(2, 5, 0),
        ];
        let ops = ops_of(&row(1, &edges), 1., 500.);
        assert_eq!(
            ops,
            vec![
                // Into: down the old lane, the arc, then along to the node's lane.
                Op::Line {
                    rect: vertical_line(3, 0., mid - ELBOW, false, 1.),
                    color: 2
                },
                Op::Curve {
                    kind: CurveKind::Into,
                    from_x: lane_center(3),
                    to_x: lane_center(1),
                    color: 2
                },
                Op::Line {
                    rect: horizontal_line(lane_center(1), lane_center(3) - ELBOW, 1.),
                    color: 2
                },
                // Out: along from the node, the arc, then down the new lane.
                Op::Line {
                    rect: horizontal_line(lane_center(1), lane_center(4) - ELBOW, 1.),
                    color: 6
                },
                Op::Curve {
                    kind: CurveKind::Out,
                    from_x: lane_center(1),
                    to_x: lane_center(4),
                    color: 6
                },
                Op::Line {
                    rect: vertical_line(4, mid + ELBOW, ROW_H, true, 1.),
                    color: 6
                },
                // A slant has no straight run.
                Op::Curve {
                    kind: CurveKind::Slant,
                    from_x: lane_center(2),
                    to_x: lane_center(5),
                    color: 0
                },
            ]
        );
    }

    #[test]
    fn a_horizontal_run_is_whole_device_pixels_in_the_middle_of_the_row() {
        assert_eq!(
            horizontal_line(21., 43., 1.),
            Rect {
                x: 21.,
                y: 16.,
                w: 22.,
                h: 2.
            }
        );
        assert_eq!(
            horizontal_line(43., 21., 2.),
            Rect {
                x: 21.,
                y: 16.,
                w: 22.,
                h: 2.
            },
            "the order of the two ends does not matter"
        );
    }

    #[test]
    fn ops_come_in_the_edge_order_of_the_layout() {
        let edges = [
            Edge::through(0, 0, 1),
            Edge::through(3, 3, 2),
            Edge::to_node(2, 2, 3),
            Edge::from_node(2, 2, 3),
            Edge::from_node(2, 4, 4),
        ];
        let colours: Vec<u8> = ops_of(&row(2, &edges), 1., 500.)
            .iter()
            .map(|op| match op {
                Op::Line { color, .. } | Op::Curve { color, .. } => *color,
            })
            .collect();
        // The last edge is an elbow: a run, an arc and a run, all in its colour.
        assert_eq!(colours, vec![1, 2, 3, 3, 4, 4, 4]);
    }

    #[test]
    fn lanes_beyond_the_column_width_make_no_ops() {
        // Lane 10 starts at 6 + 300 = 306; a 300 px column clips it.
        let edges = [
            Edge::through(10, 10, 1),
            Edge::to_node(10, 10, 1),
            Edge::from_node(10, 10, 1),
            Edge::through(0, 0, 2),
        ];
        let ops = ops_of(&row(10, &edges), 1., 300.);
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], Op::Line { color: 2, .. }));
    }

    #[test]
    fn a_lane_that_starts_inside_the_column_is_kept_even_if_it_ends_outside() {
        // Lane 9 spans x 276..: its line starts at 290; a 292 px column shows two pixels of it.
        let edges = [Edge::through(9, 9, 1)];
        assert_eq!(ops_of(&row(0, &edges), 1., 292.).len(), 1);
        assert_eq!(ops_of(&row(0, &edges), 1., 290.).len(), 0);
    }

    #[test]
    fn a_curve_is_kept_when_either_end_is_inside_the_column() {
        let into = [Edge::to_node(40, 0, 1)];
        // A run, the arc and a run.
        assert_eq!(ops_of(&row(0, &into), 1., 100.).len(), 3);
        let out_of_view = [Edge::to_node(40, 30, 1)];
        assert_eq!(ops_of(&row(30, &out_of_view), 1., 100.).len(), 0);
    }

    #[test]
    fn eighty_five_lanes_in_a_240_px_column_paint_only_the_first_eight() {
        let edges: Vec<Edge> = (0..85).map(|l| Edge::through(l, l, 0)).collect();
        let ops = ops_of(&row(0, &edges), 2., 240.);
        assert_eq!(ops.len(), 8);
    }

    #[test]
    fn the_work_tree_row_shifts_every_commit_down_by_one() {
        let map = ListMap { has_wip: true };
        assert_eq!(map.len(5), 6);
        assert_eq!(map.item(0), Item::Wip);
        assert_eq!(map.item(1), Item::Commit(0));
        assert_eq!(map.item(5), Item::Commit(4));
        assert_eq!(map.index_of(0), 1);
        assert_eq!(map.index_of(4), 5);
    }

    #[test]
    fn without_a_work_tree_the_list_is_the_commits() {
        let map = ListMap { has_wip: false };
        assert_eq!(map.len(5), 5);
        assert_eq!(map.item(0), Item::Commit(0));
        assert_eq!(map.index_of(3), 3);
    }

    #[test]
    fn the_commit_rows_of_a_list_range_skip_the_work_tree_row_and_stop_at_the_loaded_rows() {
        let wip = ListMap { has_wip: true };
        assert_eq!(wip.commit_rows(0..5, 100), 0..4);
        assert_eq!(wip.commit_rows(0..1, 100), 0..0);
        assert_eq!(wip.commit_rows(10..20, 100), 9..19);
        assert_eq!(wip.commit_rows(10..200, 100), 9..100);
        assert_eq!(wip.commit_rows(150..200, 100), 100..100);
        let bare = ListMap { has_wip: false };
        assert_eq!(bare.commit_rows(0..5, 100), 0..5);
        assert_eq!(bare.commit_rows(0..1, 0), 0..0);
    }

    #[test]
    fn the_list_and_the_rows_map_back_and_forth() {
        for has_wip in [false, true] {
            let map = ListMap { has_wip };
            for row in [0u32, 1, 99, 100_000] {
                assert_eq!(map.item(map.index_of(row)), Item::Commit(row));
            }
        }
    }
}
