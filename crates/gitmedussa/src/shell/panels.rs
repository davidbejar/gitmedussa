//! The side panels: their widths, how far they may be dragged, and the drag handles.

use super::divider::{model, Limits, Pane, Spec};
use crate::theme;
use gitmedussa_core::settings::LayoutKey;
use gpui::{
    div, px, AppContext, EmptyView, InteractiveElement, IntoElement, Pixels,
    StatefulInteractiveElement, Styled,
};

/// The left panel's width when the window opens (the mockup's 240 px).
pub const LEFT_DEFAULT: f32 = 240.;
/// The narrowest the left panel may be dragged to.
pub const LEFT_MIN: f32 = 180.;
/// The widest the left panel may be dragged to.
pub const LEFT_MAX: f32 = 480.;
/// The right panel's width when the window opens (the mockup's 380 px).
pub const RIGHT_DEFAULT: f32 = 380.;
/// The narrowest the right panel may be dragged to.
pub const RIGHT_MIN: f32 = 280.;
/// The widest the right panel may be dragged to.
pub const RIGHT_MAX: f32 = 640.;
/// The centre always keeps at least this much, when the window is wide enough for it.
pub const CENTRE_MIN: f32 = 360.;

/// The left panel's divider: the saved size and its limits.
pub const LEFT_PANEL: Spec = Spec {
    key: LayoutKey::LeftPanel,
    limits: Limits {
        default: LEFT_DEFAULT,
        min: LEFT_MIN,
        max: LEFT_MAX,
    },
};
/// The right panel's limits (its edge is not drawn by the shared divider yet).
pub const RIGHT_PANEL: Spec = Spec {
    key: LayoutKey::RightPanel,
    limits: Limits {
        default: RIGHT_DEFAULT,
        min: RIGHT_MIN,
        max: RIGHT_MAX,
    },
};

/// The right panel width for a drag that asks for `desired`: at least [`RIGHT_MIN`], at most
/// [`RIGHT_MAX`] and at most what leaves the centre [`CENTRE_MIN`] next to a left panel `left`
/// wide, in a row `total` wide. The minimum wins when the row is too narrow for all three.
/// (The left panel's drag is the shared divider's: [`super::divider::model::dragged`].)
pub fn clamp_right(desired: f32, total: f32, left: f32) -> f32 {
    clamp(desired, RIGHT_MIN, RIGHT_MAX, total - left - CENTRE_MIN)
}

/// The widths to draw for the stored `left` and `right` widths in a row `total` wide: unchanged
/// when the centre keeps [`CENTRE_MIN`], otherwise the right panel gives way first, down to
/// [`RIGHT_MIN`], then the left panel down to [`LEFT_MIN`]. The stored widths are the user's
/// choice and stay as they are, so a window made wide again gets them back.
pub fn fit_to_window(left: f32, right: f32, total: f32) -> (f32, f32) {
    let panes = [
        Pane {
            limits: RIGHT_PANEL.limits,
            wanted: right,
        },
        Pane {
            limits: LEFT_PANEL.limits,
            wanted: left,
        },
    ];
    let [right, left] = model::shown(&panes, total, CENTRE_MIN);
    (left, right)
}

/// The width of the strip the right panel collapses to (a working choice of 2026-12-10, "about
/// 28 points"): room for the arrow and the stacked letters of its label.
pub const STRIP_W: f32 = 28.;

/// How wide the right side of the row is for the layout: the stored right panel width `right`
/// while the panel is open, the strip's width while it is collapsed. The stored width is not
/// changed by collapsing, so the panel opens again at it. This is what a drag of the left panel
/// leaves room for (the stored width, not the width shown in a short row).
pub fn right_edge(open: bool, right: f32) -> f32 {
    if open {
        RIGHT_PANEL.limits.clamp(right)
    } else {
        STRIP_W
    }
}

/// [`fit_to_window`] with the right panel open or collapsed: collapsed, the right side is
/// [`STRIP_W`], which never gives way, and only the left panel is cut.
pub fn drawn_widths(left: f32, right: f32, open: bool, total: f32) -> (f32, f32) {
    if open {
        return fit_to_window(left, right, total);
    }
    let strip = Limits {
        default: STRIP_W,
        min: STRIP_W,
        max: STRIP_W,
    };
    let panes = [
        Pane {
            limits: strip,
            wanted: STRIP_W,
        },
        Pane {
            limits: LEFT_PANEL.limits,
            wanted: left,
        },
    ];
    let [strip, left] = model::shown(&panes, total, CENTRE_MIN);
    (left, strip)
}

/// The width the centre has while the right panel is open, in a row `total` wide with the stored
/// widths `left` and `right`: what the graph chooses its layout from, open or collapsed.
pub fn open_centre(left: f32, right: f32, total: f32) -> f32 {
    let (left, right) = fit_to_window(left, right, total);
    total - left - right
}

/// `desired` between `min` and the smaller of `max` and `room`, the minimum winning.
fn clamp(desired: f32, min: f32, max: f32, room: f32) -> f32 {
    desired.min(max.min(room)).max(min)
}

/// Which edge of the row a drag handle sits on, and how far in (the width of that panel). The
/// left panel's edge is the shared divider (see [`super::divider`]); only the right panel's is
/// drawn by [`handle`] for now.
#[derive(Clone, Copy)]
pub enum Edge {
    /// The left edge of the right panel.
    Right(Pixels),
}

/// How wide the area is that grabs a panel edge (the same as the shared divider's).
const HANDLE_WIDTH: f32 = super::divider::HANDLE_WIDTH;

/// A drag handle on the edge of a panel: a thin strip inside the panel along its inner border,
/// with the resize cursor. It never lies on the centre, which belongs to the graph view.
/// Dragging it starts a drag with `payload`, which the row's `on_drag_move` listener follows.
pub fn handle<T: 'static>(selector: &'static str, payload: T, edge: Edge) -> impl IntoElement {
    let strip = div()
        .id(selector)
        .debug_selector(move || selector.into())
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(HANDLE_WIDTH))
        .cursor_col_resize()
        .hover(|style| style.bg(theme::border()))
        .on_drag(payload, |_, _, _, cx| cx.new(|_| EmptyView));
    match edge {
        Edge::Right(width) => strip.right(width - px(HANDLE_WIDTH)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a drag of the left panel to `desired` gives in a row `total` wide with `right` on
    /// the right: the shared divider's rule, in the numbers the left panel always had.
    fn clamp_left(desired: f32, total: f32, right: f32) -> f32 {
        let room = model::room(total, CENTRE_MIN, right);
        model::dragged(LEFT_PANEL.limits, desired, room, LEFT_DEFAULT)
    }

    #[test]
    fn a_width_inside_the_limits_is_kept() {
        assert_eq!(clamp_left(300., 1280., RIGHT_DEFAULT), 300.);
        assert_eq!(clamp_right(400., 1280., LEFT_DEFAULT), 400.);
    }

    #[test]
    fn a_width_below_the_minimum_becomes_the_minimum() {
        assert_eq!(clamp_left(10., 1280., RIGHT_DEFAULT), LEFT_MIN);
        assert_eq!(clamp_left(-50., 1280., RIGHT_DEFAULT), LEFT_MIN);
        assert_eq!(clamp_right(10., 1280., LEFT_DEFAULT), RIGHT_MIN);
    }

    #[test]
    fn a_width_above_the_maximum_becomes_the_maximum() {
        assert_eq!(clamp_left(5000., 3000., RIGHT_DEFAULT), LEFT_MAX);
        assert_eq!(clamp_right(5000., 3000., LEFT_DEFAULT), RIGHT_MAX);
    }

    #[test]
    fn the_centre_keeps_its_minimum() {
        // 1280 - 380 (right) - 360 (centre) leaves 540 for the left panel: its maximum applies.
        assert_eq!(clamp_left(5000., 1280., RIGHT_DEFAULT), LEFT_MAX);
        // 1000 - 380 - 360 leaves 260.
        assert_eq!(clamp_left(5000., 1000., RIGHT_DEFAULT), 260.);
        // 1000 - 240 - 360 leaves 400.
        assert_eq!(clamp_right(5000., 1000., LEFT_DEFAULT), 400.);
    }

    #[test]
    fn both_panels_at_their_widest_still_leave_the_centre_its_minimum() {
        let total = 1280.;
        let left = clamp_left(f32::MAX, total, RIGHT_DEFAULT);
        let right = clamp_right(f32::MAX, total, left);
        assert!(total - left - right >= CENTRE_MIN, "{left} {right}");
        let right = clamp_right(f32::MAX, total, LEFT_DEFAULT);
        let left = clamp_left(f32::MAX, total, right);
        assert!(total - left - right >= CENTRE_MIN, "{left} {right}");
    }

    #[test]
    fn a_row_too_narrow_for_everything_keeps_the_minimums() {
        assert_eq!(clamp_left(5000., 500., RIGHT_DEFAULT), LEFT_MIN);
        assert_eq!(clamp_right(5000., 500., LEFT_DEFAULT), RIGHT_MIN);
    }

    #[test]
    fn widths_that_leave_the_centre_its_minimum_are_drawn_as_they_are() {
        assert_eq!(fit_to_window(240., 380., 1280.), (240., 380.));
        assert_eq!(fit_to_window(240., 380., 980.), (240., 380.));
    }

    #[test]
    fn a_narrow_window_takes_from_the_right_panel_first() {
        // 240 + 380 + 360 = 980; 900 leaves 80 to take.
        assert_eq!(fit_to_window(240., 380., 900.), (240., 300.));
        // 840 leaves 140 to take: the right gives its 100, the left the other 40.
        assert_eq!(fit_to_window(240., 380., 840.), (200., 280.));
        assert_eq!(fit_to_window(240., 380., 880.), (240., 280.));
    }

    #[test]
    fn then_it_takes_from_the_left_panel() {
        // 480 + 440 + 360 = 1280; in 1000 the right gives 160 down to 280, the left gives 120.
        assert_eq!(fit_to_window(480., 440., 1000.), (360., 280.));
    }

    #[test]
    fn a_window_too_narrow_for_everything_keeps_the_minimums() {
        assert_eq!(fit_to_window(240., 380., 500.), (LEFT_MIN, RIGHT_MIN));
    }

    #[test]
    fn fitting_never_widens_a_panel() {
        for total in [400., 700., 1000., 1400., 3000.] {
            let (left, right) = fit_to_window(300., 350., total);
            assert!(left <= 300. && right <= 350., "{total}: {left} {right}");
        }
    }

    #[test]
    fn collapsed_the_right_side_is_the_strip_and_open_it_is_the_stored_width() {
        assert_eq!(right_edge(false, 380.), STRIP_W);
        assert_eq!(right_edge(false, 600.), STRIP_W);
        assert_eq!(right_edge(true, 380.), 380.);
        assert_eq!(right_edge(true, 9000.), RIGHT_MAX);
    }

    #[test]
    fn collapsed_the_centre_gets_the_panel_width_less_the_strip() {
        let (left, right) = drawn_widths(240., 380., false, 1280.);
        assert_eq!((left, right), (240., STRIP_W));
        assert_eq!(1280. - left - right, 1280. - 240. - 380. + (380. - STRIP_W));
        assert_eq!(drawn_widths(240., 380., true, 1280.), (240., 380.));
    }

    #[test]
    fn collapsed_in_a_narrow_window_only_the_left_panel_gives_way() {
        // 480 + 28 + 360 = 868: in 800 the left panel gives the 68.
        assert_eq!(drawn_widths(480., 380., false, 800.), (412., STRIP_W));
        assert_eq!(drawn_widths(240., 380., false, 300.), (LEFT_MIN, STRIP_W));
    }

    #[test]
    fn collapsed_the_left_panel_may_be_dragged_into_the_room_the_panel_left() {
        // Open, 1000 - 380 - 360 leaves 260; collapsed, 1000 - 28 - 360 leaves 612, so the
        // maximum applies.
        assert_eq!(clamp_left(470., 1000., right_edge(true, 380.)), 260.);
        assert_eq!(clamp_left(470., 1000., right_edge(false, 380.)), 470.);
        assert_eq!(clamp_left(5000., 1000., STRIP_W), LEFT_MAX);
    }

    #[test]
    fn the_open_centre_is_the_row_less_both_panels_as_drawn_open() {
        assert_eq!(open_centre(240., 380., 1280.), 660.);
        // 240 + 380 + 360 = 980: in 900 the right panel gives 80, the centre keeps its 360.
        assert_eq!(open_centre(240., 380., 900.), 360.);
    }

    #[test]
    fn the_defaults_are_inside_the_limits() {
        assert!((LEFT_MIN..=LEFT_MAX).contains(&LEFT_DEFAULT));
        assert!((RIGHT_MIN..=RIGHT_MAX).contains(&RIGHT_DEFAULT));
    }
}
