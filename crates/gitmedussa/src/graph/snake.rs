//! The snake head that marks the uncommitted-changes row: its shape as pure numbers, so that the
//! sizes and the offsets are checked without a window. The shape is the head of the logo
//! (`docs/design/logo/gitmedussa-mark.svg`): an egg with a pointed chin, two eyes, and a forked
//! tongue above. It faces up; the dashed link to the commit leaves from the chin and reads as
//! the snake's body.
//!
//! Lengths are logical pixels, row-local: x from the left of the graph cell, y from the top of
//! the row.

use super::geometry::Rect;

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

/// The snake head centred on `centre_x`, for a window with `scale` device pixels per logical one.
/// The chin sits on a whole device pixel.
pub fn snake_head(_centre_x: f32, _scale: f32) -> SnakeHead {
    let zero = (0., 0.);
    SnakeHead {
        bounds: Rect {
            x: 0.,
            y: 0.,
            w: 0.,
            h: 0.,
        },
        tip: 0.,
        start: zero,
        outline: [Quad {
            ctrl: zero,
            to: zero,
        }; 4],
        tongue: [zero; 4],
        tongue_w: 0.,
        eyes: [zero; 2],
        eye_r: 0.,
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
