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

/// One quadratic curve of the outline: a control point and an end point.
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
    /// The y of the chin, the lowest point. The dashed link starts here.
    pub tip: f32,
    /// Where the outline starts: the top of the head, on the lane.
    pub start: (f32, f32),
    /// The four curves of the closed outline; the second one ends at the chin.
    pub outline: [Quad; 4],
    /// The tongue: where it leaves the head, where it forks, the left and the right tip.
    pub tongue: [(f32, f32); 4],
    /// The width of the tongue's stroke.
    pub tongue_w: f32,
    /// The centres of the left and the right eye.
    pub eyes: [(f32, f32); 2],
    /// The radius of an eye.
    pub eye_r: f32,
}

/// How many pixels one unit of the logo's drawing (the head is 12 units high) is worth.
const K: f32 = 1.3;
/// The y of the tips of the tongue's fork, row-local: the tongue starts here, before the stroke's
/// half width, so the row above never clips it.
const TONGUE_TOP: f32 = 3.;
/// The width of the tongue's stroke.
const TONGUE_W: f32 = 1.5;
/// The head's height from the top to the chin, in logo units.
const HEAD_H: f32 = 12.;
/// The tongue's height above the head, in logo units.
const TONGUE_H: f32 = 6.;
/// Half the width of the box of the outline's points (curve controls included), in logo units.
const HALF_W: f32 = 5.5;

/// The snake head centred on `centre_x`, for a window with `scale` device pixels per logical one.
/// The chin sits on a whole device pixel.
pub fn snake_head(centre_x: f32, scale: f32) -> SnakeHead {
    let chin = ((TONGUE_TOP + (HEAD_H + TONGUE_H) * K) * scale).round() / scale;
    let top = chin - HEAD_H * K;
    // A point of the logo's head, given in units from the top centre of the head.
    let at = |dx: f32, dy: f32| (centre_x + dx * K, top + dy * K);
    let quad = |ctrl: (f32, f32), to: (f32, f32)| Quad {
        ctrl: at(ctrl.0, ctrl.1),
        to: at(to.0, to.1),
    };
    let tongue_top = top - TONGUE_H * K - TONGUE_W / 2.;
    SnakeHead {
        bounds: Rect {
            x: centre_x - HALF_W * K,
            y: tongue_top,
            w: 2. * HALF_W * K,
            h: chin - tongue_top,
        },
        tip: chin,
        start: at(0., 0.),
        outline: [
            quad((4., 0.), (4.5, 5.)),
            quad((5.5, 10.), (0., HEAD_H)),
            quad((-5.5, 10.), (-4.5, 5.)),
            quad((-4., 0.), (0., 0.)),
        ],
        tongue: [
            at(0., 0.),
            at(0., -3.5),
            at(-2., -TONGUE_H),
            at(2., -TONGUE_H),
        ],
        tongue_w: TONGUE_W,
        eyes: [at(-2., 5.5), at(2., 5.5)],
        eye_r: K,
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
            assert!(s.bounds.y >= 0., "{scale}: tongue cut by the row above");
            assert!(s.bounds.y + s.bounds.h <= ROW_H, "{scale}: below the row");
            let half = s.tongue_w / 2.;
            for (x, y) in points(&s) {
                assert!(
                    x >= s.bounds.x && x <= s.bounds.x + s.bounds.w,
                    "{scale} {x}"
                );
                assert!(y - half >= s.bounds.y, "{scale}: {y} above the box");
                assert!(y <= s.bounds.y + s.bounds.h, "{scale}: {y} below the box");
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
                assert_eq!(s.outline[1].to.0, centre, "the chin is on the lane");
                let [left, right] = s.eyes;
                assert!((left.0 + right.0 - 2. * centre).abs() < 0.01);
                assert_eq!(left.1, right.1);
                let [_, fork, tip_l, tip_r] = s.tongue;
                assert_eq!(fork.0, centre);
                assert!((tip_l.0 + tip_r.0 - 2. * centre).abs() < 0.01);
            }
        }
    }

    #[test]
    fn the_link_starts_at_the_chin_on_a_whole_device_pixel() {
        for scale in SCALES {
            let s = snake_head(lane_center(1), scale);
            assert!(s.tip > 0.);
            assert_eq!(s.outline[1].to.1, s.tip, "the outline ends at the chin");
            assert_eq!(
                s.bounds.y + s.bounds.h,
                s.tip,
                "nothing hangs below the chin"
            );
            let device = s.tip * scale;
            assert!((device - device.round()).abs() < 1e-3, "{scale}: {device}");
        }
    }

    #[test]
    fn the_head_leaves_a_stretch_of_link_below_it() {
        for scale in SCALES {
            let s = snake_head(lane_center(0), scale);
            assert!(ROW_H - s.tip >= 6., "{scale}: the body needs room to show");
        }
    }

    #[test]
    fn the_whole_marker_is_about_the_size_of_a_commit_node() {
        let s = snake_head(lane_center(0), 2.);
        assert!(s.bounds.h >= 20. && s.bounds.h <= NODE, "{}", s.bounds.h);
        assert!(s.bounds.w >= 12. && s.bounds.w <= NODE, "{}", s.bounds.w);
    }

    #[test]
    fn the_tongue_is_above_the_head_and_the_eyes_are_inside_it() {
        let s = snake_head(lane_center(0), 1.5);
        for (_, y) in s.tongue {
            assert!(y <= s.start.1, "the tongue leaves the top of the head");
        }
        assert_eq!(s.tongue[0], s.start);
        assert!(s.tongue[2].1 < s.tongue[1].1, "the fork opens upwards");
        for (x, y) in s.eyes {
            assert!(y - s.eye_r > s.start.1 && y + s.eye_r < s.tip);
            assert!((x - s.start.0).abs() + s.eye_r < s.bounds.w / 2.);
        }
    }
}
