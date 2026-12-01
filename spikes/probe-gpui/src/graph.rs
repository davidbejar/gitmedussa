//! Drawing one commit-graph row: lanes, elbows and the node, exactly per probe_core's edge kinds.
//!
//! Straight segments are painted as quads (cheap rectangles). Only the rounded elbows are paths,
//! batched into one path per lane colour per row.

use gpui::{
    canvas, div, fill, point, prelude::*, px, size, App, Bounds, ContentMask, PathBuilder, Pixels,
    Point, SharedString, Window,
};
use probe_core::layout::{Edge, EdgeKind};
use probe_core::rows::{GEOMETRY, LANE_PALETTE};

use crate::theme::{c, GRAPH_BG};

pub const ROW_H: f32 = GEOMETRY.row_height as f32;
const LANE_W: f32 = GEOMETRY.lane_width as f32;
const PAD: f32 = GEOMETRY.pad as f32;
const R: f32 = GEOMETRY.elbow_radius as f32;
const STROKE: f32 = GEOMETRY.stroke as f32;
const NODE_D: f32 = GEOMETRY.node_diameter as f32;
const DOT_D: f32 = GEOMETRY.merge_dot_diameter as f32;

/// Centre x of a lane, row-local.
pub fn lane_x(lane: u16) -> f32 {
    PAD + lane as f32 * LANE_W + LANE_W / 2.
}

/// What the lane canvas of one row needs.
pub struct RowGraph {
    pub edges: Vec<Edge>,
    pub node_lane: u16,
    pub node_color: u8,
    pub has_chips: bool,
    pub is_merge: bool,
}

/// Paints lanes and elbows of one row into `bounds` (the graph cell), clipped to it.
pub fn paint_row(g: &RowGraph, bounds: Bounds<Pixels>, window: &mut Window) {
    if experiment() & 1 != 0 {
        return;
    }
    let o = bounds.origin;
    let width = f32::from(bounds.size.width);
    let h = ROW_H;
    let cy = h / 2.;
    let half = STROKE / 2.;
    let xn = lane_x(g.node_lane);

    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let vline = |window: &mut Window, x: f32, y0: f32, y1: f32, color: u32| {
            if x - half > width || y1 <= y0 {
                return;
            }
            window.paint_quad(fill(
                Bounds::new(
                    o + point(px(x - half), px(y0)),
                    size(px(STROKE), px(y1 - y0)),
                ),
                c(color),
            ));
        };
        let hline = |window: &mut Window, x0: f32, x1: f32, color: u32| {
            let (a, b) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
            if a > width || b <= a {
                return;
            }
            let b = b.min(width + 1.);
            window.paint_quad(fill(
                Bounds::new(o + point(px(a), px(cy - half)), size(px(b - a), px(STROKE))),
                c(color),
            ));
        };

        // Connector from the chips column to the node (the mockup's thin line).
        if g.has_chips {
            let end = xn - NODE_D / 2. - 1.;
            if end > 0. {
                window.paint_quad(fill(
                    Bounds::new(
                        o + point(px(0.), px(cy - 0.75)),
                        size(px(end.min(width)), px(1.5)),
                    ),
                    c(LANE_PALETTE[g.node_color as usize]),
                ));
            }
        }

        // Elbows grouped by colour: one path per colour.
        let mut elbows: [Option<PathBuilder>; 8] = Default::default();
        let mut elbow = |color: u8, from: Point<Pixels>, ctrl: Point<Pixels>, to: Point<Pixels>| {
            let b = elbows[color as usize].get_or_insert_with(|| PathBuilder::stroke(px(STROKE)));
            b.move_to(from);
            b.curve_to(to, ctrl);
        };

        for e in &g.edges {
            let color = LANE_PALETTE[e.color as usize];
            let xl = lane_x(e.lane);
            match e.kind {
                EdgeKind::Vertical => vline(window, xl, 0., h, color),
                EdgeKind::TopToNode => vline(window, xl, 0., cy, color),
                EdgeKind::NodeToBottom => vline(window, xl, cy, h, color),
                EdgeKind::CurveIn => {
                    if xl.min(xn) > width + R {
                        continue;
                    }
                    let dir = if xn < xl { -1. } else { 1. };
                    vline(window, xl, 0., cy - R, color);
                    elbow(
                        e.color,
                        o + point(px(xl), px(cy - R)),
                        o + point(px(xl), px(cy)),
                        o + point(px(xl + dir * R), px(cy)),
                    );
                    hline(window, xl + dir * R, xn, color);
                }
                EdgeKind::CurveOut => {
                    if xl.min(xn) > width + R {
                        continue;
                    }
                    let dir = if xl > xn { 1. } else { -1. };
                    hline(window, xn, xl - dir * R, color);
                    elbow(
                        e.color,
                        o + point(px(xl - dir * R), px(cy)),
                        o + point(px(xl), px(cy)),
                        o + point(px(xl), px(cy + R)),
                    );
                    vline(window, xl, cy + R, h, color);
                }
            }
        }

        if experiment() & 2 != 0 {
            return;
        }
        for (i, b) in elbows.into_iter().enumerate() {
            if let Some(b) = b {
                if let Ok(path) = b.build() {
                    window.paint_path(path, c(LANE_PALETTE[i]));
                }
            }
        }
    });
}

/// The lane canvas plus the node (avatar circle with initials, or merge dot), clipped to
/// `graph_width`.
pub fn graph_cell(
    g: RowGraph,
    graph_width: f32,
    avatar_color: u32,
    initials: SharedString,
    on_painted: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
) -> impl IntoElement {
    let xn = lane_x(g.node_lane);
    let lane_color = LANE_PALETTE[g.node_color as usize];
    let is_merge = g.is_merge;
    let node = if is_merge {
        div()
            .absolute()
            .left(px(xn - DOT_D / 2.))
            .top(px((ROW_H - DOT_D) / 2.))
            .size(px(DOT_D))
            .rounded_full()
            .bg(c(lane_color))
    } else {
        div()
            .absolute()
            .left(px(xn - NODE_D / 2.))
            .top(px((ROW_H - NODE_D) / 2.))
            .size(px(NODE_D))
            .rounded_full()
            .border_2()
            .border_color(c(lane_color))
            .bg(c(GRAPH_BG))
            .p(px(1.5))
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .bg(c(avatar_color))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(gpui::white())
                    .text_size(px(9.5))
                    .line_height(px(10.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(initials),
            )
    };
    div()
        .relative()
        .flex_none()
        .w(px(graph_width))
        .h(px(ROW_H))
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    paint_row(&g, bounds, window);
                    if let Some(f) = on_painted {
                        f(window, cx);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .when(xn - NODE_D / 2. < graph_width, |d| d.child(node))
}

/// Profiling switch, `PROBE_EXPERIMENT`: bit 1 skips all lane painting, bit 2 skips the elbow
/// paths, bit 4 renders graph rows as empty boxes. Only used to find where frame time goes; off by default.
pub fn experiment() -> u32 {
    static V: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("PROBE_EXPERIMENT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    })
}
