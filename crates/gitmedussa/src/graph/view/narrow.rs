//! The one-column graph beside an open diff: the commit graph squeezed to a strip of nodes, as the
//! mockup draws it (`docs/design/mockup/Diff.dc.html`, the `tiny` list).
//!
//! It is the same [`GraphView`] drawn another way, so it shares everything the full graph has:
//! the session and its rows, the scroll handle, the selection, the text cache and the keyboard
//! focus. Only the elements differ. There is one line down the middle of the strip and a node on
//! it for every row; the lane of the row only picks the colour of the node. No lane geometry is
//! drawn. A row is as high as a row of the full graph, so one scroll position serves both.

use super::{
    initials_disc, searched, selected_background, CloseOpenDiff, DiffCloseRequested, GraphView,
    Selection, KEY_CONTEXT,
};
use crate::graph::geometry::{Item, ROW_H};
use crate::graph::rowtext::RowText;
use crate::graph::search::RowMark;
use crate::graph::snake::{bottom_y, snake_head, snake_marker};
use crate::graph::tail::{down_piece, head_distance, row_distance, taper_len};
use crate::graph::uncommitted::link_of_commit_row;
use crate::theme;
use gitmedussa_core::{CommitRows, GraphLayout, RowIndex};
use gpui::{div, prelude::*, px, uniform_list, AnyElement, Context, Hsla, MouseButton, Window};
use std::ops::Range;
use std::rc::Rc;

/// The width of the strip, border included (the mockup's 44 px).
pub const NARROW_W: f32 = 44.;
/// The x of the line down the strip, row-local (the mockup's `left: 21px`).
const LINE_X: f32 = 21.;
/// The y where the upper line ends and the lower one starts: the middle of the row.
const MID: f32 = ROW_H / 2.;
/// The lane colour of the tail and the snake head of the work-tree row (the mockup's head
/// colour).
const HEAD_LANE: u8 = 2;
/// The size of a commit node, a merge dot and a stash square. The work-tree row has a snake head
/// instead, see [`crate::graph::snake`].
const COMMIT_D: f32 = 22.;
const MERGE_D: f32 = 10.;
const STASH_D: f32 = 12.;
/// The ring of the background colour around a node, on each side.
const HALO: f32 = 2.;

/// What a narrow row draws, taken from the row model.
#[derive(Clone, Copy)]
enum Kind {
    Commit,
    Merge,
    Stash,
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
            .size_full()
            .flex()
            .flex_col()
            .pt(px(4.))
            .bg(theme::centre())
            .border_r_1()
            .border_color(theme::border())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(
                |this: &mut Self, _: &CloseOpenDiff, _window: &mut Window, cx| {
                    if this.narrow {
                        cx.emit(DiffCloseRequested);
                    } else {
                        cx.propagate();
                    }
                },
            ))
            .child(div().flex_1().min_h_0().child(list))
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
        let place = self.place.filter(|_| map.has_wip);
        let head = place.and_then(|place| place.head);
        let head_row = head.map(|h| h.row);
        let pending = place.is_some_and(|place| place.pending);
        let link_color: Hsla = theme::lane_color(head.map_or(HEAD_LANE, |h| h.color)).into();
        // The tail is as thin as it gets where it reaches the commit's circle.
        let taper = taper_len(head_row.map(|row| head_distance(row, bottom_y(scale), 0.)));
        let mut elements = Vec::with_capacity(range.len());
        for index in range {
            let element = match map.item(index) {
                Item::Wip => {
                    let selected = self.selected == Some(Selection::Wip);
                    // The tail to `HEAD` leaves the flat bottom of the snake head.
                    let snake = snake_head(LINE_X + 1., scale);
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
                            let kind = if stash {
                                Kind::Stash
                            } else if merge {
                                Kind::Merge
                            } else {
                                Kind::Commit
                            };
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
                            .child(node(
                                kind,
                                lane_color,
                                Some(&text),
                                Name::Row(row),
                                Some(row),
                            ));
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
                LINE_X + 1.,
                (top, len),
                (d, strip.taper),
                color.into(),
            )
        } else {
            div()
                .absolute()
                .left(px(LINE_X))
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
) -> gpui::Div {
    let d = match kind {
        Kind::Commit => COMMIT_D,
        Kind::Merge => MERGE_D,
        Kind::Stash => STASH_D,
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
        Kind::Stash => ring
            .debug_selector(inner_selector("stash"))
            .rounded(px(3.))
            .border_dashed()
            .bg(theme::centre())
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
        .left(px(LINE_X + 1. - halo / 2.))
        .top(px(MID - halo / 2.))
        .size(px(halo))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::centre())
        .child(inner)
}
