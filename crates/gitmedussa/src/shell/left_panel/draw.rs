//! Drawing the left panel: the filter box over a virtual list of rows, one element per visible
//! row. All rows have one height, which is what `uniform_list` needs (the mockup's section
//! headers are a little taller than its branch rows; see the deviations in the package report).
//!
//! The pixels of the icons are not observable on the test platform (the standing exception for
//! painting); the rows, their order, their text, their marks and where they sit are.

use super::icons::{icon, Icon};
use super::view::PanelView;
use crate::graph::scrollbar_view::{self, scrollbar_named};
use crate::shell::commit_details::tooltip::text_tip;
use crate::shell::section_count_chip;
use crate::theme;
use gitmedussa_core::panel::{AheadBehind, PanelRow, RowKind, Section};
use gpui::{
    div, prelude::*, px, rgba, uniform_list, AnyElement, ClickEvent, Context, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, Styled, Window,
};
use std::ops::Range;

/// How much of its strength a hidden row's content keeps. The eye is not part of it: it keeps
/// full strength so that a hidden row reads as hidden at a glance.
const HIDDEN_OPACITY: f32 = 0.55;
/// The height of every row.
pub const ROW_H: f32 = 28.;
/// The space kept free at the right end of every row: the scrollbar's track (its width and its
/// inset from the edge) lies over the rows, and the counts and the eye must end before it.
const ROW_END: f32 = scrollbar_view::TRACK_W + scrollbar_view::TRACK_INSET + 4.;
/// How far each level of depth moves a row to the right.
const INDENT: f32 = 16.;

impl Render for PanelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.after_draw_work(cx);
        let list = uniform_list(
            "left-panel-rows",
            self.rows().len(),
            cx.processor(|this, range: Range<usize>, _window, cx| {
                range
                    .filter_map(|ix| {
                        let row = this.rows().get(ix)?;
                        Some(this.row_element(ix, row, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .pl(px(10.))
                    .pr(px(super::FILTER_END))
                    .pt(px(10.))
                    .pb(px(8.))
                    .child(self.input()),
            )
            .children(self.hidden_row(cx))
            .child(
                div()
                    .debug_selector(|| "lp-list".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .pb(px(12.))
                    .child(list)
                    .child(scrollbar_named(
                        "lp-scrollbar",
                        self.scroll.clone(),
                        self.scrollbar.clone(),
                    )),
            )
    }
}

impl PanelView {
    /// The thin row under the filter box while something is hidden: how many, and "Show all".
    fn hidden_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let note = self.hidden_note()?;
        Some(
            div()
                .debug_selector(|| "lp-hidden-note".into())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(24.))
                .pl(px(14.))
                .pr(px(super::FILTER_END))
                .text_size(px(11.5))
                .text_color(theme::muted())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(note)),
                )
                .child(
                    div()
                        .id("lp-show-all")
                        .debug_selector(|| "lp-show-all".into())
                        .flex_none()
                        .text_color(theme::accent())
                        .cursor_pointer()
                        .hover(|style| style.underline())
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                            cx.emit(crate::shell::branch_visibility::BranchCommand::ShowAll)
                        }))
                        .child("Show all"),
                )
                .into_any_element(),
        )
    }

    /// The eye at the right end of row `ix`: open on the hovered row of a shown branch, closed
    /// and always there on a hidden one; `None` for every other row.
    fn eye(&self, ix: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hidden = self.row_hidden(ix);
        if !self.has_eye(ix) || !(hidden || self.hovered_row() == Some(ix)) {
            return None;
        }
        let (which, tip) = if hidden {
            (Icon::EyeClosed, "Show in the graph")
        } else {
            (Icon::Eye, "Hide from the graph")
        };
        // The closed eye is in the text colour at full strength; the open one stays muted.
        let eye_colour = if hidden {
            theme::text()
        } else {
            theme::muted()
        };
        Some(
            div()
                .id(("lp-eye", ix))
                .debug_selector(move || format!("lp-eye-{ix}"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|style| style.bg(hover()))
                .tooltip(text_tip(tip.into()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    // The click is the eye's: the row behind it does not take it.
                    cx.stop_propagation();
                    this.eye_clicked(ix, cx)
                }))
                .child(icon(which, 14., 1.8, eye_colour))
                .into_any_element(),
        )
    }

    fn row_element(&self, ix: usize, row: &PanelRow, cx: &mut Context<Self>) -> AnyElement {
        let dim = self.row_hidden(ix);
        let eye = self.eye(ix, cx);
        let base = div()
            .id(("lp-row", ix))
            .debug_selector(move || format!("lp-row-{ix}"))
            .flex()
            .items_center()
            .gap(px(7.))
            .w_full()
            .h(px(ROW_H))
            .pr(px(ROW_END))
            // Only the rows that can carry an eye follow the pointer.
            .when(self.has_eye(ix), |row| {
                row.on_hover(
                    cx.listener(move |this, over: &bool, _, cx| this.set_hover(ix, *over, cx)),
                )
            });
        match row.kind {
            RowKind::Section(section) => base
                .pl(px(8.))
                .border_t_1()
                .border_color(theme::separator())
                .cursor_pointer()
                .hover(|style| style.bg(hover()))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.row_clicked(ix, event, cx)
                }))
                .child(chevron(row.open == Some(true)))
                .child(icon(section_icon(section), 15., 1.8, theme::muted()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(SharedString::from(row.label.clone())),
                )
                .child(
                    section_count_chip(row.count.unwrap_or(0).to_string())
                        .debug_selector(move || format!("lp-count-{ix}")),
                )
                .into_any_element(),
            RowKind::RemoteGroup | RowKind::Folder => {
                let which = if row.kind == RowKind::Folder {
                    Icon::Folder
                } else {
                    Icon::Cloud
                };
                base.pl(px(indent(row.depth) - 13.))
                    .text_size(px(12.5))
                    .text_color(theme::muted())
                    .cursor_pointer()
                    .hover(|style| style.bg(hover()))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.row_clicked(ix, event, cx)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .flex_none()
                            .child(chevron_small(row.open == Some(true)))
                            .when(dim, |d| d.opacity(HIDDEN_OPACITY))
                            .child(icon(which, 14., 1.8, theme::muted())),
                    )
                    .child(label(row, dim))
                    .children(eye)
                    .into_any_element()
            }
            RowKind::NoMatches => base
                .pl(px(30.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(SharedString::from(row.label.clone()))
                .into_any_element(),
            RowKind::Branch
            | RowKind::RemoteBranch
            | RowKind::Tag
            | RowKind::Stash
            | RowKind::DetachedHead => {
                let which = match row.kind {
                    RowKind::Tag => Icon::Tag,
                    RowKind::Stash => Icon::Stash,
                    _ => Icon::Branch,
                };
                let selected = row.target.is_some() && row.target == self.selected_commit();
                let full = SharedString::from(row.full_name.clone().unwrap_or_default());
                let mut line = base
                    .pl(px(indent(row.depth)))
                    .text_size(px(12.5))
                    .text_color(theme::text())
                    .when(row.is_checked_out, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .when(selected, |d| d.bg(selected_background()))
                    .cursor_pointer()
                    .hover(|style| style.bg(hover()))
                    .tooltip(text_tip(full))
                    .when(Self::branch_of(row).is_some(), |line| {
                        line.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                window.prevent_default();
                                this.menu_requested(ix, event.position, cx)
                            }),
                        )
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.row_clicked(ix, event, cx)
                    }))
                    .child(
                        div()
                            .flex_none()
                            .when(dim, |d| d.opacity(HIDDEN_OPACITY))
                            .child(icon(which, 13., 2., theme::muted())),
                    )
                    .child(label(row, dim));
                if let Some(counts) = row.ahead_behind {
                    line = line.child(tracking_mark(ix, counts, dim));
                }
                if row.upstream_gone {
                    line = line.child(gone_mark(ix, dim));
                }
                if row.is_checked_out {
                    line = line.child(
                        div()
                            .debug_selector(move || format!("lp-tick-{ix}"))
                            .flex_none()
                            .when(dim, |d| d.opacity(HIDDEN_OPACITY))
                            .child(icon(Icon::Tick, 14., 2.8, theme::accent())),
                    );
                }
                line.children(eye).into_any_element()
            }
        }
    }
}

/// The left edge of a row at `depth`, as the mockup indents it.
fn indent(depth: u16) -> f32 {
    f32::from(depth) * INDENT
}

fn hover() -> gpui::Rgba {
    rgba(0xffffff0d)
}

/// The accent at 14% for the row of the selected commit, as the mockup does.
fn selected_background() -> gpui::Rgba {
    let mut tint = theme::accent();
    tint.a = 0.14;
    tint
}

fn section_icon(section: Section) -> Icon {
    match section {
        Section::Local => Icon::Local,
        Section::Remote => Icon::Cloud,
        Section::Stashes => Icon::Stash,
        Section::Tags => Icon::Tag,
    }
}

fn chevron(open: bool) -> impl IntoElement {
    icon(
        if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        12.,
        2.4,
        theme::muted(),
    )
}

fn chevron_small(open: bool) -> impl IntoElement {
    icon(
        if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        11.,
        2.6,
        theme::muted(),
    )
}

/// The name, cut with an ellipsis and never wrapped.
fn label(row: &PanelRow, dim: bool) -> impl IntoElement {
    div()
        .when(dim, |d| d.opacity(HIDDEN_OPACITY))
        .flex_1()
        .min_w_0()
        .truncate()
        .child(SharedString::from(row.label.clone()))
}

fn plural(n: u32) -> &'static str {
    if n == 1 {
        "commit"
    } else {
        "commits"
    }
}

/// The ahead and behind numbers of a branch: an arrow up and a number, an arrow down and a
/// number, each only when it is not zero.
fn tracking_mark(ix: usize, counts: AheadBehind, dim: bool) -> impl IntoElement {
    let AheadBehind { ahead, behind } = counts;
    let title = match (ahead, behind) {
        (a, 0) => format!("{a} {} ahead of its upstream", plural(a)),
        (0, b) => format!("{b} {} behind its upstream", plural(b)),
        (a, b) => format!("{a} {} ahead of and {b} behind its upstream", plural(a)),
    };
    let count = |which: Icon, n: u32, selector: &'static str| {
        div()
            .debug_selector(move || format!("{selector}-{ix}"))
            .flex()
            .items_center()
            .gap(px(2.))
            .child(icon(which, 11., 2.6, theme::muted()))
            .child(n.to_string())
    };
    div()
        .id(("lp-track", ix))
        .flex()
        .items_center()
        .gap(px(6.))
        .flex_none()
        .when(dim, |d| d.opacity(HIDDEN_OPACITY))
        .text_color(theme::muted())
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .tooltip(text_tip(title.into()))
        .when(ahead > 0, |d| {
            d.child(count(Icon::ArrowUp, ahead, "lp-ahead"))
        })
        .when(behind > 0, |d| {
            d.child(count(Icon::ArrowDown, behind, "lp-behind"))
        })
}

/// The quiet mark of a branch whose upstream no longer exists.
fn gone_mark(ix: usize, dim: bool) -> impl IntoElement {
    div()
        .id(("lp-gone", ix))
        .debug_selector(move || format!("lp-gone-{ix}"))
        .flex_none()
        .when(dim, |d| d.opacity(HIDDEN_OPACITY))
        .text_size(px(11.))
        .text_color(theme::muted())
        .tooltip(text_tip("The upstream branch no longer exists".into()))
        .child("gone")
}
