//! The marker of a stash row: a lesser snake head, form "D2" of the maintainer's decision of
//! 2026-12-12. It is the uncommitted head's own shape (see [`super::snake`]) at its full size,
//! drawn as an outline only: a 2 pt line in the lane colour round a dark interior, the crown solid
//! from cheek to cheek, the jaw in three dashes that meet the crown with no gap, a forked tongue
//! above and two eyes in the lane colour. The solid lane line leaves from the chin.
//!
//! This file holds the shape as pure numbers, so that the sizes and the pieces are checked
//! without a window. x is relative to the axis of the head (the middle of the lane line), y is
//! row-local. The shape depends only on the scale factor, so one is built per scale and shared
//! by every stash row.

use super::geometry::{device, Rect, LINE_W, ROW_H};
use super::snake::{shield_curves, Quad, HEAD_H, PRONG, RIGHT, STEM, TONGUE_W};
use crate::theme;
use gpui::{
    canvas, div, point, px, quad, size, BorderStyle, Bounds, Corners, Div, InteractiveElement,
    LineCap, LineJoin, ParentElement, PathBuilder, PathStyle, Pixels, Rgba, StrokeOptions, Styled,
    Window,
};
use std::cell::RefCell;
use std::rc::Rc;

/// A point.
pub type P = (f32, f32);

/// Everything to paint for a stash head at one scale factor.
#[derive(Clone, Debug, PartialEq)]
pub struct StashShape {
    /// The width of the outline, on whole device pixels.
    pub stroke_w: f32,
    /// The closed centre line of the outline, for the dark interior (the start is not repeated).
    pub fill: Vec<P>,
    /// The solid crown, from the left cheek over the top to the right cheek.
    pub crown: Vec<P>,
    /// The dashes of the jaw, from the right cheek round the chin to the left cheek.
    pub dashes: Vec<Vec<P>>,
    /// The tongue: where it leaves the head, the fork, the left and the right tip.
    pub tongue: [P; 4],
    /// The width of the tongue's stroke, on whole device pixels.
    pub tongue_w: f32,
    /// The centres of the left and the right eye.
    pub eyes: [P; 2],
    /// The radius of an eye.
    pub eye_r: f32,
    /// The row-local y of the outer top of the head.
    pub top: f32,
    /// The row-local y of the outer bottom of the head, on a whole device pixel.
    pub bottom: f32,
    /// The row-local y of the top of the tongue's stroke.
    pub tongue_top: f32,
    /// Half the width of the head with its outline.
    pub half_w: f32,
}

/// Where the head's box goes in the row, for a lane line whose middle is at `axis_x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StashBox {
    /// The box, row-local, on whole device pixels.
    pub rect: Rect,
    /// The x of the axis inside the box.
    pub axis: f32,
}

/// The width of the outline in points.
const STROKE: f32 = 2.;
/// The jaw has this many dashes, whatever the scale: the mock-up's rule (about 5 pt on, 2 pt off)
/// gives two at 1.25, where the outline is a little thicker, and the maintainer decided three.
const DASHES: usize = 3;
/// The gap between two dashes in points.
const GAP: f32 = 2.;
/// The cheek: how far down the head (in units of the head, before scaling) the crown ends.
const CHEEK_Y: f32 = 7.;
/// The eyes: the distance from the axis, the depth below the outer top, the radius.
const EYE: (f32, f32, f32) = (2.1, 6.3, 1.0);
/// Flat pieces per curve of the outline. Four keep it within a quarter of a device pixel of the
/// true curve, but leave a corner of 25 degrees between two pieces, a faint facet on a 2x display.
/// Six keep every corner under 18 degrees. The shape is cached per scale, so this costs nothing
/// per frame.
const STEPS: usize = 6;

/// `value` points as whole device pixels, at least one, back in points.
fn snapped(value: f32, scale: f32) -> f32 {
    device(value, scale).max(1) as f32 / scale
}

/// The row-local y of the outer bottom of the head: the middle of the row plus half the head's
/// height, on a whole device pixel.
pub fn stash_bottom(scale: f32) -> f32 {
    ((ROW_H / 2. + HEAD_H / 2.) * scale).round() / scale
}

/// The closed outline as a polyline: `STEPS` points per curve, starting at the top centre and
/// ending on it again.
fn flatten(curves: &[Quad; 7], steps: usize) -> Vec<P> {
    let mut points = vec![(0., 0.)];
    let mut from = (0., 0.);
    for q in curves {
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let u = 1. - t;
            points.push((
                u * u * from.0 + 2. * u * t * q.ctrl.0 + t * t * q.to.0,
                u * u * from.1 + 2. * u * t * q.ctrl.1 + t * t * q.to.1,
            ));
        }
        from = q.to;
    }
    let last = points.len() - 1;
    points[last] = (0., 0.);
    points
}

/// The cumulative length along `points` at each of them.
fn cumulative(points: &[P]) -> Vec<f32> {
    let mut sum = 0.;
    let mut out = vec![0.];
    for w in points.windows(2) {
        sum += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        out.push(sum);
    }
    out
}

/// The point at length `at` along `points`.
fn point_at(points: &[P], cum: &[f32], at: f32) -> P {
    let j = cum.partition_point(|&c| c <= at).clamp(1, points.len() - 1) - 1;
    let span = cum[j + 1] - cum[j];
    let t = if span > 0. { (at - cum[j]) / span } else { 0. };
    (
        points[j].0 + (points[j + 1].0 - points[j].0) * t,
        points[j].1 + (points[j + 1].1 - points[j].1) * t,
    )
}

/// The part of `points` from length `from` to length `to`.
fn slice(points: &[P], cum: &[f32], from: f32, to: f32) -> Vec<P> {
    let mut out = vec![point_at(points, cum, from)];
    for (p, &c) in points.iter().zip(cum) {
        if c > from && c < to {
            out.push(*p);
        }
    }
    out.push(point_at(points, cum, to));
    out
}

/// The shape at `scale`.
pub fn build_shape(scale: f32) -> StashShape {
    let stroke_w = snapped(STROKE, scale);
    let bottom = stash_bottom(scale);
    let top = bottom - HEAD_H;
    // The centre line is the head's own outline, drawn smaller so that the stroke fills the
    // 12 pt of the head: half of it inside, half outside.
    let k = (HEAD_H - stroke_w) / HEAD_H;
    let line_top = top + stroke_w / 2.;
    let path = flatten(&shield_curves(k), STEPS);
    let cum = cumulative(&path);
    let length = cum[cum.len() - 1];
    // The right cheek: where the centre line first reaches CHEEK_Y of the head.
    let cheek_y = CHEEK_Y * k;
    let j = path.iter().position(|p| p.1 >= cheek_y).unwrap_or(1).max(1);
    let t = (cheek_y - path[j - 1].1) / (path[j].1 - path[j - 1].1);
    let cheek = cum[j - 1] + (cum[j] - cum[j - 1]) * t;
    // The jaw from the right cheek to the left one, in n dashes with a gap between each two,
    // the first and the last starting and ending on the cheeks.
    let jaw = length - 2. * cheek;
    let n = DASHES;
    let dash = (jaw - (n - 1) as f32 * GAP) / n as f32;
    let dashes: Vec<Vec<P>> = (0..n)
        .map(|i| {
            let from = if i == 0 {
                cheek
            } else {
                cheek + i as f32 * (dash + GAP)
            };
            let to = if i == n - 1 {
                length - cheek
            } else {
                from + dash
            };
            slice(&path, &cum, from, to)
        })
        .collect();
    let mut crown = slice(&path, &cum, length - cheek, length);
    crown.extend(slice(&path, &cum, 0., cheek).into_iter().skip(1));
    let lower = |p: &P| (p.0, line_top + p.1);
    // The closed centre line without its repeated start.
    let fill: Vec<P> = path[..path.len() - 1].iter().map(lower).collect();
    let crown: Vec<P> = crown.iter().map(lower).collect();
    let dashes: Vec<Vec<P>> = dashes
        .into_iter()
        .map(|d| d.iter().map(lower).collect())
        .collect();
    // The tongue: a line of odd device width must stand on a pixel's middle, and the lane line
    // (whose middle is the axis) is on one only when its own width is odd.
    let tongue_w = snapped(TONGUE_W, scale);
    let lane_px = device(LINE_W, scale).max(1);
    let tongue_px = device(TONGUE_W, scale).max(1);
    let shift = if lane_px % 2 == tongue_px % 2 {
        0.
    } else {
        0.5 / scale
    };
    let [stem_a, stem_b, prong] = [STEM.0, STEM.1, PRONG];
    let tongue = [
        (shift, top + stem_a.1),
        (shift, top + stem_b.1),
        (shift - prong.0, top + prong.1),
        (shift + prong.0, top + prong.1),
    ];
    let half_w = RIGHT[1].0 .0 * k + stroke_w / 2.;
    StashShape {
        stroke_w,
        fill,
        crown,
        dashes,
        tongue,
        tongue_w,
        eyes: [(-EYE.0, top + EYE.1), (EYE.0, top + EYE.1)],
        eye_r: EYE.2,
        top,
        bottom,
        tongue_top: top + prong.1 - tongue_w / 2.,
        half_w,
    }
}

/// The box that holds the head for a lane line whose middle is at `axis_x` at `scale`: whole
/// device pixels all round, wide enough for the head on both sides of the axis (which sits on a
/// pixel's middle when the lane line is an odd number of pixels wide), a pixel to spare.
pub fn stash_box(axis_x: f32, shape: &StashShape, scale: f32) -> StashBox {
    let half = (shape.half_w * scale).ceil();
    let left = (axis_x * scale - half).floor();
    let top = (shape.tongue_top * scale).floor();
    let rect = Rect {
        x: left / scale,
        y: top / scale,
        w: (2. * half + 2.) / scale,
        h: shape.bottom - top / scale,
    };
    StashBox {
        rect,
        axis: axis_x - rect.x,
    }
}

thread_local! {
    static SHAPE: RefCell<Option<(u32, Rc<StashShape>)>> = const { RefCell::new(None) };
}

/// The shape at `scale`, built once and shared by every stash row.
pub fn shape_for(scale: f32) -> Rc<StashShape> {
    SHAPE.with(|cache| {
        let mut cache = cache.borrow_mut();
        match &*cache {
            Some((bits, shape)) if *bits == scale.to_bits() => Rc::clone(shape),
            _ => {
                let shape = Rc::new(build_shape(scale));
                *cache = Some((scale.to_bits(), Rc::clone(&shape)));
                shape
            }
        }
    })
}

/// The marker box of a stash row: the head in the lane colour `color`, in a box at its place in
/// the row. `node` names the box and `head` the element inside it, for the tests. The shape of
/// the paths is not observable on the test platform (the standing exception for painting).
pub fn stash_marker(
    shape: Rc<StashShape>,
    place: StashBox,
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
                    move |cell, (), window, _| paint_stash(&shape, place, cell, color, window),
                )
                .size_full(),
            ),
        )
}

/// Paints the head into `cell`, the box at `place`. Not covered by a test (the standing
/// exception for painting: GPUI's test platform cannot read paths back); what the paths are made
/// from is [`StashShape`], which the tests cover. The eyes are quads.
fn paint_stash(
    shape: &StashShape,
    place: StashBox,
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
    // The dark interior.
    let mut inside = PathBuilder::fill();
    let [first, rest @ ..] = shape.fill.as_slice() else {
        return;
    };
    inside.move_to(at(*first));
    for p in rest {
        inside.line_to(at(*p));
    }
    inside.close();
    if let Ok(path) = inside.build() {
        window.paint_path(path, theme::centre());
    }
    // The crown and the dashes of the jaw: flat ends, so that the crown and the first and the
    // last dash meet exactly on the cheeks.
    let mut outline = line(shape.stroke_w, LineCap::Butt);
    for run in std::iter::once(&shape.crown).chain(&shape.dashes) {
        if let Some((first, rest)) = run.split_first() {
            outline.move_to(at(*first));
            for p in rest {
                outline.line_to(at(*p));
            }
        }
    }
    if let Ok(path) = outline.build() {
        window.paint_path(path, color);
    }
    let mut tongue = line(shape.tongue_w, LineCap::Round);
    let [base, fork, left, right] = shape.tongue;
    tongue.move_to(at(base));
    tongue.line_to(at(fork));
    tongue.move_to(at(fork));
    tongue.line_to(at(left));
    tongue.move_to(at(fork));
    tongue.line_to(at(right));
    if let Ok(path) = tongue.build() {
        window.paint_path(path, color);
    }
    for eye in shape.eyes {
        let d = 2. * shape.eye_r;
        let square = Bounds::new(
            at((eye.0 - shape.eye_r, eye.1 - shape.eye_r)),
            size(px(d), px(d)),
        );
        window.paint_quad(quad(
            square,
            Corners::all(px(shape.eye_r)),
            color,
            0.,
            gpui::transparent_black(),
            BorderStyle::default(),
        ));
    }
}

/// A stroke `width` wide with the given end caps and round joins.
fn line(width: f32, cap: LineCap) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: cap,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::geometry::{lane_center, vertical_line};

    const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];

    fn whole(v: f32, scale: f32) -> bool {
        let d = v * scale;
        (d - d.round()).abs() < 1e-3
    }

    fn len(poly: &[P]) -> f32 {
        poly.windows(2)
            .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
            .sum()
    }

    fn mirrored(a: P, b: P) -> bool {
        (a.0 + b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn everything_is_inside_the_row_and_inside_the_box() {
        for scale in SCALES {
            let s = build_shape(scale);
            assert!(!s.fill.is_empty(), "{scale}: empty");
            let b = stash_box(lane_center(2), &s, scale);
            assert!(b.rect.y >= 0., "{scale}: tongue cut by the row above");
            assert!(b.rect.y + b.rect.h <= ROW_H, "{scale}: below the row");
            assert!(b.rect.y <= s.tongue_top, "{scale}: tongue outside its box");
            assert!(b.rect.y + b.rect.h >= s.bottom - 1e-3);
            let half = s.stroke_w / 2.;
            for &(x, y) in s.fill.iter() {
                assert!(x.abs() + half <= s.half_w + 1e-3, "{scale}: {x}");
                assert!(y - half >= s.top - 1e-3 && y + half <= s.bottom + 1e-3);
            }
            for &(x, y) in &s.tongue {
                assert!(y - s.tongue_w / 2. >= s.tongue_top - 1e-3, "{scale}: {y}");
                assert!(x.abs() + s.tongue_w / 2. <= s.half_w, "{scale}: {x}");
            }
            for &(x, _) in &s.eyes {
                assert!(x.abs() + s.eye_r <= s.half_w);
            }
            // The box holds the head's width on both sides of the axis.
            assert!(b.axis - s.half_w >= -1e-3, "{scale}: left");
            assert!(b.axis + s.half_w <= b.rect.w + 1e-3, "{scale}: right");
        }
    }

    #[test]
    fn it_is_symmetric_left_to_right() {
        for scale in SCALES {
            let s = build_shape(scale);
            let n = s.fill.len();
            for i in 1..n {
                assert!(mirrored(s.fill[i], s.fill[n - i]), "{scale}: fill {i}");
            }
            let m = s.crown.len();
            for i in 0..m {
                assert!(mirrored(s.crown[i], s.crown[m - 1 - i]), "{scale}: crown");
            }
            assert!(mirrored(s.eyes[0], s.eyes[1]), "{scale}: eyes");
            let [base, fork, left, right] = s.tongue;
            assert_eq!(base.0, fork.0);
            assert!(((left.0 + right.0) / 2. - fork.0).abs() < 1e-3);
            assert_eq!(left.1, right.1);
            // The chin is in the middle dash, which is itself symmetric.
            let middle = &s.dashes[1];
            let k = middle.len();
            for i in 0..k {
                assert!(
                    mirrored(middle[i], middle[k - 1 - i]),
                    "{scale}: middle dash"
                );
            }
        }
    }

    #[test]
    fn the_jaw_has_three_separate_dashes_of_about_five_on_and_two_off() {
        for scale in SCALES {
            let s = build_shape(scale);
            assert_eq!(s.dashes.len(), 3, "{scale}");
            for d in &s.dashes {
                let l = len(d);
                assert!((3.0..=6.).contains(&l), "{scale}: a dash of {l}");
            }
            for pair in s.dashes.windows(2) {
                let (a, b) = (pair[0].last().unwrap(), pair[1][0]);
                let gap = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
                assert!((1.5..=2.1).contains(&gap), "{scale}: a gap of {gap}");
            }
        }
    }

    #[test]
    fn the_crown_is_one_solid_run_that_meets_the_jaw_without_a_gap() {
        for scale in SCALES {
            let s = build_shape(scale);
            let right = *s.crown.last().unwrap();
            assert_eq!(right, s.dashes[0][0], "{scale}: right cheek");
            let left = s.crown[0];
            assert_eq!(left, *s.dashes[2].last().unwrap(), "{scale}: left cheek");
            // The crown runs over the top of the head: its highest point is on the axis.
            let top = s.crown.iter().map(|p| p.1).fold(f32::MAX, f32::min);
            assert!((top - (s.top + s.stroke_w / 2.)).abs() < 1e-3, "{scale}");
            assert!(s.crown.iter().any(|p| p.0.abs() < 1e-3 && p.1 == top));
            // Cheek to cheek: the cheeks are in the lower half of the head, above the chin.
            assert!(right.1 > s.top + 4. && right.1 < s.bottom - 3.);
        }
    }

    #[test]
    fn the_tongue_is_forked_points_up_and_stays_above_the_crown() {
        for scale in SCALES {
            let s = build_shape(scale);
            let [base, fork, left, right] = s.tongue;
            assert!(
                fork.1 < s.top && left.1 < fork.1 && right.1 < fork.1,
                "{scale}"
            );
            assert!(
                base.1 >= s.top,
                "{scale}: the stem starts in the crown's line"
            );
            assert!(left.0 < fork.0 && right.0 > fork.0);
            assert!(s.tongue_top >= 0.);
        }
    }

    #[test]
    fn strokes_are_whole_device_pixels_and_the_head_sits_on_one() {
        for scale in SCALES {
            let s = build_shape(scale);
            assert!(whole(s.stroke_w, scale) && s.stroke_w * scale >= 1.);
            assert!(whole(s.tongue_w, scale) && s.tongue_w * scale >= 1.);
            assert!(whole(s.bottom, scale), "{scale}: bottom {}", s.bottom);
            assert!(whole(s.top, scale), "{scale}: top {}", s.top);
            assert!((s.bottom - s.top - 12.).abs() < 1e-3, "{scale}: 12 pt high");
            assert!(((s.top + s.bottom) / 2. - ROW_H / 2.).abs() <= 1. / scale + 1e-3);
        }
        assert_eq!(build_shape(1.).stroke_w, 2.);
        assert_eq!(build_shape(2.).stroke_w, 2.);
        assert_eq!(build_shape(1.).tongue_w, 1.);
    }

    #[test]
    fn the_tongue_line_is_on_whole_pixels_next_to_the_lane_line() {
        for scale in SCALES {
            let s = build_shape(scale);
            // The lane line's middle is on a half pixel when its width is odd.
            let lane_px = device(LINE_W, scale).max(1);
            let axis_frac = (lane_px % 2) as f32 / 2.;
            let edge = axis_frac + s.tongue[1].0 * scale - s.tongue_w * scale / 2.;
            assert!((edge - edge.round()).abs() < 1e-3, "{scale}: edge {edge}");
        }
    }

    #[test]
    fn the_box_is_on_whole_device_pixels_and_centred_on_the_lane_line() {
        for scale in SCALES {
            let s = build_shape(scale);
            for lane in [0, 1, 5] {
                let line = vertical_line(lane, 0., ROW_H, false, scale);
                let axis_x = line.x + line.w / 2.;
                let b = stash_box(axis_x, &s, scale);
                assert!(whole(b.rect.x, scale) && whole(b.rect.w, scale), "{scale}");
                assert!(whole(b.rect.y, scale) && whole(b.rect.h, scale), "{scale}");
                assert!((b.rect.x + b.axis - axis_x).abs() < 1e-3, "{scale}: axis");
            }
        }
    }

    #[test]
    fn one_shape_is_shared_per_scale() {
        let a = shape_for(1.5);
        let b = shape_for(1.5);
        assert!(Rc::ptr_eq(&a, &b));
        assert_eq!(*a, build_shape(1.5));
        assert_ne!(shape_for(2.).bottom, 0.);
    }

    /// The largest distance, in points, between the true curves of the centre line at `scale`
    /// and the polyline of `steps` pieces per curve: each piece's true points (a hundred per
    /// piece) against its chord.
    fn deviation(steps: usize, scale: f32) -> f32 {
        let k = (HEAD_H - snapped(STROKE, scale)) / HEAD_H;
        let curves = shield_curves(k);
        let mut worst = 0_f32;
        let mut from = (0_f32, 0_f32);
        for q in curves {
            let at = |t: f32| {
                let u = 1. - t;
                (
                    u * u * from.0 + 2. * u * t * q.ctrl.0 + t * t * q.to.0,
                    u * u * from.1 + 2. * u * t * q.ctrl.1 + t * t * q.to.1,
                )
            };
            for i in 0..steps {
                let a = at(i as f32 / steps as f32);
                let b = at((i + 1) as f32 / steps as f32);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let chord = (dx * dx + dy * dy).sqrt().max(1e-6);
                for j in 0..=100 {
                    let t = (i as f32 + j as f32 / 100.) / steps as f32;
                    let p = at(t);
                    let d = ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / chord;
                    worst = worst.max(d);
                }
            }
            from = q.to;
        }
        worst
    }

    /// The largest turn, in degrees, between two consecutive segments of the flattened outline
    /// at `scale`, the join of the last and the first segment included.
    fn largest_turn(steps: usize, scale: f32) -> f32 {
        let k = (HEAD_H - snapped(STROKE, scale)) / HEAD_H;
        let pts = flatten(&shield_curves(k), steps);
        // The outline is closed: the last point is the first.
        let n = pts.len() - 1;
        let dir = |i: usize| {
            let (a, b) = (pts[i % n], pts[(i + 1) % n]);
            (b.1 - a.1).atan2(b.0 - a.0)
        };
        (0..n)
            .map(|i| {
                let mut d = (dir(i + 1) - dir(i)).abs();
                if d > std::f32::consts::PI {
                    d = 2. * std::f32::consts::PI - d;
                }
                d.to_degrees()
            })
            .fold(0., f32::max)
    }

    #[test]
    fn the_outline_stays_within_a_quarter_of_a_device_pixel_and_turns_at_most_18_degrees_a_corner()
    {
        // A quarter of a device pixel at scale 2, in points: the finest scale tested.
        let bound = 0.25 / 2.;
        for scale in SCALES {
            let worst = deviation(STEPS, scale);
            assert!(worst <= bound, "{scale}: {STEPS} pieces are {worst} off");
            let turn = largest_turn(STEPS, scale);
            assert!(
                turn <= 18.,
                "{scale}: a corner of {turn} degrees is a facet"
            );
        }
    }
}
