//! The items of the list as elements, and the strings of the rows in view.
//!
//! Rows never change, so the text of a row (subject, second line, short id, initials) is built
//! once and kept for a few hundred rows, as the graph does ([`crate::graph`]): drawing a frame
//! again builds no `String` for a row that was drawn before.

use super::chunk::Row;
use super::text::{lossy, row_meta};
use super::view::HistoryView;
use crate::diff::status_colour;
use crate::graph::text::{author_label, avatar_color, initials};
use crate::history::diff_pane::change_status;
use crate::theme;
use gitmedussa_core::ObjectId;
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, Hsla, SharedString};
use std::collections::HashMap;
use std::rc::Rc;

/// The height of every item of the list, in logical pixels (the mockup's rows are 54).
pub const ROW_H: f32 = 54.;

/// The most rows whose text is kept.
const KEPT_ROWS: usize = 512;

/// The text of one row.
#[derive(Debug)]
pub struct RowText {
    /// The first line of the message.
    pub subject: SharedString,
    /// The day, the author and what the commit did to the file.
    pub meta: SharedString,
    /// The first seven hexadecimal digits of the id.
    pub short: SharedString,
    /// The author's initials, for the avatar.
    pub initials: SharedString,
    /// The author's avatar colour, `0xRRGGBB`.
    pub avatar: u32,
    /// The ring round the avatar: the colour of what the commit did.
    pub ring: gpui::Rgba,
}

/// The text of the rows that were in view lately.
#[derive(Default)]
pub struct TextCache {
    rows: HashMap<ObjectId, Rc<RowText>>,
}

impl TextCache {
    /// The text of `row`; built on first use. `current` is the file's name at the commit the
    /// screen started from.
    pub fn get(&mut self, row: &Row<'_>, current: &[u8]) -> Rc<RowText> {
        if let Some(text) = self.rows.get(&row.id()) {
            return Rc::clone(text);
        }
        if self.rows.len() >= KEPT_ROWS {
            self.rows.clear();
        }
        let author = lossy(row.author());
        let name = author_label(&author, "");
        let text = Rc::new(RowText {
            subject: lossy(row.subject()).into_owned().into(),
            meta: row_meta(row, current).into(),
            short: row.id().short_hex(7).to_string().into(),
            initials: initials(name).into(),
            avatar: avatar_color(name),
            ring: status_colour(change_status(row.status())),
        });
        self.rows.insert(row.id(), Rc::clone(&text));
        text
    }

    /// How many rows are kept.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// True when no row is kept.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

fn mono() -> &'static str {
    theme::MONO
}

/// One commit row. `ix` is the item's index in the list.
pub fn commit_row(
    ix: usize,
    id: ObjectId,
    text: &RowText,
    selected: bool,
    cx: &mut Context<HistoryView>,
) -> AnyElement {
    let muted = if selected {
        Hsla::from(theme::body())
    } else {
        Hsla::from(theme::muted())
    };
    div()
        .id(("history-row", ix))
        .debug_selector(move || format!("history-row-{id}"))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .w_full()
        .h(px(ROW_H))
        .px(px(12.))
        .cursor_pointer()
        .bg(if selected {
            Hsla::from(theme::with_alpha(theme::accent(), 0.17))
        } else {
            gpui::transparent_black()
        })
        .hover(|style| style.bg(gpui::white().opacity(0.035)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.select_commit(id, window, cx);
        }))
        .child(
            // The avatar inside its ring, 28 px as in the mockup.
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded_full()
                .border_2()
                .border_color(text.ring)
                .bg(theme::centre())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(21.))
                        .rounded_full()
                        .bg(gpui::rgb(text.avatar))
                        .text_color(gpui::white())
                        .text_size(px(9.))
                        .font_weight(FontWeight::BOLD)
                        .child(text.initials.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text.subject.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(text.meta.clone()),
                ),
        )
        .child(
            div()
                .flex_none()
                .self_start()
                .mt(px(9.))
                .font_family(mono())
                .text_size(px(11.5))
                .text_color(muted)
                .child(text.short.clone()),
        )
        .into_any_element()
}

/// The second line of the extra row: what it is. The screen holds no counts of the file's staged
/// and unstaged lines, and the row costs no `git` run, so it says only where the changes are.
pub const EXTRA_DETAIL: &str = "On disk \u{b7} not committed";

/// The extra row above everything (package 4's "Uncommitted changes"), in the form of a commit
/// row: the same height and columns, a marker where the avatar is, the title, a detail line, and
/// no hash.
pub fn extra_row(
    ix: usize,
    label: SharedString,
    selected: bool,
    cx: &mut Context<HistoryView>,
) -> AnyElement {
    let muted = if selected {
        Hsla::from(theme::body())
    } else {
        Hsla::from(theme::muted())
    };
    div()
        .id(("history-row", ix))
        .debug_selector(|| "history-extra".into())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .w_full()
        .h(px(ROW_H))
        .px(px(12.))
        .cursor_pointer()
        .bg(if selected {
            Hsla::from(theme::with_alpha(theme::accent(), 0.17))
        } else {
            gpui::transparent_black()
        })
        .hover(|style| style.bg(gpui::white().opacity(0.035)))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.select_extra(window, cx)))
        .child(
            // Work in progress, as the graph's row says it with its "WIP" tag: the tag's word in
            // a dashed circle of the avatar's size, in the accent colour.
            div()
                .debug_selector(|| "history-extra-marker".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded_full()
                .border_2()
                .border_dashed()
                .border_color(theme::accent())
                .text_color(theme::accent())
                .font_family(mono())
                .text_size(px(8.5))
                .font_weight(FontWeight::BOLD)
                .child("WIP"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .debug_selector(|| "history-extra-title".into())
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    div()
                        .debug_selector(|| "history-extra-detail".into())
                        .truncate()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(EXTRA_DETAIL),
                ),
        )
        .into_any_element()
}

/// The line "Show N later commits".
pub fn later_line(ix: usize, count: usize, cx: &mut Context<HistoryView>) -> AnyElement {
    let label = if count == 1 {
        "Show 1 later commit".to_string()
    } else {
        format!("Show {count} later commits")
    };
    div()
        .id(("history-row", ix))
        .debug_selector(|| "history-later".into())
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .h(px(ROW_H))
        .px(px(14.))
        .cursor_pointer()
        .text_color(theme::link())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .hover(|style| style.bg(gpui::white().opacity(0.035)))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.show_later(window, cx)))
        .child("\u{2191}")
        .child(label)
        .into_any_element()
}

/// An item that is no longer in the list (the list changed between the count and the build).
pub fn gone() -> AnyElement {
    div().h(px(ROW_H)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_detail_line_says_where_the_changes_are() {
        assert_eq!(EXTRA_DETAIL, "On disk \u{b7} not committed");
    }
}
