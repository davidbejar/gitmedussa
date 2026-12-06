//! The filter box: a single-line text input (GPUI has none). Stub.

use gpui::{div, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window};

/// Emitted when the text of the box changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterChanged;

/// Emitted when Escape is pressed with nothing left to clear: the keyboard goes back to the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterReleased;

/// The input.
pub struct FilterInput {
    focus: FocusHandle,
}

impl EventEmitter<FilterChanged> for FilterInput {}
impl EventEmitter<FilterReleased> for FilterInput {}

impl Focusable for FilterInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Binds the keys of the filter box. Call once at start-up (and in tests).
pub fn bind_filter_keys(_cx: &mut App) {}

impl FilterInput {
    /// An empty box.
    pub fn new(cx: &mut Context<Self>) -> FilterInput {
        FilterInput {
            focus: cx.focus_handle(),
        }
    }

    /// The text.
    pub fn text(&self) -> &str {
        ""
    }

    /// Empties the box.
    pub fn clear(&mut self, _cx: &mut Context<Self>) {}
}

impl Render for FilterInput {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
