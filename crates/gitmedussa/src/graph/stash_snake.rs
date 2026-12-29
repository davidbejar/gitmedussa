//! The marker of a stash: a tiny snake that leans out of its lane (decision DES-0155). A quarter
//! arc of a body, 6 points long, leaves the lane line sideways and ends in the D2 head of
//! [`super::stash_head`] (outline, solid crown, dashed jaw, tongue, two eyes), turned 30 degrees
//! so that it leans to the upper right, or, mirrored, to the upper left. The lane line starts at
//! the root of the body.
//!
//! This file holds the shape as pure numbers, so that the sizes, the box and the turn are checked
//! without a window. x is relative to the axis of the lane line, y is row-local. The shape
//! depends only on the scale factor and the side, so one of each is built per scale and shared by
//! every stash row.

use super::geometry::{device, Rect, LINE_W};
use super::stash_head::{build_shape, line, paint_stash, StashShape, P};
use gitmedussa_core::Edge;
use gpui::{
    canvas, div, point, px, Bounds, Div, InteractiveElement, LineCap, ParentElement, Pixels, Rgba,
    Styled, Window,
};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

/// The side a head leans to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// To the upper left.
    Left,
    /// To the upper right.
    Right,
}

/// Everything to paint for a tiny snake at one scale factor and one side.
#[derive(Clone, Debug, PartialEq)]
pub struct TinyShape {
    /// The side the head leans to.
    pub side: Side,
    /// The head, turned and moved to its place, x from the axis, y row-local. Its `top`, `bottom`,
    /// `tongue_top` and `half_w` are the extents of the turned head.
    pub head: StashShape,
    /// The centre line of the body: from the lane line's axis, a quarter arc up into the chin and
    /// one point further, under the head's dark fill.
    pub body: Vec<P>,
    /// The width of the body, on whole device pixels: the lane line's.
    pub body_w: f32,
    /// The row-local y of the top of the lane line of a stash row, on a whole device pixel: the
    /// top of the body's root.
    pub line_top: f32,
    /// Everything painted, strokes included, x from the axis, y row-local.
    pub bounds: Rect,
}

/// Where the snake's box goes in the row, for a lane line whose middle is at `axis_x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TinyBox {
    /// The box, row-local, on whole device pixels.
    pub rect: Rect,
    /// The x of the axis inside the box.
    pub axis: f32,
}

/// The side a stash at `lane` leans to: away from the nearest lane in use in its row, the lanes
/// that `edges` touch; when both sides are equally near (or no lane is in use), `stash@{n}` leans
/// left for an even `n` and right for an odd one.
pub fn turn(lane: u16, edges: &[Edge], stash_no: u32) -> Side {
    let (mut left, mut right) = (u16::MAX, u16::MAX);
    for used in edges.iter().flat_map(|e| [e.from_lane, e.to_lane]) {
        if used < lane {
            left = left.min(lane - used);
        } else if used > lane {
            right = right.min(used - lane);
        }
    }
    match left.cmp(&right) {
        // The lane on the right is nearer: lean left.
        Ordering::Greater => Side::Left,
        Ordering::Less => Side::Right,
        Ordering::Equal if stash_no.is_multiple_of(2) => Side::Left,
        Ordering::Equal => Side::Right,
    }
}

/// The middle of the head, from the axis and from the top of the row, in points (the mock-up's
/// variant D of sheet 2c).
const HEAD_AT: P = (9., 15.);
/// How far the head leans, in degrees.
const LEAN: f32 = 30.;
/// How far below the chin the body's root is, in points.
const DROP: f32 = 3.;
/// Where the body's first control point is, as a share of the chin's distance from the axis.
const SWING: f32 = 0.55;
/// How far the body's second control point is from the chin, along the head's axis.
const PULL: f32 = 2.5;
/// How far the body goes on under the head's fill, past the chin.
const INTO: f32 = 1.;
/// Flat pieces of the body.
const BODY_STEPS: usize = 12;

/// The shape at `scale`, leaning to `side`.
pub fn build_tiny(scale: f32, side: Side) -> TinyShape {
    let upright = build_shape(scale);
    let (sin, cos) = LEAN.to_radians().sin_cos();
    let cy = (upright.top + upright.bottom) / 2.;
    // The upright head's point turned clockwise about its middle and moved to its place.
    let turn_point = |(x, y): P| {
        (
            HEAD_AT.0 + x * cos - (y - cy) * sin,
            HEAD_AT.1 + x * sin + (y - cy) * cos,
        )
    };
    let flip = side == Side::Left;
    let place = |p: P| {
        let (x, y) = turn_point(p);
        (if flip { -x } else { x }, y)
    };
    let line = |points: &[P]| points.iter().map(|&p| place(p)).collect::<Vec<P>>();
    let fill = line(&upright.fill);
    let tongue = upright.tongue.map(place);
    let eyes = upright.eyes.map(place);
    let body_w = device(LINE_W, scale).max(1) as f32 / scale;
    // The body, built for a head leaning right: from the chin, one head's radius from its middle
    // along the head's axis.
    let chin = (HEAD_AT.0 - 6. * sin, HEAD_AT.1 + 6. * cos);
    let along = (sin, -cos);
    let line_top = ((chin.1 + DROP - body_w / 2.) * scale).round() / scale;
    let root = (0., line_top + body_w / 2.);
    let c1 = (chin.0 * SWING, root.1);
    let c2 = (chin.0 - along.0 * PULL, chin.1 - along.1 * PULL);
    let mut body: Vec<P> = (0..=BODY_STEPS)
        .map(|i| {
            let t = i as f32 / BODY_STEPS as f32;
            let u = 1. - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
            };
            (
                mix(root.0, c1.0, c2.0, chin.0),
                mix(root.1, c1.1, c2.1, chin.1),
            )
        })
        .collect();
    body[0] = root;
    body.push((chin.0 - along.0 * INTO, chin.1 - along.1 * INTO));
    let body = if flip {
        body.into_iter().map(|(x, y)| (-x, y)).collect()
    } else {
        body
    };
    // The extents of everything painted.
    let half = upright.stroke_w / 2.;
    let mut ext = Extent::new();
    for &(x, y) in &fill {
        ext.add(x, y, half);
    }
    for &(x, y) in &tongue {
        ext.add(x, y, upright.tongue_w / 2.);
    }
    for &(x, y) in &eyes {
        ext.add(x, y, upright.eye_r);
    }
    for &(x, y) in &body {
        ext.add(x, y, body_w / 2.);
    }
    ext.add(0., line_top, body_w / 2.);
    let head_ext = {
        let mut e = Extent::new();
        for &(x, y) in &fill {
            e.add(x, y, half);
        }
        e
    };
    let mut tongue_ext = Extent::new();
    for &(x, y) in &tongue {
        tongue_ext.add(x, y, upright.tongue_w / 2.);
    }
    let head = StashShape {
        crown: line(&upright.crown),
        dashes: upright.dashes.iter().map(|d| line(d)).collect(),
        fill,
        tongue,
        eyes,
        top: head_ext.top,
        bottom: head_ext.bottom,
        tongue_top: tongue_ext.top,
        half_w: head_ext.left.abs().max(head_ext.right.abs()),
        ..upright
    };
    TinyShape {
        side,
        head,
        body,
        body_w,
        line_top,
        bounds: Rect {
            x: ext.left,
            y: ext.top,
            w: ext.right - ext.left,
            h: ext.bottom - ext.top,
        },
    }
}

/// The extents of a set of round-ended strokes.
struct Extent {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

impl Extent {
    fn new() -> Extent {
        Extent {
            left: f32::MAX,
            right: f32::MIN,
            top: f32::MAX,
            bottom: f32::MIN,
        }
    }

    /// Takes in the point `(x, y)` drawn with a reach of `pad` all round.
    fn add(&mut self, x: f32, y: f32, pad: f32) {
        self.left = self.left.min(x - pad);
        self.right = self.right.max(x + pad);
        self.top = self.top.min(y - pad);
        self.bottom = self.bottom.max(y + pad);
    }
}

/// The box that holds the snake for a lane line whose middle is at `axis_x` at `scale`: whole
/// device pixels all round, one-sided, from the lane line's near edge to the head's far edge,
/// a pixel to spare on the far side.
pub fn tiny_box(axis_x: f32, shape: &TinyShape, scale: f32) -> TinyBox {
    let b = shape.bounds;
    let (near, far) = match shape.side {
        Side::Right => (b.x, b.x + b.w + 1. / scale),
        Side::Left => (b.x - 1. / scale, b.x + b.w),
    };
    let left = ((axis_x + near) * scale).floor();
    let right = ((axis_x + far) * scale).ceil();
    let top = (b.y * scale).floor();
    let bottom = ((b.y + b.h) * scale).ceil();
    let rect = Rect {
        x: left / scale,
        y: top / scale,
        w: (right - left) / scale,
        h: (bottom - top) / scale,
    };
    TinyBox {
        rect,
        axis: axis_x - rect.x,
    }
}

/// The air left between the head's outline and the edge of a tail band it is moved clear of.
pub const TAIL_GAP: f32 = 1.;

/// How far from the axis, towards the side the head leans to, the nearest point of the head's
/// outline is: negative when the head crosses the axis.
pub fn head_near(shape: &TinyShape) -> f32 {
    let sign = if shape.side == Side::Right { 1. } else { -1. };
    let inner = shape
        .head
        .fill
        .iter()
        .map(|&(x, _)| sign * x)
        .fold(f32::MAX, f32::min);
    inner - shape.head.stroke_w / 2.
}

/// How far the whole snake (body and head) moves away from the axis, so that the head's outline
/// clears a band of the tail, `tail_w` wide and centred on the axis, by [`TAIL_GAP`]. Zero when it
/// clears it already. A whole number of device pixels at `scale`, so that the box stays on the
/// pixel grid.
pub fn clearance(shape: &TinyShape, tail_w: f32, scale: f32) -> f32 {
    let needed = tail_w / 2. + TAIL_GAP - head_near(shape);
    if needed <= 0. {
        0.
    } else {
        // The small subtraction keeps a need that is a whole pixel from taking one more.
        (needed * scale - 1e-3).ceil() / scale
    }
}

thread_local! {
    static SHAPES: RefCell<Option<(u32, [Rc<TinyShape>; 2])>> = const { RefCell::new(None) };
}

/// The shape at `scale` leaning to `side`, built once and shared by every stash row.
pub fn tiny_for(scale: f32, side: Side) -> Rc<TinyShape> {
    SHAPES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let both = match &*cache {
            Some((bits, both)) if *bits == scale.to_bits() => both,
            _ => {
                let both = [
                    Rc::new(build_tiny(scale, Side::Left)),
                    Rc::new(build_tiny(scale, Side::Right)),
                ];
                &cache.insert((scale.to_bits(), both)).1
            }
        };
        Rc::clone(&both[usize::from(side == Side::Right)])
    })
}

/// The marker box of a stash: the tiny snake in the lane colour `color`, in a box at its place
/// in the row. `node` names the box and `head` the element inside it, for the tests. The shape of
/// the paths is not observable on the test platform (the standing exception for painting).
pub fn tiny_marker(
    shape: Rc<TinyShape>,
    place: TinyBox,
    color: Rgba,
    node: impl FnOnce() -> String + 'static,
    head: impl FnOnce() -> String + 'static,
) -> Div {
    let rect = place.rect;
    div()
        .debug_selector(node)
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.w))
        .h(px(rect.h))
        .child(
            div().debug_selector(head).size_full().child(
                canvas(
                    |_, _, _| (),
                    move |cell, (), window, _| paint_tiny(&shape, place, cell, color, window),
                )
                .size_full(),
            ),
        )
}

/// Paints the snake into `cell`, the box at `place`: the body, then the head over its end. Not
/// covered by a test (the standing exception for painting: GPUI's test platform cannot read
/// paths back); what the paths are made from is [`TinyShape`], which the tests cover.
fn paint_tiny(
    shape: &TinyShape,
    place: TinyBox,
    cell: Bounds<Pixels>,
    color: Rgba,
    window: &mut Window,
) {
    let at = |(x, y): P| {
        point(
            cell.left() + px(place.axis + x),
            cell.top() + px(y - place.rect.y),
        )
    };
    if let Some((first, rest)) = shape.body.split_first() {
        let mut body = line(shape.body_w, LineCap::Butt);
        body.move_to(at(*first));
        for p in rest {
            body.line_to(at(*p));
        }
        if let Ok(path) = body.build() {
            window.paint_path(path, color);
        }
    }
    paint_stash(&shape.head, (place.axis, place.rect.y), cell, color, window);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::geometry::{device, lane_center, vertical_line, LINE_W, ROW_H};
    use gitmedussa_core::EdgeKind;

    const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];
    const SIDES: [Side; 2] = [Side::Left, Side::Right];

    fn whole(v: f32, scale: f32) -> bool {
        let d = v * scale;
        (d - d.round()).abs() < 1e-3
    }

    fn edge(from: u16, to: u16) -> Edge {
        Edge {
            from_lane: from,
            to_lane: to,
            kind: EdgeKind::Through,
            color: 0,
        }
    }

    fn line_w(scale: f32) -> f32 {
        device(LINE_W, scale).max(1) as f32 / scale
    }

    // ---- which way the head turns

    #[test]
    fn a_head_leans_away_from_the_nearer_lane_in_use() {
        // Lane 3 is next door on the right, lane 0 is two lanes away on the left.
        assert_eq!(turn(2, &[edge(0, 0), edge(3, 3)], 1), Side::Left);
        assert_eq!(turn(2, &[edge(0, 0), edge(3, 3)], 0), Side::Left);
        // The other way round: the nearer lane is on the left.
        assert_eq!(turn(1, &[edge(0, 0), edge(3, 3)], 0), Side::Right);
        assert_eq!(turn(3, &[edge(2, 2), edge(5, 5)], 0), Side::Right);
    }

    #[test]
    fn a_lane_only_on_one_side_makes_the_head_lean_the_other_way() {
        assert_eq!(turn(2, &[edge(0, 0)], 0), Side::Right);
        assert_eq!(turn(0, &[edge(3, 3)], 1), Side::Left);
    }

    #[test]
    fn when_both_sides_are_equally_near_even_stashes_lean_left_and_odd_ones_right() {
        let both = [edge(0, 0), edge(2, 2)];
        assert_eq!(turn(1, &both, 0), Side::Left);
        assert_eq!(turn(1, &both, 2), Side::Left);
        assert_eq!(turn(1, &both, 1), Side::Right);
        assert_eq!(turn(1, &both, 7), Side::Right);
        // No lane in use at all is a tie too.
        assert_eq!(turn(4, &[], 4), Side::Left);
        assert_eq!(turn(4, &[], 3), Side::Right);
    }

    #[test]
    fn a_line_that_changes_lane_uses_both_of_its_lanes_and_the_own_lane_is_no_neighbour() {
        // A slant from lane 0 above to lane 1 below: both are in use.
        assert_eq!(
            turn(2, &[edge(0, 1)], 0),
            Side::Right,
            "lane 1 is the near one"
        );
        assert_eq!(
            turn(0, &[edge(0, 0), edge(1, 3)], 0),
            Side::Left,
            "lane 1 is near, right"
        );
        // Edges of the stash's own lane are ignored.
        assert_eq!(turn(1, &[edge(1, 1), edge(3, 3)], 0), Side::Left);
    }

    // ---- clearing the tail of the uncommitted row

    /// The widest and the narrowest the tail is (`tail::TAIL_W` and `tail::END_W`).
    const TAIL_WIDTHS: [f32; 4] = [7.2, 5., 3., 2.2];

    #[test]
    fn a_head_beside_the_axis_reaches_in_over_a_wide_tail_band() {
        for scale in SCALES {
            for side in SIDES {
                let s = build_tiny(scale, side);
                let near = head_near(&s);
                assert!(near > 0. && near < 7.2 / 2., "{scale} {side:?}: {near}");
            }
        }
    }

    #[test]
    fn the_snake_is_moved_so_that_its_head_clears_every_width_of_the_tail() {
        for scale in SCALES {
            for side in SIDES {
                let s = build_tiny(scale, side);
                for tail_w in TAIL_WIDTHS {
                    let moved = clearance(&s, tail_w, scale);
                    let gap = head_near(&s) + moved - tail_w / 2.;
                    assert!(
                        gap >= TAIL_GAP - 1e-3,
                        "{scale} {side:?} tail {tail_w}: gap {gap}"
                    );
                    // Not further than it must be, to a device pixel.
                    assert!(
                        gap < TAIL_GAP + 1. / scale + 1e-3,
                        "{scale} {side:?} tail {tail_w}: gap {gap}"
                    );
                    assert!(whole(moved, scale), "{scale} {tail_w}: {moved}");
                }
            }
        }
    }

    #[test]
    fn a_head_that_already_clears_the_tail_is_not_moved() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            assert_eq!(clearance(&s, 0., scale), 0.);
            assert_eq!(clearance(&s, 2. * (head_near(&s) - TAIL_GAP), scale), 0.);
        }
    }

    #[test]
    fn a_wider_tail_moves_the_snake_further_never_less() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let moves: Vec<f32> = TAIL_WIDTHS
                .iter()
                .map(|w| clearance(&s, *w, scale))
                .collect();
            assert!(moves.windows(2).all(|w| w[0] >= w[1]), "{moves:?}");
        }
    }

    #[test]
    fn even_moved_clear_of_the_widest_tail_the_snake_stays_inside_the_strip() {
        // From the axis the 44-point strip has 22 points to its right edge: the strip's own
        // 21-point line position plus the half of the line.
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let moved = clearance(&s, 7.2, scale);
            let place = tiny_box(0., &s, scale);
            let right = place.rect.x + place.rect.w + moved;
            assert!(right <= 22., "{scale}: reaches {right}");
        }
    }

    // ---- the shape

    #[test]
    fn the_right_head_leans_thirty_degrees_to_the_upper_right() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let [base, fork, ..] = s.head.tongue;
            let lean = (fork.0 - base.0).atan2(base.1 - fork.1).to_degrees();
            assert!((lean - 30.).abs() < 1., "{scale}: leans {lean} degrees");
            let l = build_tiny(scale, Side::Left);
            let [base, fork, ..] = l.head.tongue;
            let lean = (fork.0 - base.0).atan2(base.1 - fork.1).to_degrees();
            assert!((lean + 30.).abs() < 1., "{scale}: leans {lean} degrees");
        }
    }

    fn mirrored(a: &[P], b: &[P]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| (p.0 + q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3)
    }

    #[test]
    fn the_left_snake_is_the_mirror_image_of_the_right_one() {
        for scale in SCALES {
            let r = build_tiny(scale, Side::Right);
            let l = build_tiny(scale, Side::Left);
            assert!(!r.body.is_empty() && !r.head.fill.is_empty(), "{scale}");
            assert!(mirrored(&r.body, &l.body), "{scale}: body");
            assert!(mirrored(&r.head.fill, &l.head.fill), "{scale}: fill");
            assert!(mirrored(&r.head.crown, &l.head.crown), "{scale}: crown");
            assert!(mirrored(&r.head.tongue, &l.head.tongue), "{scale}: tongue");
            assert!(mirrored(&r.head.eyes, &l.head.eyes), "{scale}: eyes");
            for (a, b) in r.head.dashes.iter().zip(&l.head.dashes) {
                assert!(mirrored(a, b), "{scale}: dash");
            }
            assert_eq!(r.line_top, l.line_top);
            assert_eq!(r.bounds.w, l.bounds.w);
            assert!(
                (r.bounds.x + l.bounds.x + r.bounds.w).abs() < 1e-3,
                "{scale}"
            );
        }
    }

    #[test]
    fn the_body_leaves_the_lane_line_and_is_about_six_points_long() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let first = s.body[0];
            assert_eq!(first.0, 0., "{scale}: starts on the axis");
            assert!(
                (first.1 - (s.line_top + s.body_w / 2.)).abs() < 1e-3,
                "{scale}: its root is at the top of the lane line"
            );
            // From where it leaves the line (its edge) to the end: about six points.
            let half = line_w(scale) / 2.;
            let mut length = 0.;
            for w in s.body.windows(2) {
                if w[0].0.abs() > half || w[1].0.abs() > half {
                    length += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
                }
            }
            assert!((5.5..=8.5).contains(&length), "{scale}: a body of {length}");
            // It ends under the head's fill: inside the head.
            let end = *s.body.last().unwrap();
            let cx = (s.head.fill.iter().map(|p| p.0).sum::<f32>()) / s.head.fill.len() as f32;
            let cy = (s.head.fill.iter().map(|p| p.1).sum::<f32>()) / s.head.fill.len() as f32;
            let d = ((end.0 - cx).powi(2) + (end.1 - cy).powi(2)).sqrt();
            assert!(d < 6., "{scale}: the end is {d} from the head's middle");
        }
    }

    #[test]
    fn the_head_clears_the_lane_line() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let edge = line_w(scale) / 2.;
            let left = s
                .head
                .fill
                .iter()
                .map(|p| p.0 - s.head.stroke_w / 2.)
                .fold(f32::MAX, f32::min);
            assert!(left >= edge + 0.5, "{scale}: the head's edge is at {left}");
            let tongue = s
                .head
                .tongue
                .iter()
                .map(|p| p.0 - s.head.tongue_w / 2.)
                .fold(f32::MAX, f32::min);
            assert!(
                tongue >= edge + 0.5,
                "{scale}: the tongue's edge is at {tongue}"
            );
        }
    }

    #[test]
    fn the_head_is_the_stash_head_12_points_high_with_a_whole_pixel_outline() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            let upright = crate::graph::stash_head::build_shape(scale);
            assert_eq!(s.head.stroke_w, upright.stroke_w);
            assert_eq!(s.head.dashes.len(), 3);
            assert_eq!(s.head.eyes.len(), 2);
            assert!(whole(s.body_w, scale) && s.body_w * scale >= 1., "{scale}");
            assert_eq!(s.body_w, line_w(scale), "{scale}: as wide as the lane line");
            assert!(whole(s.line_top, scale), "{scale}: line top {}", s.line_top);
        }
    }

    #[test]
    fn the_lane_line_starts_below_the_middle_of_the_row_at_the_root_of_the_body() {
        for scale in SCALES {
            let s = build_tiny(scale, Side::Right);
            assert!(
                s.line_top > ROW_H / 2. + 3. && s.line_top < ROW_H - 6.,
                "{scale}: the line starts at {}",
                s.line_top
            );
            // The head sits above the root: its middle is above the middle of the row.
            assert!(s.head.top < ROW_H / 2. - 4., "{scale}");
        }
    }

    // ---- the box

    #[test]
    fn the_box_is_on_whole_device_pixels_and_inside_the_row() {
        for scale in SCALES {
            for side in SIDES {
                let s = build_tiny(scale, side);
                for lane in [0, 1, 5] {
                    let line = vertical_line(lane, 0., ROW_H, false, scale);
                    let axis_x = line.x + line.w / 2.;
                    let b = tiny_box(axis_x, &s, scale);
                    let r = b.rect;
                    assert!(whole(r.x, scale) && whole(r.w, scale), "{scale}");
                    assert!(whole(r.y, scale) && whole(r.h, scale), "{scale}");
                    assert!((r.x + b.axis - axis_x).abs() < 1e-3, "{scale}: axis");
                    assert!(
                        r.y >= 0. && r.y + r.h <= ROW_H + 1e-3,
                        "{scale}: in the row"
                    );
                }
            }
        }
    }

    #[test]
    fn the_box_is_one_sided_and_reaches_about_sixteen_points_to_the_side_it_leans_to() {
        for scale in SCALES {
            let axis_x = lane_center(1);
            let half = line_w(scale) / 2.;
            let r = tiny_box(axis_x, &build_tiny(scale, Side::Right), scale);
            let (near, far) = (r.axis, r.rect.w - r.axis);
            assert!(
                near >= half - 1e-3 && near <= half + 1.5,
                "{scale}: near {near}"
            );
            assert!((15. ..=19.).contains(&far), "{scale}: far {far}");
            let l = tiny_box(axis_x, &build_tiny(scale, Side::Left), scale);
            let (far, near) = (l.axis, l.rect.w - l.axis);
            assert!(
                near >= half - 1e-3 && near <= half + 1.5,
                "{scale}: near {near}"
            );
            assert!((15. ..=19.).contains(&far), "{scale}: far {far}");
        }
    }

    #[test]
    fn one_shape_is_shared_per_scale_and_side() {
        let a = tiny_for(1.5, Side::Right);
        assert!(Rc::ptr_eq(&a, &tiny_for(1.5, Side::Right)));
        assert_eq!(*a, build_tiny(1.5, Side::Right));
        let l = tiny_for(1.5, Side::Left);
        assert_eq!(*l, build_tiny(1.5, Side::Left));
        assert!(!Rc::ptr_eq(&a, &l));
        assert_eq!(tiny_for(2., Side::Left).side, Side::Left);
        assert_eq!(*tiny_for(2., Side::Right), build_tiny(2., Side::Right));
    }

    #[test]
    fn the_box_holds_everything_that_is_painted() {
        for scale in SCALES {
            for side in SIDES {
                let s = build_tiny(scale, side);
                let b = tiny_box(lane_center(2), &s, scale);
                let half = s.head.stroke_w / 2.;
                let inside = |x: f32, y: f32, pad: f32| {
                    let (x, y) = (b.axis + x, y - b.rect.y);
                    x - pad >= -1e-3
                        && x + pad <= b.rect.w + 1e-3
                        && y - pad >= -1e-3
                        && y + pad <= b.rect.h + 1e-3
                };
                for &(x, y) in s.head.fill.iter().chain(&s.body) {
                    assert!(inside(x, y, half), "{scale} {side:?}: ({x}, {y})");
                }
                for &(x, y) in &s.head.tongue {
                    assert!(inside(x, y, s.head.tongue_w / 2.), "{scale}: tongue");
                }
                for &(x, y) in &s.head.eyes {
                    assert!(inside(x, y, s.head.eye_r), "{scale}: eye");
                }
                // The line's own top corner.
                assert!(inside(0., s.line_top, 0.), "{scale}: root");
            }
        }
    }
}
