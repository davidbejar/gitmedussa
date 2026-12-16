//! The edges between the columns of the graph: the strips that grab them, how they look, and what
//! a drag, a release and a double-click do to the column widths.
//!
//! There is one strip per edge, never one per row, over the header and the list. A strip is a bare
//! element that takes the mouse, shows the resize cursor and starts the drag. How an edge looks and
//! what a release does are done by one canvas for all the strips ([`edges_layer`]), laid over the
//! view: it puts a hitbox on every strip, paints the line of the edge under the pointer (`LINE_WIDTH`
//! pixels wide, in the middle of the 6 px strip, over the full height of the view: the accent
//! colour at 60 %; at full opacity while the edge is dragged; at rest a one-pixel mark in the border colour,
//! on the pixel left of the edge), and registers one
//! mouse listener for the view (and two more: one that asks for a frame when the pointer enters or
//! leaves an edge, which nothing else would, and one that notes which strip a press was on). The
//! release listener ends a drag on a release anywhere, and puts the columns back on a double-click
//! whose press and release are on the same strip. One canvas and three listeners replace what a
//! child element and three listeners on each strip would cost in allocations in every frame (the
//! graph is the product's hot path; `tests/graph_alloc.rs` holds the bound).
//!
//! Only the held edge and the edge last painted as hovered are fields of the view, so that nothing
//! runs while nothing is dragged.
//!
//! The widths are kept in the window's [`super::SharedColumns`], not in the shared `Sizes` of the
//! other dividers: the graph keeps its own column code and its `columns.*` keys. A drag changes
//! them as the pointer moves and asks for no save; the release (over the strip or anywhere else)
//! sends one [`ColumnsSettled`], which the window saves on.

use super::{ColumnsSettled, GraphView};
use crate::graph::columns::{auto_graph_width, drag, reset, Budget, Divider, Mode};
// The look and the width of a strip are the shared divider's (`shell/divider/handle.rs`): one source
// for the line under the pointer, its two colours and the strip it sits in.
use crate::shell::divider::{
    held_line, hover_line, rest_line, HANDLE_WIDTH as HANDLE_W, LINE_WIDTH as LINE_W,
    REST_WIDTH as REST_W,
};
use gpui::{
    canvas, div, fill, point, prelude::*, px, size, Bounds, Context, DispatchPhase, EmptyView,
    Hitbox, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    WeakEntity, Window,
};
use std::cell::Cell;
use std::rc::Rc;

/// The payload of a drag of a divider between two columns.
#[derive(Clone, Copy)]
pub(super) struct DividerDrag(pub(super) Divider);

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
pub(super) fn divider_strip(divider: Divider, mode: Mode, x: f32) -> impl IntoElement {
    let name = match (divider, mode) {
        (Divider::LabelsGraph, _) => "graph-divider-labels-graph",
        (Divider::GraphMessage, _) => "graph-column-resize",
        (Divider::MessageRight, Mode::Wide) => "graph-divider-message-author",
        (Divider::MessageRight, Mode::Compact) => "graph-divider-message-meta",
        (Divider::AuthorDate, _) => "graph-divider-author-date",
        (Divider::DateSha, _) => "graph-divider-date-sha",
    };
    div()
        .id(name)
        .debug_selector(|| name.into())
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(x - HANDLE_W / 2.))
        .w(px(HANDLE_W))
        .cursor_col_resize()
        .block_mouse_except_scroll()
        .on_drag(DividerDrag(divider), |_, _, _, cx| cx.new(|_| EmptyView))
}

/// The edge whose strip the pointer is over, if any.
fn under_pointer(found: &Hitboxes, window: &Window) -> Option<Divider> {
    found
        .iter()
        .flatten()
        .find(|(_, hitbox)| hitbox.is_hovered(window))
        .map(|(divider, _)| *divider)
}

/// The edges of a frame: each divider the layout has, with the hitbox laid on its strip.
type Hitboxes = [Option<(Divider, Hitbox)>; ALL_DIVIDERS.len()];

/// The canvas laid over the view, after the list and the strips, for all the edges: see the
/// module's documentation. `held` is the edge being dragged; `release` is the view, which a
/// release or a double-click is told to.
pub(super) fn edges_layer(
    plan: Budget,
    held: Option<Divider>,
    hovered: Rc<Cell<Option<Divider>>>,
    pressed: Rc<Cell<Option<Divider>>>,
    release: WeakEntity<GraphView>,
) -> impl IntoElement {
    canvas(
        move |view: Bounds<Pixels>, window, _| {
            let mut found: Hitboxes = Default::default();
            for (slot, divider) in found.iter_mut().zip(ALL_DIVIDERS) {
                if let Some(x) = plan.divider_x(divider) {
                    let strip = Bounds::new(
                        point(view.left() + px(x - HANDLE_W / 2.), view.top()),
                        size(px(HANDLE_W), view.size.height),
                    );
                    // Under the strip's own hitbox, which blocks the mouse: this one only says
                    // whether the pointer is over the strip, and is hidden by whatever covers it.
                    *slot = Some((divider, window.insert_hitbox(strip, HitboxBehavior::Normal)));
                }
            }
            found
        },
        move |view, found, window, _| {
            let under = under_pointer(&found, window);
            hovered.set(under);
            for (divider, hitbox) in found.iter().flatten() {
                let colour = if held == Some(*divider) {
                    held_line()
                } else if under == Some(*divider) {
                    hover_line()
                } else {
                    // At rest: the resting mark, one pixel wide in the border colour on the pixel
                    // left of the edge (the strip is centred on the edge), over the full height
                    // of the view. It takes no layout width, and one quad serves all the rows.
                    let mark = Bounds::new(
                        point(
                            hitbox.bounds.left() + px(HANDLE_W / 2. - REST_W),
                            view.top(),
                        ),
                        size(px(REST_W), view.size.height),
                    );
                    window.paint_quad(fill(mark, rest_line()));
                    continue;
                };
                let line = Bounds::new(
                    point(
                        hitbox.bounds.left() + px((HANDLE_W - LINE_W) / 2.),
                        view.top(),
                    ),
                    size(px(LINE_W), view.size.height),
                );
                window.paint_quad(fill(line, colour));
            }
            // One listener for the view. It sees every release in the capture phase, before any
            // element does, and does nothing unless a change is pending.
            let found = Rc::new(found);
            let moves = Rc::clone(&found);
            let view_id = window.current_view();
            // Nothing redraws when the pointer comes onto an edge or leaves it: ask for a frame
            // when it does, as an element with a hover style does.
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && under_pointer(&moves, window) != hovered.get()
                {
                    cx.notify(view_id);
                }
            });
            // Which strip a press was on, for the release to compare with: a double-click resets
            // only when its press and its release are on the same strip.
            let presses = Rc::clone(&pressed);
            let at_press = Rc::clone(&found);
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    presses.set(under_pointer(&at_press, window));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                let over = under_pointer(&found, window);
                let began = pressed.take();
                let clicks = event.click_count;
                release
                    .update(cx, |this, cx| this.released(over, began, clicks, cx))
                    .ok();
            });
        },
    )
    .absolute()
    .size_full()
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
        let was_held = self.held.take().is_some() | std::mem::take(&mut self.narrow_held);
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

    /// The left button was released, `clicks` being the system's click count, with the pointer over
    /// the strip of `over` (if over one) and the press having been on the strip of `began`. The
    /// second click of a double-click puts the columns back when its press and its release are on
    /// the same strip, unless the press went on to drag; any release ends a drag.
    pub(super) fn released(
        &mut self,
        over: Option<Divider>,
        began: Option<Divider>,
        clicks: usize,
        cx: &mut Context<Self>,
    ) {
        match over {
            Some(divider) if clicks == 2 && began == over && self.held.is_none() => {
                self.reset_columns(divider, cx)
            }
            _ => self.settle_columns(cx),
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
