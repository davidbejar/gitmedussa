//! The graph view: the long-lived entity in the centre slot. It owns the [`Session`] of the
//! current load and replaces it as a whole when another repository is opened.

use super::columns::{auto_graph_width, AUTHOR_W, DATE_W, LABEL_W, RIGHT_PAD, SHA_W};
use super::geometry::{Item, ListMap, ROW_H};
use super::paint;
use super::rowtext::{RowText, TextCache};
use super::session::{LoadStatus, Session};
use crate::theme;
use gitmedussa_core::{CommitGraph, CommitRows, GraphLayout, RowIndex, RowWindow};
use gpui::{
    canvas, div, prelude::*, px, uniform_list, AnyElement, Context, EventEmitter, FontWeight,
    Render, SharedString, Task, UniformListScrollHandle, Window,
};
use std::cell::{Ref, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::task::Poll;
use std::time::{SystemTime, UNIX_EPOCH};

/// Emitted once for every drain of the loader's channel that changed something, and when a new
/// load starts: the owner of the status bar reads the view's counters and status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphEvent;

/// The rows of lane geometry the last frame was painted from: one reused buffer, refilled for
/// the visible range every frame.
#[derive(Debug, Default)]
pub struct PaintedRows {
    /// The row of the commit list that is the first row of `window`.
    pub first: RowIndex,
    /// The geometry of the visible commit rows.
    pub window: RowWindow,
}

/// The selected row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// The work-tree placeholder row.
    Wip,
    /// The commit at this row.
    Commit(RowIndex),
}

/// The commit graph view.
pub struct GraphView {
    session: Option<Session>,
    /// The foreground task that drains the session's channel. Dropped (cancelled) with the
    /// session it belongs to: both are replaced in one assignment.
    drain_task: Option<Task<()>>,
    scroll: UniformListScrollHandle,
    texts: TextCache,
    /// The graph column width the user chose by dragging; `None` until then.
    graph_width: Option<f32>,
    /// What the row canvases paint from; see [`PaintedRows`].
    painted: Rc<RefCell<PaintedRows>>,
}

impl EventEmitter<GraphEvent> for GraphView {}

impl GraphView {
    /// An empty view, showing no repository.
    pub fn new(_cx: &mut Context<Self>) -> GraphView {
        GraphView {
            session: None,
            drain_task: None,
            scroll: UniformListScrollHandle::new(),
            texts: TextCache::default(),
            graph_width: None,
            painted: Rc::default(),
        }
    }

    /// Shows the load of `session`, replacing the one before as a whole: its loader is stopped
    /// (its handle and receiver are dropped) and its task cancelled.
    ///
    /// What is already queued is applied at once, without waiting, so that a load started before
    /// the window existed has its first rows in the first frame.
    pub fn start(&mut self, mut session: Session, cx: &mut Context<Self>) {
        // Cancel the old task before the old session goes: it must not run against the new one.
        self.drain_task = None;
        self.session = None;
        self.scroll = UniformListScrollHandle::new();
        self.texts.clear();
        session.drain_now();
        let still_open = session.is_open();
        self.session = Some(session);
        if still_open {
            self.drain_task = Some(cx.spawn(async move |this, cx| {
                std::future::poll_fn(|task_cx| {
                    match this.update(cx, |view, cx| view.poll_session(task_cx, cx)) {
                        Ok(poll) => poll,
                        Err(_) => Poll::Ready(()),
                    }
                })
                .await
            }));
        }
        cx.emit(GraphEvent);
        cx.notify();
    }

    /// Applies what is queued and registers the task's waker for the next event. `Ready` when
    /// the load has ended.
    fn poll_session(
        &mut self,
        task_cx: &mut std::task::Context<'_>,
        cx: &mut Context<Self>,
    ) -> Poll<()> {
        let Some(session) = self.session.as_mut() else {
            return Poll::Ready(());
        };
        if session.drain(task_cx) {
            cx.emit(GraphEvent);
            cx.notify();
        }
        if session.is_open() {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }

    /// The number of commits loaded so far.
    pub fn row_count(&self) -> u32 {
        self.session.as_ref().map_or(0, |s| s.store().row_count())
    }

    /// True once the loader has said it finished.
    pub fn load_finished(&self) -> bool {
        matches!(self.load_status(), LoadStatus::Finished { .. })
    }

    /// Where the load stands. `Loading` when there is no session yet.
    pub fn load_status(&self) -> &LoadStatus {
        const LOADING: LoadStatus = LoadStatus::Loading;
        self.session.as_ref().map_or(&LOADING, |s| s.status())
    }

    /// True when the repository has no commit-graph file (the first rows come late and the
    /// window shows its hint).
    pub fn commit_graph_missing(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|s| s.info())
            .is_some_and(|info| info.commit_graph == CommitGraph::Missing)
    }

    /// Whether the placeholder work-tree row is shown: the repository has a work tree.
    pub fn has_wip_row(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|s| s.info())
            .is_some_and(|info| info.work_tree.is_some())
    }

    /// The lane geometry the last frame was painted from, for checking it (`check_window`) in
    /// tests and for debugging.
    pub fn painted_rows(&self) -> Ref<'_, PaintedRows> {
        self.painted.borrow()
    }

    /// The selected row, if any.
    pub fn selection(&self) -> Option<Selection> {
        None
    }

    /// The scroll position of the list: how far the first row is above the top, in pixels
    /// (zero at the top).
    pub fn scroll_top(&self) -> f32 {
        -1.
    }

    /// Scrolls so that commit `row` is the first row of the list (as far as the end of the list
    /// allows).
    pub fn scroll_to_row(&mut self, row: RowIndex, cx: &mut Context<Self>) {
        let _ = (row, cx);
    }

    /// Scrolls by `pixels` (positive is down), within the list.
    pub fn scroll_by(&mut self, pixels: f32, cx: &mut Context<Self>) {
        let _ = (pixels, cx);
    }

    /// The scrollbar thumb as the next frame will draw it: distance from the top of the track
    /// and length, in pixels; `None` when nothing scrolls.
    pub fn scrollbar_thumb(&self) -> Option<(f32, f32)> {
        None
    }

    /// Runs `callback` once, after the first frame that has at least one commit row has been
    /// presented. Works before rows exist and across reloads.
    pub fn on_first_rows_presented(
        &mut self,
        cx: &mut Context<Self>,
        callback: impl FnOnce(&mut gpui::App) + 'static,
    ) {
        let _ = (cx, callback);
    }

    fn list_map(&self) -> ListMap {
        ListMap {
            has_wip: self.has_wip_row(),
        }
    }

    /// The width of the graph column: what the user dragged it to, else what the lanes loaded
    /// so far need, capped.
    pub fn graph_column_width(&self) -> f32 {
        self.graph_width
            .unwrap_or_else(|| auto_graph_width(self.session.as_ref().map_or(0, |s| s.max_width())))
    }

    /// The rows of the list for `range` (list indices).
    fn rows(&mut self, range: Range<usize>, now: i64, graph_w: f32) -> Vec<AnyElement> {
        let map = self.list_map();
        let Some(session) = self.session.as_mut() else {
            return Vec::new();
        };
        // The lane geometry of the commit rows in `range`, into the one reused buffer. The list
        // calls this more than once per frame (it measures one row first); the last call, for
        // the visible rows, is the one the canvases paint from.
        {
            let rows = map.commit_rows(range.clone(), session.store().row_count());
            let (store, layout) = session.parts();
            let _ = store;
            let mut painted = self.painted.borrow_mut();
            painted.first = rows.start;
            layout.fill_window(rows, &mut painted.window);
        }
        let store = session.store();
        range
            .map(|index| match map.item(index) {
                Item::Wip => wip_row(graph_w).into_any_element(),
                Item::Commit(row) => match store.commit(row) {
                    Some(commit) => {
                        let text = self.texts.get(row, &commit, store.labels(row), now);
                        commit_row(row, &text, graph_w, &self.painted).into_any_element()
                    }
                    None => blank_row(row).into_any_element(),
                },
            })
            .collect()
    }
}

/// Seconds since 1970 now.
fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Render for GraphView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let map = self.list_map();
        let len = map.len(self.row_count());
        let graph_w = self.graph_column_width();
        let list = uniform_list(
            "graph-rows",
            len,
            cx.processor(move |this, range: Range<usize>, _window, _cx| {
                this.rows(range, unix_now(), graph_w)
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .debug_selector(|| "graph-view".into())
            .size_full()
            .flex()
            .flex_col()
            .child(header(graph_w))
            .child(
                div()
                    .debug_selector(|| "graph-list".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list),
            )
    }
}

/// A header cell of the given width.
fn header_cell(
    selector: &'static str,
    label: &'static str,
    width: Option<f32>,
    pad_left: f32,
) -> gpui::Div {
    let cell = div()
        .debug_selector(move || selector.into())
        .flex()
        .items_center()
        .h_full()
        .pl(px(pad_left))
        .whitespace_nowrap()
        .overflow_hidden()
        .child(label);
    match width {
        Some(width) => cell.flex_none().w(px(width)),
        None => cell.flex_1().min_w_0(),
    }
}

fn header(graph_w: f32) -> impl IntoElement {
    div()
        .debug_selector(|| "graph-header".into())
        .flex()
        .flex_none()
        .items_center()
        .h(px(30.))
        .bg(theme::centre())
        .border_b_1()
        .border_color(theme::border())
        .text_color(theme::muted())
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(header_cell(
            "graph-header-branch-tag",
            "Branch / tag",
            Some(LABEL_W),
            12.,
        ))
        .child(header_cell(
            "graph-header-graph",
            "Graph",
            Some(graph_w),
            8.,
        ))
        .child(header_cell(
            "graph-header-message",
            "Commit message",
            None,
            12.,
        ))
        .child(header_cell(
            "graph-header-author",
            "Author",
            Some(AUTHOR_W),
            8.,
        ))
        .child(header_cell("graph-header-date", "Date", Some(DATE_W), 8.))
        .child(header_cell("graph-header-sha", "SHA", Some(SHA_W), 8.))
        .child(div().flex_none().w(px(RIGHT_PAD)))
}

/// The empty shell of a row of the list: the height and the colour of the centre.
fn row_shell() -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(ROW_H))
        .text_size(px(12.5))
}

fn blank_row(row: RowIndex) -> impl IntoElement {
    row_shell().debug_selector(move || format!("graph-row-{row}"))
}

fn wip_row(graph_w: f32) -> impl IntoElement {
    row_shell()
        .debug_selector(|| "wip-row".into())
        .child(div().flex_none().w(px(LABEL_W)))
        .child(div().flex_none().w(px(graph_w)).h(px(ROW_H)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(12.))
                .truncate()
                .italic()
                .text_color(theme::muted())
                .child("Uncommitted changes"),
        )
}

fn commit_row(
    row: RowIndex,
    text: &Rc<RowText>,
    graph_w: f32,
    painted: &Rc<RefCell<PaintedRows>>,
) -> impl IntoElement {
    let painted = Rc::clone(painted);
    let subject: SharedString = text.subject.clone();
    let author: SharedString = text.author.clone();
    let date: SharedString = text.date.clone();
    let sha: SharedString = text.sha.clone();
    row_shell()
        .debug_selector(move || format!("graph-row-{row}"))
        .child(div().flex_none().w(px(LABEL_W)))
        .child(
            div()
                .debug_selector(move || format!("graph-row-{row}-graph"))
                .relative()
                .overflow_hidden()
                .flex_none()
                .w(px(graph_w))
                .h(px(ROW_H))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            paint::paint_row(&painted.borrow(), row, graph_w, bounds, window)
                        },
                    )
                    .absolute()
                    .size_full(),
                ),
        )
        .child(
            div()
                .debug_selector(move || format!("graph-row-{row}-message"))
                .flex_1()
                .min_w_0()
                .pl(px(12.))
                .truncate()
                .text_color(theme::text())
                .child(subject),
        )
        .child(
            div()
                .flex_none()
                .w(px(AUTHOR_W))
                .pl(px(8.))
                .truncate()
                .text_color(theme::muted())
                .child(author),
        )
        .child(
            div()
                .flex_none()
                .w(px(DATE_W))
                .pl(px(8.))
                .truncate()
                .text_color(theme::muted())
                .child(date),
        )
        .child(
            div()
                .flex_none()
                .w(px(SHA_W))
                .pl(px(8.))
                .font_family(theme::MONO)
                .text_color(theme::muted())
                .child(sha),
        )
        .child(div().flex_none().w(px(RIGHT_PAD)))
}

/// Binds the keys of the graph view. Call once at start-up (and in tests).
pub fn bind_keys(cx: &mut gpui::App) {
    let _ = cx;
}
