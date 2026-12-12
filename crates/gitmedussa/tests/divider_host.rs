//! The shared divider in a window of its own (a test view that is not the main window): drag
//! with the pane on either side, the limits, the room, double-click, and when the change is
//! settled. The view is built only from what the module's documentation shows.

mod divider_common;

use divider_common::*;
use gitmedussa::divider::Side;
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{point, px, size, TestAppContext};

fn wanted(
    sizes: &gpui::Entity<gitmedussa::divider::Sizes>,
    cx: &mut gpui::VisualTestContext,
) -> f32 {
    sizes.read_with(cx, |sizes, _| sizes.wanted(&SPEC))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[gpui::test]
fn a_pane_on_the_right_grows_when_its_divider_is_dragged_left(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Right, LayoutSettings::default());
    let pane = bounds(cx, "pane");
    assert_eq!(pane.size.width, px(200.));
    let strip = bounds(cx, "divider");
    assert_eq!(
        strip.left(),
        pane.left(),
        "the strip lies on the pane's inner edge"
    );
    assert_eq!(strip.size.height, pane.size.height);
    let from = strip.center();
    let to = point(from.x - px(50.), from.y);
    press_and_move(cx, from, &[to]);
    let expected = f32::from(pane.right() - to.x);
    assert!(
        close(wanted(&sizes, cx), expected),
        "{} {expected}",
        wanted(&sizes, cx)
    );
    assert!(close(f32::from(bounds(cx, "pane").size.width), expected));
    release(cx, to);
}

#[gpui::test]
fn a_pane_on_the_left_grows_when_its_divider_is_dragged_right(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Left, LayoutSettings::default());
    let pane = bounds(cx, "pane");
    let strip = bounds(cx, "divider");
    assert_eq!(
        strip.right(),
        pane.right(),
        "the strip lies on the pane's inner edge"
    );
    let from = strip.center();
    let to = point(from.x + px(60.), from.y);
    press_and_move(cx, from, &[to]);
    let expected = f32::from(to.x - pane.left());
    assert!(
        close(wanted(&sizes, cx), expected),
        "{} {expected}",
        wanted(&sizes, cx)
    );
    assert!(close(f32::from(bounds(cx, "pane").size.width), expected));
    release(cx, to);
}

#[gpui::test]
fn the_limits_hold_on_both_sides(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let (_, sizes, cx) = host(cx, side, LayoutSettings::default());
        let total = window_width(cx);
        // Far on the pane's growing side, then far on the other.
        let (grow, shrink) = match side {
            Side::Left => (total, 0.),
            Side::Right => (0., total),
        };
        let from = bounds(cx, "divider").center();
        press_and_move(cx, from, &[point(px(grow), from.y)]);
        assert_eq!(wanted(&sizes, cx), 400., "{side:?} at the maximum");
        release(cx, point(px(grow), from.y));
        let from = bounds(cx, "divider").center();
        press_and_move(cx, from, &[point(px(shrink), from.y)]);
        assert_eq!(wanted(&sizes, cx), 100., "{side:?} at the minimum");
        release(cx, point(px(shrink), from.y));
    }
}

#[gpui::test]
fn the_drag_goes_on_when_the_pointer_leaves_the_strip_and_the_window(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Right, LayoutSettings::default());
    let from = bounds(cx, "divider").center();
    // Far above and to the left of the window.
    press_and_move(cx, from, &[point(from.x - px(40.), px(-900.))]);
    assert!(
        wanted(&sizes, cx) > 200.,
        "it followed the pointer outside the strip"
    );
    release(cx, point(px(0.), px(0.)));
}

#[gpui::test]
fn a_drag_cannot_take_the_room_of_the_flexible_part(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Right, LayoutSettings::default());
    // 600 wide: the flexible part keeps 300, so the pane may be 300 and not 400.
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.run_until_parked();
    let from = bounds(cx, "divider").center();
    press_and_move(cx, from, &[point(px(0.), from.y)]);
    assert_eq!(wanted(&sizes, cx), 300.);
    assert!(f32::from(bounds(cx, "rest").size.width) >= 300. - 0.01);
}

#[gpui::test]
fn a_small_window_shows_the_pane_narrower_and_the_wanted_size_is_not_changed(
    cx: &mut TestAppContext,
) {
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::HistoryList, Some(400.));
    let (_, sizes, cx) = host(cx, Side::Right, saved);
    assert_eq!(bounds(cx, "pane").size.width, px(400.));
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.run_until_parked();
    assert_eq!(bounds(cx, "pane").size.width, px(300.));
    cx.simulate_resize(size(px(150.), px(400.)));
    cx.run_until_parked();
    assert_eq!(
        bounds(cx, "pane").size.width,
        px(100.),
        "the minimum, nothing negative"
    );
    assert_eq!(wanted(&sizes, cx), 400.);
    cx.simulate_resize(size(px(1200.), px(400.)));
    cx.run_until_parked();
    assert_eq!(
        bounds(cx, "pane").size.width,
        px(400.),
        "a wide window gives it back"
    );
    assert_eq!(
        sizes.read_with(cx, |sizes, _| sizes
            .to_settings()
            .size(LayoutKey::HistoryList)),
        Some(400.),
        "what is saved never followed the window"
    );
}

#[gpui::test]
fn a_saved_size_over_the_maximum_is_drawn_at_the_maximum(cx: &mut TestAppContext) {
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::HistoryList, Some(3000.));
    let (_, sizes, cx) = host(cx, Side::Left, saved);
    assert_eq!(bounds(cx, "pane").size.width, px(400.));
    assert_eq!(
        sizes.read_with(cx, |sizes, _| sizes
            .to_settings()
            .size(LayoutKey::HistoryList)),
        Some(3000.)
    );
}

#[gpui::test]
fn the_change_is_settled_once_when_the_pointer_is_released_and_not_while_it_moves(
    cx: &mut TestAppContext,
) {
    let (_, sizes, cx) = host(cx, Side::Left, LayoutSettings::default());
    let settled = count_settled(cx, &sizes);
    let from = bounds(cx, "divider").center();
    let far = point(from.x + px(200.), from.y);
    press_and_move(
        cx,
        from,
        &[
            point(from.x + px(20.), from.y),
            point(from.x + px(80.), from.y),
        ],
    );
    assert_eq!(settled.get(), 0, "while the pointer moves");
    assert_eq!(
        sizes.read_with(cx, |sizes, _| sizes.dragging()),
        Some(LayoutKey::HistoryList)
    );
    cx.simulate_mouse_move(far, gpui::MouseButton::Left, gpui::Modifiers::none());
    assert_eq!(settled.get(), 0);
    // Released far from the strip, outside the divider.
    release(cx, far);
    assert_eq!(settled.get(), 1);
    assert_eq!(sizes.read_with(cx, |sizes, _| sizes.dragging()), None);
}

#[gpui::test]
fn a_release_on_the_strip_settles_too(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Left, LayoutSettings::default());
    let settled = count_settled(cx, &sizes);
    let from = bounds(cx, "divider").center();
    // Out and back to where the strip is now: the release is over the strip.
    press_and_move(cx, from, &[point(from.x + px(30.), from.y)]);
    let strip = bounds(cx, "divider").center();
    cx.simulate_mouse_move(strip, gpui::MouseButton::Left, gpui::Modifiers::none());
    release(cx, strip);
    assert_eq!(settled.get(), 1);
}

#[gpui::test]
fn a_press_and_release_with_no_drag_settles_nothing(cx: &mut TestAppContext) {
    let (_, sizes, cx) = host(cx, Side::Left, LayoutSettings::default());
    let settled = count_settled(cx, &sizes);
    let at = bounds(cx, "divider").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(settled.get(), 0);
    assert_eq!(wanted(&sizes, cx), 200.);
}

#[gpui::test]
fn a_double_click_puts_the_size_back_to_the_default_and_settles(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let mut saved = LayoutSettings::default();
        saved.set_size(LayoutKey::HistoryList, Some(320.));
        let (_, sizes, cx) = host(cx, side, saved);
        let settled = count_settled(cx, &sizes);
        let at = bounds(cx, "divider").center();
        double_click(cx, at);
        assert_eq!(wanted(&sizes, cx), 200., "{side:?}");
        assert_eq!(
            bounds(cx, "pane").size.width,
            px(200.),
            "{side:?} drawn at the default"
        );
        assert_eq!(settled.get(), 1, "{side:?}");
        assert_eq!(
            sizes.read_with(cx, |sizes, _| sizes.to_settings()),
            LayoutSettings::default()
        );
    }
}

#[gpui::test]
fn the_drag_follows_the_pointer_at_a_fractional_scale_factor(cx: &mut TestAppContext) {
    for scale in [1.25, 1.5, 1.75] {
        let (_, sizes, cx) = host(cx, Side::Left, LayoutSettings::default());
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        let pane = bounds(cx, "pane");
        let from = bounds(cx, "divider").center();
        let to = point(from.x + px(33.3), from.y);
        press_and_move(cx, from, &[to]);
        // The edges of the boxes lie on whole device pixels, so the size is the pointer's to
        // within one device pixel.
        let expected = f32::from(to.x - pane.left());
        let wanted = wanted(&sizes, cx);
        assert!(
            (wanted - expected).abs() <= 1. / scale + 0.01,
            "{scale}: {wanted} {expected}"
        );
        release(cx, to);
    }
}

#[gpui::test]
fn a_pane_that_starts_away_from_the_edge_has_its_divider_on_its_own_edge(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let (_, sizes, cx) = host_inset(cx, side, LayoutSettings::default(), 40.);
        let pane = bounds(cx, "pane");
        let strip = bounds(cx, "divider");
        let total = window_width(cx);
        let (from, to, expected) = match side {
            Side::Left => {
                assert_eq!(pane.left(), px(40.));
                assert_eq!(strip.right(), pane.right(), "on the pane's inner edge");
                let to = point(strip.center().x + px(30.), strip.center().y);
                (strip.center(), to, f32::from(to.x - pane.left()))
            }
            Side::Right => {
                assert_eq!(pane.right(), px(total - 40.));
                assert_eq!(strip.left(), pane.left(), "on the pane's inner edge");
                let to = point(strip.center().x - px(30.), strip.center().y);
                (strip.center(), to, f32::from(pane.right() - to.x))
            }
        };
        press_and_move(cx, from, &[to]);
        assert!(
            close(wanted(&sizes, cx), expected),
            "{side:?}: {} {expected}",
            wanted(&sizes, cx)
        );
        release(cx, to);
    }
}

// ---- the strip is not see-through ------------------------------------------------------------

#[gpui::test]
fn a_click_on_the_strip_does_not_click_what_lies_under_it(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let (_, under, cx) = host_over_a_row(cx, side, LayoutSettings::default());
        let at = bounds(cx, "divider").center();
        single_click(cx, at);
        assert_eq!(under.clicks.get(), 0, "{side:?}: a plain click");
        double_click(cx, at);
        assert_eq!(under.clicks.get(), 0, "{side:?}: a double-click");
        // Control: the same row, away from the strip, is clicked.
        let pane = bounds(cx, "pane");
        let away = match side {
            Side::Left => point(pane.left() + px(20.), at.y),
            Side::Right => point(pane.right() - px(20.), at.y),
        };
        single_click(cx, away);
        assert_eq!(under.clicks.get(), 1, "{side:?}: the row is clickable");
    }
}

#[gpui::test]
fn the_wheel_over_the_strip_still_scrolls_what_lies_under_it(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let (_, under, cx) = host_over_a_row(cx, side, LayoutSettings::default());
        let at = bounds(cx, "divider").center();
        wheel(cx, at, 100.);
        assert!(
            under.scroll.offset().y < px(0.),
            "{side:?}: {:?}",
            under.scroll.offset()
        );
    }
}

// ---- a single click changes nothing ----------------------------------------------------------

#[gpui::test]
fn a_single_click_on_the_strip_changes_nothing_and_settles_nothing(cx: &mut TestAppContext) {
    for side in [Side::Left, Side::Right] {
        let mut saved = LayoutSettings::default();
        saved.set_size(LayoutKey::HistoryList, Some(260.));
        let (_, sizes, cx) = host(cx, side, saved);
        let settled = count_settled(cx, &sizes);
        let at = bounds(cx, "divider").center();
        single_click(cx, at);
        assert_eq!(wanted(&sizes, cx), 260., "{side:?}");
        assert_eq!(settled.get(), 0, "{side:?}");
        assert_eq!(
            sizes.read_with(cx, |sizes, _| sizes
                .to_settings()
                .size(LayoutKey::HistoryList)),
            Some(260.),
            "{side:?}"
        );
        // And two single clicks in a row are still not a double-click.
        single_click(cx, at);
        assert_eq!(wanted(&sizes, cx), 260., "{side:?}");
        assert_eq!(settled.get(), 0, "{side:?}");
    }
}
