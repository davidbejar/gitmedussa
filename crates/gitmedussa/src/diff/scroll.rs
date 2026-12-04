//! The scroll position of the diff body and its scrollbars. The position is kept in `f64` pixels
//! (a 2 million pixel diff must not lose lines to `f32`), shared between the view, the painting
//! and the scrollbars through one [`ScrollState`].
//!
//! The arithmetic of the thumb is the commit graph's ([`crate::graph::scrollbar`]); this module
//! keeps the state and draws the same thumb on a track along either axis.

use std::cell::Cell;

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

    /// Scrolls to `top` pixels, inside the content.
    pub fn set_top(&self, top: f64) {
        self.top.set(self.clamp_top(top));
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
