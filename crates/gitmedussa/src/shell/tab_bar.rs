//! The tab bar of the mockup: one tab for each open repository, the one shown marked, a close
//! button on each, and the "+" after the last.
//!
//! Tabs are as wide as their title up to a limit and shrink to a minimum, cutting the title with
//! an ellipsis; when even the minimum widths do not fit, the strip of tabs scrolls sideways, and
//! the window scrolls the tab it selects into view, so the tab shown is never hidden. The strip
//! does not draw a scroll bar (the mockup has none): the mouse wheel or a trackpad scrolls it.

use crate::shell::commit_details::tooltip::text_tip;
use crate::theme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, px, AnyElement, App, ClickEvent, FontWeight, InteractiveElement, IntoElement,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window,
};
use std::path::Path;
use std::rc::Rc;

/// The narrowest a tab is drawn before the strip scrolls.
pub const TAB_MIN_W: f32 = 100.;
/// The widest a tab is drawn: a longer title is cut with an ellipsis.
pub const TAB_MAX_W: f32 = 240.;

/// What the bar draws of one tab.
pub struct TabView {
    /// The folder name.
    pub title: SharedString,
    /// The whole path, in the tooltip.
    pub path: SharedString,
    /// This is the tab shown.
    pub active: bool,
}

/// The tab number `index` (the debug selector is `tab-<index>`, its close button
/// `tab-close-<index>`). Clicking the title runs `on_select`; the close button, and a middle
/// click on the tab, run `on_close`. With no repository (`closable` false: the welcome tab) the
/// close button is drawn dimmed and does nothing.
///
/// Not covered by a test of its own beyond what the window's tests read back (bounds and
/// clicks): the look is the mockup's, seen by the maintainer.
pub fn tab(
    index: usize,
    view: TabView,
    closable: bool,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_close = Rc::new(on_close);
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
    let close = if closable {
        let on_close = Rc::clone(&on_close);
        close
            .id(("tab-close", index))
            .debug_selector(move || format!("tab-close-{index}"))
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()).text_color(theme::text()))
            .on_click(move |event, window, cx| on_close(event, window, cx))
            .into_any_element()
    } else {
        super::dimmed(close)
            .debug_selector(move || format!("tab-close-{index}"))
            .into_any_element()
    };
    let (colour, weight) = if view.active {
        (theme::text(), FontWeight::SEMIBOLD)
    } else {
        (theme::muted(), FontWeight::MEDIUM)
    };
    let title = div()
        .id(("tab-select", index))
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .h(px(34.))
        .pl(px(14.))
        .pr(px(4.))
        .text_size(px(13.))
        .font_weight(weight)
        .text_color(colour)
        .cursor_pointer()
        .on_click(on_select)
        .on_aux_click(move |event, window, cx| {
            if event.is_middle_click() && closable {
                on_close(event, window, cx);
            }
        })
        .tooltip(text_tip(view.path))
        .child(div().min_w_0().truncate().child(view.title));
    div()
        .debug_selector(move || format!("tab-{index}"))
        .flex()
        .items_center()
        .flex_shrink(1.)
        .min_w(px(TAB_MIN_W))
        .max_w(px(TAB_MAX_W))
        .h(px(34.))
        .rounded_t(px(8.))
        .when(view.active, |tab| {
            tab.bg(theme::toolbar())
                .border_t_1()
                .border_color(theme::border())
        })
        .child(title)
        .child(close)
        .into_any_element()
}

/// The tab bar of the mockup around `tabs` (made with [`tab`]), with the "+" button after the
/// last. `scroll` is the strip's scroll state, kept by the window so that it can scroll a tab
/// into view. `on_new` runs when the "+" is clicked.
pub fn tab_bar(
    tabs: Vec<AnyElement>,
    scroll: &ScrollHandle,
    on_new: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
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
                .id("tab-strip")
                .flex()
                .items_end()
                .gap(px(2.))
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(scroll)
                .children(tabs),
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
