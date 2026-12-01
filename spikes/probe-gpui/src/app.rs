//! The probe's single window: toolbar, branch panel, commit graph or diff, details, status line.

use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use probe_core::diff::{Diff, DiffLineKind};

use gpui::{
    anchored, deferred, div, point, prelude::*, px, svg, uniform_list, AnyElement, AnyWindowHandle,
    App, Context, DragMoveEvent, Entity, ExternalPaths, FocusHandle, Focusable, KeyBinding,
    MouseButton, MouseDownEvent, Pixels, Point, ScrollEvent, ScrollStrategy, SharedString,
    Subscription, UniformListScrollHandle, Window,
};
use probe_core::rows::{DateStyle, RowOptions, Rows, AVATAR_PALETTE, LANE_PALETTE};
use probe_core::snapshot::{ChipKind, RefChip, Snapshot};

use crate::bench::{self, Bench, Phase, Scenario};
use crate::graph::{self, RowGraph, ROW_H};
use crate::text_input::{InputChanged, TextInput};
use crate::theme::*;

gpui::actions!(
    probe,
    [
        Cancel,
        SelectPrev,
        SelectNext,
        SelectPageUp,
        SelectPageDown,
        SelectFirst,
        SelectLast,
        OpenDiff
    ]
);

pub const TOOLBAR_H: f32 = 44.;
pub const LEFT_W: f32 = 220.;
pub const RIGHT_W: f32 = 340.;
pub const STATUS_H: f32 = 24.;
pub const HEADER_H: f32 = 28.;
pub const CHIPS_W: f32 = 150.;
const BRANCH_ROW_H: f32 = 26.;
const AUTHOR_W: f32 = 108.;
const DATE_W: f32 = 90.;
const SHA_W: f32 = 66.;
const MENU_W: f32 = 230.;
const DIFF_ROW_H: f32 = 20.;
const DIFF_GUTTER_W: f32 = 52.;
const DIFF_MARK_W: f32 = 20.;
const DIFF_FONT: f32 = 12.;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some("Probe")),
        KeyBinding::new("up", SelectPrev, Some("Graph")),
        KeyBinding::new("down", SelectNext, Some("Graph")),
        KeyBinding::new("pageup", SelectPageUp, Some("Graph")),
        KeyBinding::new("pagedown", SelectPageDown, Some("Graph")),
        KeyBinding::new("home", SelectFirst, Some("Graph")),
        KeyBinding::new("end", SelectLast, Some("Graph")),
        KeyBinding::new("d", OpenDiff, Some("Graph")),
    ]);
}

/// A local branch listed in the left panel.
#[derive(Clone)]
struct Branch {
    name: SharedString,
    row: u32,
    is_head: bool,
}

/// Marker dragged by the graph/subject divider.
struct DividerDrag;

/// The value carried while a commit row is dragged.
#[derive(Clone)]
pub struct RowDrag {
    pub row: u32,
    label: SharedString,
}

/// The floating chip that follows the pointer during a row drag.
struct DragGhost {
    label: SharedString,
    offset: Point<Pixels>,
}

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.offset.x + px(14.))
            .pt(self.offset.y + px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(px(5.))
                    .bg(c(RAISED))
                    .border_1()
                    .border_color(c(INFO))
                    .shadow_lg()
                    .font_family(UI_FONT)
                    .text_size(px(11.5))
                    .text_color(c(TEXT))
                    .child(self.label.clone()),
            )
    }
}

/// Menu shown after a row is dropped onto another row.
struct DropMenu {
    source: u32,
    target: u32,
    position: Point<Pixels>,
}

/// Right-click menu on a commit row.
struct ContextMenu {
    row: u32,
    position: Point<Pixels>,
    submenu_open: bool,
}

pub struct ProbeView {
    pub(crate) snap: &'static Snapshot,
    rows: Rows<'static>,
    detail_rows: Rows<'static>,
    row_options: RowOptions,
    focus: FocusHandle,
    pub(crate) graph_focus: FocusHandle,
    filter: Entity<TextInput>,
    branches: Vec<Branch>,
    filtered: Vec<u32>,
    branch_scroll: UniformListScrollHandle,
    pub(crate) graph_scroll: UniformListScrollHandle,
    /// Rows exposed to the list (all of them, except while the scroll-stream bench fills it).
    pub(crate) visible_count: u32,
    graph_width: f32,
    pub(crate) selected: Option<u32>,
    context_menu: Option<ContextMenu>,
    drop_menu: Option<DropMenu>,
    last_action: Option<SharedString>,
    status: SharedString,
    // Diff view.
    diff_mode: bool,
    diff_path: Option<String>,
    diff: Option<Rc<Diff>>,
    diff_scroll: UniformListScrollHandle,
    diff_focus: FocusHandle,
    diff_h: f32,
    diff_char_w: f32,
    diff_max_chars: usize,
    // Bench mode.
    bench: Option<Bench>,
    /// `--trivial-rows`: the graph list shows one fixed short text per row, nothing from the
    /// snapshot (noise-floor control, see spikes/measure/README.md).
    trivial_rows: bool,
    window_handle: Option<AnyWindowHandle>,
    frame_times: std::collections::VecDeque<Instant>,
    _subscriptions: Vec<Subscription>,
}

impl ProbeView {
    pub fn new(snap: &'static Snapshot, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextInput::new("Filter", cx));
        let sub = cx.subscribe_in(
            &filter,
            window,
            |this, input, _: &InputChanged, _window, cx| {
                let query = input.read(cx).text().to_lowercase();
                this.apply_filter(&query);
                cx.notify();
            },
        );

        let branches = collect_local_branches(snap);
        let filtered = (0..branches.len() as u32).collect();
        Self {
            snap,
            rows: Rows::new(snap),
            detail_rows: Rows::new(snap),
            row_options: RowOptions::default(),
            focus: cx.focus_handle(),
            graph_focus: cx.focus_handle(),
            filter,
            branches,
            filtered,
            branch_scroll: UniformListScrollHandle::new(),
            graph_scroll: UniformListScrollHandle::new(),
            visible_count: snap.row_count(),
            graph_width: 360.,
            selected: None,
            context_menu: None,
            drop_menu: None,
            last_action: None,
            status: "Ready".into(),
            diff_mode: false,
            diff_path: None,
            diff: None,
            diff_scroll: UniformListScrollHandle::new(),
            diff_focus: cx.focus_handle(),
            diff_h: 0.,
            diff_char_w: 0.,
            diff_max_chars: 0,
            bench: None,
            trivial_rows: false,
            window_handle: None,
            frame_times: Default::default(),
            _subscriptions: vec![sub],
        }
    }

    /// Source and target rows of the open drop menu, if any.
    pub fn drop_menu_rows(&self) -> Option<(u32, u32)> {
        self.drop_menu.as_ref().map(|m| (m.source, m.target))
    }

    /// Labels (ref chip or short SHA) of the drop menu's source and target.
    pub fn drop_menu_labels(&self) -> Option<(String, String)> {
        self.drop_menu
            .as_ref()
            .map(|m| (self.row_label(m.source), self.row_label(m.target)))
    }

    /// Selected row, for tests.
    pub fn selected(&self) -> Option<u32> {
        self.selected
    }

    /// Number of branches shown in the left panel, for tests.
    pub fn branches_shown(&self) -> usize {
        self.filtered.len()
    }

    /// Whether the context menu is open, for tests.
    pub fn context_menu_open(&self) -> bool {
        self.context_menu.is_some()
    }

    /// Whether the Reset submenu is open, for tests.
    pub fn submenu_open(&self) -> bool {
        self.context_menu.as_ref().is_some_and(|m| m.submenu_open)
    }

    /// Graph column width in logical pixels, for tests.
    pub fn graph_width(&self) -> f32 {
        self.graph_width
    }

    /// Status line text, for tests.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Opens a UI state for screenshots (`PROBE_START`): `select`, `menu`, `submenu`, `drop`, `diff`.
    pub fn apply_start_state(&mut self, state: &str, window: &mut Window, cx: &mut Context<Self>) {
        let row = 3u32.min(self.visible_count.saturating_sub(1));
        self.select(row, cx);
        let at = point(
            px(LEFT_W + CHIPS_W + 200.),
            px(TOOLBAR_H + HEADER_H + ROW_H * (row as f32 + 0.5)),
        );
        match state {
            "menu" | "submenu" => {
                self.context_menu = Some(ContextMenu {
                    row,
                    position: at,
                    submenu_open: state == "submenu",
                })
            }
            "drop" => {
                self.drop_menu = Some(DropMenu {
                    source: 0,
                    target: row,
                    position: at,
                })
            }
            "diff" => {
                self.open_diff(window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Whether the diff view replaces the graph, for tests.
    pub fn diff_mode(&self) -> bool {
        self.diff_mode
    }

    /// The last menu action recorded (context menu or drop menu), for tests.
    pub fn last_action(&self) -> Option<&str> {
        self.last_action.as_deref()
    }

    fn apply_filter(&mut self, query: &str) {
        self.filtered.clear();
        for (i, b) in self.branches.iter().enumerate() {
            if query.is_empty() || b.name.to_lowercase().contains(query) {
                self.filtered.push(i as u32);
            }
        }
    }

    fn set_status(&mut self, text: impl Into<SharedString>) {
        self.status = text.into();
    }

    fn record_action(&mut self, text: String) {
        let text: SharedString = text.into();
        self.status = text.clone();
        self.last_action = Some(text);
    }

    /// Short label of a row: its first ref chip, else its short SHA.
    pub(crate) fn row_label(&self, row: u32) -> String {
        match self.snap.chips(row).next() {
            Some(chip) => chip.name.to_string(),
            None => self.snap.sha_hex(row)[..7].to_string(),
        }
    }

    // ---- selection and keyboard ----

    pub(crate) fn select(&mut self, row: u32, cx: &mut Context<Self>) {
        let count = self.visible_count;
        if count == 0 {
            return;
        }
        let row = row.min(count - 1);
        self.selected = Some(row);
        self.graph_scroll
            .scroll_to_item(row as usize, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn page_rows(&self) -> u32 {
        let h = f32::from(
            self.graph_scroll
                .0
                .borrow()
                .base_handle
                .bounds()
                .size
                .height,
        );
        ((h / ROW_H).floor() as u32).saturating_sub(1).max(1)
    }

    fn select_prev(&mut self, _: &SelectPrev, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.selected.map_or(0, |r| r.saturating_sub(1));
        self.select(r, cx);
    }
    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.selected.map_or(0, |r| r + 1);
        self.select(r, cx);
    }
    fn select_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        let r = self
            .selected
            .map_or(0, |r| r.saturating_sub(self.page_rows()));
        self.select(r, cx);
    }
    fn select_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.selected.map_or(0, |r| r + self.page_rows());
        self.select(r, cx);
    }
    fn select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.select(0, cx);
    }
    fn select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.select(u32::MAX, cx);
    }
    fn open_diff_action(&mut self, _: &OpenDiff, window: &mut Window, cx: &mut Context<Self>) {
        self.open_diff(window, cx);
    }

    /// `--trivial-rows` (noise-floor control): every graph row is one short fixed text.
    pub fn set_trivial_rows(&mut self, on: bool) {
        self.trivial_rows = on;
        if let Some(b) = self.bench.as_mut() {
            b.trivial_rows = on;
        }
    }

    pub fn set_diff_path(&mut self, path: Option<String>) {
        self.diff_path = path;
    }

    /// Loads and parses the diff fixture on first use, then shows the diff view.
    fn open_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.diff.is_none() {
            let Some(path) = self.diff_path.clone() else {
                self.set_status("No diff file: start with --diff <file>");
                cx.notify();
                return false;
            };
            let t = Instant::now();
            let parsed = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    Diff::parse(text).map_err(|e| format!("line {}: {}", e.line, e.message))
                });
            match parsed {
                Ok(d) => {
                    self.diff_max_chars = (0..d.len())
                        .map(|i| d.line_text(i).chars().count())
                        .max()
                        .unwrap_or(0);
                    let ms = t.elapsed().as_secs_f64() * 1000.;
                    self.set_status(format!(
                        "Diff loaded and parsed in {ms:.1} ms: {} lines, {} files",
                        group_thousands(d.len() as u64),
                        d.files().len()
                    ));
                    if let Some(b) = self.bench.as_mut() {
                        b.diff_open_ms = Some(ms);
                    }
                    self.diff = Some(Rc::new(d));
                }
                Err(e) => {
                    self.set_status(format!("Cannot open diff {path}: {e}"));
                    cx.notify();
                    return false;
                }
            }
        }
        self.context_menu = None;
        self.drop_menu = None;
        self.diff_mode = true;
        window.focus(&self.diff_focus, cx);
        cx.notify();
        true
    }

    fn close_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.diff_mode = false;
        window.focus(&self.graph_focus, cx);
        self.set_status("Back to the graph");
        cx.notify();
    }

    fn close_menus(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.drop_menu = None;
        self.set_status("Menu closed");
        cx.notify();
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if cx.has_active_drag() {
            cx.stop_active_drag(window);
            self.set_status("Drag cancelled");
        } else if self.context_menu.is_some() || self.drop_menu.is_some() {
            self.context_menu = None;
            self.drop_menu = None;
            self.set_status("Menu closed");
        } else if self.diff_mode {
            self.close_diff(window, cx);
        }
        cx.notify();
    }

    fn row_dropped(
        &mut self,
        drag: &RowDrag,
        target: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if drag.row == target {
            return;
        }
        self.context_menu = None;
        self.drop_menu = Some(DropMenu {
            source: drag.row,
            target,
            position: window.mouse_position(),
        });
        cx.notify();
    }

    // ---- mouse on rows ----

    fn row_mouse_down(&mut self, row: u32, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.graph_focus, cx);
        self.select(row, cx);
    }

    fn row_right_click(
        &mut self,
        row: u32,
        ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.graph_focus, cx);
        self.select(row, cx);
        self.context_menu = Some(ContextMenu {
            row,
            position: ev.position,
            submenu_open: false,
        });
        cx.notify();
    }

    // ---- rendering ----

    fn render_toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: &'static str, icon: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .w(px(54.))
                .h(px(38.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(c(RAISED)))
                .child(svg().path(icon).size(px(17.)).text_color(c(TEXT)))
                .child(div().text_size(px(11.)).text_color(c(MUTED)).child(label))
        };
        let sep = || div().w(px(1.)).h(px(24.)).mx(px(6.)).bg(c(HAIRLINE));
        let view = cx.entity().downgrade();
        let clicked = move |label: &'static str| {
            let view = view.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.set_status(format!("Toolbar: {label} (no behaviour in the probe)"));
                    cx.notify();
                })
                .ok();
            }
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(TOOLBAR_H))
            .bg(c(TOOLBAR))
            .border_b_1()
            .border_color(c(HAIRLINE))
            .child(button("tb-undo", "Undo", "icons/undo.svg").on_click(clicked("Undo")))
            .child(button("tb-redo", "Redo", "icons/redo.svg").on_click(clicked("Redo")))
            .child(sep())
            .child(button("tb-pull", "Pull", "icons/pull.svg").on_click(clicked("Pull")))
            .child(button("tb-push", "Push", "icons/push.svg").on_click(clicked("Push")))
            .child(sep())
            .child(button("tb-branch", "Branch", "icons/branch.svg").on_click(clicked("Branch")))
            .child(button("tb-stash", "Stash", "icons/stash.svg").on_click(clicked("Stash")))
            .child(button("tb-pop", "Pop", "icons/pop.svg").on_click(clicked("Pop")))
    }

    fn render_left(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.filtered.len();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(LEFT_W))
            .h_full()
            .bg(c(LEFT_PANEL))
            .border_r_1()
            .border_color(c(HAIRLINE))
            .child(
                div().p(px(10.)).pb(px(8.)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .h(px(30.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(c(HAIRLINE))
                        .bg(c(WINDOW))
                        .child(
                            svg()
                                .path("icons/filter.svg")
                                .size(px(14.))
                                .text_color(c(MUTED)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .debug_selector(|| "filter".into())
                                .child(self.filter.clone()),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(32.))
                    .px(px(10.))
                    .border_t_1()
                    .border_color(c(RIGHT_PANEL))
                    .child(
                        svg()
                            .path("icons/local.svg")
                            .size(px(15.))
                            .text_color(c(MUTED)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("LOCAL"),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .h(px(18.))
                            .rounded(px(9.))
                            .bg(c(RAISED))
                            .text_size(px(11.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .line_height(px(18.))
                            .child(SharedString::from(count.to_string())),
                    ),
            )
            .child(
                uniform_list(
                    "branches",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        range
                            .map(|i| {
                                let b = this.branches[this.filtered[i] as usize].clone();
                                let row = b.row;
                                let selected = this.selected == Some(row);
                                div()
                                    .id(("branch", i))
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .h(px(BRANCH_ROW_H))
                                    .pl(px(28.))
                                    .pr(px(10.))
                                    .text_size(px(12.5))
                                    .cursor_pointer()
                                    .when(selected, |d| d.bg(ca(ACCENT, 0.14)))
                                    .hover(|s| s.bg(ca(0xffffff, 0.05)))
                                    .when(b.is_head, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                                    .child(
                                        div().flex_1().min_w_0().truncate().child(b.name.clone()),
                                    )
                                    .when(b.is_head, |d| {
                                        d.child(
                                            svg()
                                                .path("icons/check.svg")
                                                .size(px(13.))
                                                .text_color(c(ACCENT)),
                                        )
                                    })
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.select(row, cx);
                                    }))
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.branch_scroll)
                .flex_1(),
            )
    }

    fn render_graph_header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let col = |w: Option<f32>, label: &'static str| {
            let d = div().pl(px(8.)).truncate().child(label);
            match w {
                Some(w) => d.flex_none().w(px(w)),
                None => d.flex_1().min_w_0(),
            }
        };
        let _ = cx;
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEADER_H))
            .pr(px(8.))
            .border_b_1()
            .border_color(c(HAIRLINE))
            .text_size(px(11.5))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(c(MUTED))
            .child(col(Some(CHIPS_W), "Branch / tag"))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(self.graph_width))
                    .h_full()
                    .flex()
                    .items_center()
                    .child(div().pl(px(8.)).child("Graph"))
                    .child(
                        div()
                            .id("graph-divider")
                            .debug_selector(|| "graph-divider".into())
                            .absolute()
                            .right(px(-4.))
                            .top_0()
                            .w(px(9.))
                            .h_full()
                            .flex()
                            .justify_center()
                            .cursor_col_resize()
                            .child(div().w(px(1.)).h_full().bg(c(HAIRLINE)))
                            .hover(|s| s.bg(ca(ACCENT, 0.25)))
                            .on_drag(DividerDrag, |_, _, _, cx| cx.new(|_| gpui::EmptyView)),
                    ),
            )
            .child(col(None, "Commit message").pl(px(12.)))
            .child(col(Some(AUTHOR_W), "Author"))
            .child(col(Some(DATE_W), "Date"))
            .child(col(Some(SHA_W), "SHA"))
    }

    fn render_graph_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.trivial_rows {
            // Noise-floor control: one short fixed text per row, nothing read from the snapshot.
            // The empty canvas only carries the first-rows timing hook; it draws nothing.
            let mut hook = self.first_rows_hook(cx);
            return range
                .map(|_| {
                    let h = hook.take();
                    div()
                        .relative()
                        .h(px(ROW_H))
                        .w_full()
                        .px_2()
                        .text_color(c(TEXT))
                        .child("Trivial row")
                        .child(
                            gpui::canvas(
                                |_, _, _| (),
                                move |_, _, w, cx| {
                                    if let Some(f) = h {
                                        f(w, cx)
                                    }
                                },
                            )
                            .absolute()
                            .size_full(),
                        )
                        .into_any_element()
                })
                .collect();
        }
        self.rows
            .fill(range.start as u32..range.end as u32, &self.row_options);
        let snap = self.snap;
        let mut out = Vec::with_capacity(self.rows.len());
        let mut hook = self.first_rows_hook(cx);
        for i in 0..self.rows.len() {
            let row = self.rows.get(i);
            let idx = row.index;
            if graph::experiment() & 4 != 0 {
                // Profiling only: an empty row of the right height.
                let h = hook.take();
                out.push(
                    div()
                        .h(px(ROW_H))
                        .w_full()
                        .child(
                            gpui::canvas(
                                |_, _, _| (),
                                move |_, _, w, cx| {
                                    if let Some(f) = h {
                                        f(w, cx)
                                    }
                                },
                            )
                            .size_full(),
                        )
                        .into_any_element(),
                );
                continue;
            }
            let author = snap.author_of(idx);
            let lane_color = LANE_PALETTE[row.node_color as usize];
            let selected = self.selected == Some(idx);
            let g = RowGraph {
                edges: row.edges.to_vec(),
                node_lane: row.node_lane,
                node_color: row.node_color,
                has_chips: !row.refs.is_empty(),
                is_merge: row.is_merge,
            };
            let chips: Vec<AnyElement> = row
                .refs
                .iter()
                .take(2)
                .map(|chip| chip_element(chip_static(snap, idx, chip), lane_color))
                .collect();
            let more = row.refs.len().saturating_sub(2);
            let date: SharedString = row.date.to_string().into();
            let sha: SharedString = row.short_sha.to_string().into();
            let muted = if selected { TEXT_SOFT } else { MUTED };
            let drag = RowDrag {
                row: idx,
                label: self.row_label(idx).into(),
            };

            let el = div()
                .id(("row", idx as usize))
                .debug_selector(|| format!("row-{idx}"))
                .flex()
                .items_center()
                .w_full()
                .h(px(ROW_H))
                .pr(px(8.))
                .when(selected, |d| d.bg(ca(ACCENT, 0.17)))
                .when(!selected, |d| d.hover(|s| s.bg(ca(0xffffff, 0.035))))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.row_mouse_down(idx, window, cx)
                    }),
                )
                .on_drag(drag, |drag: &RowDrag, offset, _window, cx| {
                    let label = drag.label.clone();
                    cx.new(|_| DragGhost { label, offset })
                })
                .drag_over::<RowDrag>(|style, _, _, _| {
                    style.bg(ca(INFO, 0.22)).border_color(c(INFO))
                })
                .on_drop(cx.listener(move |this, drag: &RowDrag, window, cx| {
                    this.row_dropped(drag, idx, window, cx)
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        this.row_right_click(idx, ev, window, cx)
                    }),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .w(px(CHIPS_W))
                        .h_full()
                        .pl(px(8.))
                        .pr(px(4.))
                        .overflow_hidden()
                        .children(chips)
                        .when(more > 0, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .h(px(18.))
                                    .rounded(px(5.))
                                    .bg(c(RAISED))
                                    .text_size(px(11.))
                                    .line_height(px(18.))
                                    .text_color(c(TEXT_SOFT))
                                    .child(SharedString::from(format!("+{more}"))),
                            )
                        }),
                )
                .child(graph::graph_cell(
                    g,
                    self.graph_width,
                    AVATAR_PALETTE[snap.avatar_color(author) as usize],
                    SharedString::new_static(snap.author_initials(author)),
                    hook.take(),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(12.))
                        .truncate()
                        .text_color(c(if row.is_merge { muted } else { TEXT }))
                        .child(SharedString::new_static(snap.subject(idx))),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(AUTHOR_W))
                        .pl(px(8.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(c(muted))
                        .child(SharedString::new_static(snap.author_name(author))),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(DATE_W))
                        .pl(px(8.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(c(muted))
                        .child(date),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(SHA_W))
                        .pl(px(8.))
                        .font_family(MONO_FONT)
                        .text_size(px(11.5))
                        .text_color(c(muted))
                        .child(sha),
                );
            out.push(el.into_any_element());
        }
        out
    }

    fn render_graph(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.visible_count as usize;
        div()
            .id("graph-pane")
            .key_context("Graph")
            .track_focus(&self.graph_focus)
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_page_up))
            .on_action(cx.listener(Self::select_page_down))
            .on_action(cx.listener(Self::select_first))
            .on_action(cx.listener(Self::select_last))
            .on_action(cx.listener(Self::open_diff_action))
            .on_drag_move(
                cx.listener(|this, ev: &DragMoveEvent<DividerDrag>, _window, cx| {
                    let x = f32::from(ev.event.position.x - ev.bounds.left()) - CHIPS_W;
                    this.graph_width = x.clamp(40., 2000.);
                    cx.notify();
                }),
            )
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c(GRAPH_BG))
            .child(self.render_graph_header(cx))
            .child(
                uniform_list(
                    "graph",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_graph_rows(range, cx)
                    }),
                )
                .track_scroll(&self.graph_scroll)
                .flex_1(),
            )
    }

    fn render_right(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .id("details")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(RIGHT_W))
            .h_full()
            .overflow_y_scroll()
            .bg(c(RIGHT_PANEL))
            .border_l_1()
            .border_color(c(HAIRLINE));
        let Some(row) = self.selected else {
            return panel.child(
                div()
                    .p(px(16.))
                    .text_color(c(MUTED))
                    .text_size(px(12.5))
                    .child("Select a commit to see its details."),
            );
        };
        let snap = self.snap;
        let author = snap.author_of(row);
        let opts = RowOptions {
            date_style: DateStyle::Absolute,
            now: None,
        };
        self.detail_rows.fill(row..row + 1, &opts);
        let r = self.detail_rows.get(0);
        let abs_date: SharedString = r.date.to_string().into();
        let lane_color = LANE_PALETTE[r.node_color as usize];
        let short: SharedString = r.short_sha.to_string().into();
        let parents: Vec<SharedString> = snap
            .parents(row)
            .iter()
            .map(|&p| SharedString::from(snap.sha_hex(p)[..7].to_string()))
            .collect();
        let chips: Vec<AnyElement> = snap
            .chips(row)
            .map(|chip| chip_element(chip, lane_color))
            .collect();
        let field = |label: &'static str, value: AnyElement| {
            div()
                .flex()
                .gap(px(12.))
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .w(px(64.))
                        .text_color(c(MUTED))
                        .flex()
                        .justify_end()
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(value))
        };
        panel
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(44.))
                    .px(px(16.))
                    .border_b_1()
                    .border_color(c(HAIRLINE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_size(px(12.)).text_color(c(MUTED)).child(
                                if snap.parents(row).len() > 1 {
                                    "Merge commit"
                                } else {
                                    "Commit"
                                },
                            ))
                            .child(
                                div()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(c(LEFT_PANEL))
                                    .border_1()
                                    .border_color(c(HAIRLINE))
                                    .font_family(MONO_FONT)
                                    .text_size(px(12.))
                                    .child(short),
                            ),
                    )
                    .child(
                        div()
                            .id("open-diff")
                            .px(px(12.))
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .bg(c(ACCENT))
                            .text_color(rgb_u(0x0d1512))
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.9))
                            .child("Open diff")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_diff_action(&OpenDiff, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(16.))
                    .pt(px(16.))
                    .pb(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(44.))
                            .rounded_full()
                            .border_2()
                            .border_color(c(lane_color))
                            .p(px(2.))
                            .child(
                                div()
                                    .size_full()
                                    .rounded_full()
                                    .bg(c(AVATAR_PALETTE[snap.avatar_color(author) as usize]))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(14.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(gpui::white())
                                    .child(SharedString::new_static(snap.author_initials(author))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(SharedString::new_static(snap.author_name(author))),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(c(MUTED))
                                    .truncate()
                                    .child(SharedString::new_static(snap.author_email(author))),
                            ),
                    ),
            )
            .child(
                div()
                    .mx(px(16.))
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(8.))
                    .bg(c(LEFT_PANEL))
                    .border_1()
                    .border_color(c(HAIRLINE))
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .child(SharedString::new_static(snap.subject(row))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(14.))
                    .text_size(px(12.))
                    .child(field(
                        "Commit",
                        div()
                            .font_family(MONO_FONT)
                            .text_size(px(11.))
                            .child(SharedString::from(snap.sha_hex(row)))
                            .into_any_element(),
                    ))
                    .child(field(
                        "Author",
                        div()
                            .child(SharedString::new_static(snap.author_name(author)))
                            .into_any_element(),
                    ))
                    .child(field(
                        "Email",
                        div()
                            .truncate()
                            .child(SharedString::new_static(snap.author_email(author)))
                            .into_any_element(),
                    ))
                    .child(field("Date", div().child(abs_date).into_any_element()))
                    .child(field(
                        if parents.len() > 1 {
                            "Parents"
                        } else {
                            "Parent"
                        },
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .font_family(MONO_FONT)
                            .text_size(px(11.5))
                            .text_color(c(INFO))
                            .children(parents)
                            .into_any_element(),
                    ))
                    .when(!chips.is_empty(), |d| {
                        d.child(field(
                            "Refs",
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(chips)
                                .into_any_element(),
                        ))
                    }),
            )
    }

    fn render_status(&mut self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(STATUS_H))
            .px(px(10.))
            .bg(c(TOOLBAR))
            .border_t_1()
            .border_color(c(HAIRLINE))
            .text_size(px(11.5))
            .text_color(c(MUTED))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.status.clone()),
            )
            .child(SharedString::from(format!(
                "{} rows",
                group_thousands(self.visible_count as u64)
            )))
            .child(SharedString::from(if self.frame_times.len() > 2 {
                format!("{} fps", self.frame_times.len())
            } else {
                "idle".to_string()
            }))
    }

    fn render_context_menu(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.context_menu.as_ref()?;
        let row = menu.row;
        let label = self.row_label(row);
        let short = self.snap.sha_hex(row)[..7].to_string();
        let submenu_open = menu.submenu_open;
        let view = cx.entity().downgrade();

        // `top_level`: hovering a top-level entry closes the Reset submenu; submenu entries must not.
        let item = |id: &'static str,
                    text: &'static str,
                    action: String,
                    danger: bool,
                    top_level: bool| {
            let view = view.clone();
            menu_item(id, text, danger)
                .on_hover({
                    let view = view.clone();
                    move |hovered, _, cx| {
                        if *hovered && top_level {
                            view.update(cx, |this, cx| {
                                if let Some(m) = this.context_menu.as_mut() {
                                    m.submenu_open = false;
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                    }
                })
                .on_click(move |_, _, cx| {
                    let action = action.clone();
                    view.update(cx, |this, cx| {
                        this.context_menu = None;
                        this.record_action(action);
                        cx.notify();
                    })
                    .ok();
                })
        };

        let reset_item = {
            let view_h = view.clone();
            menu_item("cm-reset", "Reset to this commit", false)
                .relative()
                .child(
                    div().absolute().right(px(8.)).top(px(7.)).child(
                        svg()
                            .path("icons/chevron-right.svg")
                            .size(px(14.))
                            .text_color(c(MUTED)),
                    ),
                )
                .on_hover(move |hovered, _, cx| {
                    if *hovered {
                        view_h
                            .update(cx, |this, cx| {
                                if let Some(m) = this.context_menu.as_mut() {
                                    m.submenu_open = true;
                                }
                                cx.notify();
                            })
                            .ok();
                    }
                })
                .when(submenu_open, |d| {
                    d.child(
                        menu_panel()
                            .absolute()
                            .left(px(MENU_W - 14.))
                            .top(px(-6.))
                            .w(px(160.))
                            .child(item(
                                "cm-reset-soft",
                                "Soft",
                                format!("Reset (soft) to {short}"),
                                false,
                                false,
                            ))
                            .child(item(
                                "cm-reset-mixed",
                                "Mixed",
                                format!("Reset (mixed) to {short}"),
                                false,
                                false,
                            ))
                            .child(item(
                                "cm-reset-hard",
                                "Hard",
                                format!("Reset (hard) to {short}"),
                                true,
                                false,
                            )),
                    )
                })
        };

        let panel = menu_panel()
            .id("context-menu")
            .w(px(MENU_W))
            .child(item(
                "cm-checkout",
                "Checkout this commit",
                format!("Checkout {label}"),
                false,
                true,
            ))
            .child(item(
                "cm-branch",
                "Create branch here",
                format!("Create branch at {short}"),
                false,
                true,
            ))
            .child(item(
                "cm-cherry",
                "Cherry-pick commit",
                format!("Cherry-pick {label}"),
                false,
                true,
            ))
            .child(reset_item)
            .child(item(
                "cm-edit",
                "Edit commit message",
                format!("Edit message of {short}"),
                false,
                true,
            ))
            .child(item(
                "cm-revert",
                "Revert commit",
                format!("Revert {label}"),
                false,
                true,
            ))
            .child(div().h(px(1.)).mx(px(6.)).my(px(5.)).bg(c(RAISED_BORDER)))
            .child(item(
                "cm-copy",
                "Copy commit SHA",
                format!("Copy SHA {short}"),
                false,
                true,
            ))
            .child(item(
                "cm-tag",
                "Create tag here",
                format!("Create tag at {short}"),
                false,
                true,
            ));

        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2),
        )
    }

    fn render_drop_menu(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.drop_menu.as_ref()?;
        let source = self.row_label(menu.source);
        let target = self.row_label(menu.target);
        let entries = [
            ("dm-merge", format!("Merge {source} into {target}")),
            ("dm-rebase", format!("Rebase {source} onto {target}")),
            ("dm-cherry", format!("Cherry-pick {source}")),
        ];
        let mut panel = menu_panel().id("drop-menu").min_w(px(MENU_W));
        for (id, text) in entries {
            let action = text.clone();
            panel = panel.child(
                div()
                    .id(id)
                    .debug_selector(|| id.to_string())
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(5.))
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(|s| s.bg(ca(ACCENT, 0.18)))
                    .child(SharedString::from(text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.drop_menu = None;
                        this.record_action(action.clone());
                        cx.notify();
                    })),
            );
        }
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2),
        )
    }

    fn render_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.diff_char_w == 0. {
            let ts = window.text_system();
            let id = ts.resolve_font(&gpui::font(MONO_FONT));
            self.diff_char_w = ts
                .advance(id, px(DIFF_FONT), 'm')
                .map(|s| f32::from(s.width))
                .unwrap_or(7.2);
        }
        let diff = self.diff.clone().expect("diff loaded");
        let title = format!(
            "{}  ·  {} lines  ·  {} files  ·  Esc returns to the graph",
            self.diff_path
                .as_deref()
                .and_then(|p| std::path::Path::new(p).file_name()?.to_str())
                .unwrap_or("diff"),
            group_thousands(diff.len() as u64),
            diff.files().len()
        );
        div()
            .id("diff-pane")
            .key_context("Diff")
            .track_focus(&self.diff_focus)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c(GRAPH_BG))
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _window, cx| {
                let d = ev.delta.pixel_delta(px(DIFF_ROW_H));
                let mut dx = f32::from(d.x);
                if dx == 0. && ev.modifiers.shift {
                    dx = f32::from(d.y);
                }
                if dx != 0. {
                    let view_w =
                        f32::from(this.diff_scroll.0.borrow().base_handle.bounds().size.width);
                    let content_w = (view_w - 2. * DIFF_GUTTER_W - DIFF_MARK_W).max(100.);
                    let max =
                        (this.diff_max_chars as f32 * this.diff_char_w - content_w + 40.).max(0.);
                    this.diff_h = (this.diff_h - dx).clamp(0., max);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(HEADER_H + 8.))
                    .px(px(14.))
                    .bg(c(LEFT_PANEL))
                    .border_b_1()
                    .border_color(c(HAIRLINE))
                    .text_size(px(12.))
                    .text_color(c(TEXT_SOFT))
                    .child(SharedString::from(title)),
            )
            .child(
                uniform_list(
                    "diff",
                    diff.len(),
                    cx.processor(|this, range: Range<usize>, _window, _cx| {
                        this.render_diff_rows(range)
                    }),
                )
                .track_scroll(&self.diff_scroll)
                .flex_1(),
            )
    }

    fn render_diff_rows(&mut self, range: Range<usize>) -> Vec<AnyElement> {
        let diff = self.diff.clone().expect("diff loaded");
        let cw = self.diff_char_w.max(1.);
        let view_w = f32::from(self.diff_scroll.0.borrow().base_handle.bounds().size.width);
        let view_w = if view_w > 0. { view_w } else { 2000. };
        let content_w = (view_w - 2. * DIFF_GUTTER_W - DIFF_MARK_W).max(100.);
        let first_char = (self.diff_h / cw).floor() as usize;
        let shift = self.diff_h - first_char as f32 * cw;
        let n_chars = (content_w / cw).ceil() as usize + 2;
        let lines = diff.lines();
        range
            .map(|i| {
                let line = lines[i];
                let (bg, gutter_bg, mark, mark_color, text_color, text) = match line.kind {
                    DiffLineKind::FileHeader => {
                        (c(TOOLBAR), c(TOOLBAR), "", MUTED, TEXT, diff.line_text(i))
                    }
                    DiffLineKind::HunkHeader => (
                        c(LEFT_PANEL),
                        c(LEFT_PANEL),
                        "",
                        MUTED,
                        INFO,
                        diff.line_text(i),
                    ),
                    DiffLineKind::Context => {
                        (ca(0, 0.), ca(0, 0.), "", MUTED, TEXT, diff.content(i))
                    }
                    DiffLineKind::Added => (
                        c(DIFF_ADDED_BG),
                        c(DIFF_ADDED_GUTTER),
                        "+",
                        ADDED,
                        TEXT,
                        diff.content(i),
                    ),
                    DiffLineKind::Removed => (
                        c(DIFF_REMOVED_BG),
                        c(DIFF_REMOVED_GUTTER),
                        "\u{2212}",
                        DANGER,
                        TEXT,
                        diff.content(i),
                    ),
                    DiffLineKind::NoNewline => {
                        (ca(0, 0.), ca(0, 0.), "", MUTED, MUTED, diff.line_text(i))
                    }
                };
                let visible = slice_chars(text, first_char, n_chars);
                let num = |n: Option<u32>| {
                    SharedString::from(n.map(|n| n.to_string()).unwrap_or_default())
                };
                let is_header = matches!(
                    line.kind,
                    DiffLineKind::FileHeader | DiffLineKind::HunkHeader
                );
                div()
                    .flex()
                    .w_full()
                    .h(px(DIFF_ROW_H))
                    .bg(bg)
                    .font_family(MONO_FONT)
                    .text_size(px(DIFF_FONT))
                    .line_height(px(DIFF_ROW_H))
                    .when(line.kind == DiffLineKind::FileHeader, |d| {
                        d.font_weight(gpui::FontWeight::MEDIUM)
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(DIFF_GUTTER_W))
                            .pr(px(8.))
                            .flex()
                            .justify_end()
                            .bg(gutter_bg)
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .child(num(line.old_line)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(DIFF_GUTTER_W))
                            .pr(px(8.))
                            .flex()
                            .justify_end()
                            .bg(gutter_bg)
                            .text_size(px(11.5))
                            .text_color(c(MUTED))
                            .child(num(line.new_line)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(DIFF_MARK_W))
                            .flex()
                            .justify_center()
                            .text_color(c(mark_color))
                            .child(mark),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .when(is_header, |d| d.pl(px(4.)))
                            .child(
                                div()
                                    .ml(px(-shift))
                                    .whitespace_nowrap()
                                    .text_color(c(text_color))
                                    .child(SharedString::from(visible.to_string())),
                            ),
                    )
                    .into_any_element()
            })
            .collect()
    }

    // ---- bench mode ----

    /// Starts a bench scenario. Called once, right after the window opened.
    pub fn start_bench(&mut self, mut bench: Bench, window: &mut Window, cx: &mut Context<Self>) {
        self.window_handle = Some(window.window_handle());
        bench.trivial_rows = self.trivial_rows;
        if bench.scenario == Scenario::ScrollStream {
            self.visible_count = 0;
            let total = self.snap.row_count();
            let (tx, mut rx) = futures::channel::mpsc::unbounded::<u32>();
            let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
            bench.stream_go = Some(go_tx);
            std::thread::Builder::new()
                .name("row-stream".into())
                .spawn(move || {
                    // The first batch at once, so first rows can be timed; the rest every 10 ms
                    // once scrolling has started.
                    let mut n = bench::STREAM_BATCH.min(total);
                    if tx.unbounded_send(n).is_err() || go_rx.recv().is_err() {
                        return;
                    }
                    while n < total {
                        std::thread::sleep(bench::STREAM_INTERVAL);
                        n = (n + bench::STREAM_BATCH).min(total);
                        if tx.unbounded_send(n).is_err() {
                            return;
                        }
                    }
                })
                .expect("spawn row-stream thread");
            cx.spawn(async move |this, cx| {
                while let Some(n) = rx.next().await {
                    let ok = this.update(cx, |v, cx| {
                        v.visible_count = n;
                        if n == total {
                            if let Some(b) = v.bench.as_mut() {
                                b.stream_complete_at = Some(Instant::now());
                            }
                        }
                        cx.notify();
                    });
                    if ok.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        // Watchdog: ends the run on wall-clock time even if frames stop (hidden window).
        let limit = Duration::from_secs_f64(bench.seconds + 60.);
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(limit).await;
            handle
                .update(cx, |_, window, cx| {
                    this.update(cx, |v, cx| {
                        if let Some(b) = v.bench.as_mut() {
                            b.timed_out = true;
                        }
                        v.bench_finish(window, cx);
                    })
                    .ok();
                })
                .ok();
        })
        .detach();
        self.bench = Some(bench);
    }

    /// For the first row of a frame while the bench waits for first rows: a paint callback that
    /// records the paint time and, after the frame was presented, the presented time.
    fn first_rows_hook(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Box<dyn FnOnce(&mut Window, &mut App)>> {
        let b = self.bench.as_ref()?;
        if b.phase != Phase::WaitingFirstRows {
            return None;
        }
        let weak = cx.entity().downgrade();
        Some(Box::new(move |_window, cx| {
            let paint = Instant::now();
            cx.defer(move |cx| {
                let presented = Instant::now();
                let wall = bench::epoch_ms_now();
                weak.update(cx, |v, cx| v.bench_first_rows(paint, presented, wall, cx))
                    .ok();
            });
        }))
    }

    fn bench_first_rows(
        &mut self,
        paint: Instant,
        presented: Instant,
        wall_ms: f64,
        cx: &mut Context<Self>,
    ) {
        let Some(b) = self.bench.as_mut() else { return };
        if b.phase != Phase::WaitingFirstRows {
            return;
        }
        if std::env::var_os("PROBE_DEBUG").is_some() {
            eprintln!("first rows presented {:?}", b.t0.elapsed());
        }
        b.first_rows_paint = Some(paint);
        b.first_rows_presented = Some(presented);
        b.first_rows_epoch_ms = Some(wall_ms);
        let wait = match b.scenario {
            Scenario::Startup => Duration::from_millis(500),
            Scenario::Idle => Duration::from_secs_f64(b.seconds),
            Scenario::SelectWalk => Duration::ZERO,
            _ => Duration::from_millis(1000),
        };
        b.phase = Phase::Settling;
        let scenario = b.scenario;
        let wh = self.window_handle;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            if std::env::var_os("PROBE_DEBUG").is_some() {
                if let Some(wh) = wh {
                    wh.update(cx, |_, window, _| {
                        eprintln!(
                            "settle timer fired; visible {} active {}",
                            window.is_visible(),
                            window.is_window_active()
                        )
                    })
                    .ok();
                }
            }
            // Start-up and idle end here, without needing another frame.
            if let (true, Some(wh)) = (!scenario.has_frames(), wh) {
                wh.update(cx, |_, window, cx| {
                    this.update(cx, |v, cx| v.bench_finish(window, cx)).ok();
                })
                .ok();
                return;
            }
            this.update(cx, |v, cx| {
                if let Some(b) = v.bench.as_mut() {
                    if b.phase == Phase::Settling {
                        let now = Instant::now();
                        b.phase = Phase::Measuring { start: now };
                        b.measure_start = Some(now);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Called at the start of every render.
    fn bench_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_ref() else { return };
        if std::env::var_os("PROBE_DEBUG").is_some() {
            eprintln!(
                "render {:?} phase {:?} active {}",
                b.t0.elapsed(),
                b.phase,
                window.is_window_active()
            );
        }
        let scenario = b.scenario;
        let seconds = b.seconds;
        let walk_steps = b.walk_steps;
        match b.phase {
            Phase::WaitingFirstRows | Phase::Done => return,
            Phase::Settling => {
                if scenario == Scenario::DiffScroll && !self.diff_mode {
                    self.open_diff(window, cx);
                }
                return;
            }
            Phase::Measuring { start } => {
                if !scenario.has_frames() {
                    self.bench_finish(window, cx);
                    return;
                }
                if scenario == Scenario::ScrollStream {
                    if let Some(go) = self.bench.as_mut().and_then(|b| b.stream_go.take()) {
                        go.send(()).ok();
                    }
                }
                let now = Instant::now();
                let (active, visible) = (window.is_window_active(), window.is_visible());
                if let Some(b) = self.bench.as_mut() {
                    if !active {
                        b.frames_inactive += 1;
                    }
                    if !visible {
                        b.frames_not_visible += 1;
                    }
                }
                if scenario == Scenario::SelectWalk {
                    if walk_steps >= bench::SELECT_WALK_FRAMES {
                        self.bench_finish(window, cx);
                        return;
                    }
                    let next = self.selected.map_or(0, |r| r + 1);
                    self.selected = Some(next.min(self.visible_count.saturating_sub(1)));
                    self.graph_scroll
                        .scroll_to_item(next as usize, ScrollStrategy::Nearest);
                    if let Some(b) = self.bench.as_mut() {
                        b.walk_steps += 1;
                    }
                } else {
                    let elapsed = (now - start).as_secs_f64();
                    if elapsed >= seconds {
                        self.bench_finish(window, cx);
                        return;
                    }
                    let handle = if scenario == Scenario::DiffScroll {
                        &self.diff_scroll
                    } else {
                        &self.graph_scroll
                    };
                    let state = handle.0.borrow();
                    let max = f32::from(state.base_handle.max_offset().y) as f64;
                    let y = if max > 0. {
                        (elapsed * bench::SCROLL_PX_PER_S) % max
                    } else {
                        0.
                    };
                    state.base_handle.set_offset(point(px(0.), px(-(y as f32))));
                    drop(state);
                    if let Some(b) = self.bench.as_mut() {
                        b.last_offset = y;
                        b.last_max_offset = max;
                        b.max_offset_seen = b.max_offset_seen.max(max);
                        b.offset_travelled += (y - b.prev_offset).abs();
                        b.prev_offset = y;
                        if max <= 0. {
                            b.zero_range_frames += 1;
                        }
                    }
                }
                let weak = cx.entity().downgrade();
                cx.defer(move |cx| {
                    let t = Instant::now();
                    weak.update(cx, |v, _| {
                        if let Some(b) = v.bench.as_mut() {
                            if matches!(b.phase, Phase::Measuring { .. }) {
                                b.frames.push(t);
                                b.frame_starts.push(now);
                                b.cpu_ms.push((t - now).as_secs_f64() * 1000.0);
                            }
                        }
                    })
                    .ok();
                });
                window.request_animation_frame();
            }
        }
    }

    fn bench_finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        if b.phase == Phase::Done {
            return;
        }
        b.phase = Phase::Done;
        b.measure_end = Some(Instant::now());
        let vs = window.viewport_size();
        let facts = bench::WindowFacts {
            width: f32::from(vs.width),
            height: f32::from(vs.height),
            scale_factor: window.scale_factor(),
            active: window.is_window_active(),
            visible: window.is_visible(),
            refresh_interval_ms: window.refresh_interval(cx).map(|d| d.as_secs_f64() * 1000.),
            snapshot_rows: self.snap.row_count(),
            rows_in_list: self.visible_count,
        };
        let json = bench::render_json(b, &facts);
        if let Err(e) = std::fs::write(&b.out, json) {
            eprintln!("probe-gpui: cannot write {}: {e}", b.out.display());
        }
        cx.quit();
    }

    fn render_backdrop(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.context_menu.is_none() && self.drop_menu.is_none() {
            return None;
        }
        let close_l =
            cx.listener(|this: &mut Self, _: &MouseDownEvent, _window, cx| this.close_menus(cx));
        let close_r =
            cx.listener(|this: &mut Self, _: &MouseDownEvent, _window, cx| this.close_menus(cx));
        Some(
            deferred(
                div()
                    .id("backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, close_l)
                    .on_mouse_down(MouseButton::Right, close_r),
            )
            .with_priority(1),
        )
    }
}

impl Focusable for ProbeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.graph_focus.clone()
    }
}

impl Render for ProbeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.bench_frame(window, cx);
        let now = Instant::now();
        self.frame_times.push_back(now);
        while self
            .frame_times
            .front()
            .is_some_and(|t| now - *t > Duration::from_secs(1))
        {
            self.frame_times.pop_front();
        }
        let backdrop = self.render_backdrop(cx);
        let menu = self.render_context_menu(cx);
        let drop_menu = self.render_drop_menu(cx);
        div()
            .id("probe-root")
            .key_context("Probe")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::cancel))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                let list: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();
                this.record_action(format!("File dropped: {}", list.join(", ")));
                cx.notify();
            }))
            .drag_over::<ExternalPaths>(|style, _, _, _| style.border_2().border_color(c(INFO)))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(c(WINDOW))
            .text_color(c(TEXT))
            .font_family(UI_FONT)
            .text_size(px(13.))
            .child(self.render_toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_left(cx))
                    .map(|d| {
                        if self.diff_mode {
                            d.child(self.render_diff(window, cx).into_any_element())
                        } else {
                            d.child(self.render_graph(cx).into_any_element())
                        }
                    })
                    .child(self.render_right(cx)),
            )
            .child(self.render_status())
            .children(backdrop)
            .children(menu)
            .children(drop_menu)
    }
}

fn rgb_u(hex: u32) -> gpui::Hsla {
    c(hex)
}

fn menu_panel() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .p(px(5.))
        .bg(c(RAISED))
        .border_1()
        .border_color(c(RAISED_BORDER))
        .rounded(px(8.))
        .shadow_lg()
        .occlude()
}

fn menu_item(id: &'static str, text: &'static str, danger: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(|| id.to_string())
        .flex()
        .items_center()
        .h(px(28.))
        .px(px(10.))
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(c(if danger { DANGER } else { TEXT }))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(if danger {
                ca(0xff5d5d, 0.12)
            } else {
                ca(ACCENT, 0.18)
            })
        })
        .child(text)
}

/// Re-reads a chip from the snapshot so its name is `'static` (the row's copy borrows the
/// `Rows` buffer).
fn chip_static(snap: &'static Snapshot, row: u32, chip: &RefChip<'_>) -> RefChip<'static> {
    snap.chips(row)
        .find(|c| c.name == chip.name && c.kind == chip.kind)
        .unwrap_or(RefChip {
            kind: chip.kind,
            name: "?",
            is_head: false,
            on_remote: false,
        })
}

fn chip_element(chip: RefChip<'static>, lane_color: u32) -> AnyElement {
    let (bg, border, fg, weight) = match chip.kind {
        ChipKind::Branch | ChipKind::Head if chip.is_head || chip.kind == ChipKind::Head => (
            c(lane_color),
            c(lane_color),
            c(HEAD_CHIP_TEXT),
            gpui::FontWeight::BOLD,
        ),
        ChipKind::Branch => (
            ca(lane_color, 0.16),
            ca(lane_color, 0.55),
            c(TEXT),
            gpui::FontWeight::MEDIUM,
        ),
        ChipKind::Remote => (
            ca(lane_color, 0.0),
            ca(lane_color, 0.55),
            c(TEXT),
            gpui::FontWeight::MEDIUM,
        ),
        ChipKind::Tag => (
            c(RAISED),
            c(RAISED_BORDER),
            c(TEXT),
            gpui::FontWeight::MEDIUM,
        ),
        ChipKind::Head => unreachable!(),
    };
    let icon = match chip.kind {
        ChipKind::Head => None,
        ChipKind::Branch if chip.is_head => Some("icons/check.svg"),
        ChipKind::Branch if chip.on_remote => Some("icons/remote.svg"),
        ChipKind::Branch => Some("icons/local.svg"),
        ChipKind::Remote => Some("icons/remote.svg"),
        ChipKind::Tag => Some("icons/tag.svg"),
    };
    div()
        .flex()
        .flex_shrink(1.)
        .min_w_0()
        .max_w(px(96.))
        .items_center()
        .gap(px(4.))
        .h(px(20.))
        .px(px(6.))
        .rounded(px(5.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .text_size(px(11.5))
        .font_weight(weight)
        .when_some(icon, |d, icon| {
            d.child(svg().flex_none().path(icon).size(px(11.)).text_color(fg))
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::new_static(chip.name)),
        )
        .into_any_element()
}

fn collect_local_branches(snap: &'static Snapshot) -> Vec<Branch> {
    let mut out = Vec::new();
    for row in 0..snap.row_count() {
        for chip in snap.chips(row) {
            if chip.kind == ChipKind::Branch {
                out.push(Branch {
                    name: SharedString::new_static(chip.name),
                    row,
                    is_head: chip.is_head,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// At most `n` characters of `text`, starting at character `start`.
fn slice_chars(text: &str, start: usize, n: usize) -> &str {
    let mut it = text.char_indices();
    let begin = match it.nth(start) {
        Some((i, _)) => i,
        None => return "",
    };
    let end = text[begin..]
        .char_indices()
        .nth(n)
        .map_or(text.len(), |(i, _)| begin + i);
    &text[begin..end]
}
