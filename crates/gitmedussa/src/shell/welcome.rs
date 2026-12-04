//! The welcome screen: the product name and the button that opens the folder picker.

use crate::theme;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    div, px, App, ClickEvent, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};

/// The word-mark: "git" in the accent colour and "Medussa" in white, as the logo does.
fn name() -> impl IntoElement {
    let (git, medussa) = PRODUCT_NAME.split_at(3);
    div()
        .debug_selector(|| "product-name".into())
        .flex()
        .text_size(px(32.))
        .line_height(px(40.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().text_color(theme::accent()).child(git))
        .child(div().child(medussa))
}

/// The welcome screen. `on_open` runs when the button is clicked.
pub fn welcome(on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    div()
        .debug_selector(|| "welcome".into())
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .child(name())
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme::muted())
                .child("Open a folder that contains a Git repository."),
        )
        .child(
            div()
                .id("open-repository")
                .debug_selector(|| "open-repository".into())
                .mt(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .h(px(38.))
                .px(px(22.))
                .rounded(px(8.))
                .bg(theme::accent())
                .text_color(theme::on_accent())
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|style| style.bg(Hsla::from(theme::accent()).opacity(0.85)))
                .on_click(on_open)
                .child("Open repository"),
        )
}
