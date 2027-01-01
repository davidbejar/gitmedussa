//! The link from the uncommitted-changes row down to its commit is the snake's tail: bands of
//! eight points with gaps of three, tapering from 7.2 points at the head to 2.2, in the lane
//! colour, in every row the link crosses and in the one-column graph too; the head has eyes. Read
//! back from the quads of the last frame, so the bands, their gaps and where they end are checked.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gpui::{BorderStyle, Bounds, Hsla, Pixels, TestAppContext, rgb};

/// The mockup's lane colours (docs/design/mockup/Main.dc.html).
const LANES: [u32; 8] = [
    0x2bc4e0, 0x4c8dff, 0xa56bff, 0xf062b5, 0xff5d5d, 0xff9a3d, 0xf2c94c, 0x4cd964,
];

/// The height of a row, and the middle of it.
const ROW_H: f32 = 34.;
const MID: f32 = ROW_H / 2.;

/// A painted quad in logical pixels.
#[derive(Debug, Clone, Copy)]
struct Q {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    colour: Option<Hsla>,
    radius: f32,
    dashed: bool,
}

fn quads(cx: &mut VisualTestContext) -> (Vec<Q>, f32) {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window
            .painted_quads()
            .into_iter()
            .map(|q| Q {
                x: q.bounds.origin.x.0 / scale,
                y: q.bounds.origin.y.0 / scale,
                w: q.bounds.size.width.0 / scale,
                h: q.bounds.size.height.0 / scale,
                colour: q.background.as_solid(),
                radius: q.corner_radii.top_left.0 / scale,
                dashed: q.border_style == BorderStyle::Dashed,
            })
            .collect();
        (quads, scale)
    })
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn num(value: Pixels) -> f32 {
    f32::from(value)
}

fn history() -> Vec<gitmedussa_core::LoadEvent<gitmedussa_core::CommitBatch>> {
    history_from(&[&[1], &[2], &[3], &[4], &[5], &[6], &[]], true)
}

/// Puts `HEAD` at commit `row` and returns the lane colour of its node.
fn set_head(rig: &Rig, cx: &mut VisualTestContext, row: u32) -> Hsla {
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(row))), cx));
    cx.run_until_parked();
    let head = rig
        .graph
        .read_with(cx, |g, _| g.uncommitted_place())
        .and_then(|place| place.head)
        .expect("HEAD is loaded");
    Hsla::from(rgb(LANES[usize::from(head.color) % 8]))
}

/// One solid band of the tail: where it starts and ends down the page, and how wide it is.
#[derive(Debug, Clone, Copy)]
struct Band {
    top: f32,
    bottom: f32,
    width: f32,
}

/// The vertical bands in `colour` centred on `x`, between `y0` and `y1`, top to bottom, with
/// quads that touch or overlap joined (a band cut by a row boundary is two quads).
fn column_bands(all: &[Q], colour: Hsla, x: f32, y0: f32, y1: f32) -> Vec<Band> {
    let mut found: Vec<&Q> = all
        .iter()
        .filter(|q| q.colour == Some(colour) && !q.dashed && q.radius == 0.)
        .filter(|q| (q.x + q.w / 2. - x).abs() <= 0.6 && q.w <= 7.5 && q.h > 0.)
        .filter(|q| q.y >= y0 && q.y < y1)
        .collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut bands: Vec<Band> = Vec::new();
    for q in found {
        match bands.last_mut() {
            Some(last) if q.y <= last.bottom + 1e-3 => last.bottom = last.bottom.max(q.y + q.h),
            _ => bands.push(Band {
                top: q.y,
                bottom: q.y + q.h,
                width: q.w,
            }),
        }
    }
    bands
}

/// What the bands must look like from the head's bottom on: starting at it, eight long with
/// gaps of three, never growing wider, the first about as wide as the head's bottom.
fn assert_banded(bands: &[Band], head_bottom: f32, scale: f32, last_may_be_cut: bool) {
    let tol = 1.01 / scale;
    assert!(bands.len() >= 3, "{bands:?}");
    assert!(
        (bands[0].top - head_bottom).abs() <= tol,
        "starts at the head: {bands:?}"
    );
    // As wide as the bottom of the head, 7.2 points, within a device pixel either way.
    assert!(
        (bands[0].width - 7.2).abs() <= 1.01 / scale,
        "{:?}",
        bands[0]
    );
    let last = bands.len() - 1;
    for (i, band) in bands.iter().enumerate() {
        if i < last || !last_may_be_cut {
            assert!(
                ((band.bottom - band.top) - 8.).abs() <= tol,
                "band {i}: {band:?}"
            );
        }
        if i > 0 {
            let gap = band.top - bands[i - 1].bottom;
            assert!(
                (gap - 3.).abs() <= tol,
                "gap {i}: {gap}, no seam, no doubled gap"
            );
            assert!(band.width <= bands[i - 1].width + 1e-3, "tapers: {bands:?}");
        }
    }
}

#[gpui::test]
fn the_link_is_a_banded_tail_in_every_row_down_to_the_commit_row(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, history());
    let colour = set_head(&rig, cx, 3);
    let x = num(bounds(cx, "wip-node").center().x);
    let head_bottom = num(bounds(cx, "wip-node").bottom());
    let row_3_mid = num(bounds(cx, "graph-row-3").top()) + MID;
    let (all, scale) = quads(cx);
    let bands = column_bands(&all, colour, x, head_bottom - 0.01, row_3_mid - 0.25);
    assert_banded(&bands, head_bottom, scale, true);
    assert!(
        bands.len() >= 10,
        "through the row of the head and rows 0 to 2: {}",
        bands.len()
    );
    let last = bands.last().unwrap();
    assert!(
        last.bottom <= row_3_mid + 1.01 / scale,
        "it stops in the middle of the commit's row"
    );
    assert!(bands[bands.len() - 1].width <= 3.0, "thin by then");
}

#[gpui::test]
fn no_dashed_line_is_left_in_the_link(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, history());
    set_head(&rig, cx, 3);
    let x = num(bounds(cx, "wip-node").center().x);
    let top = num(bounds(cx, "wip-row").top());
    let bottom = num(bounds(cx, "graph-row-3").bottom());
    let (all, _) = quads(cx);
    let dashed: Vec<_> = all
        .iter()
        .filter(|q| q.dashed && (q.x + q.w / 2. - x).abs() <= 5. && q.y >= top && q.y < bottom)
        .collect();
    assert!(dashed.is_empty(), "{dashed:?}");
}

#[gpui::test]
fn the_tail_turns_across_into_the_commits_lane_in_the_commit_row(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, history());
    let colour = set_head(&rig, cx, 3);
    let column_x = num(bounds(cx, "wip-node").center().x);
    let lane_x = num(bounds(cx, "graph-row-3-avatar").center().x);
    assert!(
        lane_x < column_x - 20.,
        "the commit is in another lane: {lane_x} {column_x}"
    );
    let mid = num(bounds(cx, "graph-row-3").top()) + MID;
    let (all, _) = quads(cx);
    let across: Vec<&Q> = all
        .iter()
        .filter(|q| q.colour == Some(colour) && !q.dashed && q.radius == 0.)
        .filter(|q| (q.y + q.h / 2. - mid).abs() <= 1.1 && q.h <= 3.3 && q.w > 3.)
        .collect();
    assert!(across.len() >= 2, "bands run along the row: {across:?}");
    let left = across.iter().map(|q| q.x).fold(f32::MAX, f32::min);
    let right = across.iter().map(|q| q.x + q.w).fold(f32::MIN, f32::max);
    assert!(
        left <= column_x - 8.,
        "it runs toward the commit's lane: {left}"
    );
    assert!(right >= column_x, "and starts at the corner: {right}");
    assert!(left >= lane_x - 1., "and not past it: {left} {lane_x}");
}

#[gpui::test]
fn when_the_commit_is_the_first_row_the_tail_ends_in_the_middle_of_its_row(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, history());
    let colour = set_head(&rig, cx, 0);
    let x = num(bounds(cx, "wip-node").center().x);
    let head_bottom = num(bounds(cx, "wip-node").bottom());
    let mid = num(bounds(cx, "graph-row-0").top()) + MID;
    let (all, scale) = quads(cx);
    let bands = column_bands(&all, colour, x, head_bottom - 0.01, mid - 0.25);
    assert_banded(&bands, head_bottom, scale, false);
    assert!((bands.last().unwrap().bottom - mid).abs() <= 1.01 / scale);
    assert!(
        bands.last().unwrap().width <= 4.5,
        "a short tail is thin where it reaches the circle: {bands:?}"
    );
}

#[gpui::test]
fn the_snake_has_two_round_eyes_in_the_background_colour(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, history());
    let colour = set_head(&rig, cx, 0);
    let head = bounds(cx, "wip-snake");
    let (all, scale) = quads(cx);
    let mut eyes: Vec<&Q> = all
        .iter()
        .filter(|q| q.radius > 0.4 && q.w <= 3. && q.colour != Some(colour))
        .filter(|q| {
            q.x >= num(head.left()) - 0.01
                && q.x + q.w <= num(head.right()) + 0.01
                && q.y >= num(head.top())
                && q.y + q.h <= num(head.bottom())
        })
        .collect();
    eyes.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    // GPUI splits a rounded quad into a few clipped strips: count each eye once.
    eyes.dedup_by(|a, b| (a.x, a.y) == (b.x, b.y));
    assert_eq!(eyes.len(), 2, "{eyes:?}");
    let centre = num(head.center().x);
    let (a, b) = (eyes[0], eyes[1]);
    assert!(((a.x + a.w / 2.) + (b.x + b.w / 2.) - 2. * centre).abs() <= 1. / scale);
    assert!((a.w - 2.4).abs() <= 1. / scale, "{a:?}");
}

#[gpui::test]
fn a_stash_row_has_its_snake_head_with_two_eyes_and_no_dashed_square(cx: &mut TestAppContext) {
    let mut events = history();
    events.push(gitmedussa_core::LoadEvent::RefsKnown(vec![
        gitmedussa_core::GitRef {
            kind: gitmedussa_core::RefKind::Stash,
            name: "stash@{0}".into(),
            target: oid(1),
            is_checked_out: false,
        },
    ]));
    let (rig, cx) = open_with(cx, events);
    set_head(&rig, cx, 3);
    let head = bounds(cx, "graph-row-1-stash");
    let (all, _) = quads(cx);
    let (left, top) = (num(head.left()), num(head.top()));
    let inside = |q: &Q| {
        q.x >= left - 1.
            && q.y >= top - 1.
            && q.x + q.w <= left + num(head.size.width) + 1.
            && q.y + q.h <= top + num(head.size.height) + 1.
    };
    assert!(
        !all.iter().any(|q| q.dashed && inside(q)),
        "the dashed square is gone: the head is painted with paths"
    );
    // The painted quads list each quad more than once: count each place once.
    let mut eyes: Vec<(i32, i32)> = all
        .iter()
        .filter(|q| inside(q) && q.radius > 0. && (q.w - 2.).abs() < 0.6 && (q.h - 2.).abs() < 0.6)
        .map(|q| (q.x as i32, (q.y * 2.) as i32))
        .collect();
    eyes.sort_unstable();
    eyes.dedup();
    assert_eq!(eyes.len(), 2, "the head's two eyes are quads");
}

#[gpui::test]
fn the_one_column_graph_has_the_same_tail(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, history());
    let colour = set_head(&rig, cx, 3);
    rig.graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
    let x = num(bounds(cx, "narrow-wip-node").center().x);
    let head_bottom = num(bounds(cx, "narrow-wip-node").bottom());
    let mid = num(bounds(cx, "narrow-row-3").top()) + MID;
    let (all, scale) = quads(cx);
    let bands = column_bands(&all, colour, x, head_bottom - 0.01, mid - 0.25);
    assert_banded(&bands, head_bottom, scale, true);
    assert!(bands.len() >= 10, "{}", bands.len());
    let dashed = all
        .iter()
        .filter(|q| q.dashed && (q.x + q.w / 2. - x).abs() <= 5. && q.y < mid)
        .count();
    assert_eq!(dashed, 0);
}

/// A wide history: eight tips (lanes 1 to 7 and the tip above `HEAD` in lane 0) in the rows above
/// `HEAD` in row 8, whose lane is 0; lanes 1 to 7 all go on through its row. The history is wider
/// than the old 240 points; the graph column now grows by itself to 360 for every lane.
fn wide_history() -> Vec<gitmedussa_core::LoadEvent<gitmedussa_core::CommitBatch>> {
    history_from(
        &[
            &[8],
            &[9],
            &[10],
            &[11],
            &[12],
            &[13],
            &[14],
            &[15],
            &[16],
            &[16],
            &[16],
            &[16],
            &[16],
            &[16],
            &[16],
            &[16],
            &[],
        ],
        true,
    )
}

#[gpui::test]
fn the_tail_runs_in_a_column_no_lane_above_head_uses_even_in_a_wide_history(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, wide_history());
    let colour = set_head(&rig, cx, 8);
    let place = rig
        .graph
        .read_with(cx, |g, _| g.uncommitted_place())
        .expect("the row is shown");
    assert_eq!(place.column, 8, "eight lanes are used through HEAD's row");
    let x = num(bounds(cx, "wip-node").center().x);
    // Lanes 0 to 7 each have a commit circle in rows 0 to 7 (rows above HEAD) and run on through
    // HEAD's row: the tail's column is none of them.
    for row in 0..8 {
        let lane_x = num(bounds(cx, leak(format!("graph-row-{row}-avatar")))
            .center()
            .x);
        assert!(
            (lane_x - x).abs() > 25.,
            "the tail is in the lane of row {row}: {lane_x} {x}"
        );
    }
    // The snake, its tail and the across run lie inside the graph cell.
    let cell = bounds(cx, "graph-row-0-graph");
    let snake = bounds(cx, "wip-snake");
    assert!(
        num(snake.left()) >= num(cell.left()) && num(snake.right()) <= num(cell.right()),
        "the head is in the cell: {snake:?} {cell:?}"
    );
    let head_bottom = num(bounds(cx, "wip-node").bottom());
    let mid = num(bounds(cx, "graph-row-8").top()) + MID;
    let (all, scale) = quads(cx);
    let bands = column_bands(&all, colour, x, head_bottom - 0.01, mid - 0.25);
    assert_banded(&bands, head_bottom, scale, true);
    let right = all
        .iter()
        .filter(|q| q.colour == Some(colour) && q.y < mid + 1. && q.y + q.h > mid - 1.)
        .map(|q| q.x + q.w)
        .fold(f32::MIN, f32::max);
    assert!(
        right <= num(cell.right()) + 0.01,
        "the tail's corner is in the cell: {right}"
    );
}

#[gpui::test]
fn the_taper_counts_the_run_across_to_a_commit_in_another_lane(cx: &mut TestAppContext) {
    // Row 1 is HEAD, in lane 1, with the tip of lane 0 above it: the tail comes down in column 2
    // and turns across for 30 points, so it is still wide where it turns.
    let (rig, cx) = open_with(cx, history_from(&[&[3], &[2], &[3], &[]], true));
    let colour = set_head(&rig, cx, 1);
    let x = num(bounds(cx, "wip-node").center().x);
    let lane_x = num(bounds(cx, "graph-row-1-avatar").center().x);
    assert!(
        (x - lane_x - 30.).abs() < 1.,
        "across for a lane: {x} {lane_x}"
    );
    let head_bottom = num(bounds(cx, "wip-node").bottom());
    let mid = num(bounds(cx, "graph-row-1").top()) + MID;
    let (all, _) = quads(cx);
    let bands = column_bands(&all, colour, x, head_bottom - 0.01, mid - 0.25);
    // The tail narrows over 85 points when the commit's circle is 94 away (taper 85); the last
    // band before the turn starts 55 down and is about 4 points wide. A taper that forgot the
    // 30 points across would have ended 55 down, with the band at its thinnest, 2.2.
    let last = bands.last().expect("bands");
    assert!(last.width > 3.2, "{last:?} of {bands:?}");
}

#[gpui::test]
fn the_graph_does_not_change_width_when_the_snake_is_placed_because_the_history_has_grown_it(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open_with(cx, wide_history());
    // HEAD's commit is not among the loaded rows: the column follows the lanes loaded so far
    // (nine lanes, 282 points, no longer capped at 240), and the snake does not widen it.
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(999))), cx));
    cx.run_until_parked();
    let pending = rig.graph.read_with(cx, |g, _| g.column_budget().graph);
    assert_eq!(pending, 6. + 9. * 30. + 6., "the history's own lanes");
    // Once HEAD's row is in, the graph keeps that width: lane 8 is already shown.
    set_head(&rig, cx, 8);
    let placed = rig.graph.read_with(cx, |g, _| g.column_budget().graph);
    assert_eq!(placed, 6. + 9. * 30. + 6., "lane 8 is shown: {placed}");
}
