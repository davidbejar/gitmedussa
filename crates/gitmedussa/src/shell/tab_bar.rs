//! The tab bar: one tab, titled with the folder name.

use crate::theme;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use std::path::Path;

/// The tab bar of the mockup, with one tab titled `title`. `on_close` runs when the tab's close
/// button is clicked; with no repository (`closable` false) that button is drawn dimmed and does
/// nothing. `on_new` runs when the "+" button is clicked.
pub fn tab_bar(
    title: SharedString,
    closable: bool,
    on_new: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let close = div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .w(px(22.))
        .h(px(22.))
        .mx(px(8.))
        .rounded(px(6.))
        .text_color(theme::muted())
        .child("\u{d7}");
    div()
        .debug_selector(|| "tab-bar".into())
        .flex()
        .flex_none()
        .items_end()
        .gap(px(2.))
        .h(px(40.))
        .px(px(8.))
        .bg(theme::background())
        .child(
            div()
                .flex()
                .items_center()
                .flex_none()
                .max_w(px(280.))
                .h(px(34.))
                .rounded_t(px(8.))
                .bg(theme::toolbar())
                .border_t_1()
                .border_color(theme::border())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .pl(px(14.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(if closable {
                    close
                        .id("tab-close")
                        .debug_selector(|| "tab-close".into())
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::chip()).text_color(theme::text()))
                        .on_click(on_close)
                        .into_any_element()
                } else {
                    super::dimmed(close)
                        .debug_selector(|| "tab-close".into())
                        .into_any_element()
                }),
        )
        .child(
            div()
                .id("tab-new")
                .debug_selector(|| "tab-new".into())
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .w(px(28.))
                .h(px(28.))
                .mb(px(3.))
                .ml(px(4.))
                .rounded(px(7.))
                .text_color(theme::muted())
                .text_size(px(16.))
                .cursor_pointer()
                .hover(|style| style.bg(theme::chip()).text_color(theme::text()))
                .on_click(on_new)
                .child("+"),
        )
}

/// The title of the tab for the repository folder `path`: the last part of the path. A path with
/// no last part (a drive or filesystem root, `.` or `..`) is shown whole.
pub fn folder_title(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_title_is_the_folder_name() {
        let path = PathBuf::from("projects").join("notes");
        assert_eq!(folder_title(&path), "notes");
    }

    #[test]
    fn a_trailing_separator_does_not_change_the_title() {
        let path = PathBuf::from("projects").join("notes").join("");
        assert_eq!(folder_title(&path), "notes");
    }

    #[test]
    fn a_path_without_a_last_part_is_shown_whole() {
        let root = Path::new(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(folder_title(root), std::path::MAIN_SEPARATOR_STR);
        assert_eq!(folder_title(Path::new(".")), ".");
        assert_eq!(folder_title(Path::new("..")), "..");
    }

    #[test]
    fn a_name_with_spaces_and_dots_is_kept() {
        assert_eq!(folder_title(Path::new("my repo.v2")), "my repo.v2");
    }
}
