//! The probe's single window: toolbar, branch panel, commit graph or diff, details, status line.

use gpui::{
    div, prelude::*, px, svg, uniform_list, App, Context, Entity, FocusHandle, Focusable,
    KeyBinding, SharedString, Subscription, UniformListScrollHandle, Window,
};
use probe_core::rows::{RowOptions, Rows};
use probe_core::snapshot::{ChipKind, Snapshot};

use crate::text_input::{InputChanged, TextInput};
use crate::theme::*;

gpui::actions!(probe, [Cancel]);

pub const TOOLBAR_H: f32 = 44.;
pub const LEFT_W: f32 = 220.;
pub const RIGHT_W: f32 = 340.;
pub const STATUS_H: f32 = 24.;
const BRANCH_ROW_H: f32 = 26.;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some("Probe"))]);
}

/// A local branch listed in the left panel.
#[derive(Clone)]
struct Branch {
    name: SharedString,
    row: u32,
    is_head: bool,
}

pub struct ProbeView {
    snap: &'static Snapshot,
    rows: Rows<'static>,
    row_options: RowOptions,
    focus: FocusHandle,
    filter: Entity<TextInput>,
    branches: Vec<Branch>,
    filtered: Vec<u32>,
    branch_scroll: UniformListScrollHandle,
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
            row_options: RowOptions::default(),
            focus: cx.focus_handle(),
            filter,
            branches,
            filtered,
            branch_scroll: UniformListScrollHandle::new(),
            status: "Ready".into(),
            _subscriptions: vec![sub],
        }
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

    fn cancel(&mut self, _: &Cancel, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }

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
                    cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                        range
                            .map(|i| {
                                let b = this.branches[this.filtered[i] as usize].clone();
                                let row = b.row;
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
                                    .hover(|s| s.bg(ca(0xffffff, 0.05)))
                                    .when(b.is_head, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                                    .child(div().flex_1().min_w_0().truncate().child(b.name.clone()))
                                    .when(b.is_head, |d| {
                                        d.child(svg().path("icons/check.svg").size(px(13.)).text_color(c(ACCENT)))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.branch_clicked(row, window, cx);
                                    }))
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.branch_scroll)
                .flex_1(),
            )
    }

    fn branch_clicked(&mut self, row: u32, _window: &mut Window, cx: &mut Context<Self>) {
        self.set_status(format!("Branch at row {row}"));
        cx.notify();
    }

    fn render_center(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().flex_1().min_w_0().h_full().bg(c(GRAPH_BG))
    }

    fn render_right(&mut self, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(RIGHT_W))
            .h_full()
            .bg(c(RIGHT_PANEL))
            .border_l_1()
            .border_color(c(HAIRLINE))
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
                group_thousands(self.snap.row_count() as u64)
            )))
    }
}

impl Focusable for ProbeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProbeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = &self.rows;
        let _ = self.row_options;
        div()
            .id("probe-root")
            .key_context("Probe")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::cancel))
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
                    .child(self.render_center(window, cx))
                    .child(self.render_right(cx)),
            )
            .child(self.render_status())
    }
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
