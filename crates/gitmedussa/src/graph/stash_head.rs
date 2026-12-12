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

#![cfg_attr(not(test), allow(dead_code))]

use super::geometry::Rect;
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

/// The shape at `scale`.
pub fn build_shape(_scale: f32) -> StashShape {
    StashShape {
        stroke_w: 0.,
        fill: Vec::new(),
        crown: Vec::new(),
        dashes: Vec::new(),
        tongue: [(0., 0.); 4],
        tongue_w: 0.,
        eyes: [(0., 0.); 2],
        eye_r: 0.,
        top: 0.,
        bottom: 0.,
        tongue_top: 0.,
        half_w: 0.,
    }
}

/// The box that holds the head for a lane line whose middle is at `axis_x` at `scale`.
pub fn stash_box(axis_x: f32, _shape: &StashShape, _scale: f32) -> StashBox {
    StashBox {
        rect: Rect {
            x: axis_x,
            y: 0.,
            w: 0.,
            h: 0.,
        },
        axis: 0.,
    }
}

/// The shape at `scale`, built once and shared.
pub fn shape_for(scale: f32) -> Rc<StashShape> {
    Rc::new(build_shape(scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::geometry::{device, lane_center, vertical_line, LINE_W, ROW_H};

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
                assert!((4.5..=6.).contains(&l), "{scale}: a dash of {l}");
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
            // Cheek to cheek: the cheeks are below the top and above the middle of the head.
            assert!(right.1 > s.top + 4. && right.1 < (s.top + s.bottom) / 2.);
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
}
