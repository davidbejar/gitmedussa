//! The probe's single window: toolbar, branch panel, commit graph or diff, details, status line.

use std::ops::Range;

use gpui::{
    deferred, div, anchored, prelude::*, px, svg, uniform_list, AnyElement, App, Context,
    DragMoveEvent, Entity, FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, Pixels,
    Point, ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window,
};
use probe_core::rows::{DateStyle, RowOptions, Rows, AVATAR_PALETTE, LANE_PALETTE};
use probe_core::snapshot::{ChipKind, RefChip, Snapshot};

use crate::graph::{self, RowGraph, ROW_H};
use crate::text_input::{InputChanged, TextInput};
use crate::theme::*;

gpui::actions!(
    probe,
    [Cancel, SelectPrev, SelectNext, SelectPageUp, SelectPageDown, SelectFirst, SelectLast, OpenDiff]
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
        div().pl(self.offset.x + px(14.)).pt(self.offset.y + px(6.)).child(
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
    _subscriptions: Vec<Subscription>,
}

impl ProbeView {
    pub fn new(snap: &'static Snapshot, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextInput::new("Filter", cx));
        let sub = cx.subscribe_in(&filter, window, |this, input, _: &InputChanged, _window, cx| {
            let query = input.read(cx).text().to_lowercase();
            this.apply_filter(&query);
            cx.notify();
        });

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
            _subscriptions: vec![sub],
        }
    }

    /// Source and target rows of the open drop menu, if any.
    pub fn drop_menu_rows(&self) -> Option<(u32, u32)> {
        self.drop_menu.as_ref().map(|m| (m.source, m.target))
    }

    /// Labels (ref chip or short SHA) of the drop menu's source and target.
    pub fn drop_menu_labels(&self) -> Option<(String, String)> {
        self.drop_menu.as_ref().map(|m| (self.row_label(m.source), self.row_label(m.target)))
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
        self.graph_scroll.scroll_to_item(row as usize, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn page_rows(&self) -> u32 {
        let h = f32::from(self.graph_scroll.0.borrow().base_handle.bounds().size.height);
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
        let r = self.selected.map_or(0, |r| r.saturating_sub(self.page_rows()));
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
    fn open_diff_action(&mut self, _: &OpenDiff, _: &mut Window, cx: &mut Context<Self>) {
        self.set_status("Diff view: not built yet");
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
        }
        cx.notify();
    }

    fn row_dropped(&mut self, drag: &RowDrag, target: u32, window: &mut Window, cx: &mut Context<Self>) {
        if drag.row == target {
            return;
        }
        self.context_menu = None;
        self.drop_menu = Some(DropMenu { source: drag.row, target, position: window.mouse_position() });
        cx.notify();
    }

    // ---- mouse on rows ----

    fn row_mouse_down(&mut self, row: u32, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.graph_focus, cx);
        self.select(row, cx);
    }

    fn row_right_click(&mut self, row: u32, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.graph_focus, cx);
        self.select(row, cx);
        self.context_menu = Some(ContextMenu { row, position: ev.position, submenu_open: false });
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
                        .child(svg().path("icons/filter.svg").size(px(14.)).text_color(c(MUTED)))
                        .child(self.filter.clone()),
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
                    .child(svg().path("icons/local.svg").size(px(15.)).text_color(c(MUTED)))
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
                                    .child(div().flex_1().min_w_0().truncate().child(b.name.clone()))
                                    .when(b.is_head, |d| {
                                        d.child(svg().path("icons/check.svg").size(px(13.)).text_color(c(ACCENT)))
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

    fn render_graph_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.rows.fill(range.start as u32..range.end as u32, &self.row_options);
        let snap = self.snap;
        let mut out = Vec::with_capacity(self.rows.len());
        for i in 0..self.rows.len() {
            let row = self.rows.get(i);
            let idx = row.index;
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
            let drag = RowDrag { row: idx, label: self.row_label(idx).into() };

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
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| this.row_mouse_down(idx, window, cx)),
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
                    None,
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
            .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DividerDrag>, _window, cx| {
                let x = f32::from(ev.event.position.x - ev.bounds.left()) - CHIPS_W;
                this.graph_width = x.clamp(40., 2000.);
                cx.notify();
            }))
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
                    cx.processor(|this, range: Range<usize>, _window, cx| this.render_graph_rows(range, cx)),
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
        let opts = RowOptions { date_style: DateStyle::Absolute, now: None };
        self.detail_rows.fill(row..row + 1, &opts);
        let r = self.detail_rows.get(0);
        let abs_date: SharedString = r.date.to_string().into();
        let lane_color = LANE_PALETTE[r.node_color as usize];
        let short: SharedString = r.short_sha.to_string().into();
        let parents: Vec<SharedString> =
            snap.parents(row).iter().map(|&p| SharedString::from(snap.sha_hex(p)[..7].to_string())).collect();
        let chips: Vec<AnyElement> =
            snap.chips(row).map(|chip| chip_element(chip, lane_color)).collect();
        let field = |label: &'static str, value: AnyElement| {
            div()
                .flex()
                .gap(px(12.))
                .items_start()
                .child(div().flex_none().w(px(64.)).text_color(c(MUTED)).flex().justify_end().child(label))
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
                                if snap.parents(row).len() > 1 { "Merge commit" } else { "Commit" },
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
                        div().child(SharedString::new_static(snap.author_name(author))).into_any_element(),
                    ))
                    .child(field(
                        "Email",
                        div().truncate().child(SharedString::new_static(snap.author_email(author))).into_any_element(),
                    ))
                    .child(field("Date", div().child(abs_date).into_any_element()))
                    .child(field(
                        if parents.len() > 1 { "Parents" } else { "Parent" },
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
                            div().flex().flex_wrap().gap(px(4.)).children(chips).into_any_element(),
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
            .child(div().flex_1().min_w_0().truncate().child(self.status.clone()))
            .child(SharedString::from(format!(
                "{} rows",
                group_thousands(self.visible_count as u64)
            )))
    }

    fn render_context_menu(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.context_menu.as_ref()?;
        let row = menu.row;
        let label = self.row_label(row);
        let short = self.snap.sha_hex(row)[..7].to_string();
        let submenu_open = menu.submenu_open;
        let view = cx.entity().downgrade();

        let item = |id: &'static str, text: &'static str, action: String, danger: bool| {
            let view = view.clone();
            menu_item(id, text, danger)
                .on_hover({
                    let view = view.clone();
                    move |hovered, _, cx| {
                        if *hovered {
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
                    div()
                        .absolute()
                        .right(px(8.))
                        .top(px(7.))
                        .child(svg().path("icons/chevron-right.svg").size(px(14.)).text_color(c(MUTED))),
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
                            .child(item("cm-reset-soft", "Soft", format!("Reset (soft) to {short}"), false))
                            .child(item("cm-reset-mixed", "Mixed", format!("Reset (mixed) to {short}"), false))
                            .child(item("cm-reset-hard", "Hard", format!("Reset (hard) to {short}"), true)),
                    )
                })
        };

        let panel = menu_panel()
            .id("context-menu")
            .w(px(MENU_W))
            .child(item("cm-checkout", "Checkout this commit", format!("Checkout {label}"), false))
            .child(item("cm-branch", "Create branch here", format!("Create branch at {short}"), false))
            .child(item("cm-cherry", "Cherry-pick commit", format!("Cherry-pick {label}"), false))
            .child(reset_item)
            .child(item("cm-edit", "Edit commit message", format!("Edit message of {short}"), false))
            .child(item("cm-revert", "Revert commit", format!("Revert {label}"), false))
            .child(div().h(px(1.)).mx(px(6.)).my(px(5.)).bg(c(RAISED_BORDER)))
            .child(item("cm-copy", "Copy commit SHA", format!("Copy SHA {short}"), false))
            .child(item("cm-tag", "Create tag here", format!("Create tag at {short}"), false));

        Some(
            deferred(anchored().position(menu.position).snap_to_window_with_margin(px(8.)).child(panel))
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
            deferred(anchored().position(menu.position).snap_to_window_with_margin(px(8.)).child(panel))
                .with_priority(2),
        )
    }

    fn render_backdrop(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.context_menu.is_none() && self.drop_menu.is_none() {
            return None;
        }
        let close_l = cx.listener(|this: &mut Self, _: &MouseDownEvent, _window, cx| this.close_menus(cx));
        let close_r = cx.listener(|this: &mut Self, _: &MouseDownEvent, _window, cx| this.close_menus(cx));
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let backdrop = self.render_backdrop(cx);
        let menu = self.render_context_menu(cx);
        let drop_menu = self.render_drop_menu(cx);
        div()
            .id("probe-root")
            .key_context("Probe")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::cancel))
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
                    .child(self.render_graph(cx))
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
        .flex()
        .items_center()
        .h(px(28.))
        .px(px(10.))
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(c(if danger { DANGER } else { TEXT }))
        .cursor_pointer()
        .hover(move |s| s.bg(if danger { ca(0xff5d5d, 0.12) } else { ca(ACCENT, 0.18) }))
        .child(text)
}

/// Re-reads a chip from the snapshot so its name is `'static` (the row's copy borrows the
/// `Rows` buffer).
fn chip_static(snap: &'static Snapshot, row: u32, chip: &RefChip<'_>) -> RefChip<'static> {
    snap.chips(row)
        .find(|c| c.name == chip.name && c.kind == chip.kind)
        .unwrap_or(RefChip { kind: chip.kind, name: "?", is_head: false, on_remote: false })
}

fn chip_element(chip: RefChip<'static>, lane_color: u32) -> AnyElement {
    let (bg, border, fg, weight) = match chip.kind {
        ChipKind::Branch | ChipKind::Head if chip.is_head || chip.kind == ChipKind::Head => {
            (c(lane_color), c(lane_color), c(HEAD_CHIP_TEXT), gpui::FontWeight::BOLD)
        }
        ChipKind::Branch => (ca(lane_color, 0.16), ca(lane_color, 0.55), c(TEXT), gpui::FontWeight::MEDIUM),
        ChipKind::Remote => (ca(lane_color, 0.0), ca(lane_color, 0.55), c(TEXT), gpui::FontWeight::MEDIUM),
        ChipKind::Tag => (c(RAISED), c(RAISED_BORDER), c(TEXT), gpui::FontWeight::MEDIUM),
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
        .when_some(icon, |d, icon| d.child(svg().flex_none().path(icon).size(px(11.)).text_color(fg)))
        .child(div().min_w_0().truncate().child(SharedString::new_static(chip.name)))
        .into_any_element()
}

fn collect_local_branches(snap: &'static Snapshot) -> Vec<Branch> {
    let mut out = Vec::new();
    for row in 0..snap.row_count() {
        for chip in snap.chips(row) {
            if chip.kind == ChipKind::Branch {
                out.push(Branch { name: SharedString::new_static(chip.name), row, is_head: chip.is_head });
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
