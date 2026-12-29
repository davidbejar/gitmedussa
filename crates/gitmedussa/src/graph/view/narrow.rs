//! The one-column graph beside an open diff: the commit graph squeezed to a strip of nodes, as the
//! mockup draws it (`docs/design/mockup/Diff.dc.html`, the `tiny` list).
//!
//! It is the same [`GraphView`] drawn another way, so it shares everything the full graph has:
//! the session and its rows, the scroll handle, the selection, the text cache and the keyboard
//! focus. Only the elements differ. There is one line down the middle of the strip and a node on
//! it for every row; the lane of the row only picks the colour of the node. No lane geometry is
//! drawn. A row is as high as a row of the full graph, so one scroll position serves both.

use super::{
    initials_disc, labels_cell, searched, selected_background, CloseOpenDiff, DiffCloseRequested,
    GraphView, Selection, KEY_CONTEXT,
};
use crate::graph::columns::{drag_narrow, narrow_shown, reset_narrow};
use crate::graph::geometry::{Item, ROW_H};
use crate::graph::rowtext::RowText;
use crate::graph::search::RowMark;
use crate::graph::snake::{bottom_y, snake_head, snake_marker};
use crate::graph::stash_snake::{clearance, tiny_box, tiny_for, tiny_marker, Side};
use crate::graph::tail::{down_piece, head_distance, row_distance, taper_len, width_at, SOLID};
use crate::graph::uncommitted::link_of_commit_row;
use crate::shell::divider::{
    held_line, hover_line, HANDLE_WIDTH as HANDLE_W, LINE_WIDTH as LINE_W,
};
use crate::theme;
use gitmedussa_core::{CommitRows, GraphLayout, RowIndex};
use gpui::{
    canvas, div, prelude::*, px, uniform_list, AnyElement, Context, DragMoveEvent, EmptyView, Hsla,
    MouseButton, MouseDownEvent, MouseUpEvent, Window,
};
use std::ops::Range;
use std::rc::Rc;

/// The width of the strip, border included (the mockup's 44 px).
pub use crate::graph::columns::NARROW_W;
/// The x of the line down the strip, row-local (the mockup's `left: 21px`).
pub(super) const LINE_X: f32 = 21.;
/// The y where the upper line ends and the lower one starts: the middle of the row.
pub(super) const MID: f32 = ROW_H / 2.;
/// The lane colour of the tail and the snake head of the work-tree row (the mockup's head
/// colour).
const HEAD_LANE: u8 = 2;
/// The payload of a drag of the edge of the one-column graph.
#[derive(Clone, Copy)]
pub(super) struct NarrowDrag;

/// The strip along the right edge of the graph that grabs it: the resize cursor, a line in the
/// accent colour under the pointer and while it is held, and a double-click that puts the strip
/// back. The border of the graph is the line at rest.
fn edge(held: bool, cx: &mut Context<GraphView>) -> impl IntoElement {
    div()
        .id("graph-narrow-edge")
        .debug_selector(|| "graph-narrow-edge".into())
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(px(HANDLE_W))
        .border_r(px(LINE_W))
        .border_color(gpui::transparent_black())
        .hover(|style| style.border_color(hover_line()))
        .cursor_col_resize()
        .block_mouse_except_scroll()
        // The accent, solid, while the edge is dragged, wherever the pointer is.
        .when(held, |edge| {
            edge.child(
                div()
                    .debug_selector(|| "graph-narrow-edge-held".into())
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(px(LINE_W))
                    .bg(held_line()),
            )
        })
        .on_drag(NarrowDrag, |_, _, _, cx| cx.new(|_| EmptyView))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                if event.click_count == 2 {
                    this.reset_narrow_edge(cx);
                }
            }),
        )
}

/// The size of a commit node and a merge dot. The work-tree row has a snake head instead, see
/// [`crate::graph::snake`], and a stash a tiny snake, see [`crate::graph::stash_snake`].
pub(super) const COMMIT_D: f32 = 22.;
const MERGE_D: f32 = 10.;
/// The ring of the background colour around a node, on each side.
pub(super) const HALO: f32 = 2.;

/// What a narrow row draws, taken from the row model.
#[derive(Clone, Copy)]
enum Kind {
    Commit,
    Merge,
}

impl GraphView {
    /// Whether the view is drawn as the one-column graph.
    pub fn is_narrow(&self) -> bool {
        self.narrow
    }

    /// Draws the view as the one-column graph (a diff is open beside it) or as the full graph
    /// again. Changes nothing else: the scroll position, the selection and the rows stay.
    pub fn set_narrow(&mut self, narrow: bool, cx: &mut Context<Self>) {
        if self.narrow != narrow {
            self.narrow = narrow;
            cx.notify();
        }
    }

    pub(super) fn render_narrow(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.hover_validate(cx);
        let len = self.list_len();
        let list = uniform_list(
            "graph-narrow-rows",
            len,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                this.narrow_rows(range, super::unix_now(), window.scale_factor(), cx)
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .debug_selector(|| "graph-narrow".into())
            .relative()
            .flex_none()
            .h_full()
            .w(px(narrow_shown(
                &self.chosen.get(),
                self.measured_width.get(),
            )))
            .flex()
            .flex_col()
            .pt(px(4.))
            .bg(theme::centre())
            .border_r_1()
            .border_color(theme::border())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<NarrowDrag>, _window, cx| {
                    this.drag_narrow(f32::from(event.event.position.x - event.bounds.left()), cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| this.settle_columns(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| this.settle_columns(cx)),
            )
            .on_action(cx.listener(Self::jump))
            .on_action(cx.listener(
                |this: &mut Self, _: &CloseOpenDiff, _window: &mut Window, cx| {
                    if this.narrow {
                        cx.emit(DiffCloseRequested);
                    } else {
                        cx.propagate();
                    }
                },
            ))
            .child(
                div()
                    .debug_selector(|| "graph-narrow-list".into())
                    .flex_1()
                    .min_h_0()
                    .child(list),
            )
            // The tooltip's listeners (see `hover`), on a canvas of the strip's size.
            .child({
                let view = cx.weak_entity();
                canvas(
                    |bounds, window, _| GraphView::hover_hitbox(bounds, window),
                    move |_, hitbox, window, cx| {
                        GraphView::hover_listen(hitbox, view, len, window, cx)
                    },
                )
                .absolute()
                .size_full()
            })
            .child(edge(self.narrow_held, cx))
            .children(self.hover_tip())
    }

    /// The edge of the strip was dragged to `x` from the left of the view: the labels column takes
    /// what the strip does not. The width is saved when the pointer is released.
    pub(super) fn drag_narrow(&mut self, x: f32, cx: &mut Context<Self>) {
        let before = self.chosen.get();
        let after = drag_narrow(&before, x, self.measured_width.get());
        if after != before {
            self.columns_before.get_or_insert(before);
            self.chosen.set(after);
        }
        self.narrow_held = true;
        cx.notify();
    }

    /// A double-click on the edge: the graph goes back to the strip, and the change is saved.
    fn reset_narrow_edge(&mut self, cx: &mut Context<Self>) {
        let before = self.chosen.get();
        let after = reset_narrow(&before);
        if after != before {
            self.columns_before.get_or_insert(before);
            self.chosen.set(after);
        }
        self.settle_columns(cx);
    }

    /// The rows of the strip for `range` (list indices). Fills the shared lane buffer for the
    /// commit rows in `range`, as the full graph does, so that "is this row on screen" stays true.
    fn narrow_rows(
        &mut self,
        range: Range<usize>,
        now: i64,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let map = self.list_map();
        let Some(session) = self.session.as_mut() else {
            return Vec::new();
        };
        let (store, layout) = session.parts();
        if self.frozen.is_none() {
            let rows = map.commit_rows(range.clone(), store.row_count());
            let mut painted = self.painted.borrow_mut();
            painted.first = rows.start;
            layout.fill_window(rows, &mut painted.window);
        }
        let searching = self.frozen.is_none() && self.search.is_active();
        self.marks.clear();
        let hoverable = !self.scrollbar.dragging();
        // The room the labels column has left of the strip, which keeps the right end.
        let labels_w = narrow_shown(&self.chosen.get(), self.measured_width.get()) - NARROW_W;
        let place = self.place.filter(|_| map.has_wip);
        let head = place.and_then(|place| place.head);
        let head_row = head.map(|h| h.row);
        let pending = place.is_some_and(|place| place.pending);
        let link_color: Hsla = theme::lane_color(head.map_or(HEAD_LANE, |h| h.color)).into();
        // The tail is as thin as it gets where it reaches the commit's circle.
        let taper = taper_len(head_row.map(|row| head_distance(row, bottom_y(scale), 0.)));
        // The label cells ask this view for the menu of Hide, Solo and Show all.
        let view = cx.weak_entity();
        let mut elements = Vec::with_capacity(range.len());
        for index in range {
            let element = match map.item(index) {
                Item::Wip => {
                    let selected = self.selected == Some(Selection::Wip);
                    // The tail to `HEAD` leaves the flat bottom of the snake head.
                    let snake = snake_head(LINE_X + labels_w + 1., scale);
                    let strip = Strip {
                        up: false,
                        up_linked: false,
                        down_linked: head_row.is_some() || pending,
                        down_top: snake.bottom,
                        up_d: 0.,
                        down_d: 0.,
                        taper,
                        link_color,
                    };
                    let row = strip_row(
                        div()
                            .debug_selector(|| "narrow-wip-row".into())
                            .when(selected, |r| r.bg(selected_background())),
                        labels_w,
                        strip,
                        Name::Wip,
                        selected,
                        hoverable,
                    )
                    .child(snake_marker(
                        snake,
                        link_color.into(),
                        "narrow-wip-node",
                        "narrow-wip-snake",
                    ));
                    row.id("narrow-wip")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                this.press_row(
                                    Selection::Wip,
                                    event.click_count,
                                    event.modifiers,
                                    window,
                                    cx,
                                )
                            }),
                        )
                        .into_any_element()
                }
                Item::Commit(row) => {
                    match super::row_text(&self.frozen, &mut self.texts, &store, row, now) {
                        Some(text) => {
                            let lane = {
                                let painted = self.painted.borrow();
                                row.checked_sub(painted.first)
                                    .and_then(|i| painted.window.get(i as usize))
                                    .map(|r| (r.node_color, r.is_merge))
                            };
                            let (color, merge) = lane.unwrap_or((0, false));
                            let stash = text.is_stash;
                            let kind = if merge { Kind::Merge } else { Kind::Commit };
                            // The tail from the uncommitted row runs down to `HEAD`'s row.
                            let link = link_of_commit_row(row, head_row, pending);
                            let row_top = row_distance(index, bottom_y(scale));
                            let strip = Strip {
                                up: index > 0,
                                up_linked: link.up,
                                down_linked: link.down,
                                down_top: MID,
                                up_d: row_top,
                                down_d: row_top + f64::from(MID),
                                taper,
                                link_color,
                            };
                            let selected = match &self.frozen {
                                Some(frozen) => frozen.selected == Some(row),
                                None => super::row_selected(self.selected, &self.picked, row),
                            };
                            let lane_color: Hsla = theme::lane_color(color).into();
                            let mark = if searching {
                                let mark = self.search.mark(store, row);
                                self.marks.push((row, mark));
                                mark
                            } else {
                                RowMark::Plain
                            };
                            let element = strip_row(
                                searched(
                                    div().debug_selector(move || format!("narrow-row-{row}")),
                                    mark,
                                    selected,
                                ),
                                labels_w,
                                strip,
                                Name::Row(row),
                                selected,
                                hoverable,
                            )
                            .when(selected, |r| {
                                r.child(
                                    div()
                                        .debug_selector(move || {
                                            format!("narrow-row-{row}-selected")
                                        })
                                        .absolute()
                                        .size_full()
                                        .bg(selected_background()),
                                )
                            })
                            .when(labels_w > 0. && !text.labels.is_empty(), |r| {
                                r.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top_0()
                                        .h(px(ROW_H))
                                        .flex()
                                        .items_center()
                                        .child(labels_cell(
                                            row, &text, lane_color, labels_w, &view,
                                        )),
                                )
                            })
                            .child(if stash {
                                // The line runs on through the row: the stash branches off it.
                                stash_marker(
                                    row,
                                    lane_color,
                                    scale,
                                    labels_w,
                                    tail_clearance(&strip, scale),
                                )
                            } else {
                                node(
                                    kind,
                                    lane_color,
                                    Some(&text),
                                    Name::Row(row),
                                    Some(row),
                                    labels_w,
                                )
                            });
                            element
                                .id(("narrow-row", row as usize))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(
                                        move |this, event: &gpui::MouseDownEvent, window, cx| {
                                            this.click_commit(
                                                row,
                                                event.click_count,
                                                event.modifiers,
                                                window,
                                                cx,
                                            )
                                        },
                                    ),
                                )
                                .into_any_element()
                        }
                        None => div().h(px(ROW_H)).into_any_element(),
                    }
                }
            };
            elements.push(element);
        }
        elements
    }
}

/// Which row of the strip a debug selector names. The selector text is built only when the
/// selector is read (debug builds and tests), never per frame in release.
#[derive(Clone, Copy)]
enum Name {
    /// The uncommitted row.
    Wip,
    /// The commit row.
    Row(RowIndex),
}

impl Name {
    /// "narrow-wip" or "narrow-row-7".
    fn prefix(self) -> String {
        match self {
            Name::Wip => "narrow-wip".to_string(),
            Name::Row(row) => format!("narrow-row-{row}"),
        }
    }
}

/// Which parts of the line a row has.
#[derive(Clone, Copy)]
struct Strip {
    /// Whether there is a line above the node (not on the first row).
    up: bool,
    /// Whether that line is the snake's tail: it leads to the work-tree row.
    up_linked: bool,
    /// Whether the line below the node is the snake's tail: it leads on to `HEAD`'s row.
    down_linked: bool,
    /// The y where the line below the node starts.
    down_top: f32,
    /// The distance along the tail from the snake head to the start of the tail above the
    /// node, and to the start of the one below it.
    up_d: f64,
    down_d: f64,
    /// The length over which the tail narrows.
    taper: f64,
    /// The colour of the tail: the lane colour of `HEAD`.
    link_color: Hsla,
}

/// A row of the strip: its height, the selection wash and the line above and below the node.
fn strip_row(
    base: gpui::Div,
    shift: f32,
    strip: Strip,
    name: Name,
    selected: bool,
    hoverable: bool,
) -> gpui::Div {
    let line = |top: f32, tail: bool, color: Hsla, which: &'static str, d: f64| {
        let len = if top < MID { MID } else { ROW_H - top };
        if tail {
            // The tail of the snake: bands, tapering, centred on the line.
            down_piece(
                move || format!("{}-link-{which}", name.prefix()),
                LINE_X + shift + 1.,
                (top, len),
                (d, strip.taper),
                color.into(),
            )
        } else {
            div()
                .absolute()
                .left(px(LINE_X + shift))
                .top(px(top))
                .h(px(len))
                .w(px(2.))
                .bg(color)
        }
    };
    let grey: Hsla = theme::input_border().into();
    let head = strip.link_color;
    base.relative()
        .flex_none()
        .w_full()
        .h(px(ROW_H))
        .when(!selected && hoverable, |r| {
            r.hover(|style| style.bg(Hsla::from(theme::text()).opacity(0.04)))
        })
        .when(strip.up, |r| {
            r.child(line(
                0.,
                strip.up_linked,
                if strip.up_linked { head } else { grey },
                "up",
                strip.up_d,
            ))
        })
        .child(line(
            strip.down_top,
            strip.down_linked,
            if strip.down_linked { head } else { grey },
            "down",
            strip.down_d,
        ))
}

/// The node of a row, centred on the line. `row` is `None` for the work-tree row.
fn node(
    kind: Kind,
    color: Hsla,
    text: Option<&Rc<RowText>>,
    name: Name,
    row: Option<RowIndex>,
    shift: f32,
) -> gpui::Div {
    let d = match kind {
        Kind::Commit => COMMIT_D,
        Kind::Merge => MERGE_D,
    };
    let halo = d + 2. * HALO;
    let inner_selector =
        |what: &'static str| move || format!("narrow-row-{}-{what}", row.unwrap_or(0));
    let ring = div()
        .size(px(d))
        .flex()
        .flex_none()
        .border_2()
        .border_color(color);
    let inner = match kind {
        Kind::Merge => ring
            .debug_selector(inner_selector("merge"))
            .rounded_full()
            .bg(color)
            .into_any_element(),
        Kind::Commit => {
            let disc = text.map(|t| initials_disc(&t.initials, t.avatar, d - 7., 8.));
            ring.debug_selector(inner_selector("avatar"))
                .p(px(1.5))
                .rounded_full()
                .bg(theme::centre())
                .children(disc)
                .into_any_element()
        }
    };
    div()
        .debug_selector(move || format!("{}-node", name.prefix()))
        .absolute()
        .left(px(LINE_X + shift + 1. - halo / 2.))
        .top(px(MID - halo / 2.))
        .size(px(halo))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::centre())
        .child(inner)
}

/// How far a stash snake in the row `strip` describes moves right, so that its head does not
/// lie on the tail of the uncommitted row: nothing when the tail does not run through the row,
/// else what clears the widest band of the tail that is in the row. A band is as wide as the
/// tail at its start, and one can start up to [`SOLID`] before the row's top, so that is where
/// the width is taken (a little more than the row needs, and never less).
fn tail_clearance(strip: &Strip, scale: f32) -> f32 {
    if !(strip.up_linked || strip.down_linked) {
        return 0.;
    }
    let widest = width_at((strip.up_d - SOLID).max(0.), strip.taper);
    clearance(&tiny_for(scale, Side::Right), widest, scale)
}

/// The marker of a stash row: the tiny snake of [`crate::graph::stash_snake`], leaning right out
/// of the line, in the lane colour, `clear` further right when the tail of the uncommitted row
/// runs through the row. The line runs on through the row.
fn stash_marker(row: RowIndex, color: Hsla, scale: f32, shift: f32, clear: f32) -> gpui::Div {
    let shape = tiny_for(scale, Side::Right);
    let place = tiny_box(LINE_X + shift + 1. + clear, &shape, scale);
    tiny_marker(
        shape,
        place,
        color.into(),
        move || format!("narrow-row-{row}-stash"),
        move || format!("narrow-row-{row}-stash-head"),
    )
}
