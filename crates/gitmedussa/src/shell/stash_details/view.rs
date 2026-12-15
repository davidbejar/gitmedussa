//! Drawing the stash details panel. `render` only builds elements from the capped state the panel
//! holds; the list is a `uniform_list`, so only the rows in view are made.

use super::model::{Part, Row};
use super::{Files, StashPanel, StashPressed};
use crate::shell::commit_details::glyph::{folder_icon, status_glyph};
use crate::shell::commit_details::tooltip::text_tip;
use crate::shell::commit_details::FileLayout;
use crate::shell::file_list;
use crate::shell::file_menu::target_row;
use crate::theme;
use gitmedussa_core::{folder_of, split_path};
use gpui::{
    div, prelude::FluentBuilder, px, relative, uniform_list, AnyElement, Context, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use std::ops::Range;

/// The height of a row of the list; the Path and the Tree layouts share it.
const ROW_HEIGHT: f32 = 28.;
/// The left padding of the panel's rows.
const PAD: f32 = 16.;

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl Render for StashPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shown) = self.shown.as_ref() else {
            return div().size_full().into_any_element();
        };
        let header = &shown.header;
        let short = Self::short(&shown.stash.id.to_hex().to_string());
        let body = match &shown.files {
            Files::Listed { rows, listing } if listing.total() > 0 => {
                let count = rows.len();
                uniform_list(
                    "stash-files",
                    count,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.file_rows(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .size_full()
                .into_any_element()
            }
            _ => div()
                .debug_selector(|| "stash-files-note".into())
                .px(px(PAD))
                .py(px(12.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(self.files_note().unwrap_or_default())
                .into_any_element(),
        };
        let label = |text: &'static str| {
            div()
                .flex_none()
                .w(px(64.))
                .text_right()
                .text_color(theme::muted())
                .child(text)
        };
        div()
            .debug_selector(|| "stash-panel".into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(StashPressed)),
            )
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_none()
                    .h(px(44.))
                    .px(px(PAD))
                    .border_b_1()
                    .border_color(theme::border())
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child("Stash"),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(theme::left_panel())
                            .border_1()
                            .border_color(theme::border())
                            .font_family(theme::MONO)
                            .text_size(px(12.))
                            .child(short),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "stash-message".into())
                    .flex_none()
                    .mx(px(PAD))
                    .mt(px(16.))
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(8.))
                    .bg(theme::left_panel())
                    .border_1()
                    .border_color(theme::border())
                    .text_size(px(14.))
                    .line_height(relative(1.45))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(header.message.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(8.))
                    .px(px(PAD))
                    .py(px(14.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(12.))
                            .child(label("Date"))
                            .child(
                                div()
                                    .debug_selector(|| "stash-date".into())
                                    .flex_1()
                                    .min_w_0()
                                    .child(header.date.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(12.))
                            .child(label("Branch"))
                            .child(
                                div()
                                    .debug_selector(|| "stash-branch".into())
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(header.branch.clone()),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_none()
                            .h(px(36.))
                            .px(px(PAD))
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child(
                                div()
                                    .debug_selector(|| "stash-total".into())
                                    .child(self.total_text()),
                            )
                            .child(self.layout_switch(cx)),
                    )
                    .child(file_list::attach(
                        div().flex_1().min_h_0().child(body),
                        &self.files_focus,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

impl StashPanel {
    /// The Path and Tree switch, in the style of the details panel's.
    fn layout_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = self.layout;
        let option = |id: &'static str, label: &'static str, value: FileLayout| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .px(px(8.))
                .py(px(3.))
                .rounded(px(5.))
                .cursor_pointer()
                .when(layout == value, |d| {
                    d.bg(theme::chip()).text_color(theme::text())
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_layout(value, cx)))
                .child(label)
        };
        div()
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(7.))
            .border_1()
            .border_color(theme::border())
            .bg(theme::left_panel())
            .text_size(px(11.))
            .child(option("stash-layout-path", "Path", FileLayout::Path))
            .child(option("stash-layout-tree", "Tree", FileLayout::Tree))
    }

    /// The rows of the list in `range`: only these are made.
    fn file_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tree = self.layout == FileLayout::Tree;
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let Files::Listed { listing, rows } = &shown.files else {
            return Vec::new();
        };
        let selected = shown.selected;
        range
            .filter_map(|row| {
                Some(match *rows.get(row)? {
                    Row::Folder { first } => {
                        let path = &listing.entries().get(first as usize)?.path;
                        folder_row(row, lossy(folder_of(path)).into())
                    }
                    Row::More => more_row(listing.more()),
                    Row::Entry(i) => {
                        let entry = listing.entries().get(i as usize)?;
                        let (dir, name) = split_path(&entry.path);
                        let dir = if tree { String::new() } else { lossy(dir) };
                        let title = match &entry.old_path {
                            Some(old) => {
                                format!("{} to {}", lossy(old), lossy(&entry.path))
                            }
                            None => lossy(&entry.path),
                        };
                        file_row(
                            row,
                            FileLine {
                                entry: i as usize,
                                status: entry.status,
                                untracked: entry.part == Part::Untracked,
                                dir: dir.into(),
                                name: lossy(name).into(),
                                title: title.into(),
                                selected: selected == Some(i as usize),
                                menu_target: self.menu_mark == Some(i as usize),
                                indent: tree,
                            },
                            cx,
                        )
                    }
                })
            })
            .collect()
    }
}

struct FileLine {
    entry: usize,
    status: gitmedussa_core::ChangeStatus,
    untracked: bool,
    dir: SharedString,
    name: SharedString,
    title: SharedString,
    selected: bool,
    /// The open right-click menu is about this entry.
    menu_target: bool,
    indent: bool,
}

fn file_row(row: usize, file: FileLine, cx: &mut Context<StashPanel>) -> AnyElement {
    let entry = file.entry;
    let mut line = div()
        .id(("stash-file", row))
        .debug_selector(move || format!("stash-row-{row}"))
        .relative()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(PAD))
        .when(file.indent, |d| d.pl(px(PAD + 16.)))
        .text_size(px(12.5))
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .tooltip(text_tip(file.title.clone()))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.select_entry(entry, cx);
            file_list::keep_keys(window, cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.request_file_menu(entry, event.position, window, cx)
            }),
        );
    if file.menu_target {
        line = line.child(target_row("stash-row-target"));
    }
    if file.selected {
        line = line.child(
            div()
                .debug_selector(|| "stash-row-selected".into())
                .absolute()
                .inset_0()
                .bg(theme::chip()),
        );
    }
    line.child(
        div()
            .debug_selector(move || format!("stash-glyph-{row}"))
            .child(status_glyph(file.status)),
    )
    .child(
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(theme::muted())
                    .child(file.dir),
            )
            .child(div().flex_none().child(file.name)),
    )
    .children(file.untracked.then(|| {
        div()
            .debug_selector(move || format!("stash-untracked-{row}"))
            .flex_none()
            .px(px(5.))
            .rounded(px(4.))
            .bg(theme::chip())
            .text_size(px(10.5))
            .text_color(theme::muted())
            .child("untracked")
    }))
    .into_any_element()
}

fn folder_row(row: usize, path: SharedString) -> AnyElement {
    div()
        .debug_selector(move || format!("stash-folder-{row}"))
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(PAD))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(folder_icon(theme::muted()))
        .child(div().flex_1().min_w_0().truncate().child(path))
        .into_any_element()
}

fn more_row(more: usize) -> AnyElement {
    div()
        .debug_selector(|| "stash-more".into())
        .flex()
        .items_center()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(PAD))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(format!("and {more} more"))
        .into_any_element()
}
