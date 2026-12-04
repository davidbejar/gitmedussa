//! The scroll position of the diff body and its scrollbars. The position is kept in `f64` pixels
//! (a 2 million pixel diff must not lose lines to `f32`), shared between the view, the painting
//! and the scrollbars through one [`ScrollState`].
//!
//! The arithmetic of the thumb is the commit graph's ([`crate::graph::scrollbar`]); this module
//! keeps the state and draws the same thumb on a track along either axis.

use crate::graph::scrollbar::{offset_for_pointer, thumb, Thumb};
use crate::theme;
use gpui::{
    canvas, div, point, prelude::*, px, quad, size, BorderStyle, Bounds, Corners, DispatchPhase,
    HitboxBehavior, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
};
use std::cell::Cell;
use std::rc::Rc;

/// The direction a scrollbar runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Down the right edge.
    Vertical,
    /// Along the bottom edge.
    Horizontal,
}

impl Axis {
    fn index(self) -> usize {
        match self {
            Axis::Vertical => 0,
            Axis::Horizontal => 1,
        }
    }
}

/// The width of a track.
pub const TRACK_W: f32 = 10.;
/// The distance of a track from the edges of the body.
pub const TRACK_INSET: f32 = 4.;
/// The width of a thumb, centred in its track.
const THUMB_W: f32 = 6.;

/// The scroll position and extent of the body, in logical pixels, positive meaning "scrolled
/// further down or right". Interior mutability: the painting writes the extent while the view and
/// the scrollbars read and move the position.
#[derive(Debug, Default)]
pub struct ScrollState {
    top: Cell<f64>,
    left: Cell<f64>,
    /// The viewport as the last frame measured it; `(0, 0)` until the first frame.
    viewport: Cell<(f32, f32)>,
    /// How far the content can scroll: `(down, right)`. Only meaningful once `viewport` is.
    max: Cell<(f64, f64)>,
    /// The width of the part of the viewport that the text scrolls in (the viewport less the
    /// gutters), for the horizontal thumb.
    pane: Cell<f32>,
    /// Where inside its thumb each scrollbar is held while it is dragged, by axis.
    grab: [Cell<Option<f32>>; 2],
    /// The thumb of each scrollbar as the last frame drew it: distance from the start of the
    /// track and length.
    thumbs: [Cell<Option<(f32, f32)>>; 2],
}

impl ScrollState {
    /// Pixels scrolled down.
    pub fn top(&self) -> f64 {
        self.top.get()
    }

    /// Pixels scrolled right.
    pub fn left(&self) -> f64 {
        self.left.get()
    }

    /// The viewport of the last frame, `(width, height)`.
    pub fn viewport(&self) -> (f32, f32) {
        self.viewport.get()
    }

    /// The most the content scrolls down and right.
    pub fn max(&self) -> (f64, f64) {
        self.max.get()
    }

    fn measured(&self) -> bool {
        self.viewport.get() != (0., 0.)
    }

    /// Records the width of the part of the viewport the text scrolls in.
    pub fn set_pane(&self, width: f32) {
        self.pane.set(width);
    }

    /// Records the viewport and how far the content scrolls, and pulls the position back inside
    /// it.
    pub fn set_extent(&self, viewport: (f32, f32), max_top: f64, max_left: f64) {
        self.viewport.set(viewport);
        self.max.set((max_top.max(0.), max_left.max(0.)));
        self.top.set(self.clamp_top(self.top.get()));
        self.left.set(self.clamp_left(self.left.get()));
    }

    fn clamp_top(&self, top: f64) -> f64 {
        let top = if top.is_finite() { top.max(0.) } else { 0. };
        if self.measured() {
            top.min(self.max.get().0)
        } else {
            top
        }
    }

    fn clamp_left(&self, left: f64) -> f64 {
        let left = if left.is_finite() { left.max(0.) } else { 0. };
        if self.measured() {
            left.min(self.max.get().1)
        } else {
            left
        }
    }

    /// Whether a scrollbar thumb is being dragged: the rows do not react meanwhile.
    pub fn dragging(&self) -> bool {
        self.grab.iter().any(|g| g.get().is_some())
    }

    /// The thumb of the scrollbar of `axis` as the last frame drew it: distance from the start of
    /// the track and length; `None` when nothing scrolls that way.
    pub fn thumb(&self, axis: Axis) -> Option<(f32, f32)> {
        self.thumbs[axis.index()].get()
    }

    fn position(&self, axis: Axis) -> f64 {
        match axis {
            Axis::Vertical => self.top(),
            Axis::Horizontal => self.left(),
        }
    }

    fn set_position(&self, axis: Axis, position: f64) {
        match axis {
            Axis::Vertical => self.set_top(position),
            Axis::Horizontal => self.set_left(position),
        }
    }

    fn extent(&self, axis: Axis) -> (f32, f32) {
        // (viewport length, how far the content scrolls) along the axis.
        let (w, h) = self.viewport();
        let (max_top, max_left) = self.max();
        match axis {
            Axis::Vertical => (h, max_top as f32),
            Axis::Horizontal => (self.pane.get().min(w).max(1.), max_left as f32),
        }
    }

    /// Scrolls to `top` pixels, inside the content.
    pub fn set_top(&self, top: f64) {
        self.top.set(self.clamp_top(top));
    }

    /// Scrolls to `top` pixels without holding it to the extent of the last frame: for a move to
    /// a place of a layout that has not been measured yet. The next frame pulls it inside.
    pub fn force_top(&self, top: f64) {
        self.top.set(if top.is_finite() { top.max(0.) } else { 0. });
    }

    /// Scrolls to `left` pixels, inside the content.
    pub fn set_left(&self, left: f64) {
        self.left.set(self.clamp_left(left));
    }

    /// Scrolls by `(right, down)` pixels; returns whether the position changed.
    pub fn scroll_by(&self, right: f64, down: f64) -> bool {
        let before = (self.top.get(), self.left.get());
        self.set_top(before.0 + down);
        self.set_left(before.1 + right);
        (self.top.get(), self.left.get()) != before
    }
}

/// The thumb of the scrollbar of `axis` on a track `track` long, from the scroll state.
fn current_thumb(scroll: &ScrollState, axis: Axis, track: f32) -> Option<Thumb> {
    let (viewport, max) = scroll.extent(axis);
    thumb(track, viewport, max, -(scroll.position(axis) as f32))
}

/// Moves the thumb of `axis`, held `grab` from its start, to `pointer` (along the track from its
/// start).
fn drag_to(scroll: &ScrollState, axis: Axis, track: f32, grab: f32, pointer: f32) {
    let Some(t) = current_thumb(scroll, axis, track) else {
        return;
    };
    let (_, max) = scroll.extent(axis);
    let offset = offset_for_pointer(pointer, grab, track, t.len, max);
    scroll.set_position(axis, f64::from(-offset));
}

/// A scrollbar for the body, to be placed in its (relative) container: a track along an edge, a
/// thumb that follows the scroll position and can be dragged, and a click on the track that
/// jumps there. Same look and arithmetic as the commit graph's.
pub fn scrollbar(axis: Axis, scroll: Rc<ScrollState>) -> impl IntoElement {
    let measure = Rc::clone(&scroll);
    let (selector, track): (&'static str, gpui::Div) = match axis {
        Axis::Vertical => (
            "diff-scrollbar-vertical",
            div()
                .absolute()
                .top(px(TRACK_INSET))
                .bottom(px(TRACK_INSET))
                .right(px(TRACK_INSET))
                .w(px(TRACK_W)),
        ),
        Axis::Horizontal => (
            "diff-scrollbar-horizontal",
            div()
                .absolute()
                .left(px(TRACK_INSET))
                .right(px(TRACK_INSET + TRACK_W))
                .bottom(px(TRACK_INSET))
                .h(px(TRACK_W)),
        ),
    };
    let along = move |bounds: Bounds<Pixels>| match axis {
        Axis::Vertical => f32::from(bounds.size.height),
        Axis::Horizontal => f32::from(bounds.size.width),
    };
    track.debug_selector(move || selector.into()).child(
        canvas(
            move |bounds, window, _cx| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
                let thumb = current_thumb(&measure, axis, along(bounds));
                measure.thumbs[axis.index()].set(thumb.map(|t| (t.top, t.len)));
                (hitbox, thumb)
            },
            move |bounds, (hitbox, thumb), window, _cx| {
                let view = window.current_view();
                if let Some(t) = thumb {
                    let active = scroll.grab[axis.index()].get().is_some() || hitbox.is_hovered(window);
                    let tone: Hsla = if active {
                        theme::input_border().into()
                    } else {
                        theme::border().into()
                    };
                    let inset = (TRACK_W - THUMB_W) / 2.;
                    let rect = match axis {
                        Axis::Vertical => Bounds::new(
                            point(bounds.left() + px(inset), bounds.top() + px(t.top)),
                            size(px(THUMB_W), px(t.len)),
                        ),
                        Axis::Horizontal => Bounds::new(
                            point(bounds.left() + px(t.top), bounds.top() + px(inset)),
                            size(px(t.len), px(THUMB_W)),
                        ),
                    };
                    window.paint_quad(quad(
                        rect,
                        Corners::all(px(THUMB_W / 2.)),
                        tone,
                        0.,
                        gpui::transparent_black(),
                        BorderStyle::default(),
                    ));
                }
                let pointer_along = move |position: gpui::Point<Pixels>| match axis {
                    Axis::Vertical => f32::from(position.y - bounds.top()),
                    Axis::Horizontal => f32::from(position.x - bounds.left()),
                };
                let track_len = along(bounds);
                {
                    let scroll = Rc::clone(&scroll);
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble
                            || event.button != MouseButton::Left
                            || !hitbox.is_hovered(window)
                        {
                            return;
                        }
                        let Some(t) = current_thumb(&scroll, axis, track_len) else {
                            return;
                        };
                        let at = pointer_along(event.position);
                        let grab = if at >= t.top && at <= t.top + t.len {
                            at - t.top
                        } else {
                            // A click beside the thumb: the thumb jumps to centre on the pointer.
                            drag_to(&scroll, axis, track_len, t.len / 2., at);
                            t.len / 2.
                        };
                        scroll.grab[axis.index()].set(Some(grab));
                        cx.stop_propagation();
                        cx.notify(view);
                    });
                }
                {
                    let scroll = Rc::clone(&scroll);
                    // A drag listens in the capture phase only and stops the event there, so
                    // that nothing under the pointer reacts.
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let Some(grab) = scroll.grab[axis.index()].get() else {
                            return;
                        };
                        if event.pressed_button != Some(MouseButton::Left) {
                            scroll.grab[axis.index()].set(None);
                            return;
                        }
                        drag_to(&scroll, axis, track_len, grab, pointer_along(event.position));
                        cx.notify(view);
                    });
                }
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Capture
                        && scroll.grab[axis.index()].take().is_some()
                    {
                        cx.stop_propagation();
                        cx.notify(view);
                    }
                });
            },
        )
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured() -> ScrollState {
        let state = ScrollState::default();
        state.set_extent((800., 600.), 1000., 300.);
        state
    }

    #[test]
    fn the_position_stays_inside_the_content() {
        let state = measured();
        state.set_top(5000.);
        assert_eq!(state.top(), 1000.);
        state.set_top(-5.);
        assert_eq!(state.top(), 0.);
        state.set_left(400.);
        assert_eq!(state.left(), 300.);
    }

    #[test]
    fn scrolling_by_a_step_moves_and_says_whether_it_did() {
        let state = measured();
        assert!(state.scroll_by(0., 40.));
        assert_eq!(state.top(), 40.);
        assert!(state.scroll_by(25., 0.));
        assert_eq!(state.left(), 25.);
        state.set_top(1000.);
        assert!(!state.scroll_by(0., 40.), "already at the end");
    }

    #[test]
    fn a_smaller_extent_pulls_the_position_back() {
        let state = measured();
        state.set_top(900.);
        state.set_extent((800., 600.), 100., 0.);
        assert_eq!(state.top(), 100.);
        assert_eq!(state.left(), 0.);
    }

    #[test]
    fn before_the_first_frame_nothing_clamps_from_above() {
        let state = ScrollState::default();
        state.set_top(12_345.);
        assert_eq!(state.top(), 12_345.);
        state.set_top(-3.);
        assert_eq!(state.top(), 0.);
    }

    #[test]
    fn a_forced_position_waits_for_the_next_extent_to_be_held_inside() {
        let state = measured();
        state.force_top(5000.);
        assert_eq!(state.top(), 5000.);
        state.set_extent((800., 600.), 1000., 300.);
        assert_eq!(state.top(), 1000.);
    }

    #[test]
    fn a_position_that_is_not_a_number_is_the_start() {
        let state = measured();
        state.set_top(f64::NAN);
        assert_eq!(state.top(), 0.);
    }

    #[test]
    fn two_million_pixels_keep_their_pixels() {
        let state = ScrollState::default();
        state.set_extent((800., 600.), 2_000_000.5, 0.);
        state.set_top(1_999_999.25);
        assert_eq!(state.top(), 1_999_999.25);
    }
}
