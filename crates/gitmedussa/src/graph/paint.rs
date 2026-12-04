//! Painting the lane column of a row: straight segments and merge dots as quads, the elbows of
//! lines that change lane as paths. What to paint comes from [`super::geometry`].

use super::geometry::{
    connector, lane_center, node_square, row_ops, CurveKind, Op, Rect, DOT, DOT_RING, ELBOW,
    LINE_W, ROW_H,
};
use super::view::PaintedRows;
use crate::theme;
use gitmedussa_core::RowIndex;
use gpui::{
    fill, point, px, quad, size, BorderStyle, Bounds, Corners, Hsla, PathBuilder, Pixels, Window,
};

/// A row-local rectangle as bounds in the window, for a cell whose top left is `origin`.
fn bounds_of(origin: gpui::Point<Pixels>, rect: Rect) -> Bounds<Pixels> {
    Bounds::new(
        point(origin.x + px(rect.x), origin.y + px(rect.y)),
        size(px(rect.w), px(rect.h)),
    )
}

/// Paints the lanes of commit row `row` into the graph cell `cell`, which is `width` wide, from
/// the geometry in `painted`. Paints nothing when the row is not in the window (the one-item
/// measuring calls of the list leave other rows there).
pub fn paint_row(
    painted: &PaintedRows,
    row: RowIndex,
    width: f32,
    labelled: bool,
    cell: Bounds<Pixels>,
    window: &mut Window,
) {
    let Some(graph_row) = row
        .checked_sub(painted.first)
        .and_then(|i| painted.window.get(i as usize))
    else {
        return;
    };
    let scale = window.scale_factor();
    let origin = cell.origin;
    if labelled {
        if let Some(rect) = connector(graph_row.node_lane, graph_row.is_merge, width, scale) {
            window.paint_quad(fill(
                bounds_of(origin, rect),
                Hsla::from(theme::lane_color(graph_row.node_color)),
            ));
        }
    }
    row_ops(&graph_row, scale, width, |op| match op {
        Op::Line { rect, color } => {
            window.paint_quad(fill(
                bounds_of(origin, rect),
                Hsla::from(theme::lane_color(color)),
            ));
        }
        Op::Curve {
            kind,
            from_x,
            to_x,
            color,
        } => paint_curve(window, origin, kind, from_x, to_x, color),
    });
    if graph_row.is_merge && lane_center(graph_row.node_lane) - DOT / 2. < width {
        let ring = node_square(graph_row.node_lane, DOT + 2. * DOT_RING, scale);
        let dot = node_square(graph_row.node_lane, DOT, scale);
        window.paint_quad(round(bounds_of(origin, ring), Hsla::from(theme::centre())));
        window.paint_quad(round(
            bounds_of(origin, dot),
            Hsla::from(theme::lane_color(graph_row.node_color)),
        ));
    }
}

/// A filled circle in the square `bounds`.
fn round(bounds: Bounds<Pixels>, colour: Hsla) -> gpui::PaintQuad {
    quad(
        bounds,
        Corners::all(bounds.size.width / 2.),
        colour,
        0.,
        gpui::transparent_black(),
        BorderStyle::default(),
    )
}

/// One elbow, as a stroked path. Not covered by a test: GPUI's test platform cannot read paths
/// back, so the look is checked by eye.
fn paint_curve(
    window: &mut Window,
    origin: gpui::Point<Pixels>,
    kind: CurveKind,
    from_x: f32,
    to_x: f32,
    color: u8,
) {
    let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
    let mid = ROW_H / 2.;
    let dir = if to_x >= from_x { 1. } else { -1. };
    let mut path = PathBuilder::stroke(px(LINE_W));
    match kind {
        CurveKind::Into => {
            path.move_to(at(from_x, 0.));
            path.line_to(at(from_x, mid - ELBOW));
            path.curve_to(at(from_x + dir * ELBOW, mid), at(from_x, mid));
            path.line_to(at(to_x, mid));
        }
        CurveKind::Out => {
            path.move_to(at(from_x, mid));
            path.line_to(at(to_x - dir * ELBOW, mid));
            path.curve_to(at(to_x, mid + ELBOW), at(to_x, mid));
            path.line_to(at(to_x, ROW_H));
        }
        CurveKind::Slant => {
            path.move_to(at(from_x, 0.));
            path.line_to(at(to_x, ROW_H));
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, Hsla::from(theme::lane_color(color)));
    }
}
