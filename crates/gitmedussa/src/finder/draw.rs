//! The finder's parts as element functions: a key chip, a group title, a result row, the empty
//! state. They only build elements from values they are given. The pixels they paint are not
//! observable on the test platform (the standing exception for painting); their sizes and the
//! clicks on them are.

use super::model::{GROUP_GAP, HEADER_H, ROW_H};
use super::source::Entry;
use crate::shell::left_panel::icons::icon;
use crate::theme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, px, ClickEvent, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledText, Window,
};
use std::ops::Range;

/// A key chip: `Ctrl`, `Enter`, `⌘`.
pub(super) fn kbd(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .min_w(px(20.))
        .h(px(20.))
        .px(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(theme::input_border())
        .bg(theme::left_panel())
        .text_color(theme::body())
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// A group's title line with its count.
pub(super) fn header(title: &'static str, count: usize) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(HEADER_H))
        .flex_none()
        .px(px(10.))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(title),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(20.))
                .h(px(16.))
                .px(px(5.))
                .rounded(px(8.))
                .bg(theme::chip())
                .text_color(theme::body())
                .text_size(px(10.5))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(count.to_string()),
        )
}

/// A result row: icon box, label with the matched characters emphasised, description and key
/// chips. `on_click` is `None` for a disabled entry, which is dimmed and reacts to nothing.
#[allow(clippy::too_many_arguments)]
pub(super) fn row(
    index: usize,
    entry: &Entry,
    ranges: &[Range<usize>],
    selected: bool,
    last: bool,
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static>,
) -> impl IntoElement {
    let enabled = on_click.is_some();
    let emphasis = HighlightStyle {
        color: Some(theme::accent().into()),
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let label = StyledText::new(entry.label.clone())
        .with_highlights(ranges.iter().map(|range| (range.clone(), emphasis)));
    let glyph = entry.icon.map(|entry_icon| {
        icon(entry_icon.icon, 16., 1.8, entry_icon.color)
    });
    let border = if selected {
        theme::with_alpha(theme::accent(), 0.45)
    } else {
        theme::border()
    };
    let content = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .size_full()
        .when(!enabled, |content| content.opacity(theme::DISABLED_OPACITY))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .size(px(30.))
                .rounded(px(7.))
                .bg(theme::left_panel())
                .border_1()
                .border_color(border)
                .children(glyph),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(1.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(theme::text())
                        .child(label),
                )
                .children(entry.description.clone().map(|description| {
                    div()
                        .truncate()
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(if selected {
                            theme::body()
                        } else {
                            theme::muted()
                        })
                        .child(description)
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_none()
                .gap(px(3.))
                .children(entry.keys.iter().cloned().map(kbd)),
        );
    div()
        .flex_none()
        .h(px(if last { ROW_H + GROUP_GAP } else { ROW_H }))
        .child(
            div()
                .id(("finder-row", index))
                .debug_selector(move || format!("finder-row-{index}"))
                .h(px(ROW_H))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .when(selected, |row| {
                    row.bg(theme::with_alpha(theme::accent(), 0.16))
                })
                .when(!selected && enabled, |row| {
                    row.hover(|style| {
                        style.bg(theme::with_alpha(gpui::rgb(0xffffff), 0.04))
                    })
                })
                .when_some(on_click, |row, handler| {
                    row.cursor_pointer().on_click(handler)
                })
                .child(content),
        )
}

/// What the list says when it has no rows.
pub(super) fn empty(title: String, hint: &'static str) -> impl IntoElement {
    div()
        .id("finder-empty")
        .debug_selector(|| "finder-empty".into())
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .pt(px(28.))
        .px(px(16.))
        .pb(px(30.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(title),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(hint),
        )
}
