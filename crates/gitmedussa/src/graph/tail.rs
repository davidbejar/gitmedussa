//! The tail of the snake: the link from the uncommitted-changes row down to the commit it hangs
//! from, drawn as a banded, tapering body. As pure numbers, so the widths and the band edges are
//! checked without a window.
//!
//! The tail is seen as one path from the bottom of the snake head: down the lane, and across to
//! another lane in `HEAD`'s row when the commit is in another lane. Every point of it has a
//! distance `d` from the head along the path. The width and the bands are functions of `d` alone,
//! so each row paints its own piece without knowing the others, and the bands meet across row
//! boundaries. Lengths are logical pixels.

use super::geometry::{Rect, NODE, ROW_H};
use gitmedussa_core::RowIndex;
use gpui::{
    canvas, div, fill, point, px, size, Bounds, Div, InteractiveElement, ParentElement, Pixels,
    Rgba, Styled,
};

/// The width of the tail at the head: as wide as the flat bottom of the head.
pub const TAIL_W: f32 = 7.2;
/// The width of the tail from [`TAPER_LEN`] on, and at the commit.
pub const END_W: f32 = 2.2;
/// The distance over which the tail narrows from [`TAIL_W`] to [`END_W`]: what the mock-up
/// showed for a commit three rows down. Further on the tail keeps the end width.
pub const TAPER_LEN: f64 = 85.;
/// The length of a solid band.
pub const SOLID: f64 = 8.;
/// The length of the gap after a band.
pub const GAP: f64 = 3.;
/// One band and one gap.
pub const PERIOD: f64 = SOLID + GAP;

/// A solid piece of the tail inside one piece of the path, in the piece's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Where it starts along the piece.
    pub from: f32,
    /// Where it ends along the piece.
    pub to: f32,
    /// How thick it is.
    pub width: f32,
    /// Whether the band goes on past the end of the piece, into the next one.
    pub continues: bool,
}

/// The width of the tail at distance `d` from the head.
pub fn width_at(d: f64, taper: f64) -> f32 {
    if d <= 0. {
        TAIL_W
    } else if d >= taper {
        END_W
    } else {
        TAIL_W + (END_W - TAIL_W) * (d / taper) as f32
    }
}

/// The length over which the tail narrows, for a commit whose circle is centred `centre_distance`
/// along the path from the head (`None` while the commit is not known): the tail is as thin as it
/// gets where it reaches the commit's circle, but never takes more than [`TAPER_LEN`] to get
/// there.
pub fn taper_len(centre_distance: Option<f64>) -> f64 {
    centre_distance.map_or(TAPER_LEN, |d| {
        (d - f64::from(NODE / 2.)).clamp(1., TAPER_LEN)
    })
}

/// Calls `emit` for every solid band that lies in the piece of path that starts at distance
/// `d_start` and is `len` long, cut to the piece. The width of a band is the width at its start,
/// whichever piece cuts it, so the first band is as wide as the bottom of the head. `taper` is the
/// length over which the tail narrows, see [`taper_len`]. Does not allocate.
///
/// A band is a plain rectangle, where the mock-up drew a narrowing trapezoid: at the far end of a
/// band the rectangle is wider than the trapezoid by `(TAIL_W - END_W) * SOLID / taper`, which is
/// 0.47 points for the full taper (under a quarter point on each side of the axis) and up to
/// 2.35 points (1.2 on each side) for the shortest, 17-point taper of a commit in the next row.
pub fn bands(d_start: f64, len: f32, taper: f64, mut emit: impl FnMut(Band)) {
    let end = d_start + f64::from(len);
    // The band that holds `d_start`, or the one before the first gap that follows it.
    let mut k = (d_start / PERIOD).floor();
    loop {
        let from = k * PERIOD;
        if from >= end {
            break;
        }
        let to = from + SOLID;
        if to > d_start {
            emit(Band {
                from: (from.max(d_start) - d_start) as f32,
                to: (to.min(end) - d_start) as f32,
                width: width_at(from, taper),
                continues: to > end,
            });
        }
        k += 1.;
    }
}

/// The distance from the head's bottom (`bottom`, row-local) to the top of the list item at
/// `list_index`, where item 0 is the uncommitted-changes row and every item is `ROW_H` high.
/// Computed in `f64`: at 100,000 rows the distance is millions of pixels.
pub fn row_distance(list_index: usize, bottom: f32) -> f64 {
    list_index as f64 * f64::from(ROW_H) - f64::from(bottom)
}

/// The distance along the path from the head's bottom (`bottom`, row-local) to the centre of the
/// circle of the commit in commit row `head_row`: down to the middle of that row, and `across`
/// further when the tail turns into the commit's lane.
pub fn head_distance(head_row: RowIndex, bottom: f32, across: f32) -> f64 {
    row_distance(head_row as usize + 1, bottom) + f64::from(ROW_H / 2.) + f64::from(across)
}

/// The device pixels a band of `width` takes at `scale` when centred on `centre` (in device
/// pixels): the whole number nearest to the width that still puts the band's edges on whole
/// device pixels, so the band is symmetric about the axis. At least one pixel.
fn device(width: f32, scale: f32, centre: f32) -> f32 {
    let wanted = width * scale;
    // Edges at `centre -/+ n / 2` are whole pixels when `n` and `2 * centre` have the same parity.
    let parity = (2. * centre).round().rem_euclid(2.);
    let mut n = wanted.round();
    if (n - parity).rem_euclid(2.) != 0. {
        n += if wanted >= n { 1. } else { -1. };
    }
    n.max(if parity == 0. { 2. } else { 1. })
}

/// The rectangle of `band` in a vertical piece centred on `centre_x` whose top is at `top`, made
/// of whole device pixels across. A band that goes on into the next piece is one device pixel
/// longer, so two pieces meet without a seam.
pub fn vertical_band(centre_x: f32, top: f32, band: Band, scale: f32) -> Rect {
    let across = device(band.width, scale, centre_x * scale);
    let left = (centre_x * scale - across / 2.).round();
    let overlap = if band.continues { 1. / scale } else { 0. };
    Rect {
        x: left / scale,
        y: top + band.from,
        w: across / scale,
        h: band.to - band.from + overlap,
    }
}

/// The rectangle of `band` in a horizontal piece that starts at `corner_x` and runs in direction
/// `dir` (1 right, -1 left), centred on `centre_y`. A band that starts at the corner reaches back
/// half its width, so that the corner of the turn is filled.
pub fn horizontal_band(corner_x: f32, dir: f32, centre_y: f32, band: Band, scale: f32) -> Rect {
    let across = device(band.width, scale, centre_y * scale);
    let top = (centre_y * scale - across / 2.).round();
    let start = if band.from <= 1e-4 {
        -band.width / 2.
    } else {
        band.from
    };
    let (a, b) = (corner_x + dir * start, corner_x + dir * band.to);
    Rect {
        x: a.min(b),
        y: top / scale,
        w: (b - a).abs(),
        h: across / scale,
    }
}

/// A piece of the tail that runs down: a box `TAIL_W` wide centred on `centre_x`, from `top`,
/// `len` long, that paints its bands in `color`. `d_start` is the distance of its top from the
/// head. `selector` names the box for the tests.
///
/// Painting is one quad for each band in the piece, two or three. Nothing is allocated, and the
/// box has no hit testing, so it does not change what a click or a hover reaches.
pub fn down_piece(
    selector: impl Fn() -> String + 'static,
    centre_x: f32,
    (top, len): (f32, f32),
    (d_start, taper): (f64, f64),
    color: Rgba,
) -> Div {
    div()
        .debug_selector(selector)
        .absolute()
        .left(px(centre_x - TAIL_W / 2.))
        .top(px(top))
        .w(px(TAIL_W))
        .h(px(len))
        .child(
            canvas(
                |_, _, _| (),
                move |cell, (), window, _| {
                    let scale = window.scale_factor();
                    let centre = f32::from(cell.origin.x) + TAIL_W / 2.;
                    let top = f32::from(cell.origin.y);
                    bands(d_start, len, taper, |band| {
                        let r = vertical_band(centre, top, band, scale);
                        window.paint_quad(fill(bounds_of(r), color));
                    });
                },
            )
            .size_full(),
        )
}

/// A piece of the tail that runs along the middle of a row, from the corner at `corner_x` to
/// `lane_x`, to either side. `d_start` is the distance of the corner from the head.
pub fn across_piece(
    selector: impl Fn() -> String + 'static,
    (corner_x, lane_x): (f32, f32),
    (d_start, taper): (f64, f64),
    color: Rgba,
) -> Div {
    let left = corner_x.min(lane_x) - TAIL_W / 2.;
    let len = (lane_x - corner_x).abs();
    let dir = if lane_x >= corner_x { 1. } else { -1. };
    div()
        .debug_selector(selector)
        .absolute()
        .left(px(left))
        .top(px(ROW_H / 2. - TAIL_W / 2.))
        .w(px(len + TAIL_W))
        .h(px(TAIL_W))
        .child(
            canvas(
                |_, _, _| (),
                move |cell, (), window, _| {
                    let scale = window.scale_factor();
                    let corner = f32::from(cell.origin.x) + (corner_x - left);
                    let middle = f32::from(cell.origin.y) + TAIL_W / 2.;
                    bands(d_start, len, taper, |band| {
                        let r = horizontal_band(corner, dir, middle, band, scale);
                        window.paint_quad(fill(bounds_of(r), color));
                    });
                },
            )
            .size_full(),
        )
}

/// A rectangle in window coordinates as GPUI bounds. Not covered by a test (the standing
/// exception for painting): the rectangles come from the functions above, which are.
fn bounds_of(r: Rect) -> Bounds<Pixels> {
    Bounds::new(point(px(r.x), px(r.y)), size(px(r.w), px(r.h)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::geometry::ROW_H;

    const SCALES: [f32; 4] = [1., 1.25, 1.5, 2.];

    fn collect(d_start: f64, len: f32) -> Vec<Band> {
        let mut all = Vec::new();
        bands(d_start, len, TAPER_LEN, |band| all.push(band));
        all
    }

    #[test]
    fn the_tail_is_as_wide_as_the_head_at_the_head_and_narrows_to_the_end_width() {
        assert!((width_at(0., TAPER_LEN) - TAIL_W).abs() < 1e-4);
        assert!((width_at(TAPER_LEN, TAPER_LEN) - END_W).abs() < 1e-4);
        assert_eq!(width_at(TAPER_LEN + 1., TAPER_LEN), END_W);
        assert_eq!(width_at(1.0e7, TAPER_LEN), END_W);
        let mid = width_at(TAPER_LEN / 2., TAPER_LEN);
        assert!((mid - (TAIL_W + END_W) / 2.).abs() < 1e-3, "{mid}");
    }

    #[test]
    fn a_short_taper_reaches_the_end_width_sooner() {
        assert_eq!(width_at(17., 17.), END_W);
        assert!((width_at(8.5, 17.) - (TAIL_W + END_W) / 2.).abs() < 1e-3);
        assert!(width_at(8.5, 17.) < width_at(8.5, TAPER_LEN));
    }

    #[test]
    fn the_taper_ends_at_the_edge_of_the_commits_circle_but_takes_at_most_the_long_taper() {
        assert_eq!(taper_len(None), TAPER_LEN, "the commit is not loaded yet");
        // The mock-up: a commit three rows down, its circle starting 85 points from the head.
        assert_eq!(taper_len(Some(98.)), TAPER_LEN);
        assert_eq!(taper_len(Some(1.0e6)), TAPER_LEN);
        // The commit in the next row: 13 points of row below the head, then half a row.
        assert_eq!(taper_len(Some(30.)), 17.);
        assert_eq!(taper_len(Some(64.)), 51.);
        assert!(taper_len(Some(5.)) >= 1., "never zero or negative");
    }

    #[test]
    fn the_distance_to_a_commit_counts_down_to_the_middle_of_its_row_and_across() {
        assert_eq!(head_distance(0, 21., 0.), 30.);
        assert_eq!(head_distance(0, 21., 30.), 60.);
        // The mock-up's commit: two rows below the first commit row, 98 points to its middle.
        assert_eq!(head_distance(2, 21., 0.), 98.);
        assert_eq!(taper_len(Some(head_distance(2, 21., 0.))), TAPER_LEN);
        assert_eq!(taper_len(Some(head_distance(0, 21., 0.))), 17.);
    }

    #[test]
    fn the_first_band_is_as_wide_as_the_bottom_of_the_head_and_the_next_ones_narrower() {
        for taper in [TAPER_LEN, 17., 51.] {
            let mut all = Vec::new();
            bands(0., 100., taper, |band| all.push(band));
            assert_eq!(all[0].width, TAIL_W, "flush with the head: {taper}");
            for pair in all.windows(2) {
                assert!(pair[1].width <= pair[0].width);
            }
        }
    }

    #[test]
    fn a_band_is_centred_on_the_axis_at_every_scale_by_taking_a_width_of_the_right_parity() {
        for scale in SCALES {
            for centre in [21., 51., 81., 36.3, 22.] {
                for width in [7.2, 5.6, 3.5, 2.2] {
                    let band = Band {
                        from: 0.,
                        to: 8.,
                        width,
                        continues: false,
                    };
                    let r = vertical_band(centre, 0., band, scale);
                    let twice_device_centre = centre * scale * 2.;
                    let on_grid = (twice_device_centre - twice_device_centre.round()).abs() < 1e-3;
                    if on_grid {
                        assert!(
                            (r.x + r.w / 2. - centre).abs() < 1e-3,
                            "{scale} {centre} {width}: {r:?}"
                        );
                    }
                    assert!(
                        (r.w - width).abs() <= 1.01 / scale,
                        "close to the asked width"
                    );
                }
            }
        }
    }

    #[test]
    fn the_width_never_grows_with_the_distance() {
        let mut last = f32::MAX;
        for step in 0..2000 {
            let width = width_at(f64::from(step) * 0.25, TAPER_LEN);
            assert!(width <= last + 1e-6, "{step}: {width} after {last}");
            assert!((END_W - 1e-6..=TAIL_W + 1e-6).contains(&width));
            last = width;
        }
    }

    #[test]
    fn a_piece_holds_bands_of_eight_with_gaps_of_three_starting_at_the_head() {
        let all = collect(0., 34.);
        let edges: Vec<(f32, f32)> = all.iter().map(|b| (b.from, b.to)).collect();
        assert_eq!(edges, [(0., 8.), (11., 19.), (22., 30.), (33., 34.)]);
        assert!(all[0].width > all[1].width && all[1].width > all[2].width);
    }

    #[test]
    fn a_piece_in_the_middle_of_a_band_holds_the_cut_band() {
        let all = collect(5., 10.);
        let edges: Vec<(f32, f32)> = all.iter().map(|b| (b.from, b.to)).collect();
        assert_eq!(edges, [(0., 3.), (6., 10.)]);
    }

    #[test]
    fn the_bands_of_consecutive_rows_join_into_the_whole_bands() {
        let bottom = 21.;
        // Merge the bands of rows 1 to 60 as absolute intervals; touching ones are one band.
        let mut merged: Vec<(f64, f64, f32)> = Vec::new();
        for index in 1..60usize {
            let d_top = row_distance(index, bottom);
            bands(d_top, ROW_H, TAPER_LEN, |band| {
                let (from, to) = (d_top + f64::from(band.from), d_top + f64::from(band.to));
                match merged.last_mut() {
                    Some(last) if (last.1 - from).abs() < 1e-9 => {
                        assert!((band.width - last.2).abs() < 1e-6, "one band, one width");
                        last.1 = to;
                    }
                    _ => merged.push((from, to, band.width)),
                }
            });
        }
        assert!(merged.len() > 10);
        for pair in merged.windows(2) {
            let gap = pair[1].0 - pair[0].1;
            assert!(
                (gap - GAP).abs() < 1e-9,
                "a gap of {gap}: no seam, no doubled gap"
            );
        }
        for band in &merged[1..merged.len() - 1] {
            assert!((band.1 - band.0 - SOLID).abs() < 1e-9, "{band:?}");
        }
    }

    #[test]
    fn row_distances_step_by_a_row_exactly_even_a_hundred_thousand_rows_down() {
        for index in [0usize, 1, 7, 99_999, 100_000] {
            let step = row_distance(index + 1, 21.) - row_distance(index, 21.);
            assert_eq!(step, f64::from(ROW_H));
        }
        assert_eq!(row_distance(0, 21.), -21.);
        assert_eq!(row_distance(3, 21.), 3. * f64::from(ROW_H) - 21.);
    }

    #[test]
    fn far_down_the_bands_are_the_thin_ones_and_the_phase_still_holds() {
        let d_top = row_distance(100_000, 21.);
        let all = collect(d_top, ROW_H);
        assert!(all.len() >= 3);
        for band in &all {
            assert_eq!(band.width, END_W);
        }
        let phase = d_top.rem_euclid(PERIOD);
        let first = f64::from(all[0].from);
        assert!(
            (d_top + first).rem_euclid(PERIOD) < 1e-6 || first == 0.,
            "{phase}"
        );
    }

    #[test]
    fn a_vertical_band_is_whole_device_pixels_wide_and_centred() {
        for scale in SCALES {
            for width in [7.2, 5., 2.2, 0.3] {
                let band = Band {
                    from: 2.,
                    to: 6.,
                    width,
                    continues: false,
                };
                let r = vertical_band(36.3, 100., band, scale);
                let device_w = r.w * scale;
                assert!(
                    (device_w - device_w.round()).abs() < 1e-3,
                    "{scale} {width}"
                );
                assert!(device_w.round() >= 1.);
                let left = r.x * scale;
                assert!((left - left.round()).abs() < 1e-3);
                assert!(
                    (r.x + r.w / 2. - 36.3).abs() <= 0.5 / scale + 1e-3,
                    "centred"
                );
                assert_eq!((r.y, r.h), (102., 4.));
            }
        }
    }

    #[test]
    fn two_pieces_cut_one_band_into_rectangles_with_the_same_columns() {
        for scale in SCALES {
            let upper = Band {
                from: 30.,
                to: 34.,
                width: 5.1,
                continues: true,
            };
            let lower = Band {
                from: 0.,
                to: 4.,
                width: 5.1,
                continues: false,
            };
            let a = vertical_band(30.7, 0., upper, scale);
            let b = vertical_band(30.7, 34., lower, scale);
            assert_eq!((a.x, a.w), (b.x, b.w));
            assert!(
                a.y + a.h >= b.y,
                "the upper rectangle reaches the lower one"
            );
            assert!(
                (a.y + a.h - b.y - 1. / scale).abs() < 1e-4,
                "by one device pixel"
            );
        }
    }

    #[test]
    fn a_band_is_marked_as_continuing_only_when_the_piece_cuts_it() {
        // The band [0, 8) of the path, seen from a piece that starts 3 in.
        assert!(
            !collect(3., 5.)[0].continues,
            "it ends exactly where the piece ends"
        );
        assert!(
            collect(3., 4.)[0].continues,
            "it goes on into the next piece"
        );
        assert!(!collect(3., 6.)[0].continues, "it ends inside the piece");
        assert!(!collect(0., 34.).iter().any(|b| b.to < 34. && b.continues));
        assert!(
            collect(0., 34.)[3].continues,
            "the sliver at the end goes on"
        );
    }

    #[test]
    fn a_band_ending_exactly_at_the_end_of_a_piece_gets_no_overlap_into_the_gap() {
        let ends_there = Band {
            from: 0.,
            to: 8.,
            width: 5.,
            continues: false,
        };
        let r = vertical_band(10., 0., ends_there, 2.);
        assert_eq!((r.y, r.h), (0., 8.));
    }

    #[test]
    fn a_band_ending_inside_the_piece_has_no_extra_length() {
        let band = Band {
            from: 0.,
            to: 8.,
            width: 7.,
            continues: false,
        };
        let r = vertical_band(10., 0., band, 2.);
        assert_eq!((r.y, r.h), (0., 8.));
    }

    #[test]
    fn a_horizontal_band_runs_from_the_corner_and_the_band_at_the_corner_reaches_back() {
        for scale in SCALES {
            for dir in [1., -1.] {
                let at_corner = Band {
                    from: 0.,
                    to: 5.,
                    width: 2.6,
                    continues: false,
                };
                let r = horizontal_band(50., dir, 17., at_corner, scale);
                let reach = 2.6 / 2.;
                let (near, far) = if dir > 0. {
                    (r.x, r.x + r.w)
                } else {
                    (r.x + r.w, r.x)
                };
                assert!(
                    (near - (50. - dir * reach)).abs() <= 1. / scale + 1e-3,
                    "{near}"
                );
                assert!((far - (50. + dir * 5.)).abs() <= 1e-3, "{far}");
                let device_h = r.h * scale;
                assert!((device_h - device_h.round()).abs() < 1e-3);
                assert!((r.y + r.h / 2. - 17.).abs() <= 0.5 / scale + 1e-3);
                let later = Band {
                    from: 11.,
                    to: 19.,
                    width: 2.2,
                    continues: false,
                };
                let l = horizontal_band(50., dir, 17., later, scale);
                assert!(
                    (l.w - 8.).abs() < 1e-3,
                    "no reach-back away from the corner"
                );
            }
        }
    }
}
