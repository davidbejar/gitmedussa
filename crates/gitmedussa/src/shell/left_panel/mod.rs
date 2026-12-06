//! The left panel: the filter box and the four reference sections of the mockup, empty. They are
//! filled in iteration 3.

mod backend;
mod edit;
mod icons;
mod input;
mod view;

pub use backend::{PanelBackend, RealBackend, TrackingSink};
pub use input::{bind_filter_keys, FilterChanged, FilterInput, FilterReleased};
pub use view::{PanelEvent, PanelView};

use super::{count_chip, dimmed};
use crate::theme;
use gpui::{div, px, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels, Styled};

/// The mockup's section titles, in order.
const SECTIONS: [&str; 4] = ["LOCAL", "REMOTE", "STASHES", "TAGS"];

fn section(title: &'static str) -> impl IntoElement {
    dimmed(
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .flex_none()
            .h(px(32.))
            .pl(px(8.))
            .pr(px(10.))
            .border_t_1()
            .border_color(theme::separator())
            .child(
                div()
                    .w(px(12.))
                    .flex_none()
                    .text_color(theme::muted())
                    .child("\u{203a}"),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(count_chip("0")),
    )
}

/// The left panel, `width` wide.
pub fn left_panel(width: Pixels) -> impl IntoElement {
    div()
        .debug_selector(|| "left-panel".into())
        .flex()
        .flex_col()
        .flex_none()
        .min_h_0()
        .w(width)
        .bg(theme::left_panel())
        .border_r_1()
        .border_color(theme::border())
        .child(
            div()
                .flex_none()
                .px(px(10.))
                .pt(px(10.))
                .pb(px(8.))
                .child(dimmed(
                    div()
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(theme::border())
                        .bg(theme::background())
                        .text_size(px(12.5))
                        .text_color(theme::muted())
                        .child("Filter"),
                )),
        )
        .children(SECTIONS.map(section))
}
