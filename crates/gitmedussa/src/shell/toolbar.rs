//! The toolbar: the branch switcher, the seven tool buttons, the search box and settings. All of
//! it is drawn dimmed in iteration 1.

use super::text_input::TextInput;
use super::{dimmed, rule};
use crate::theme;
use gpui::{
    div, px, App, ClickEvent, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};

/// What the toolbar draws of the commit search.
pub(crate) enum SearchView {
    /// No repository to search: the box is a dimmed label that takes nothing.
    Off,
    /// The live box, and the count beside it when there is something to say.
    On {
        input: Entity<TextInput>,
        count: Option<SharedString>,
    },
}

/// The search box of the toolbar: the mockup's 240 px box with its icon, and the count in small
/// muted text to its left.
fn search_box(search: SearchView) -> gpui::AnyElement {
    match search {
        SearchView::Off => dimmed(
            div()
                .debug_selector(|| "toolbar-search".into())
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
        )
        .into_any_element(),
        SearchView::On { input, count } => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .children(count.map(|count| {
                div()
                    .debug_selector(|| "toolbar-search-count".into())
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(px(11.5))
                    .text_color(theme::muted())
                    .child(count)
            }))
            .child(
                div()
                    .debug_selector(|| "toolbar-search".into())
                    .w(px(240.))
                    .min_w_0()
                    .h(px(32.))
                    .child(input),
            )
            .into_any_element(),
    }
}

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

/// The Refresh button, left of the search box (the mockup draws none; the roadmap asks for one).
/// With `on_click` it works; without (no repository to refresh) it is drawn dimmed and does
/// nothing.
fn refresh_button(
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> impl IntoElement {
    let button = div()
        .debug_selector(|| "toolbar-refresh".into())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .flex_none()
        .gap(px(3.))
        .w(px(54.))
        .h(px(46.))
        .rounded(px(8.))
        .child(
            div()
                .text_size(px(17.))
                .line_height(px(18.))
                .child("\u{21bb}"),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme::muted())
                .child("Refresh"),
        );
    match on_click {
        Some(on_click) => button
            .id("toolbar-refresh")
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .on_click(on_click)
            .into_any_element(),
        None => dimmed(button).into_any_element(),
    }
}

/// The toolbar. `repository` is the name shown over the branch switcher, `branch` the branch.
/// `on_refresh` is what the Refresh button does; `None` while nothing can be refreshed.
pub(crate) fn toolbar(
    repository: SharedString,
    branch: SharedString,
    on_refresh: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    search: SearchView,
) -> impl IntoElement {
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
                .child(refresh_button(on_refresh))
                .child(search_box(search))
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
