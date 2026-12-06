//! The window shell: the parts of the Main window, built as element functions that the root view
//! ([`crate::MainView`]) calls. Nothing here loads anything, reads a file or shapes text ahead of
//! the draw: every function only builds elements from values it is given.
//!
//! Every part of the Main mockup is drawn. A part that does not work yet is drawn dimmed, has no
//! hover effect, no cursor change and no click handler (see [`dimmed`]).

pub mod commit_details;
pub mod copy_button;
pub mod left_panel;
pub mod messages;
pub mod notices;
pub mod panels;
pub mod right_panel;
pub mod status_bar;
pub mod tab_bar;
pub mod toolbar;
pub mod uncommitted;
pub mod welcome;

use crate::theme;
use gpui::{div, px, FontWeight, IntoElement, ParentElement, SharedString, Styled};

/// Marks an element as not working yet: dimmed, and nothing else. A disabled control is built
/// without `.id(..)`, `.on_click(..)`, `.hover(..)` or a cursor, so it cannot react.
pub(crate) fn dimmed<E: Styled>(element: E) -> E {
    element.opacity(theme::DISABLED_OPACITY)
}

/// A small rounded count badge, such as the mockup's section counts.
pub(crate) fn count_chip(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .min_w(px(22.))
        .h(px(18.))
        .px(px(6.))
        .rounded(px(9.))
        .bg(theme::chip())
        .text_color(theme::text())
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// A one-pixel vertical rule between toolbar groups.
pub(crate) fn rule() -> impl IntoElement {
    div().w(px(1.)).h(px(26.)).mx(px(6.)).bg(theme::border())
}
