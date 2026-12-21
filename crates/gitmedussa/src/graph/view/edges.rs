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
use crate::graph::geometry::ROW_H;
// The look and the width of a strip are the shared divider's (`shell/divider/handle.rs`): one source
// for the line under the pointer, its two colours and the strip it sits in.
use crate::shell::divider::{
    held_line, hover_line, rest_line, HANDLE_WIDTH as HANDLE_W, LINE_WIDTH as LINE_W,
    REST_WIDTH as REST_W,
};
use gpui::{
    canvas, div, fill, point, prelude::*, px, size, Bounds, Context, DispatchPhase, EmptyView,
    Hitbox, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    UniformListScrollHandle, WeakEntity, Window,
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
/// release or a double-click is told to. `wip` is the list's scroll handle and the number of its
/// rows while the list has the uncommitted-changes row, `None` without it: the lines of the edges that would cut across its
/// summary leave the row out (see [`crosses_summary`]).
pub(super) fn edges_layer(
    plan: Budget,
    held: Option<Divider>,
    hovered: Rc<Cell<Option<Divider>>>,
    pressed: Rc<Cell<Option<Divider>>>,
    wip: Option<(UniformListScrollHandle, usize)>,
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
            // Where the uncommitted row is in this frame: the list has prepainted before this
            // canvas (GPUI rules L9), so its bounds and offset are this frame's.
            let row = wip.as_ref().and_then(|(list, rows)| {
                let list = list.0.borrow();
                // The row is as high as the list measured it: a device-pixel whole number at a
                // fractional scale, which is not `ROW_H` (GPUI rules P10).
                let row_h = list
                    .last_item_size
                    .filter(|_| *rows > 0)
                    .map_or(ROW_H, |size| f32::from(size.contents.height) / *rows as f32);
                let list = &list.base_handle;
                wip_span(
                    f32::from(list.bounds().top()),
                    f32::from(list.offset().y),
                    f32::from(list.max_offset().y),
                    row_h,
                )
            });
            let (view_top, view_bottom) = (f32::from(view.top()), f32::from(view.bottom()));
            for (divider, hitbox) in found.iter().flatten() {
                let gap = row.filter(|_| crosses_summary(*divider));
                let colour = if held == Some(*divider) {
                    held_line()
                } else if under == Some(*divider) {
                    hover_line()
                } else {
                    // At rest: the resting mark, one pixel wide in the border colour on the pixel
                    // left of the edge (the strip is centred on the edge), over the full height
                    // of the view. It takes no layout width, and one quad serves all the rows.
                    let left = hitbox.bounds.left() + px(HANDLE_W / 2. - REST_W);
                    for (top, bottom) in pieces(view_top, view_bottom, gap).into_iter().flatten() {
                        let mark =
                            Bounds::new(point(left, px(top)), size(px(REST_W), px(bottom - top)));
                        window.paint_quad(fill(mark, rest_line()));
                    }
                    continue;
                };
                let left = hitbox.bounds.left() + px((HANDLE_W - LINE_W) / 2.);
                for (top, bottom) in pieces(view_top, view_bottom, gap).into_iter().flatten() {
                    let line =
                        Bounds::new(point(left, px(top)), size(px(LINE_W), px(bottom - top)));
                    window.paint_quad(fill(line, colour));
                }
            }
            // One listener for the view. It sees every release in the capture phase, before any
            // element does, and does nothing unless a change is pending.
            // Each listener takes its own copy of the hitboxes: a copy costs no allocation, a
            // shared `Rc` would cost one in every frame.
            let moves = found.clone();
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
            let at_press = found.clone();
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

/// Whether `divider` runs through the summary of the uncommitted-changes row. That row's text
/// cell begins at the edge between the graph and the message and takes the rest of the row, so
/// the edges to the right of the message (and the two before it, which bound the cell, do not)
/// cut across its words.
pub(super) fn crosses_summary(divider: Divider) -> bool {
    !matches!(divider, Divider::LabelsGraph | Divider::GraphMessage)
}

/// The pieces, as `(top, bottom)`, of a line from `top` to `bottom` that leaves out `gap`: one
/// piece when the gap is not inside it, two when it is, none of the part that is gone.
pub(super) fn pieces(top: f32, bottom: f32, gap: Option<(f32, f32)>) -> [Option<(f32, f32)>; 2] {
    let Some((from, to)) = gap else {
        return [Some((top, bottom)), None];
    };
    let above = (from > top).then(|| (top, bottom.min(from)));
    let below = (to < bottom).then(|| (top.max(to), bottom));
    if above.is_some() {
        [above, below]
    } else {
        [below, None]
    }
}

/// The span of the uncommitted row in the window, from the top of the list, the list's scroll
/// offset (zero or negative, as the list holds it) and how far it can scroll; `None` when none of
/// the row is in view. The row is the first of the list, `row_h` high.
pub(super) fn wip_span(
    list_top: f32,
    offset_y: f32,
    max_offset_y: f32,
    row_h: f32,
) -> Option<(f32, f32)> {
    let top = list_top + offset_y.clamp(-max_offset_y.max(0.), 0.);
    let bottom = top + row_h;
    (bottom > list_top).then(|| (top.max(list_top), bottom))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_right_of_the_graph_cross_the_summary_and_the_first_two_do_not() {
        assert!(!crosses_summary(Divider::LabelsGraph));
        assert!(!crosses_summary(Divider::GraphMessage));
        assert!(crosses_summary(Divider::MessageRight));
        assert!(crosses_summary(Divider::AuthorDate));
        assert!(crosses_summary(Divider::DateSha));
    }

    #[test]
    fn a_line_without_a_gap_is_one_piece() {
        assert_eq!(pieces(0., 100., None), [Some((0., 100.)), None]);
    }

    #[test]
    fn a_gap_inside_the_line_leaves_two_pieces() {
        assert_eq!(
            pieces(0., 100., Some((30., 64.))),
            [Some((0., 30.)), Some((64., 100.))]
        );
    }

    #[test]
    fn a_gap_at_either_end_leaves_one_piece() {
        assert_eq!(
            pieces(30., 100., Some((30., 64.))),
            [Some((64., 100.)), None]
        );
        assert_eq!(pieces(0., 64., Some((30., 64.))), [Some((0., 30.)), None]);
    }

    #[test]
    fn a_gap_outside_the_line_or_covering_it_changes_nothing_or_removes_it() {
        assert_eq!(
            pieces(0., 100., Some((120., 154.))),
            [Some((0., 100.)), None]
        );
        assert_eq!(
            pieces(40., 100., Some((0., 34.))),
            [Some((40., 100.)), None]
        );
        assert_eq!(pieces(0., 100., Some((-10., 110.))), [None, None]);
    }

    #[test]
    fn the_uncommitted_row_is_the_first_row_of_the_list_and_moves_up_as_the_list_scrolls() {
        assert_eq!(wip_span(30., 0., 900., 34.), Some((30., 64.)));
        assert_eq!(wip_span(30., -10., 900., 34.), Some((30., 54.)));
        assert_eq!(wip_span(30., -33., 900., 34.), Some((30., 31.)));
        assert_eq!(wip_span(30., -34., 900., 34.), None);
        assert_eq!(wip_span(30., -500., 900., 34.), None);
    }

    #[test]
    fn an_offset_that_overshoots_the_ends_is_clamped_as_the_list_will_clamp_it() {
        // Positive (pulled past the top) is no offset; past the end is the end.
        assert_eq!(wip_span(30., 12., 900., 34.), Some((30., 64.)));
        assert_eq!(wip_span(30., -5000., 900., 34.), None);
        assert_eq!(wip_span(30., -5., 0., 34.), Some((30., 64.)));
    }
}
