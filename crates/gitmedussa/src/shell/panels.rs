//! The side panels: their widths, how far they may be dragged, and the drag handles.

use crate::theme;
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

/// The left panel width for a drag that asks for `desired`: at least [`LEFT_MIN`], at most
/// [`LEFT_MAX`] and at most what leaves the centre [`CENTRE_MIN`] next to a right panel `right`
/// wide, in a row `total` wide. The minimum wins when the row is too narrow for all three.
pub fn clamp_left(desired: f32, total: f32, right: f32) -> f32 {
    clamp(desired, LEFT_MIN, LEFT_MAX, total - right - CENTRE_MIN)
}

/// The right panel width for a drag that asks for `desired`; see [`clamp_left`].
pub fn clamp_right(desired: f32, total: f32, left: f32) -> f32 {
    clamp(desired, RIGHT_MIN, RIGHT_MAX, total - left - CENTRE_MIN)
}

/// `desired` between `min` and the smaller of `max` and `room`, the minimum winning.
fn clamp(desired: f32, min: f32, max: f32, room: f32) -> f32 {
    desired.min(max.min(room)).max(min)
}

/// Which edge of the row a drag handle sits on, and how far in (the width of that panel).
#[derive(Clone, Copy)]
pub enum Edge {
    /// The right edge of the left panel.
    Left(Pixels),
    /// The left edge of the right panel.
    Right(Pixels),
}

/// How wide the area is that grabs a panel edge: wider than the one-pixel line it sits on.
const HANDLE_WIDTH: f32 = 6.;

/// A drag handle on the edge of a panel: a thin strip over the border, with the resize cursor.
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
        Edge::Left(width) => strip.left(width - px(HANDLE_WIDTH / 2.)),
        Edge::Right(width) => strip.right(width - px(HANDLE_WIDTH / 2.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_defaults_are_inside_the_limits() {
        assert!((LEFT_MIN..=LEFT_MAX).contains(&LEFT_DEFAULT));
        assert!((RIGHT_MIN..=RIGHT_MAX).contains(&RIGHT_DEFAULT));
    }
}
