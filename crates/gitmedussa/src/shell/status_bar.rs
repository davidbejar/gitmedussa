//! The status bar: the repository, the branch, the commit count and the zoom.

use super::dimmed;
use super::left_panel::icons::{icon, Icon};
use crate::theme;
use gpui::{
    div, px, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The commit count as the status bar says it.
///
/// - no repository open: "No repository open";
/// - `loading` and nothing loaded yet: "Loading commits…";
/// - `loading` with `count` loaded so far: "N commits loaded…";
/// - not loading (finished, or stopped by an error): "N commits loaded" ("1 commit loaded").
pub fn status_text(repository_open: bool, count: usize, loading: bool) -> String {
    match (repository_open, count, loading) {
        (false, ..) => "No repository open".to_string(),
        (true, 0, true) => "Loading commits\u{2026}".to_string(),
        (true, 1, false) => "1 commit loaded".to_string(),
        (true, n, false) => format!("{n} commits loaded"),
        (true, 1, true) => "1 commit loaded\u{2026}".to_string(),
        (true, n, true) => format!("{n} commits loaded\u{2026}"),
    }
}

/// The note of the partial graph: a small text in the status bar that, when clicked, goes back to
/// the error page (where the load can be tried again).
pub fn incomplete_note(
    note: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id("status-incomplete")
        .debug_selector(|| "status-incomplete".into())
        .flex_none()
        .text_color(theme::modified())
        .cursor_pointer()
        .hover(|style| style.underline())
        .on_click(on_click)
        .child(note)
        .into_any_element()
}

/// The status bar. `repository` is the folder (or "No repository"), `branch` is what it is on,
/// and `status` is the commit text.
///
/// `note` is a lasting note after them, such as a refresh that was stopped. `incomplete` is the
/// note of the partial graph (see [`incomplete_note`]). `hidden` says how many branches the graph
/// hides, while some are.
pub fn status_bar(
    repository: SharedString,
    branch: SharedString,
    status: SharedString,
    note: Option<SharedString>,
    hidden: Option<SharedString>,
    incomplete: Option<AnyElement>,
) -> impl IntoElement {
    div()
        .debug_selector(|| "status-bar".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .h(px(26.))
        .px(px(12.))
        .overflow_hidden()
        .whitespace_nowrap()
        .bg(theme::background())
        .border_t_1()
        .border_color(theme::border())
        .text_color(theme::muted())
        .text_size(px(11.5))
        .child(div().min_w_0().truncate().child(repository))
        .child(dimmed(
            div()
                .debug_selector(|| "status-branch".into())
                .flex_none()
                .child(branch),
        ))
        .child(
            div()
                .debug_selector(|| "status-commits".into())
                .flex_none()
                .child(status),
        )
        .children(note.map(|note| {
            // The inner selector names the text, so that a test can read what is drawn.
            let text = note.clone();
            div()
                .debug_selector(|| "status-note".into())
                .flex_none()
                .text_color(theme::modified())
                .child(
                    div()
                        .debug_selector(move || format!("status-note-text:{text}"))
                        .child(note),
                )
        }))
        .children(hidden.map(|text| {
            // The note is in the text colour: hiding is a choice, not a warning.
            let said = text.clone();
            div()
                .debug_selector(|| "status-hidden".into())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .debug_selector(|| "status-hidden-icon".into())
                        .flex_none()
                        .child(icon(Icon::EyeClosed, 14., 1.8, theme::text())),
                )
                .child(
                    div()
                        .debug_selector(move || format!("status-hidden-text:{said}"))
                        .child(text),
                )
        }))
        .children(incomplete)
        .child(div().flex_1())
        .child(dimmed(
            div().flex_none().px(px(6.)).rounded(px(4.)).child("100%"),
        ))
}
