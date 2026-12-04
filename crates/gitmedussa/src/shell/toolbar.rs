//! The toolbar: the branch switcher, the seven tool buttons, the search box and settings. All of
//! it is drawn dimmed in iteration 1.

use super::{dimmed, rule};
use crate::theme;
use gpui::{
    div, px, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
};

/// One tool button of the mockup: a glyph over a label. Plain text glyphs stand in for the icons
/// of the mockup (no icon set is embedded yet).
fn tool_button(
    selector: &'static str,
    glyph: &'static str,
    label: &'static str,
    width: f32,
) -> impl IntoElement {
    dimmed(
        div()
            .debug_selector(move || selector.into())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .flex_none()
            .gap(px(3.))
            .w(px(width))
            .h(px(46.))
            .rounded(px(8.))
            .child(div().text_size(px(17.)).line_height(px(18.)).child(glyph))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::muted())
                    .child(label),
            ),
    )
}

/// The toolbar. `repository` is the name shown over the branch switcher, `branch` the branch.
pub fn toolbar(repository: SharedString, branch: SharedString) -> impl IntoElement {
    div()
        .debug_selector(|| "toolbar".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .min_h(px(60.))
        .px(px(12.))
        .py(px(6.))
        .bg(theme::toolbar())
        .border_b_1()
        .border_color(theme::border())
        .child(
            // The branch switcher.
            div().flex().flex_1().items_center().min_w_0().child(dimmed(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(44.))
                    .px(px(10.))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_none()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(7.))
                            .bg(theme::chip())
                            .text_color(theme::accent())
                            .child("+"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(theme::muted())
                                    .child(repository),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "toolbar-branch-name".into())
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(branch),
                            ),
                    ),
            )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(tool_button("toolbar-undo", "\u{2190}", "Undo", 54.))
                .child(tool_button("toolbar-redo", "\u{2192}", "Redo", 54.))
                .child(rule())
                .child(tool_button("toolbar-pull", "\u{2193}", "Pull", 54.))
                .child(tool_button("toolbar-push", "\u{2191}", "Push", 54.))
                .child(rule())
                .child(tool_button("toolbar-branch", "+", "Branch", 54.))
                .child(tool_button("toolbar-stash", "\u{2039}", "Stash", 54.))
                .child(tool_button("toolbar-pop", "\u{203a}", "Pop", 54.)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .min_w_0()
                .child(dimmed(
                    div()
                        .flex()
                        .items_center()
                        .w(px(240.))
                        .min_w_0()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme::border())
                        .bg(theme::background())
                        .text_color(theme::muted())
                        .child("Search commits"),
                ))
                .child(dimmed(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(8.))
                        .child("\u{2026}"),
                )),
        )
}
