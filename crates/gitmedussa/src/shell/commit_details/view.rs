//! Drawing the commit details: what the mockup's right panel shows for a selected commit.
//!
//! `render` here only builds elements from the strings and state the panel already holds. The
//! top of the panel (header, author, message, the grid) is a block of its own that scrolls when
//! the message is long, above the counts line and the file list, which takes the rest of the
//! panel and draws only the rows in view. (The mockup scrolls everything as one column; one
//! column cannot hold 20,000 file rows without drawing them all.)

use super::glyph::{folder_icon, status_glyph};
use super::model::{Compared, Files, Shown, FILES_STOPPED};
use super::rows::{self, BadgeText, FileRowText, RowText};
use super::text::{CountsText, Derived, HeaderText};
use super::tooltip::text_tip;
use super::FileLayout;
use super::{CommitDetailsPanel, PanelPressed, ParentSelected};
use crate::shell::branch_visibility::BranchCommand;
use crate::shell::copy_button::copy_button;
use crate::shell::dimmed;
use crate::shell::file_list;
use crate::shell::left_panel::icons::{icon, Icon};
use crate::theme;
use gitmedussa_core::{ChangeStatus, RefKind};
use gpui::{
    div, prelude::FluentBuilder, px, relative, uniform_list, AnyElement, ClickEvent, Context,
    FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use std::ops::Range;

/// The top block never takes more than this share of the window's height: the files below it keep
/// room.
const TOP_SHARE: f32 = 0.5;

/// The file list keeps at least this much height: a long message shrinks the top block, not the
/// list.
const FILES_MIN_HEIGHT: f32 = 150.;

/// The height of a row of the list; the Path and the Tree views share it, so a switch keeps the
/// scroll arithmetic simple.
const ROW_HEIGHT: f32 = 28.;

/// The left padding of the panel's rows.
const PAD: f32 = 16.;

/// The note above the commit shown.
fn note_line(note: &'static str) -> impl IntoElement {
    div()
        .debug_selector(|| "details-note".into())
        .flex_none()
        .px(px(PAD))
        .py(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(note)
}

impl CommitDetailsPanel {
    /// The panel with a commit selected.
    pub(super) fn details_view(
        &mut self,
        shown: &Shown,
        header: &HeaderText,
        derived: &Derived,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top_max = f32::from(window.viewport_size().height) * TOP_SHARE;
        div()
            .debug_selector(|| "commit-details".into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(PanelPressed)),
            )
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header_bar(header))
            .when_some(self.note, |panel, note| panel.child(note_line(note)))
            .child(
                div()
                    .id("details-top")
                    .debug_selector(|| "details-top".into())
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .max_h(px(top_max))
                    .overflow_y_scroll()
                    .child(author_row(shown, header))
                    .child(message_card(shown, derived))
                    .child(self.labels_row(cx))
                    .child(self.grid(shown, header, cx)),
            )
            .child(counts_bar(&derived.counts))
            .child(self.files_area(shown, derived, cx))
            .into_any_element()
    }

    /// The panel with a comparison of several commits selected: the heading, the stash note when
    /// there is one, the newest end, an arrow, the oldest end, then the files as for a commit.
    /// `headers` are the newest end's strings and the oldest's.
    pub(super) fn compare_view(
        &mut self,
        shown: &Shown,
        compared: &Compared,
        headers: [&HeaderText; 2],
        derived: &Derived,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let [newest, oldest] = headers;
        div()
            .debug_selector(|| "commit-details".into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(PanelPressed)),
            )
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .debug_selector(|| "details-compare-heading".into())
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(px(44.))
                    .pl(px(PAD))
                    .pr(px(crate::shell::right_panel::HEADER_END))
                    .border_b_1()
                    .border_color(theme::border())
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(compared.heading()),
            )
            .when_some(shown.stash_note(), |panel, note| {
                panel.child(
                    div()
                        .debug_selector(|| "details-compare-stash-note".into())
                        .flex_none()
                        .px(px(PAD))
                        .pt(px(6.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(note),
                )
            })
            .when_some(self.note, |panel, note| panel.child(note_line(note)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(2.))
                    .py(px(10.))
                    .child(end_line(
                        "details-compare-newest",
                        newest,
                        &shown.summary.subject,
                    ))
                    .child(
                        div()
                            .debug_selector(|| "details-compare-arrow".into())
                            .pl(px(PAD + 22.))
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child("\u{2191}"),
                    )
                    .child(end_line(
                        "details-compare-oldest",
                        oldest,
                        &compared.oldest.subject,
                    )),
            )
            .child(counts_bar(&derived.counts))
            .child(self.files_area(shown, derived, cx))
            .into_any_element()
    }

    /// The row of the commit's labels under the message: a chip for each branch and tag. A
    /// branch chip has a hide and a solo icon; a hidden one is dimmed and shows the closed eye.
    /// A commit with no branch label (none at all, or tags only) gets a dimmed eye and viewfinder
    /// after the chips instead, with the tooltip `NO_BRANCH_TIP` and no action (DES-0158). The row
    /// wraps.
    fn labels_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_branch = self
            .labels()
            .iter()
            .any(|(label, _)| matches!(label.kind, RefKind::LocalBranch | RefKind::RemoteBranch));
        let mut chips: Vec<AnyElement> = self
            .labels()
            .iter()
            .enumerate()
            .map(|(i, (label, hidden))| {
                let branch = matches!(label.kind, RefKind::LocalBranch | RefKind::RemoteBranch);
                let hidden = *hidden;
                let icon_button = |id: &'static str, which: Icon, tip: &'static str| {
                    div()
                        .id((id, i))
                        .debug_selector(move || format!("{id}-{i}"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::chip()))
                        .tooltip(text_tip(tip.into()))
                        .child(icon(which, 13., 1.8, theme::muted()))
                };
                let (hide_icon, hide_tip) = if hidden {
                    (Icon::EyeClosed, "Show in the graph")
                } else {
                    (Icon::Eye, "Hide from the graph")
                };
                let for_hide = label.clone();
                let for_solo = label.clone();
                div()
                    .debug_selector(move || format!("details-label-{i}"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .h(px(24.))
                    .pl(px(8.))
                    .pr(px(if branch { 3. } else { 8. }))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::chip())
                    .text_size(px(11.5))
                    .when(hidden, |chip| chip.opacity(0.6))
                    .child(div().max_w(px(220.)).truncate().child(label.name.clone()))
                    .when(branch, |chip| {
                        chip.child(
                            icon_button("details-label-hide", hide_icon, hide_tip).on_click(
                                cx.listener(move |_, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(if hidden {
                                        BranchCommand::Show(for_hide.clone())
                                    } else {
                                        BranchCommand::Hide(for_hide.clone())
                                    })
                                }),
                            ),
                        )
                        .child(
                            icon_button("details-label-solo", Icon::Solo, "Show only this branch")
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(BranchCommand::Solo(for_solo.clone()))
                                })),
                        )
                    })
                    .into_any_element()
            })
            .collect();
        if !has_branch {
            chips.push(no_branch_icons());
        }
        div()
            .debug_selector(|| "details-labels".into())
            .flex()
            .flex_wrap()
            .flex_none()
            .gap(px(6.))
            .mx(px(PAD))
            .mt(px(10.))
            .children(chips)
            .into_any_element()
    }

    /// The mockup's grid of labelled values: id, parents, author, date.
    fn grid(&self, shown: &Shown, header: &HeaderText, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .px(px(PAD))
            .py(px(14.))
            .text_size(px(12.))
            .child(grid_row(
                "Commit",
                div()
                    .debug_selector(|| "details-sha".into())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::MONO)
                            .text_size(px(11.))
                            .child(header.full_id.clone()),
                    )
                    .child(copy_button("details-copy-sha", header.full_id.clone())),
            ));
        let parents = &shown.summary.parents;
        let mut links = div().flex().flex_wrap().gap(px(6.)).min_w_0();
        if parents.is_empty() {
            links = links.child(
                div()
                    .debug_selector(|| "details-parent-none".into())
                    .text_color(theme::muted())
                    .child("none"),
            );
        }
        for (i, parent) in parents.iter().enumerate() {
            let short = header.parent_ids[i].clone();
            links = links.child(match parent.row {
                Some(row) => {
                    let id = parent.id;
                    let mut link = div()
                        .id(("details-parent", i))
                        .debug_selector(move || format!("details-parent-{i}"))
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(theme::border())
                        .text_color(theme::link())
                        .font_family(theme::MONO)
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::chip()))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ParentSelected { id, row });
                        }))
                        .child(short);
                    if let Some(subject) = parent.subject.clone() {
                        link = link.tooltip(text_tip(subject));
                    }
                    link.into_any_element()
                }
                None => div()
                    .debug_selector(move || format!("details-parent-text-{i}"))
                    .py(px(1.))
                    .text_color(theme::muted())
                    .font_family(theme::MONO)
                    .text_size(px(11.5))
                    .child(short)
                    .into_any_element(),
            });
        }
        grid = grid
            .child(grid_row(header.parent_label, links))
            .child(grid_row(
                "Author",
                div()
                    .debug_selector(|| "details-author".into())
                    .truncate()
                    .child(header.author.clone()),
            ))
            .children(self.co_authors_text.clone().map(|text| {
                grid_row(
                    "Co-authors",
                    div()
                        .debug_selector(|| "details-co-authors".into())
                        .truncate()
                        .child(text),
                )
            }))
            .child(grid_row(
                "Date",
                div()
                    .debug_selector(|| "details-date".into())
                    .child(header.long_date.clone()),
            ));
        if let Some(text) = &self.committer_text {
            grid = grid.child(grid_row(
                "Committer",
                div()
                    .debug_selector(|| "details-committer".into())
                    .child(text.clone()),
            ));
        }
        grid
    }

    /// The heading of the file list, with the Path and Tree switch, and the list or what stands
    /// in its place.
    fn files_area(
        &self,
        shown: &Shown,
        derived: &Derived,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let layout = self.choices.file_layout;
        let body = match &shown.files {
            Files::Loading => note("details-files-loading", "Reading the changed files\u{2026}"),
            Files::Failed(_) => note(
                "details-files-note",
                "The changed files could not be listed.",
            ),
            Files::Stopped => note("details-files-note", FILES_STOPPED),
            Files::NoDifferences => note("details-files-note", "No differences"),
            Files::Listed { listing, .. } if listing.files().is_empty() => {
                note("details-files-note", "This commit changes no files.")
            }
            Files::Listed { listing, .. } => {
                let count = rows::row_count(layout, listing);
                uniform_list(
                    "details-files",
                    count,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.file_rows(range, cx)
                    }),
                )
                .track_scroll(&self.files_scroll)
                .size_full()
                .into_any_element()
            }
        };
        div()
            .debug_selector(|| "details-files-area".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(FILES_MIN_HEIGHT))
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
                    .child(derived.heading.clone())
                    .child(self.layout_switch(layout, cx)),
            )
            .child(file_list::attach(
                div().flex_1().min_h_0().child(body),
                &self.files_focus,
                cx,
            ))
    }

    /// The Path and Tree switch, in the style of the staging form's.
    fn layout_switch(&self, layout: FileLayout, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(option("details-layout-path", "Path", FileLayout::Path))
            .child(option("details-layout-tree", "Tree", FileLayout::Tree))
    }

    /// The rows of the list in `range`: only these are made.
    fn file_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let layout = self.choices.file_layout;
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let Files::Listed { listing, counts } = &shown.files else {
            return Vec::new();
        };
        range
            .filter_map(|row| {
                let text = rows::row_text(layout, listing, row, *counts)?;
                Some(match text {
                    RowText::Folder(path) => folder_row(row, path),
                    RowText::File(file) => {
                        let selected = shown.selected_file == Some(file.index);
                        self.file_row(row, file, layout, selected, cx)
                    }
                })
            })
            .collect()
    }

    fn file_row(
        &self,
        row: usize,
        file: FileRowText,
        layout: FileLayout,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = file.index;
        let line =
            div()
                .id(("details-file", row))
                .debug_selector(move || format!("details-row-{row}"))
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .w_full()
                .h(px(ROW_HEIGHT))
                .px(px(PAD))
                .when(layout == FileLayout::Tree, |d| d.pl(px(PAD + 16.)))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|style| style.bg(theme::chip()))
                .tooltip(text_tip(file.title.clone()))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    this.set_row_hover(row, *hovered, cx)
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_file(index, cx);
                    file_list::keep_keys(window, cx);
                }));
        let mut line = self.with_file_menu(line, index, cx);
        if selected {
            line = line.child(
                div()
                    .debug_selector(|| "details-row-selected".into())
                    .absolute()
                    .inset_0()
                    .bg(theme::chip()),
            );
        }
        line.child(
            div()
                .debug_selector(move || format!("details-glyph-{row}"))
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
                    // The directory is the part that gives way when the row is too narrow.
                    div()
                        .debug_selector(move || format!("details-file-dir-{row}"))
                        .min_w_0()
                        .truncate()
                        .text_color(theme::muted())
                        .child(file.dir),
                )
                .child(
                    div()
                        .debug_selector(move || format!("details-file-name-{row}"))
                        .flex_none()
                        .child(file.name),
                ),
        )
        .children(file.note.map(|note| {
            div()
                .flex_none()
                .px(px(5.))
                .rounded(px(4.))
                .bg(theme::chip())
                .text_size(px(10.5))
                .text_color(theme::muted())
                .child(note)
        }))
        .child(badge(row, file.badge))
        .when(self.hovered_row == Some(row), |line| {
            line.child(self.history_icon_button(row, index, cx))
        })
        .into_any_element()
    }
}

/// A line that stands where the list would be.
fn note(selector: &'static str, text: &'static str) -> AnyElement {
    div()
        .debug_selector(move || selector.into())
        .px(px(PAD))
        .py(px(12.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(text)
        .into_any_element()
}

/// A directory row of the Tree view.
fn folder_row(row: usize, path: SharedString) -> AnyElement {
    div()
        .debug_selector(move || format!("details-folder-{row}"))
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

/// The line counts at the end of a row.
fn badge(row: usize, badge: BadgeText) -> AnyElement {
    let base = div()
        .flex_none()
        .font_family(theme::MONO)
        .text_size(px(11.));
    match badge {
        BadgeText::Ellipsis => base
            .debug_selector(move || format!("details-badge-pending-{row}"))
            .text_color(theme::muted())
            .child("\u{2026}")
            .into_any_element(),
        BadgeText::Lines { added, removed } => base
            .debug_selector(move || format!("details-badge-lines-{row}"))
            .flex()
            .gap(px(6.))
            .child(div().text_color(theme::added()).child(added))
            .child(div().text_color(theme::deleted()).child(removed))
            .into_any_element(),
        BadgeText::Word(word) => base
            .debug_selector(move || format!("details-badge-word-{row}"))
            .text_color(theme::muted())
            .child(word)
            .into_any_element(),
        BadgeText::None => base.into_any_element(),
    }
}

/// The 44 pixel bar at the top: the kind and the short id at the left, the date at the right.
fn header_bar(header: &HeaderText) -> impl IntoElement {
    div()
        .debug_selector(|| "details-header".into())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .flex_none()
        .h(px(44.))
        .pl(px(PAD))
        .pr(px(crate::shell::right_panel::HEADER_END))
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .debug_selector(|| "details-kind".into())
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(header.kind),
                )
                .child(
                    div()
                        .debug_selector(|| "details-short-sha".into())
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .bg(theme::left_panel())
                        .border_1()
                        .border_color(theme::border())
                        .font_family(theme::MONO)
                        .text_size(px(12.))
                        .text_color(theme::text())
                        .child(header.short_id.clone()),
                ),
        )
        .child(
            div()
                .debug_selector(|| "details-relative-date".into())
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(header.relative.clone()),
        )
}

/// One end of a comparison on one line: the short id, a small avatar, the first line of the
/// message and the date.
fn end_line(
    selector: &'static str,
    header: &HeaderText,
    subject: &SharedString,
) -> impl IntoElement {
    div()
        .debug_selector(move || selector.into())
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(PAD))
        .h(px(26.))
        .child(
            div()
                .flex_none()
                .font_family(theme::MONO)
                .text_size(px(12.))
                .text_color(theme::text())
                .child(header.short_id.clone()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(18.))
                .rounded_full()
                .bg(gpui::rgb(header.avatar))
                .text_color(gpui::white())
                .text_size(px(9.))
                .font_weight(FontWeight::BOLD)
                .child(header.initials.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .text_color(theme::text())
                .child(subject.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(header.relative.clone()),
        )
}

/// The avatar with the lane colour's ring, the name and the email.
fn author_row(shown: &Shown, header: &HeaderText) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .flex_none()
        .gap(px(12.))
        .px(px(PAD))
        .pt(px(16.))
        .pb(px(12.))
        .child(
            div()
                .debug_selector(|| "details-avatar".into())
                .relative()
                .flex_none()
                .size(px(44.))
                .child(
                    // The mockup's `box-shadow: 0 0 0 2px <panel>, 0 0 0 4px <lane>`: a ring two
                    // pixels outside the avatar, which takes no room in the layout.
                    div()
                        .debug_selector(|| "details-avatar-ring".into())
                        .absolute()
                        .top(px(-4.))
                        .left(px(-4.))
                        .size(px(52.))
                        .rounded_full()
                        .border_2()
                        .border_color(theme::lane_color(shown.summary.lane_color)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.))
                        .rounded_full()
                        .bg(gpui::rgb(header.avatar))
                        .text_color(gpui::white())
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .child(header.initials.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .debug_selector(|| "details-author-name".into())
                        .truncate()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(header.author.clone()),
                )
                .child(
                    div()
                        .debug_selector(|| "details-author-email".into())
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(shown.summary.author_email.clone()),
                ),
        )
}

/// The summary and, once the commit object is read, the body, in the mockup's card.
fn message_card(shown: &Shown, derived: &Derived) -> impl IntoElement {
    let (body, note) = (derived.body.clone(), derived.note.clone());
    div()
        .debug_selector(|| "details-message".into())
        .flex()
        .flex_col()
        .flex_none()
        .mx(px(PAD))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(8.))
        .bg(theme::left_panel())
        .border_1()
        .border_color(theme::border())
        .child(
            div()
                .debug_selector(|| "details-summary".into())
                .text_size(px(14.))
                .line_height(relative(1.45))
                .font_weight(FontWeight::SEMIBOLD)
                .child(shown.summary.subject.clone()),
        )
        .children(body.map(|body| {
            div()
                .debug_selector(|| "details-body".into())
                .mt(px(8.))
                .text_size(px(12.5))
                .line_height(relative(1.55))
                .text_color(theme::body())
                .child(body)
        }))
        .children(note.map(|note| {
            div()
                .debug_selector(|| "details-message-note".into())
                .mt(px(8.))
                .text_size(px(11.5))
                .text_color(theme::muted())
                .child(note)
        }))
}

/// The words that open the row of a commit with no branch (DES-0158, decision of 2026-12-21).
pub(super) const NO_BRANCH_TEXT: &str = "No branch";

/// What the words and the dimmed icons of a commit with no branch say.
pub(super) const NO_BRANCH_TIP: &str = "This commit has no branch";

/// The words "No branch" in muted text at the row's left edge (no box: a statement, not a
/// label), then the eye and the viewfinder of a commit that no branch reaches: the disabled Hide
/// and Solo controls. The words never wrap and have the tooltip too. The icons have the size of
/// a chip's icons and the space a chip puts between them (4 points; the same 4 separate the words
/// from the eye), in a row of the chip's height, so they sit where a chip's icons would. They are
/// dimmed as every disabled control of the product is ([`dimmed`], `theme::DISABLED_OPACITY`),
/// and have a tooltip, no click handler, no hover and no pointer, so they do nothing. The size,
/// the spacing and the place are tested; the dimming is painting that no test sees.
fn no_branch_icons() -> AnyElement {
    let one = |id: &'static str, which: Icon| {
        dimmed(
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(18.)),
        )
        .tooltip(text_tip(NO_BRANCH_TIP.into()))
        .child(icon(which, 13., 1.8, theme::muted()))
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .child(
            div()
                .id("details-no-branch-text")
                .debug_selector(|| "details-no-branch-text".into())
                .flex_none()
                .whitespace_nowrap()
                .text_size(px(11.5))
                .text_color(theme::muted())
                .tooltip(text_tip(NO_BRANCH_TIP.into()))
                .child(NO_BRANCH_TEXT),
        )
        .child(one("details-no-branch-hide", Icon::Eye))
        .child(one("details-no-branch-solo", Icon::Solo))
        .into_any_element()
}

/// The least width of the grid's label column. "Co-authors" is the longest label: it measures 72
/// pixels on the Mac, more than the 64 the column had, so it broke after "Co-". The column keeps
/// a margin over that (other fonts differ), so every value starts at the same x; it
/// never wraps, and a label wider still pushes its own value, not the others.
const LABEL_MIN_W: f32 = 76.;

/// One labelled row of the grid: the label right-aligned in at least `LABEL_MIN_W` pixels, on one
/// line, then the value.
fn grid_row(label: &'static str, value: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .gap(px(12.))
        .child(
            div()
                .debug_selector(move || format!("details-grid-label-{label}"))
                .flex_none()
                .min_w(px(LABEL_MIN_W))
                .whitespace_nowrap()
                .text_right()
                .text_color(theme::muted())
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(value))
}

/// The line "N added / N modified / N deleted / N renamed" between the top and the files.
fn counts_bar(counts: &CountsText) -> impl IntoElement {
    let counts = counts.clone();
    let item = |selector: &'static str, status: ChangeStatus, text: SharedString| {
        div()
            .debug_selector(move || selector.into())
            .flex()
            .items_center()
            .gap(px(6.))
            .child(status_glyph(status))
            .child(text)
    };
    div()
        .debug_selector(|| "details-counts".into())
        .flex()
        .flex_wrap()
        .items_center()
        .flex_none()
        .gap_x(px(14.))
        .gap_y(px(4.))
        .px(px(PAD))
        .py(px(10.))
        .border_t_1()
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.))
        .child(item(
            "details-count-added",
            ChangeStatus::Added,
            counts.added,
        ))
        .child(item(
            "details-count-modified",
            ChangeStatus::Modified,
            counts.modified,
        ))
        .child(item(
            "details-count-deleted",
            ChangeStatus::Deleted,
            counts.deleted,
        ))
        .children(
            counts
                .renamed
                .map(|text| item("details-count-renamed", ChangeStatus::Renamed, text)),
        )
}
