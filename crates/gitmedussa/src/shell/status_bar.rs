//! The status bar: the repository, the branch, the commit count and the zoom.

use super::dimmed;
use crate::theme;
use gpui::{div, px, InteractiveElement, IntoElement, ParentElement, SharedString, Styled};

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

/// The status bar. `repository` is the folder (or "No repository"), `branch` what it is on,
/// `status` the commit text, and `note` a lasting note after it (a refresh that was stopped).
pub fn status_bar(
    repository: SharedString,
    branch: SharedString,
    status: SharedString,
    note: Option<SharedString>,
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
            div()
                .debug_selector(|| "status-note".into())
                .flex_none()
                .text_color(theme::modified())
                .child(note)
        }))
        .child(div().flex_1())
        .child(dimmed(
            div().flex_none().px(px(6.)).rounded(px(4.)).child("100%"),
        ))
}
