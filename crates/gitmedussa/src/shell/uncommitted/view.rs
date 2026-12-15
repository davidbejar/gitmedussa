//! Drawing the uncommitted-changes panel. `render` only builds elements from the capped state the
//! panel holds; each list is a `uniform_list`, so only the rows in view are made.

use super::model::{directory_of, FolderState, List, Mark, Row, Snapshot, TrackedEntry};
use super::{UncommittedPanel, UncommittedPressed};
use crate::graph::operation_notice;
use crate::shell::commit_details::tooltip::text_tip;
use crate::shell::commit_details::FileLayout;
use crate::shell::file_list;
use crate::theme;
use gitmedussa_core::split_path;
use gpui::{
    div, prelude::FluentBuilder, px, uniform_list, AnyElement, Context, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use std::borrow::Cow;
use std::ops::Range;

/// The height of a row of the lists; the Path and the Tree layouts share it.
const ROW_HEIGHT: f32 = 28.;
/// The left padding of the panel's rows.
const PAD: f32 = 16.;
/// How far a file is indented under a directory row or inside an opened folder.
const INDENT: f32 = 16.;

fn lossy(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// A 14 by 14 mark: a rounded square with a plus, a dot, a minus, an arrow, a question mark or an
/// exclamation mark in it, in the colour of the kind of change.
fn glyph(mark: Mark) -> gpui::Div {
    let color = match mark {
        Mark::Added => theme::added(),
        Mark::Modified => theme::modified(),
        Mark::Deleted | Mark::Conflict => theme::deleted(),
        Mark::Renamed => theme::renamed(),
        Mark::Untracked => theme::muted(),
    };
    let bar = |left: f32, top: f32, width: f32, height: f32| {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .rounded(px(0.7))
            .bg(color)
    };
    let word = |text: &'static str| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.))
            .font_weight(FontWeight::BOLD)
            .text_color(color)
            .child(text)
    };
    let frame = div()
        .relative()
        .flex_none()
        .size(px(14.))
        .rounded(px(3.))
        .border_1()
        .border_color(color);
    match mark {
        Mark::Added => frame
            .child(bar(3.5, 5.3, 5., 1.4))
            .child(bar(5.3, 3.5, 1.4, 5.)),
        Mark::Deleted => frame.child(bar(3.5, 5.3, 5., 1.4)),
        Mark::Modified => frame.child(
            div()
                .absolute()
                .left(px(4.3))
                .top(px(4.3))
                .size(px(3.4))
                .rounded_full()
                .border_1()
                .border_color(color),
        ),
        Mark::Renamed => frame.child(word("\u{2192}")),
        Mark::Untracked => frame.child(word("?")),
        Mark::Conflict => frame.child(word("!")),
    }
}

/// What the panel says when its last read of Git's status was stopped for not answering.
const STOPPED_NOTE: &str =
    "Git did not answer, so these changes may be out of date. They show as they were.";

impl Render for UncommittedPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.snapshot.as_ref();
        let notice = snapshot.and_then(|s| s.operation).map(operation_notice);
        let filtered = self.filtered_text();
        let layout = self.layout;
        let total: SharedString = self.total_text().into();
        let sections: Vec<AnyElement> = List::ALL
            .into_iter()
            .map(|list| self.section(list, cx))
            .collect();
        div()
            .debug_selector(|| "uncommitted-panel".into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(UncommittedPressed)),
            )
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(44.))
                    .pl(px(PAD))
                    .pr(px(crate::shell::right_panel::HEADER_END))
                    .border_b_1()
                    .border_color(theme::border())
                    .child(
                        div()
                            .debug_selector(|| "uncommitted-total".into())
                            .text_size(px(12.5))
                            .text_color(theme::muted())
                            .child(total),
                    )
                    .child(layout_switch(layout, cx)),
            )
            .children(notice.map(|notice| {
                div()
                    .debug_selector(|| "uncommitted-notice".into())
                    .flex_none()
                    .px(px(PAD))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(theme::border())
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::modified())
                    .child(notice)
            }))
            .when(self.stopped, |panel| {
                panel.child(
                    div()
                        .debug_selector(|| "uncommitted-stopped".into())
                        .flex_none()
                        .px(px(PAD))
                        .py(px(10.))
                        .border_b_1()
                        .border_color(theme::border())
                        .text_size(px(12.5))
                        .text_color(theme::modified())
                        .child(STOPPED_NOTE),
                )
            })
            .child(file_list::attach(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .children(sections),
                &self.files_focus,
                cx,
            ))
            .when_some(filtered, |panel, filtered| {
                panel.child(
                    div()
                        .debug_selector(|| "uncommitted-filtered".into())
                        .flex_none()
                        .px(px(PAD))
                        .py(px(8.))
                        .border_t_1()
                        .border_color(theme::border())
                        .text_size(px(11.5))
                        .text_color(theme::muted())
                        .child(filtered),
                )
            })
    }
}

/// The Path and Tree switch, in the style of the commit details'.
fn layout_switch(layout: FileLayout, cx: &mut Context<UncommittedPanel>) -> impl IntoElement {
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
        .child(option("uncommitted-layout-path", "Path", FileLayout::Path))
        .child(option("uncommitted-layout-tree", "Tree", FileLayout::Tree))
}

impl UncommittedPanel {
    /// One list: its heading with the exact count, and its rows or a note.
    fn section(&self, list: List, cx: &mut Context<Self>) -> AnyElement {
        let key = list.key();
        let total = self.snapshot.as_ref().map_or(0, |s| s.total(list));
        let rows = self.rows[list.index()].len();
        let body = if total == 0 {
            div()
                .px(px(PAD))
                .py(px(6.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(list.empty_note())
                .into_any_element()
        } else {
            uniform_list(
                SharedString::from(format!("uncommitted-{key}-list")),
                rows,
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    this.list_rows(list, range, cx)
                }),
            )
            .track_scroll(&self.scrolls[list.index()])
            .size_full()
            .into_any_element()
        };
        div()
            .debug_selector(move || format!("uncommitted-{key}"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(72.))
            .border_b_1()
            .border_color(theme::border())
            .when(total == 0, |d| d.opacity(0.4))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .gap(px(8.))
                    .h(px(36.))
                    .px(px(PAD))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(list.title()),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("uncommitted-{key}-count"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_none()
                            .min_w(px(22.))
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(9.))
                            .bg(theme::chip())
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(total.to_string()),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    /// The rows of `list` in `range`: only these are made.
    fn list_rows(
        &mut self,
        list: List,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let rows = &self.rows[list.index()];
        let mut elements = Vec::with_capacity(range.len());
        for n in range {
            let Some(row) = rows.get(n).copied() else {
                continue;
            };
            elements.push(self.row(snapshot, list, n, row, cx));
        }
        elements
    }

    fn row(
        &self,
        snapshot: &Snapshot,
        list: List,
        n: usize,
        row: Row,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = list.key();
        let tree = self.layout == FileLayout::Tree;
        let shell = |id: SharedString| {
            div()
                .id(id)
                .debug_selector(move || format!("uncommitted-{key}-row-{n}"))
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .w_full()
                .h(px(ROW_HEIGHT))
                .px(px(PAD))
                .text_size(px(12.5))
        };
        let id = |what: &str| SharedString::from(format!("uncommitted-{key}-{what}-{n}"));
        match row {
            Row::Folder { first } => {
                let path = lossy(directory_of(snapshot, list, first as usize)).into_owned();
                shell(id("dir"))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(div().flex_1().min_w_0().truncate().child(path))
                    .into_any_element()
            }
            Row::Entry(i) => {
                let i = i as usize;
                match list {
                    List::Staged | List::Unstaged => {
                        let entry = match list {
                            List::Staged => &snapshot.staged[i],
                            _ => &snapshot.unstaged[i],
                        };
                        self.tracked_row(shell(id("file")), list, n, entry, tree, cx)
                    }
                    List::Untracked => {
                        let item = &snapshot.untracked[i];
                        if item.is_folder {
                            self.folder_row(shell(id("folder")), &item.path, tree, cx)
                        } else {
                            let path = item.path.clone();
                            self.file_row(
                                shell(id("file")),
                                list,
                                path,
                                Mark::Untracked,
                                tree,
                                0.,
                                cx,
                            )
                        }
                    }
                }
            }
            Row::Child { folder, file } => {
                let listing = snapshot
                    .untracked
                    .get(folder as usize)
                    .and_then(|item| self.folders.get(&item.path));
                let Some(FolderState::Listed(listing)) = listing else {
                    return shell(id("child")).into_any_element();
                };
                let Some(entry) = listing.files().nth(file as usize) else {
                    return shell(id("child")).into_any_element();
                };
                self.file_row(
                    shell(id("child")),
                    list,
                    entry.path.into(),
                    Mark::Untracked,
                    tree,
                    INDENT,
                    cx,
                )
            }
            Row::ChildLoading { .. } => note_row(
                shell(id("loading")),
                self.note_text(list, n).unwrap_or_default(),
            ),
            Row::ChildFailed { .. } => note_row(
                shell(id("failed")),
                self.note_text(list, n).unwrap_or_default(),
            ),
            Row::More { folder } => {
                let text = self.note_text(list, n).unwrap_or_default();
                shell(id("more"))
                    .when(folder.is_some(), |d| d.pl(px(PAD + INDENT)))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .italic()
                    .child(text)
                    .into_any_element()
            }
        }
    }

    /// A row of the staged or unstaged list.
    fn tracked_row(
        &self,
        shell: gpui::Stateful<gpui::Div>,
        list: List,
        n: usize,
        entry: &TrackedEntry,
        tree: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path: Box<[u8]> = entry.path().into();
        let (dir, name) = split_path(entry.path());
        let selected = self
            .selected()
            .is_some_and(|(l, p)| l == list && p == entry.path());
        let title = match &entry.old_path {
            Some(old) => format!("{} to {}", lossy(old), lossy(entry.path())),
            None => lossy(entry.path()).into_owned(),
        };
        let note = entry.note();
        let icon = self.history_icon_for(list, n, entry, cx);
        let dir = if tree {
            String::new()
        } else {
            lossy(dir).into_owned()
        };
        let shell = self.with_tracked_file_menu(shell, list, n, entry.path(), cx);
        shell
            .when(tree, |d| d.pl(px(PAD + INDENT)))
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .when(selected, |d| d.bg(theme::chip()))
            .tooltip(text_tip(title.into()))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.set_row_hover(list, n, *hovered, cx)
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose_file(list, &path, cx);
                file_list::keep_keys(window, cx);
            }))
            .child(glyph(entry.mark()))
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
                            .child(dir),
                    )
                    .child(div().flex_none().child(lossy(name).into_owned())),
            )
            .children(note.map(|note| {
                div()
                    .flex_none()
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(theme::chip())
                    .text_size(px(10.5))
                    .text_color(theme::muted())
                    .child(note)
            }))
            .children(icon)
            .into_any_element()
    }

    /// A file of the untracked list, at the top level or inside an opened folder.
    #[allow(clippy::too_many_arguments)]
    fn file_row(
        &self,
        shell: gpui::Stateful<gpui::Div>,
        list: List,
        path: Box<[u8]>,
        mark: Mark,
        tree: bool,
        indent: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (dir, name) = split_path(&path);
        let selected = self
            .selected()
            .is_some_and(|(l, p)| l == list && p == &*path);
        let (dir, name) = (lossy(dir).into_owned(), lossy(name).into_owned());
        let nested = indent > 0.;
        let click_path = path.clone();
        let shell = self.with_file_menu(shell, list, &path, cx);
        shell
            .when(tree || nested, |d| d.pl(px(PAD + INDENT + indent)))
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .when(selected, |d| d.bg(theme::chip()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose_file(list, &click_path, cx);
                file_list::keep_keys(window, cx);
            }))
            .child(glyph(mark))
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
                            .child(if tree || nested { String::new() } else { dir }),
                    )
                    .child(div().flex_none().child(name)),
            )
            .into_any_element()
    }

    /// The row of an untracked folder: a chevron, the path and a slash.
    fn folder_row(
        &self,
        shell: gpui::Stateful<gpui::Div>,
        path: &[u8],
        tree: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.is_open(path);
        let shown = if tree {
            lossy(split_path(path).1).into_owned()
        } else {
            lossy(path).into_owned()
        };
        let click_path: Box<[u8]> = path.into();
        shell
            .when(tree, |d| d.pl(px(PAD + INDENT)))
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_folder(&click_path, cx)))
            .child(
                div()
                    .flex_none()
                    .w(px(12.))
                    .text_color(theme::muted())
                    .child(if open { "\u{25be}" } else { "\u{25b8}" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(format!("{shown}/")),
            )
            .into_any_element()
    }
}

fn note_row(shell: gpui::Stateful<gpui::Div>, text: String) -> AnyElement {
    shell
        .pl(px(PAD + INDENT))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(text)
        .into_any_element()
}
