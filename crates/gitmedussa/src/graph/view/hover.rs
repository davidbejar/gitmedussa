//! The graph's one tooltip: over an avatar (who made the commit and, once read, who co-authored
//! it) and over the "+N" chip of the labels (every label of the commit). See ADR-0129 and
//! DES-0140, DES-0152 and DES-0153.
//!
//! **One tracked tooltip, no listener per row.** The list has one mouse-move handler. It works
//! out the row and the zone under the pointer from geometry alone ([`hover_zone`]), and a move
//! that finds the same zone as before does nothing: no redraw, no allocation. A move inside the
//! message cell finds nothing before it has looked at any row's text.
//!
//! **When it shows.** The pointer must rest on a zone for [`HOVER_DELAY`], GPUI's own delay for
//! tooltips. Only then is the tooltip drawn and the co-authors asked for ([`PeekWanted`]): a
//! pointer that passes over rows sends no request. Once a tooltip is shown, moving to another
//! zone changes it at once (and asks at once), as there is nothing to wait for; leaving every
//! zone, scrolling, a press, or a change of the rows, the labels or the hidden branches ends it.
//!
//! **The co-authors** come later than the author, from the reader of the repository (see
//! `graph::peeks`); an answer for a commit that is no longer under the pointer is dropped, and
//! an absent answer or one for a cut message leaves the author line alone.

use super::narrow::{COMMIT_D, HALO, LINE_X, MID};
use super::{chip, initials_disc, row_text, unix_now, GraphView};
use crate::graph::columns::{narrow_shown, NARROW_W};
use crate::graph::geometry::{node_square, Item, NODE};
use crate::graph::hover_zone::{more_chip_span, on_chips, row_at};
use crate::graph::rowtext::RowText;
use crate::graph::text::{avatar_color, initials};
use crate::theme;
use gitmedussa_core::{CoAuthors, CommitRows, ObjectId, PeekAnswer};
use gpui::{
    anchored, deferred, div, point, prelude::*, px, AnyElement, App, Context, DispatchPhase,
    EventEmitter, Hitbox, HitboxBehavior, Hsla, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, Pixels, Point, SharedString, Task, WeakEntity, Window,
};
use std::rc::Rc;
use std::time::Duration;

/// How long the pointer rests on a zone before the tooltip shows: the delay of GPUI's tooltips,
/// which every other tooltip of the application follows.
pub const HOVER_DELAY: Duration = Duration::from_millis(500);

/// How many co-authors the tooltip names: a commit message can carry thousands of trailers, and
/// the tooltip is built again with every frame while it shows. The rest is counted ("and 32 more").
pub const MAX_CO_AUTHORS_SHOWN: usize = 8;

/// Where the tooltip sits from the pointer.
const OFFSET: (f32, f32) = (10., 18.);

/// The graph's tooltip wants the co-authors of this commit (the one under the pointer), or
/// nothing any more (`None`). The window passes it to the co-author reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeekWanted(pub Option<ObjectId>);

impl EventEmitter<PeekWanted> for GraphView {}

/// What the pointer rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    /// An avatar of the full graph: the author part.
    Author,
    /// The "+N" chip of the full graph: the labels part.
    Labels,
    /// The avatar or the "+N" chip of the one-column graph: one tooltip, the author part and
    /// then the labels.
    Row,
}

impl Zone {
    fn has_author(self) -> bool {
        matches!(self, Zone::Author | Zone::Row)
    }

    fn has_labels(self) -> bool {
        matches!(self, Zone::Labels | Zone::Row)
    }
}

/// The row and the zone under the pointer, and what the tooltip is made from.
struct Target {
    commit: ObjectId,
    zone: Zone,
    text: Rc<RowText>,
    /// The lane colour of the commit's node (what its chips are drawn in).
    lane: u8,
    /// What the tooltip was made for: the graph is drawn another way, loaded again, or has other
    /// labels or other hidden branches when this is no longer what the view holds.
    epoch: Epoch,
    /// How far the list was scrolled.
    scroll: f32,
}

/// What the tooltip's content depends on, besides the rows themselves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Epoch {
    generation: u32,
    refs: u32,
    hidden: u32,
    narrow: bool,
    /// Whether the uncommitted-changes row is the first row: it shifts every other row by one.
    wip: bool,
}

/// The state of the tooltip, one per graph.
#[derive(Default)]
pub(super) struct Hover {
    target: Option<Target>,
    shown: bool,
    /// The wait before the tooltip shows; dropped (so cancelled) when the target changes.
    delay: Option<Task<()>>,
    /// Where the pointer last was, in the window.
    pointer: Point<Pixels>,
    /// Where the tooltip is drawn from: the pointer when the tooltip showed or moved.
    anchor: Point<Pixels>,
    /// The first co-authors of the target's commit, once read, and how many more there are.
    co_authors: Vec<SharedString>,
    co_authors_more: usize,
    /// What the last [`PeekWanted`] said.
    wanted: Option<ObjectId>,
}

impl GraphView {
    /// The hitbox of the area the tooltip tracks (the whole view, in the prepaint of the canvas
    /// that already measures it). The area is hovered when nothing blocks the mouse over it.
    pub(super) fn hover_hitbox(bounds: gpui::Bounds<Pixels>, window: &mut Window) -> Hitbox {
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    /// The listeners of the view's area, registered in the paint of the canvas: the tooltip's
    /// pair (every move of the pointer, and its leaving the window), and the right-click that
    /// asks for a row's menu ([`GraphView::row_menu_at`]). A move that is not over the area ends
    /// the tooltip; one over it is worked out from geometry ([`GraphView::hover_move`]). Three
    /// listeners for the whole list, none per row. `rows` is how many rows this frame's list
    /// holds: a press is on this frame, whatever rows came since.
    pub(super) fn hover_listen(
        hitbox: Hitbox,
        view: WeakEntity<GraphView>,
        rows: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        // A pointer that is not over the view as it is drawn now ends a tooltip that shows or
        // waits: a key was pressed (GPUI counts nothing as hovered after one), a modal opened
        // over the view, or the window lost the keyboard. A mouse move does not tell of these.
        if !hitbox.is_hovered(window) {
            let waiting = view
                .read_with(cx, |this, _| this.hover.target.is_some())
                .unwrap_or(false);
            if waiting {
                let view = view.clone();
                cx.defer(move |cx| {
                    view.update(cx, |this, cx| this.hover_clear(true, cx)).ok();
                });
            }
        }
        let exited = view.clone();
        // A right-click on a row asks for the row's menu. In the bubble phase, after the
        // elements over the view: a branch label's own menu stops the press before it gets here.
        let (pressed, pressed_over) = (view.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Right
                || !pressed_over.is_hovered(window)
            {
                return;
            }
            let asked = pressed
                .update(cx, |this, cx| this.row_menu_at(event.position, rows, cx))
                .unwrap_or(false);
            // The keyboard stays where it is: the menu takes it and gives it back. A press that
            // opens no menu focuses the graph, as any press does.
            if asked {
                window.prevent_default();
            }
        });
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let over = hitbox.is_hovered(window);
            let scale = window.scale_factor();
            view.update(cx, |this, cx| {
                if over {
                    this.hover_move(event.position, scale, cx)
                } else {
                    this.hover_clear(true, cx)
                }
            })
            .ok();
        });
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _window, cx| {
            if phase == DispatchPhase::Bubble {
                exited
                    .update(cx, |this, cx| this.hover_clear(true, cx))
                    .ok();
            }
        });
    }

    /// The pointer moved to `position` (in the window) over the view.
    fn hover_move(&mut self, position: Point<Pixels>, scale: f32, cx: &mut Context<Self>) {
        self.hover.pointer = position;
        let area = self.scroll.0.borrow().base_handle.bounds();
        let local = position - area.origin;
        let (x, y) = (f32::from(local.x), f32::from(local.y));
        let inside = x >= 0. && y >= 0. && x < f32::from(area.size.width);
        let found = if inside {
            self.zone_at(x, y, scale)
        } else {
            None
        };
        let Some(found) = found else {
            self.hover_clear(true, cx);
            return;
        };
        let same = self
            .hover
            .target
            .as_ref()
            .is_some_and(|t| t.commit == found.commit && t.zone == found.zone);
        if same {
            return;
        }
        let epoch = self.epoch();
        let scroll = self.scroll_top();
        self.hover.target = Some(Target {
            commit: found.commit,
            zone: found.zone,
            text: found.text,
            lane: found.lane,
            epoch,
            scroll,
        });
        self.hover.co_authors.clear();
        self.hover.co_authors_more = 0;
        self.hover.delay = None;
        if self.hover.shown {
            // Already showing: follow the pointer to the new zone without waiting.
            self.hover.anchor = position;
            self.hover_want(cx);
            cx.notify();
        } else {
            self.hover.delay = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(HOVER_DELAY).await;
                this.update(cx, |this, cx| this.hover_show(cx)).ok();
            }));
        }
    }

    /// The pointer has rested: show the tooltip and ask for the co-authors.
    fn hover_show(&mut self, cx: &mut Context<Self>) {
        self.hover.delay = None;
        if self.hover.target.is_none() || self.hover.shown {
            return;
        }
        self.hover.shown = true;
        self.hover.anchor = self.hover.pointer;
        self.hover_want(cx);
        cx.notify();
    }

    /// Says which commit's co-authors the tooltip wants now (none for the labels alone).
    fn hover_want(&mut self, cx: &mut Context<Self>) {
        let commit = self
            .hover
            .target
            .as_ref()
            .filter(|t| t.zone.has_author())
            .map(|t| t.commit);
        self.hover_say(commit, cx);
    }

    /// Emits [`PeekWanted`] when what is wanted changed. An event is an effect, run when the
    /// update that made it ends, so this is safe to call while a frame is being drawn.
    fn hover_say(&mut self, commit: Option<ObjectId>, cx: &mut Context<Self>) {
        if self.hover.wanted != commit {
            self.hover.wanted = commit;
            cx.emit(PeekWanted(commit));
        }
    }

    /// Ends the tooltip and anything waiting for it. `notify`: the frame is not being drawn now.
    pub(super) fn hover_clear(&mut self, notify: bool, cx: &mut Context<Self>) {
        if self.hover.target.is_none() && !self.hover.shown && self.hover.wanted.is_none() {
            return;
        }
        let was_shown = self.hover.shown;
        self.hover.target = None;
        self.hover.shown = false;
        self.hover.delay = None;
        self.hover.co_authors.clear();
        self.hover.co_authors_more = 0;
        self.hover_say(None, cx);
        if was_shown && notify {
            cx.notify();
        }
    }

    /// Called at the start of every frame of the graph: a tooltip whose scroll position, rows,
    /// labels or hidden branches are not the view's any more ends. One comparison when nothing
    /// is hovered.
    pub(super) fn hover_validate(&mut self, cx: &mut Context<Self>) {
        let Some(target) = &self.hover.target else {
            return;
        };
        let stale = target.epoch != self.epoch() || target.scroll != self.scroll_top();
        if stale {
            self.hover_clear(false, cx);
        }
    }

    fn epoch(&self) -> Epoch {
        Epoch {
            generation: self.generation,
            refs: self.refs_seen,
            hidden: self.session.as_ref().map_or(0, |s| s.hidden_version()),
            narrow: self.narrow,
            wip: self.list_map().has_wip,
        }
    }

    /// The co-author reader answered for `commit`: the tooltip takes it in when it is still
    /// about that commit.
    pub fn apply_co_authors(
        &mut self,
        commit: ObjectId,
        answer: PeekAnswer,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .hover
            .target
            .as_ref()
            .is_some_and(|t| t.commit == commit && t.zone.has_author());
        if !current || !self.hover.shown {
            return;
        }
        // A cut message and an answer that is absent leave the author line alone.
        let (names, more): (Vec<SharedString>, usize) = match answer {
            PeekAnswer::CoAuthors(CoAuthors::Known(people)) => {
                let more = people.len().saturating_sub(MAX_CO_AUTHORS_SHOWN);
                let names = people
                    .into_iter()
                    .take(MAX_CO_AUTHORS_SHOWN)
                    .map(|p| p.name.into())
                    .collect();
                (names, more)
            }
            PeekAnswer::CoAuthors(CoAuthors::MessageTruncated) | PeekAnswer::Absent => {
                (Vec::new(), 0)
            }
        };
        if names != self.hover.co_authors || more != self.hover.co_authors_more {
            self.hover.co_authors = names;
            self.hover.co_authors_more = more;
            cx.notify();
        }
    }

    /// Ends the tooltip (the window shows another page, say).
    pub fn hide_tooltip(&mut self, cx: &mut Context<Self>) {
        self.hover_clear(true, cx);
    }

    /// Whether a tooltip is drawn now.
    pub fn tooltip_shown(&self) -> bool {
        self.hover.shown
    }

    /// The lines of the tooltip as it reads now, in order ("Author: Ada Lovelace",
    /// "Co-authors: A, B", "Labels: main, v1"); empty when no tooltip is shown.
    pub fn tooltip_lines(&self) -> Vec<String> {
        let Some(target) = self.hover.target.as_ref().filter(|_| self.hover.shown) else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if target.zone.has_author() {
            lines.push(format!("Author: {}", target.text.author));
            if !self.hover.co_authors.is_empty() {
                let mut line = format!("Co-authors: {}", self.hover.co_authors.join(", "));
                if self.hover.co_authors_more > 0 {
                    line.push_str(&format!(", and {} more", self.hover.co_authors_more));
                }
                lines.push(line);
            }
        }
        if target.zone.has_labels() && !target.text.labels.is_empty() {
            let names: Vec<&str> = target.text.labels.iter().map(|l| &*l.name).collect();
            lines.push(format!("Labels: {}", names.join(", ")));
        }
        lines
    }

    /// Where the pointer is, if it rests on a zone: from geometry alone. `x` and `y` are from
    /// the top left of the list.
    fn zone_at(&mut self, x: f32, y: f32, scale: f32) -> Option<Found> {
        if self.frozen.is_some() {
            return None;
        }
        let (index, local_y) = row_at(y, self.scroll_top())?;
        if index >= self.list_len() {
            return None;
        }
        let map = self.list_map();
        let Item::Commit(row) = map.item(index) else {
            return None;
        };
        let plan = self.budget;
        // The labels column and the node's place along the row, in the graph that is drawn.
        let (labels_w, node_hit): (f32, NodeHit) = if self.narrow {
            let labels_w = narrow_shown(&self.chosen.get(), self.measured_width.get()) - NARROW_W;
            let half = (COMMIT_D + 2. * HALO) / 2.;
            (
                labels_w,
                NodeHit::Strip {
                    centre: LINE_X + labels_w + 1.,
                    half,
                },
            )
        } else {
            (
                plan.labels,
                NodeHit::Lane {
                    left: plan.labels,
                    width: plan.graph,
                },
            )
        };
        let in_labels = x < labels_w;
        let node = {
            let painted = self.painted.borrow();
            let at = row.checked_sub(painted.first)?;
            let r = painted.window.get(at as usize)?;
            (r.node_lane, r.node_color, r.is_merge)
        };
        let on_avatar = !in_labels && !node.2 && node_hit.contains(x, local_y, node.0, scale);
        if !in_labels && !on_avatar {
            return None;
        }
        let (store, _) = self.session.as_mut()?.parts();
        let text = row_text(&self.frozen, &mut self.texts, &store, row, unix_now())?;
        let zone = if in_labels {
            let (left, right) = more_chip_span(&text.label_widths, labels_w)?;
            if !(left..right).contains(&x) || !on_chips(local_y) {
                return None;
            }
            if self.narrow {
                Zone::Row
            } else {
                Zone::Labels
            }
        } else {
            if text.is_stash {
                return None;
            }
            if self.narrow {
                Zone::Row
            } else {
                Zone::Author
            }
        };
        let commit = store.commit(row)?.id;
        Some(Found {
            commit,
            zone,
            text,
            lane: node.1,
        })
    }

    /// The tooltip, when one is shown: drawn after everything else (deferred), from the pointer.
    pub(super) fn hover_tip(&self) -> Option<AnyElement> {
        let target = self.hover.target.as_ref().filter(|_| self.hover.shown)?;
        let lane: Hsla = theme::lane_color(target.lane).into();
        let mut parts: Vec<AnyElement> = Vec::new();
        if target.zone.has_author() {
            parts.push(
                person_line(
                    "graph-tip-author",
                    "Author",
                    std::iter::once((
                        target.text.author.clone(),
                        target.text.initials.clone(),
                        target.text.avatar,
                    )),
                    0,
                )
                .into_any_element(),
            );
            if !self.hover.co_authors.is_empty() {
                parts.push(
                    person_line(
                        "graph-tip-co-authors",
                        "Co-authors",
                        self.hover.co_authors.iter().map(|name| {
                            (
                                name.clone(),
                                SharedString::from(initials(name)),
                                avatar_color(name),
                            )
                        }),
                        self.hover.co_authors_more,
                    )
                    .into_any_element(),
                );
            }
        }
        if target.zone.has_labels() && !target.text.labels.is_empty() {
            if !parts.is_empty() {
                parts.push(
                    div()
                        .h(px(1.))
                        .my(px(7.))
                        .bg(theme::border())
                        .into_any_element(),
                );
            }
            parts.push(
                div()
                    .debug_selector(|| "graph-tip-labels".into())
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(4.))
                    .py(px(1.))
                    .children(target.text.labels.iter().enumerate().map(|(i, label)| {
                        chip(label, label.name.clone(), label.width, lane)
                            .debug_selector(move || format!("graph-tip-label-{i}"))
                    }))
                    .into_any_element(),
            );
        }
        let at = self.hover.anchor + point(px(OFFSET.0), px(OFFSET.1));
        let tip = div()
            .debug_selector(|| "graph-tip".into())
            .flex()
            .flex_col()
            .max_w(px(480.))
            .px(px(9.))
            .py(px(7.))
            .rounded(px(6.))
            .bg(theme::toolbar())
            .border_1()
            .border_color(theme::border())
            .shadow_md()
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(theme::text())
            .children(parts);
        Some(
            deferred(
                anchored()
                    .position(at)
                    .snap_to_window_with_margin(px(8.))
                    .child(tip),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// What a move found.
struct Found {
    commit: ObjectId,
    zone: Zone,
    text: Rc<RowText>,
    lane: u8,
}

/// Where a commit's avatar is, in the graph that is drawn.
enum NodeHit {
    /// The full graph: the lane's square in the graph column.
    Lane { left: f32, width: f32 },
    /// The one-column graph: a disc on the line of the strip.
    Strip { centre: f32, half: f32 },
}

impl NodeHit {
    fn contains(&self, x: f32, y: f32, lane: u16, scale: f32) -> bool {
        match *self {
            NodeHit::Lane { left, width } => {
                let gx = x - left;
                let square = node_square(lane, NODE, scale);
                gx >= 0.
                    && gx < width
                    && (square.x..square.x + square.w).contains(&gx)
                    && (square.y..square.y + square.h).contains(&y)
            }
            NodeHit::Strip { centre, half } => (x - centre).abs() < half && (y - MID).abs() < half,
        }
    }
}

/// A caption and, after it, people each with a small disc of initials, separated by commas, and
/// `more` others that are only counted. The line wraps at the tooltip's width, a person never
/// breaking in two; a name wider than the tooltip is cut.
fn person_line(
    selector: &'static str,
    caption: &'static str,
    people: impl Iterator<Item = (SharedString, SharedString, u32)>,
    more: usize,
) -> gpui::Div {
    let mut line = div()
        .debug_selector(move || selector.into())
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(6.))
        .gap_y(px(2.))
        .min_h(px(20.))
        .child(
            div()
                .flex_none()
                .text_color(theme::muted())
                .child(format!("{caption}:")),
        );
    for (i, (name, letters, colour)) in people.enumerate() {
        line = line.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .whitespace_nowrap()
                .when(i > 0, |person| {
                    person.child(div().flex_none().text_color(theme::muted()).child(","))
                })
                .child(initials_disc(&letters, colour, 16., 7.))
                .child(div().flex_none().max_w(px(380.)).truncate().child(name)),
        );
    }
    if more > 0 {
        line = line.child(
            div()
                .flex_none()
                .text_color(theme::muted())
                .child(format!(", and {more} more")),
        );
    }
    line
}
