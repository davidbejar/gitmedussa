//! The edges between the columns of the graph: the strips that grab them, how they look, and what
//! a drag, a release and a double-click do to the column widths.
//!
//! There is one strip per edge, never one per row, over the header and the list. At rest a strip
//! draws nothing. Under the pointer it shows a line of [`LINE_W`] pixels in the middle of the
//! strip, in the accent colour at 60 %; while it is dragged the line is the accent colour at full
//! opacity. The hover is the style system's (no state, no redraw of its own); only "held" is a
//! field of the view, so that nothing runs while nothing is dragged.
//!
//! The widths are kept in the window's [`super::SharedColumns`], not in the shared `Sizes` of the
//! other dividers: the graph keeps its own column code and its `columns.*` keys. A drag changes
//! them as the pointer moves and asks for no save; the release (over the strip or anywhere else)
//! sends one [`ColumnsSettled`], which the window saves on.

use super::{ColumnsSettled, GraphView};
use crate::graph::columns::{auto_graph_width, drag, reset, Divider, Mode};
use crate::theme;
use gpui::{div, prelude::*, px, ClickEvent, Context, EmptyView, MouseButton, Rgba, SharedString};

/// The payload of a drag of a divider between two columns.
#[derive(Clone, Copy)]
pub(super) struct DividerDrag(pub(super) Divider);

/// The width of the strip that grabs a divider: a few pixels each side of the line. It is the
/// width of every other divider (`HANDLE_WIDTH` in `shell/divider/handle.rs`).
const HANDLE_W: f32 = 6.;

/// The width of the line a strip shows under the pointer (`LINE_WIDTH` of the shared divider).
const LINE_W: f32 = 2.;

/// The colour of a strip's line under the pointer: the accent at 60 %. It mirrors `hover_line()`
/// of `shell/divider/handle.rs`, which is the rule of every divider; the graph keeps its own copy
/// so that the row path does not depend on the shared piece.
fn hover_line() -> Rgba {
    theme::with_alpha(theme::accent(), 0.6)
}

/// The colour of a strip's line while it is dragged: the accent at full opacity. It mirrors
/// `held_line()` of `shell/divider/handle.rs`.
fn held_line() -> Rgba {
    theme::accent()
}

/// Every divider, left to right.
pub(super) const ALL_DIVIDERS: [Divider; 5] = [
    Divider::LabelsGraph,
    Divider::GraphMessage,
    Divider::MessageRight,
    Divider::AuthorDate,
    Divider::DateSha,
];

/// The strip that grabs `divider`, which is `x` from the left edge of the view: as high as the
/// view, so that it is the same line in the header and along every row. It takes the mouse from
/// the rows under it (a press on the line starts a drag and selects nothing) but not the wheel.
/// `held` is whether a drag of this divider is on.
pub(super) fn divider_strip(
    divider: Divider,
    mode: Mode,
    x: f32,
    held: bool,
    cx: &mut Context<GraphView>,
) -> impl IntoElement {
    let name = match (divider, mode) {
        (Divider::LabelsGraph, _) => "graph-divider-labels-graph",
        (Divider::GraphMessage, _) => "graph-column-resize",
        (Divider::MessageRight, Mode::Wide) => "graph-divider-message-author",
        (Divider::MessageRight, Mode::Compact) => "graph-divider-message-meta",
        (Divider::AuthorDate, _) => "graph-divider-author-date",
        (Divider::DateSha, _) => "graph-divider-date-sha",
    };
    let line = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px((HANDLE_W - LINE_W) / 2.))
        .w(px(LINE_W));
    // A `&str` over 23 bytes is copied into a shared string on every conversion: build it once
    // here, from the static name.
    let group = SharedString::new_static(name);
    let line = if held {
        line.bg(held_line())
    } else {
        line.group_hover(group.clone(), |style| style.bg(hover_line()))
    };
    div()
        .id(name)
        .group(group)
        .debug_selector(|| name.into())
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(x - HANDLE_W / 2.))
        .w(px(HANDLE_W))
        .cursor_col_resize()
        .block_mouse_except_scroll()
        .child(line)
        .on_drag(DividerDrag(divider), |_, _, _, cx| cx.new(|_| EmptyView))
        // A release over the strip or anywhere else ends the drag.
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| this.settle_columns(cx)),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| this.settle_columns(cx)),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            if event.click_count() == 2 {
                this.reset_columns(divider, cx);
            }
        }))
}

impl GraphView {
    /// Follows a drag of `divider`: it moves to `x` from the left edge of the view, within the
    /// limits of the two columns next to it. Notifies only when a width or the held edge changed,
    /// and asks for no save: that is [`GraphView::settle_columns`].
    pub(super) fn drag_divider(&mut self, divider: Divider, x: f32, cx: &mut Context<Self>) {
        let started = self.held.replace(divider) != Some(divider);
        let lanes = self.lanes();
        let chosen = drag(&self.chosen.get(), &self.budget, lanes, divider, x);
        let moved = chosen != self.chosen.get();
        if moved {
            self.columns_before.get_or_insert(self.chosen.get());
            self.chosen.set(chosen);
        }
        if started || moved {
            cx.notify();
        }
    }

    /// The pointer was released, or a reset is done: the drag is over, a width that is the
    /// default is kept as nothing, and if a width changed one [`ColumnsSettled`] is sent.
    pub(super) fn settle_columns(&mut self, cx: &mut Context<Self>) {
        let was_held = self.held.take().is_some();
        // What the widths were before the change began: a drag that ends where it started, or a
        // reset of what was never dragged, is no change.
        let before = self.columns_before.take();
        let mut after = self.chosen.get().without_defaults();
        // A drag fixes the lanes column at the width it has. When it was automatic and ends at the
        // width the history gives it, it stays automatic.
        if before.is_some_and(|before| before.graph.is_none())
            && after
                .graph
                .is_some_and(|w| (w - auto_graph_width(self.lanes())).abs() <= 0.01)
        {
            after.graph = None;
        }
        let changed = before.is_some_and(|before| before != after);
        if before.is_some() {
            self.chosen.set(after);
        }
        if changed {
            cx.emit(ColumnsSettled);
        }
        if was_held || changed || before.is_some() {
            cx.notify();
        }
    }

    /// A double-click on `divider`: the columns it moves go back to their defaults (the graph
    /// column to being chosen from the history), and the change is settled at once.
    pub(super) fn reset_columns(&mut self, divider: Divider, cx: &mut Context<Self>) {
        let chosen = reset(&self.chosen.get(), divider, self.budget.mode);
        if chosen != self.chosen.get() {
            self.columns_before.get_or_insert(self.chosen.get());
            self.chosen.set(chosen);
        }
        self.settle_columns(cx);
    }
}
