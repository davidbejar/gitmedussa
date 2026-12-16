//! The window shell: the parts of the Main window, built as element functions that the root view
//! ([`crate::MainView`]) calls. Nothing here loads anything, reads a file or shapes text ahead of
//! the draw: every function only builds elements from values it is given.
//!
//! Every part of the Main mockup is drawn. A part that does not work yet is drawn dimmed, has no
//! hover effect, no cursor change and no click handler (see [`dimmed`]).

pub mod branch_visibility;
pub mod collapse;
pub mod commit_details;
pub mod copy_button;
pub mod divider;
pub mod file_list;
pub mod file_menu;
pub mod git_prompt;
pub mod history_icon;
pub mod left_panel;
pub mod messages;
pub mod notices;
pub mod panel_strip;
pub mod panels;
pub mod right_panel;
pub mod search_box;
pub mod stash_details;
pub mod status_bar;
pub mod status_note;
pub mod tab_bar;
pub mod text_input;
pub mod toolbar;
pub mod uncommitted;
pub mod welcome;

use crate::theme;
use gpui::{div, px, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled};

/// Marks an element as not working yet: dimmed, and nothing else. A disabled control is built
/// without `.id(..)`, `.on_click(..)`, `.hover(..)` or a cursor, so it cannot react.
pub(crate) fn dimmed<E: Styled>(element: E) -> E {
    element.opacity(theme::DISABLED_OPACITY)
}

/// A small rounded count badge, 20 wide at least, as in the mockup's right panel.
pub(crate) fn count_chip(text: impl Into<SharedString>) -> Div {
    chip(text.into(), 20., FontWeight::NORMAL)
}

/// The count badge of the left panel's sections: 22 wide at least, semibold, as in the mockup.
pub(crate) fn section_count_chip(text: impl Into<SharedString>) -> Div {
    chip(text.into(), 22., FontWeight::SEMIBOLD)
}

fn chip(text: SharedString, min_width: f32, weight: FontWeight) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .min_w(px(min_width))
        .h(px(18.))
        .px(px(6.))
        .rounded(px(9.))
        .bg(theme::chip())
        .text_color(theme::text())
        .text_size(px(11.))
        .font_weight(weight)
        .child(text)
}

/// A one-pixel vertical rule between toolbar groups.
pub(crate) fn rule() -> impl IntoElement {
    div().w(px(1.)).h(px(26.)).mx(px(6.)).bg(theme::border())
}
