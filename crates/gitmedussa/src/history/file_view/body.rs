//! The drawing of the File view: the panels for what is not text, and the lines in view with
//! their gutter.
//!
//! Only the lines that meet the viewport are built, from the scroll position of one
//! [`ScrollState`] (the diff view's, with its scrollbars). A canvas in the body measures the
//! viewport and the content and pulls the position inside it; when what it measures is not what
//! the frame was built for, it asks for one more frame.
//!
//! GPUI's test platform cannot see pixels: what is built is read back through
//! [`FileView::painted`] when recording is on. The look (colours, sizes, the band) is the part
//! that is not tested; it follows docs/design/mockup/History.dc.html.

use super::gutter::{self, EntryShape, BLAME_GUTTER};
use super::pin::{self, Pin};
use super::view::{
    BlameStatus, Content, FileView, LineDown, LineUp, PageDown, PageUp, PaintedGutter, PaintedLine,
    PaintedPin, ScrollEnd, ScrollHome, KEY_CONTEXT,
};
use super::words::{self, gutter_text, NOT_COMMITTED};
use crate::diff::{
    action_button, checkbox, display_line, group_digits, panel, quiet, scrollbar, title,
    truncation_marker, Axis, LINE_H,
};
use crate::shell::commit_details::tooltip::text_tip;
use crate::shell::divider::{Divider, Side, Sizes};
use crate::theme;
use gitmedussa_core::blame::{Attribution, BlameModel};
use gitmedussa_core::ObjectId;
use gpui::{
    canvas, div, prelude::*, px, rgb, AnyElement, App, ClickEvent, Context, Entity, FontWeight,
    MouseMoveEvent, Rgba, ScrollEvent, SharedString, Window,
};
use std::rc::Rc;

/// The room above the first line.
pub const PAD_TOP: f64 = 6.;
/// The room under the last line.
const PAD_BOTTOM: f64 = 24.;
/// The width of the column of line numbers.
pub(super) const NUM_W: f32 = 48.;
/// The space between the numbers and the text.
pub(super) const TEXT_PAD_L: f32 = 6.;
/// The space after the longest line, at the end of the horizontal scroll.
const TEXT_PAD_R: f32 = 24.;
/// The size of the code font.
const CODE_SIZE: f32 = 12.5;
/// The size of the line numbers and of the gutter's words.
const SMALL_SIZE: f32 = 11.5;
/// The colour of the band of a line that is not committed yet, `#9aa3b2`.
const MUTED_BAND: u32 = super::lanes::NO_LANE_BAND;
/// How much of the viewport is built before the first measure.
const FIRST_VIEWPORT: f32 = 1000.;

impl gpui::Render for FileView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.count_draw();
        self.refresh_lanes(cx);
        if self.take_focus_request() {
            window.focus(&self.focus_handle, cx);
        }
        let root = div()
            .id("file-view")
            .debug_selector(|| "file-view".into())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &LineUp, _, cx| this.key_scroll(-LINE_H, cx)))
            .on_action(cx.listener(|this, _: &LineDown, _, cx| this.key_scroll(LINE_H, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                let page = this.page();
                this.key_scroll(-page, cx)
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                let page = this.page();
                this.key_scroll(page, cx)
            }))
            .on_action(cx.listener(|this, _: &ScrollHome, _, cx| this.key_to(0., cx)))
            .on_action(cx.listener(|this, _: &ScrollEnd, _, cx| this.key_to(1e12, cx)))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(theme::centre())
            .text_color(theme::text());
        let bar = (self.blame_on() && self.side_shown()).then(|| self.blame_bar(cx));
        let root = root.children(bar);
        match self.content() {
            Content::Nothing => root,
            Content::Loading => {
                root.child(panel("file-state-loading").child(quiet("Reading the file\u{2026}")))
            }
            Content::Notice(notice) => {
                let notice = notice.clone();
                root.child(
                    panel(notice.selector)
                        .child(title(notice.title))
                        .children(notice.lines.into_iter().map(quiet))
                        .when(notice.load_anyway, |panel| {
                            panel.child(action_button(
                                "file-load-anyway",
                                "Load anyway",
                                cx.listener(|this, _, _, cx| this.load_anyway(cx)),
                            ))
                        }),
                )
            }
            Content::Text(_) => root.child(self.text_body(window, cx)),
        }
    }
}

impl FileView {
    /// The strip above the lines while blame is on: the two switches, and the progress of the
    /// run with a way to stop it.
    fn blame_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let (moved, copied) = (self.moved(), self.copied());
        let sign = |selector: &'static str, text: SharedString| {
            div()
                .id(selector)
                .debug_selector(move || selector.into())
                .flex_none()
                .whitespace_nowrap()
                .text_color(theme::muted())
                .child(text)
        };
        let status = match self.blame_status() {
            BlameStatus::Waiting => Some(sign("file-blame-progress", "Blame starts soon".into())),
            BlameStatus::Running { done, total } => Some(sign(
                "file-blame-progress",
                format!(
                    "Blaming: {} of {} lines",
                    group_digits(u64::from(done)),
                    group_digits(u64::from(total))
                )
                .into(),
            )),
            BlameStatus::Stopped => Some(sign("file-blame-stopped", "Blame stopped".into())),
            BlameStatus::Failed(why) => {
                Some(sign("file-blame-failed", "Blame failed".into()).tooltip(text_tip(why)))
            }
            BlameStatus::Done | BlameStatus::Off => None,
        };
        let running = matches!(self.blame_status(), BlameStatus::Running { .. });
        div()
            .debug_selector(|| "file-blame-bar".into())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(34.))
            .px(px(14.))
            .bg(theme::diff_header())
            .border_b_1()
            .border_color(theme::border())
            .text_size(px(12.))
            .child(checkbox(
                "file-detect-moved",
                "Detect moved lines",
                moved || copied,
                // With copied lines on, moved lines are included: the switch is checked and fixed.
                (!copied).then(|| {
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.set_moved(!moved, cx))
                }),
            ))
            .child(checkbox(
                "file-detect-copied",
                "Detect copied lines",
                copied,
                Some(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_copied(!copied, cx))),
            ))
            .children(status)
            .when(running, |bar| {
                bar.child(action_button(
                    "file-blame-stop",
                    "Stop",
                    cx.listener(|this, _, _, cx| this.stop_blame(cx)),
                ))
            })
            .into_any_element()
    }

    fn text_body(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (data_lines, widest) = match self.text() {
            Some((_, indexed)) => (indexed.lines(), indexed.widest()),
            None => (0, 0),
        };
        // The gutter's width and its divider, once per frame: the rows only read the result.
        let (draw, strip) = if self.blame_on() {
            self.gutter_draw(cx)
        } else {
            (GutterDraw::OFF, None)
        };
        let gutter_w = draw.w;
        let geometry = Rc::clone(&self.geometry);
        geometry.lines.set(data_lines);
        geometry.widest.set(widest);
        geometry.gutter_w.set(gutter_w);
        let viewport_h = match self.scroll.viewport().1 {
            h if h > 0. => h,
            _ => FIRST_VIEWPORT,
        };
        let (top, left) = (self.scroll.top(), self.scroll.left());
        geometry.built.set((top, left, self.scroll.viewport().1));

        // Points and the blame's start wait for the frame to be presented.
        let text_gen = self.announce_text();
        let due = if self.points_armed() {
            self.due_points()
        } else {
            Vec::new()
        };
        if text_gen.is_some() || !due.is_empty() {
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                weak.update(cx, |this, cx| this.presented(text_gen, due, cx))
                    .ok();
            });
        }

        let first = (((top - PAD_TOP) / LINE_H).floor().max(0.)) as u32;
        let last = ((((top + f64::from(viewport_h) - PAD_TOP) / LINE_H).ceil() as i64 + 1)
            .clamp(0, i64::from(data_lines))) as u32;
        let x0 = gutter_w + NUM_W + TEXT_PAD_L;
        let text_x = x0 - left as f32;

        let record = self.recording();
        let mut painted = Vec::new();
        let mut rows = Vec::with_capacity((last.saturating_sub(first)) as usize);
        for n in first..last {
            let y = (PAD_TOP + f64::from(n) * LINE_H - top) as f32;
            rows.push(self.row(n, y, text_x, draw, record.then_some(&mut painted), cx));
        }
        let pin = if gutter_w > 0. {
            self.gutter().and_then(|model| {
                pin::pin(top, data_lines, |n| model.gutter_run(n).map(|r| r.lines))
            })
        } else {
            None
        };
        let pinned = pin.and_then(|pin| self.pinned_entry(pin, draw, cx));
        if record {
            self.set_painted(painted);
            self.set_painted_pin(pin.and_then(|pin| {
                gutter_info(self, pin.start, true).and_then(|i| {
                    i.painted.map(|gutter| PaintedPin {
                        line: pin.start,
                        top: pin.top,
                        gutter,
                        boundary: i.boundary,
                    })
                })
            }));
        }

        let scroll = Rc::clone(&self.scroll);
        let measure = Rc::clone(&geometry);
        let measure_scroll = Rc::clone(&self.scroll);
        div()
            .id("file-body")
            .debug_selector(|| "file-body".into())
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.on_scroll(event, cx)))
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    this.hover_at(event.position, cx)
                }),
            )
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !hovered {
                    this.hover_gone(cx);
                }
            }))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        measure_body(&measure, &measure_scroll, bounds, window, cx)
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(rows)
            .children(pinned)
            // One strip for the whole gutter, over the body that does not scroll: never one per
            // row, and not inside the lines that do.
            .children(strip.map(|StripInputs { sizes, room }| {
                let divider =
                    Divider::new("blame-divider", &sizes, BLAME_GUTTER, Side::Left, gutter_w)
                        .resting_line();
                match room {
                    Some(room) => divider.room(room),
                    None => divider,
                }
            }))
            .child(scrollbar(Axis::Vertical, Rc::clone(&scroll)))
            .child(scrollbar(Axis::Horizontal, scroll))
            .into_any_element()
    }

    /// One line: its text, then the part that stays in place when the text scrolls sideways (the
    /// gutter and the number).
    fn row(
        &self,
        n: u32,
        y: f32,
        text_x: f32,
        draw: GutterDraw,
        painted: Option<&mut Vec<PaintedLine>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (data, indexed) = self.text().expect("text is shown");
        let raw = indexed.line(data, n);
        let shown = display_line(raw);
        let mut text = shown.text;
        if shown.omitted > 0 {
            text.push(' ');
            text.push_str(&truncation_marker(shown.omitted));
        }
        let text = SharedString::from(text);

        let info = gutter_info(self, n, false);
        let bg: Rgba = info.as_ref().map_or_else(theme::centre, |i| i.bg);
        let info_boundary = info.as_ref().is_some_and(|i| i.boundary);
        if let Some(painted) = painted {
            painted.push(PaintedLine {
                line: n,
                top: y,
                text: text.clone(),
                gutter: info.as_ref().and_then(|i| i.painted.clone()),
                band: info.as_ref().map(|i| i.band),
                of_selected: info.as_ref().is_some_and(|i| i.selected),
                hot: info.as_ref().is_some_and(|i| i.hot),
                boundary: info.as_ref().is_some_and(|i| i.boundary),
            });
        }

        let number = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .w(px(NUM_W))
            .pr(px(10.))
            .text_size(px(SMALL_SIZE))
            .text_color(theme::muted())
            .child(SharedString::from((n + 1).to_string()));

        let cluster = div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .h(px(LINE_H as f32))
            .flex()
            .flex_none()
            .bg(bg)
            .when(draw.w > 0., |d| {
                d.child(self.gutter_cell(n, info, false, draw, cx))
            })
            .child(number);

        div()
            .debug_selector(move || format!("file-line-{n}"))
            .absolute()
            .top(px(y))
            .left(px(0.))
            .w_full()
            .h(px(LINE_H as f32))
            .bg(bg)
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(text_x))
                    .h(px(LINE_H as f32))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .font_family(theme::MONO)
                    .text_size(px(CODE_SIZE))
                    .child(text),
            )
            .child(cluster)
            .when(info_boundary, |row| {
                // Where one run ends and the next starts: one line, so that two runs of nearly
                // the same colours are told apart.
                row.child(
                    div()
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .w_full()
                        .h(px(1.))
                        .bg(theme::border()),
                )
            })
            .into_any_element()
    }

    /// The pinned entry: the entry of the run at the top, drawn over the gutter's top line, with
    /// the run's own background and band. It is the normal entry's element.
    fn pinned_entry(
        &self,
        pin: Pin,
        draw: GutterDraw,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let info = gutter_info(self, pin.start, true)?;
        let bg = info.bg;
        Some(
            div()
                .absolute()
                // The pin takes the mouse (one click, one tooltip) but not the wheel.
                .block_mouse_except_scroll()
                .top(px(pin.top))
                .left(px(0.))
                .w(px(draw.w))
                .h(px(LINE_H as f32))
                .bg(bg)
                .border_b_1()
                .border_color(theme::border())
                .child(self.gutter_cell(pin.start, Some(info), true, draw, cx))
                .into_any_element(),
        )
    }

    fn gutter_cell(
        &self,
        n: u32,
        info: Option<GutterInfo>,
        pinned: bool,
        draw: GutterDraw,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shape = draw.shape;
        let base = div()
            .id(if pinned {
                ("file-gutter-pin", 0)
            } else {
                ("file-gutter", n as usize)
            })
            .debug_selector(move || {
                if pinned {
                    "file-gutter-pin".into()
                } else {
                    format!("file-gutter-{n}")
                }
            })
            .flex()
            .flex_none()
            .items_center()
            .w(px(draw.w))
            .h(px(LINE_H as f32))
            .text_size(px(SMALL_SIZE));
        let Some(info) = info else {
            return base.into_any_element();
        };
        let view = cx.weak_entity();
        let entry = info.entry.map(|entry| {
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(6.))
                .pl(px(10.))
                .pr(px(8.))
                .children(entry.avatar.map(|(initials, colour)| {
                    div()
                        .debug_selector(part_selector("avatar", n, pinned))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded_full()
                        .bg(rgb(colour))
                        .text_color(rgb(0xffffff))
                        .text_size(px(7.))
                        .font_weight(FontWeight::BOLD)
                        .child(initials)
                }))
                .child(
                    div()
                        .debug_selector(part_selector("author", n, pinned))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(entry.muted, |d| d.text_color(theme::muted()))
                        .child(entry.author),
                )
                // The age is the first part to go when the gutter is narrow.
                .children(entry.ago.filter(|_| shape.age).map(|ago| {
                    div()
                        .debug_selector(part_selector("age", n, pinned))
                        .flex_none()
                        .text_color(theme::muted())
                        .child(ago)
                }))
                .children(entry.short.map(|short| {
                    div()
                        .debug_selector(part_selector("short", n, pinned))
                        .flex_none()
                        .text_color(theme::muted())
                        .font_family(theme::MONO)
                        .text_size(px(11.))
                        .child(short)
                }))
        });
        let commit = info.commit;
        base.tooltip(move |window, cx| {
            // The text is built now, when the tooltip is shown, not for every line of every frame.
            let tip = view
                .upgrade()
                .and_then(|view| view.read(cx).tip_for(n))
                .unwrap_or_default();
            text_tip(tip.into())(window, cx)
        })
        .when_some(commit, |d, commit| {
            d.cursor_pointer().on_click(
                cx.listener(move |this, _, window, cx| this.select_blamed(commit, window, cx)),
            )
        })
        .child(entry.unwrap_or_else(|| div().flex_1().min_w_0()))
        .child(
            div()
                .flex_none()
                .w(px(3.))
                .h(px(LINE_H as f32))
                .bg(rgb(info.band)),
        )
        .into_any_element()
    }
}

/// How the gutter is drawn in this frame: its width, and what an entry shows at that width.
#[derive(Clone, Copy)]
struct GutterDraw {
    w: f32,
    shape: EntryShape,
}

impl GutterDraw {
    /// Blame is off: no gutter.
    const OFF: GutterDraw = GutterDraw {
        w: 0.,
        shape: EntryShape { age: false },
    };
}

/// What the gutter's strip is made from: the window's sizes and the room a drag may take.
struct StripInputs {
    sizes: Entity<Sizes>,
    room: Option<f32>,
}

/// The test selector of one part of an entry (only called in a test build).
fn part_selector(part: &'static str, n: u32, pinned: bool) -> impl Fn() -> String + 'static {
    move || {
        if pinned {
            format!("file-gutter-{part}-pin")
        } else {
            format!("file-gutter-{part}-{n}")
        }
    }
}

impl FileView {
    /// The gutter's width for this frame, and what its divider needs: the window's sizes and the
    /// room a drag may take. Read once per frame, from the screen the view lives in. A view
    /// without a screen (gone) has the default width and no divider.
    fn gutter_draw(&self, cx: &App) -> (GutterDraw, Option<StripInputs>) {
        let Some(history) = self.history_entity() else {
            let w = BLAME_GUTTER.limits.default;
            let shape = gutter::entry_shape(w);
            return (GutterDraw { w, shape }, None);
        };
        let history = history.read(cx);
        let sizes = history.sizes();
        let wanted = sizes.read(cx).wanted(&BLAME_GUTTER);
        let width = gutter::gutter_width(wanted, history.right_width());
        let draw = GutterDraw {
            w: width.shown,
            shape: gutter::entry_shape(width.shown),
        };
        // No check of the side or of a notice here: the body is not drawn at all on the Diff side or
        // over a notice, so this is only reached with the text shown.
        let strip = Some(StripInputs {
            sizes: sizes.clone(),
            room: width.room,
        });
        (draw, strip)
    }
}

/// What the gutter says about one line.
struct GutterInfo {
    /// The line starts a run and is not the first of the file.
    boundary: bool,
    band: u32,
    bg: Rgba,
    selected: bool,
    hot: bool,
    commit: Option<ObjectId>,
    entry: Option<Entry>,
    painted: Option<PaintedGutter>,
}

struct Entry {
    avatar: Option<(SharedString, u32)>,
    author: SharedString,
    ago: Option<SharedString>,
    short: Option<SharedString>,
    muted: bool,
}

/// The gutter of line `n`; `None` when blame has not reached it. With `pinned` the entry is
/// given whichever line of its run `n` is, and no line marks the start of the run.
fn gutter_info(view: &FileView, n: u32, pinned: bool) -> Option<GutterInfo> {
    let model: &BlameModel = view.gutter()?;
    let run = model.gutter_run(n)?;
    let hot = view.hover_line.is_some_and(|h| run.lines.contains(&h));
    let first = run.lines.start == n || pinned;
    let starts = run.lines.start == n && !pinned;
    match run.attribution {
        Attribution::NotCommitted => Some(GutterInfo {
            boundary: starts && n > 0,
            band: MUTED_BAND,
            bg: if hot {
                theme::blame_hot()
            } else {
                theme::blame_even()
            },
            selected: false,
            hot,
            commit: None,
            entry: first.then(|| Entry {
                avatar: None,
                author: NOT_COMMITTED.into(),
                ago: None,
                short: None,
                muted: true,
            }),
            painted: first.then(|| PaintedGutter {
                author: SharedString::default(),
                ago: SharedString::default(),
                short: SharedString::default(),
                not_committed: true,
            }),
        }),
        Attribution::Commit(index) => {
            let commit = model.commit(index)?;
            let selected = view.selected_id() == Some(commit.id);
            let bg = if hot {
                theme::blame_hot()
            } else if selected {
                theme::blame_selected()
            } else if words::odd_background(&commit.id) {
                theme::blame_odd()
            } else {
                theme::blame_even()
            };
            let text = first.then(|| gutter_text(&commit, view.now()));
            Some(GutterInfo {
                boundary: starts && n > 0,
                band: view.band_of(&commit.id),
                bg,
                selected,
                hot,
                commit: Some(commit.id),
                painted: text.as_ref().map(|t| PaintedGutter {
                    author: t.author.clone().into(),
                    ago: t.ago.clone().into(),
                    short: t.short.clone().into(),
                    not_committed: false,
                }),
                entry: text.map(|t| Entry {
                    avatar: Some((t.initials.into(), t.avatar)),
                    author: t.author.into(),
                    ago: Some(t.ago.into()),
                    short: Some(t.short.into()),
                    muted: false,
                }),
            })
        }
    }
}

/// Measures the viewport and the content, pulls the scroll position inside them, and asks for
/// another frame when the rows were built for something else.
fn measure_body(
    geometry: &super::view::Geometry,
    scroll: &crate::diff::ScrollState,
    bounds: gpui::Bounds<gpui::Pixels>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let viewport = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    geometry
        .origin
        .set((f32::from(bounds.origin.x), f32::from(bounds.origin.y)));
    if geometry.cell.get() == 0. {
        let mono = gpui::font(theme::MONO);
        let id = window.text_system().resolve_font(&mono);
        let cell = window
            .text_system()
            .advance(id, px(CODE_SIZE), '0')
            .map_or(CODE_SIZE * 0.6, |s| f32::from(s.width));
        geometry.cell.set(cell);
    }
    let x0 = geometry.gutter_w.get() + NUM_W + TEXT_PAD_L;
    let content_w = geometry.widest.get() as f32 * geometry.cell.get() + TEXT_PAD_R;
    let pane = (viewport.0 - x0).max(1.);
    let max_left = f64::from(content_w - pane);
    let max_top =
        PAD_TOP + f64::from(geometry.lines.get()) * LINE_H + PAD_BOTTOM - f64::from(viewport.1);
    scroll.set_pane(pane);
    scroll.set_extent(viewport, max_top, max_left);
    if geometry.built.get() != (scroll.top(), scroll.left(), viewport.1) {
        geometry
            .built
            .set((scroll.top(), scroll.left(), viewport.1));
        cx.notify(window.current_view());
    }
}
