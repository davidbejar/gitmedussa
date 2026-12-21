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

/// The commit count while branches are hidden: "X of N commits loaded" (`shown` of `count`
/// loaded), with the ellipsis while `loading`. The grammar follows `count` ("0 of 1 commit
/// loaded"). Nothing loaded yet says "Loading commits…", as without hiding.
pub fn hidden_status_text(count: usize, shown: usize, loading: bool) -> String {
    if count == 0 && loading {
        return "Loading commits\u{2026}".to_string();
    }
    let noun = if count == 1 { "commit" } else { "commits" };
    let dots = if loading { "\u{2026}" } else { "" };
    format!("{shown} of {count} {noun} loaded{dots}")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_nothing_hidden_the_text_is_what_it_was() {
        assert_eq!(status_text(true, 0, true), "Loading commits\u{2026}");
        assert_eq!(status_text(true, 1, false), "1 commit loaded");
        assert_eq!(status_text(true, 1200, false), "1200 commits loaded");
        assert_eq!(status_text(true, 7, true), "7 commits loaded\u{2026}");
        assert_eq!(status_text(false, 0, false), "No repository open");
    }

    #[test]
    fn while_something_is_hidden_the_text_says_shown_of_loaded() {
        assert_eq!(
            hidden_status_text(100_000, 1_240, false),
            "1240 of 100000 commits loaded"
        );
        assert_eq!(
            hidden_status_text(500, 40, true),
            "40 of 500 commits loaded\u{2026}"
        );
    }

    #[test]
    fn the_grammar_follows_the_loaded_count() {
        assert_eq!(hidden_status_text(5, 0, false), "0 of 5 commits loaded");
        assert_eq!(hidden_status_text(1, 0, false), "0 of 1 commit loaded");
        assert_eq!(
            hidden_status_text(1, 1, true),
            "1 of 1 commit loaded\u{2026}"
        );
    }

    #[test]
    fn nothing_loaded_yet_says_loading_even_while_hidden() {
        assert_eq!(hidden_status_text(0, 0, true), "Loading commits\u{2026}");
    }
}
