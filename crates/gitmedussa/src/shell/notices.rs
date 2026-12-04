//! The message area (an error in place of the centre content) and the commit-graph hint.

use super::copy_button::copy_button;
use super::messages::{error_text, COMMIT_GRAPH_COMMAND, COMMIT_GRAPH_HINT};
use crate::theme;
use gitmedussa_core::Error;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};

/// The monospace family of the system, for commands.
#[cfg(target_os = "macos")]
const MONO: &str = "Menlo";
/// The monospace family of the system, for commands.
#[cfg(not(target_os = "macos"))]
const MONO: &str = "Consolas";

/// The message area for `error`. `on_open_another` runs when "Open another folder" is clicked.
pub fn error_view(
    error: &Error,
    on_open_another: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let text = error_text(error);
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.))
        .child(
            div()
                .debug_selector(|| "error-message".into())
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.))
                .max_w(px(520.))
                .p(px(24.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme::border())
                .bg(theme::left_panel())
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text.heading),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(theme::muted())
                        .child(text.body),
                )
                .child(
                    div()
                        .id("open-another-folder")
                        .debug_selector(|| "open-another-folder".into())
                        .mt(px(6.))
                        .flex()
                        .items_center()
                        .h(px(34.))
                        .px(px(14.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(theme::accent())
                        .text_color(theme::accent())
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::chip()))
                        .on_click(on_open_another)
                        .child("Open another folder"),
                ),
        )
}

/// The commit-graph hint: a strip above the centre. The command is shown to be typed or copied
/// by hand; nothing in the application runs it. `on_dismiss` runs when the strip is closed.
pub fn commit_graph_hint(
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .debug_selector(|| "commit-graph-hint".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(8.))
        .bg(theme::toolbar())
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.5))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(theme::muted())
                .child(COMMIT_GRAPH_HINT),
        )
        .child(
            div()
                .flex_none()
                .px(px(8.))
                .py(px(3.))
                .rounded(px(5.))
                .border_1()
                .border_color(theme::border())
                .bg(theme::background())
                .font_family(MONO)
                .text_size(px(12.))
                .child(COMMIT_GRAPH_COMMAND),
        )
        .child(copy_button("commit-graph-hint-copy", COMMIT_GRAPH_COMMAND))
        .child(
            div()
                .id("commit-graph-hint-dismiss")
                .debug_selector(|| "commit-graph-hint-dismiss".into())
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .w(px(24.))
                .h(px(24.))
                .rounded(px(6.))
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|style| style.bg(theme::chip()))
                .on_click(on_dismiss)
                .child("\u{d7}"),
        )
}
