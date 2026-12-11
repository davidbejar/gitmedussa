//! The message area (an error in place of the centre content) and the commit-graph hint.

use super::copy_button::copy_button;
use super::messages::{
    error_text, COMMIT_GRAPH_COMMAND, COMMIT_GRAPH_HINT, RETRY, SHOW_ROWS_LOADED,
};
use crate::theme;
use gitmedussa_core::Error;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The monospace family of the system, for commands.
#[cfg(target_os = "macos")]
const MONO: &str = "Menlo";
/// The monospace family of the system, for commands.
#[cfg(not(target_os = "macos"))]
const MONO: &str = "Consolas";

/// What a click on a button of the message area does.
pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The message area for `error`. `on_retry` runs when "Retry" is clicked, `on_show_rows` when
/// "Show the rows loaded" is (the button is drawn only when it is given), and `on_open_another`
/// when "Open another folder" is.
pub fn error_view(
    error: &Error,
    on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_show_rows: Option<ClickHandler>,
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
                        .mt(px(6.))
                        .flex()
                        .flex_wrap()
                        .gap(px(10.))
                        .child(page_button("retry-load", RETRY, on_retry))
                        .children(on_show_rows.map(|on_show_rows| {
                            page_button("show-rows-loaded", SHOW_ROWS_LOADED, on_show_rows)
                        }))
                        .child(page_button(
                            "open-another-folder",
                            "Open another folder",
                            on_open_another,
                        )),
                ),
        )
}

/// One button of the message area.
fn page_button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(|| id.into())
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
        .on_click(on_click)
        .child(label)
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

/// The settings notice: a strip above the centre, with a plain sentence and a close button. It
/// does not block anything, and it is drawn with or without a repository. `on_dismiss` runs when
/// the strip is closed. Pixel painting: no test looks at its colours or its size.
pub fn settings_notice(
    text: impl Into<SharedString>,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .debug_selector(|| "settings-notice".into())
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
                .child(text.into()),
        )
        .child(
            div()
                .id("settings-notice-dismiss")
                .debug_selector(|| "settings-notice-dismiss".into())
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
