//! The snake head that marks the uncommitted-changes row: its shape as pure numbers, so that the
//! sizes and the offsets are checked without a window. The shape is the head of the logo
//! (`docs/design/logo/gitmedussa-mark.svg`): an egg with a pointed chin, two eyes, and a forked
//! tongue above. It faces up; the dashed link to the commit leaves from the chin and reads as
//! the snake's body.
//!
//! Lengths are logical pixels, row-local: x from the left of the graph cell, y from the top of
//! the row.

use super::geometry::Rect;
use crate::theme;
use gpui::{
    canvas, div, point, px, quad, size, BorderStyle, Bounds, Corners, Div, InteractiveElement,
    LineCap, LineJoin, ParentElement, PathBuilder, PathStyle, Pixels, Rgba, StrokeOptions, Styled,
    Window,
};

/// One quadratic curve of the outline: a control point and an end point. A straight side is a
/// curve whose control point is the middle of the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// The control point.
    pub ctrl: (f32, f32),
    /// The end point.
    pub to: (f32, f32),
}

/// Everything to paint for the snake head of one row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnakeHead {
    /// A box that holds everything painted, tongue stroke included.
    pub bounds: Rect,
    /// The y of the flat bottom of the head. The tail starts here, as wide as the bottom.
    pub bottom: f32,
    /// Where the outline starts: the top of the head, on the lane.
    pub start: (f32, f32),
    /// The seven curves of the closed outline: round shoulders, a nearly flat bottom (the third
    /// and fifth curves are its corners, the fourth is the bottom itself).
    pub outline: [Quad; 7],
    /// The tongue: where it leaves the head, where it forks, the left and the right tip.
    pub tongue: [(f32, f32); 4],
    /// The width of the tongue's stroke.
    pub tongue_w: f32,
    /// The centres of the left and the right eye.
    pub eyes: [(f32, f32); 2],
    /// The radius of an eye.
    pub eye_r: f32,
}

/// The snake head centred on `centre_x`, for a window with `scale` device pixels per logical one.
/// The bottom sits on a whole device pixel.
pub fn snake_head(_centre_x: f32, _scale: f32) -> SnakeHead {
    let zero = (0., 0.);
    SnakeHead {
        bounds: Rect {
            x: 0.,
            y: 0.,
            w: 0.,
            h: 0.,
        },
        bottom: 0.,
        start: zero,
        outline: [Quad {
            ctrl: zero,
            to: zero,
        }; 7],
        tongue: [zero; 4],
        tongue_w: 0.,
        eyes: [zero; 2],
        eye_r: 0.,
    }
}

/// The marker box of the uncommitted row: the snake `head` in the lane colour `color`, as a box
/// at its place in the row. `node` names the box and `snake` the element inside it, for the
/// tests. The pixels are not observable on the test platform (the standing exception for
/// painting); the boxes are.
pub fn snake_marker(head: SnakeHead, color: Rgba, node: &'static str, snake: &'static str) -> Div {
    let bounds = head.bounds;
    div()
        .debug_selector(|| node.into())
        .absolute()
        .left(px(bounds.x))
        .top(px(bounds.y))
        .w(px(bounds.w))
        .h(px(bounds.h))
        .child(
            div().debug_selector(|| snake.into()).size_full().child(
                canvas(
                    |_, _, _| (),
                    move |cell, (), window, _| paint_snake(&head, cell, color, window),
                )
                .size_full(),
            ),
        )
}

/// Paints the head, tongue and eyes into `cell`, the box that sits at `head.bounds`. Not covered
/// by a test: GPUI's test platform cannot read pixels, so the look is checked by eye. What is
/// painted is a function of [`SnakeHead`], which the tests do cover.
fn paint_snake(head: &SnakeHead, cell: Bounds<Pixels>, color: Rgba, window: &mut Window) {
    let at = |(x, y): (f32, f32)| {
        point(
            cell.left() + px(x - head.bounds.x),
            cell.top() + px(y - head.bounds.y),
        )
    };
    // The tongue first: its stem starts at the top of the head, which covers the join.
    let mut tongue =
        PathBuilder::stroke(px(head.tongue_w)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: head.tongue_w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }));
    let [base, fork, left, right] = head.tongue;
    tongue.move_to(at(base));
    tongue.line_to(at(fork));
    tongue.move_to(at(fork));
    tongue.line_to(at(left));
    tongue.move_to(at(fork));
    tongue.line_to(at(right));
    if let Ok(path) = tongue.build() {
        window.paint_path(path, theme::accent());
    }
    let mut outline = PathBuilder::fill();
    outline.move_to(at(head.start));
    for curve in head.outline {
        outline.curve_to(at(curve.to), at(curve.ctrl));
    }
    outline.close();
    if let Ok(path) = outline.build() {
        window.paint_path(path, color);
    }
    for eye in head.eyes {
        let d = 2. * head.eye_r;
        let square = Bounds::new(
            at((eye.0 - head.eye_r, eye.1 - head.eye_r)),
            size(px(d), px(d)),
        );
        window.paint_quad(quad(
            square,
            Corners::all(px(head.eye_r)),
            theme::centre(),
            0.,
            gpui::transparent_black(),
            BorderStyle::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::geometry::{lane_center, NODE, ROW_H};
    use crate::graph::tail::TAIL_W;

    /// The scales the graph is drawn at: a standard display, the two usual Windows scalings, and
    /// a retina display.
    const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];

    fn points(s: &SnakeHead) -> Vec<(f32, f32)> {
        let mut all = vec![s.start];
        for quad in &s.outline {
            all.push(quad.ctrl);
            all.push(quad.to);
        }
        all.extend(s.tongue);
        all.extend(s.eyes);
        all
    }

    #[test]
    fn everything_stays_inside_the_box_and_the_box_inside_the_row() {
        for scale in SCALES {
            let s = snake_head(lane_center(0), scale);
            assert!(s.bounds.h > 0., "{scale}: an empty box");
            assert!(s.bounds.y >= 0., "{scale}: tongue cut by the row above");
            assert!(s.bounds.y + s.bounds.h <= ROW_H, "{scale}: below the row");
            // The tongue's stroke has round caps: half its width reaches past its points.
            let half = s.tongue_w / 2.;
            for (x, y) in points(&s) {
                assert!(x - half >= s.bounds.x - 0.01, "{scale} {x}");
                assert!(x + half <= s.bounds.x + s.bounds.w + 0.01, "{scale} {x}");
                assert!(y - half >= s.bounds.y - 0.01, "{scale}: {y} above the box");
                assert!(y <= s.bounds.y + s.bounds.h + 0.01, "{scale}: {y} below");
            }
        }
    }

    #[test]
    fn the_shape_is_centred_on_the_lane() {
        for scale in SCALES {
            for centre in [lane_center(0), lane_center(3), 22.] {
                let s = snake_head(centre, scale);
                let middle = s.bounds.x + s.bounds.w / 2.;
                assert!((middle - centre).abs() < 0.01, "{scale} {centre}: {middle}");
                assert_eq!(s.start.0, centre);
                let [left, right] = s.eyes;
                assert!((left.0 + right.0 - 2. * centre).abs() < 0.01);
                assert_eq!(left.1, right.1);
                let [base, fork, tip_l, tip_r] = s.tongue;
                assert_eq!((base.0, fork.0), (centre, centre));
                assert!((tip_l.0 + tip_r.0 - 2. * centre).abs() < 0.01);
            }
        }
    }

    #[test]
    fn the_bottom_is_flat_as_wide_as_the_tail_and_on_a_whole_device_pixel() {
        for scale in SCALES {
            let centre = lane_center(1);
            let s = snake_head(centre, scale);
            let [_, _, corner_r, bottom, corner_l, _, _] = s.outline;
            assert_eq!(corner_r.to.1, s.bottom);
            assert_eq!(bottom.to.1, s.bottom);
            assert_eq!(bottom.ctrl.1, s.bottom, "a straight bottom");
            let width = corner_r.to.0 - bottom.to.0;
            assert!((width - TAIL_W).abs() < 0.01, "{scale}: {width}");
            assert!((bottom.to.0 - (centre - TAIL_W / 2.)).abs() < 0.01);
            assert_eq!(corner_l.to.1, s.bottom);
            assert_eq!(s.bounds.y + s.bounds.h, s.bottom, "nothing hangs below it");
            let device = s.bottom * scale;
            assert!((device - device.round()).abs() < 1e-3, "{scale}: {device}");
        }
    }

    #[test]
    fn the_head_is_twelve_by_twelve_and_the_tongue_about_three_and_a_half() {
        for scale in SCALES {
            let s = snake_head(lane_center(0), scale);
            assert!((s.bottom - s.start.1 - 12.).abs() < 0.01, "{scale}");
            let widest = s
                .outline
                .iter()
                .map(|q| (q.to.0 - lane_center(0)).abs())
                .fold(0., f32::max);
            assert!((2. * widest - 11.52).abs() < 0.1, "{scale}: {widest}");
            let tongue_top = s.tongue[2].1 - s.tongue_w / 2.;
            let height = s.start.1 - tongue_top;
            assert!(height >= 3.3 && height <= 4., "{scale}: {height}");
            assert!((s.tongue_w - 1.04).abs() < 0.01);
            assert!(s.bounds.w <= NODE && s.bounds.h <= NODE);
        }
    }

    #[test]
    fn the_tail_has_room_below_the_head_in_the_row() {
        for scale in SCALES {
            let s = snake_head(lane_center(0), scale);
            assert!(
                ROW_H - s.bottom >= 10.,
                "{scale}: the body needs room to show"
            );
        }
    }

    #[test]
    fn the_tongue_is_above_the_head_and_the_eyes_are_inside_it() {
        let s = snake_head(lane_center(0), 1.5);
        assert!(s.tongue[1].1 < s.start.1 && s.tongue[2].1 < s.tongue[1].1);
        assert!(
            s.tongue[0].1 >= s.start.1,
            "the stem starts inside the head"
        );
        for (x, y) in s.eyes {
            assert!(y - s.eye_r > s.start.1 && y + s.eye_r < s.bottom);
            assert!((x - lane_center(0)).abs() + s.eye_r < 4.);
        }
    }
}
