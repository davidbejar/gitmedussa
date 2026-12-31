//! The diff view entity: the file header with its switches, the body, and the panels for the
//! states that have no lines (loading, binary, too large, submodule, unchanged, error).
//!
//! The view is a pure view over the [`DiffDocument`] it is given. It runs no `git`, reads no file
//! and computes no diff: what the user asks for that needs a new document (ignore whitespace, the
//! whole file, loading a large file, an MD5) leaves as a [`DiffEvent`], and the owner answers by
//! setting a document. Only what needs no new document happens here (the layout, scrolling).
//!
//! Controls that write to the repository (Stage, Discard, the hunk and line controls) are drawn
//! dimmed and are built without an id, a handler, a hover or a cursor (see
//! [`crate::shell::dimmed`]): they cannot react. The inline layout and the "Word diff" switch
//! are live: they need no new document (see [`DiffView::set_mode`] and
//! [`DiffView::set_word_diff`]).
//!
//! # A developer's way to see it
//!
//! `GITMEDUSSA_DIFF_DEMO=1 cargo run -p gitmedussa -- <repository>` opens the window with a
//! synthetic diff in the centre (see [`super::demo`]); `GITMEDUSSA_DIFF_DEMO` may also name a
//! state: `text` (the default), `huge`, `binary`, `large`, `submodule`, `unchanged`, `loading`,
//! `error`.

use super::body::{body_canvas, is_large, BodyState, PaintedBody, Position, Request};
use super::choices::{DiffChoices, DiffMode, SharedChoices};
use super::messages;
use super::model::{
    BinaryDiff, ChangeStatus, DiffBody, DiffDocument, DiffHeader, Md5State, Side, TextDiff,
    TooLargeDiff,
};
use super::rows::{Layout, LINE_H};
use super::scroll::{scrollbar, Axis};
use crate::shell::copy_button::copy_button;
use crate::shell::dimmed;
use crate::theme;
use gitmedussa_core::diff::{Context as DiffContext, DEFAULT_CONTEXT_LINES};
use gpui::{
    actions, div, prelude::*, px, size, App, ClickEvent, Context, EventEmitter, FocusHandle,
    Focusable, FontWeight, Hsla, KeyBinding, MouseMoveEvent, Pixels, Point, Render, ScrollEvent,
    SharedString, Window,
};
use std::cell::Ref;
use std::rc::Rc;

actions!(
    diff_view,
    [
        /// Close the diff and go back to the commit graph.
        CloseDiff,
        /// Scroll one line up.
        ScrollUp,
        /// Scroll one line down.
        ScrollDown,
        /// Scroll one page up.
        PageUp,
        /// Scroll one page down.
        PageDown,
        /// Scroll to the first row.
        ScrollToStart,
        /// Scroll to the last row.
        ScrollToEnd
    ]
);

/// A scroll key of the diff: what Page Up, Page Down, Home and End do. A file list that has the
/// keyboard sends them to the open diff through one data action (DES-0141).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    /// One page up.
    PageUp,
    /// One page down.
    PageDown,
    /// To the first row.
    Start,
    /// To the last row.
    End,
}

/// The key context of the diff view.
pub const KEY_CONTEXT: &str = "DiffView";

/// Binds the keys of the diff view: Escape closes it; the arrows, Page Up and Down, Home and End
/// scroll. Call once at start-up (and in tests).
pub fn bind_diff_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseDiff, Some(KEY_CONTEXT)),
        KeyBinding::new("up", ScrollUp, Some(KEY_CONTEXT)),
        KeyBinding::new("down", ScrollDown, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("home", ScrollToStart, Some(KEY_CONTEXT)),
        KeyBinding::new("end", ScrollToEnd, Some(KEY_CONTEXT)),
    ]);
}

/// What the view tells whoever owns it. The view recomputes nothing: the owner answers a request
/// by setting a new document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffEvent {
    /// The layout changed (already applied: unified and split need no new document).
    ModeChanged(DiffMode),
    /// "Word diff" was switched.
    WordDiffChanged(bool),
    /// "Ignore whitespace" was switched: the diff must be computed again.
    IgnoreWhitespaceChanged(bool),
    /// "Whole file" was switched: the diff must be computed again.
    WholeFileChanged(bool),
    /// "Load anyway" was pressed on a too-large file.
    LoadAnyway,
    /// "Compute MD5" was pressed for a side of a binary file; the view shows the side as
    /// computing until the owner calls [`DiffView::set_md5`].
    ComputeMd5(Side),
    /// The user wants the diff closed (the close button, or Escape).
    CloseRequested,
    /// The History button of the header was pressed: the owner opens the history of the file.
    HistoryRequested,
}

/// The layout a mode is drawn in.
fn layout_of(mode: DiffMode) -> Layout {
    match mode {
        DiffMode::Unified => Layout::Unified,
        DiffMode::Split => Layout::Split,
        DiffMode::Inline => Layout::Inline,
    }
}

/// The diff view of one file. A pure view over the [`DiffDocument`] it is given.
pub struct DiffView {
    choices: SharedChoices,
    document: Option<DiffDocument>,
    body: Rc<BodyState>,
    focus: FocusHandle,
    /// A layout being built in the background.
    build: Option<gpui::Task<()>>,
    /// The text being brought to the context the "whole file" choice asks for in the background
    /// (a copy of the line tables of a large diff is not for the UI thread).
    convert: Option<gpui::Task<()>>,
    /// The last place of the pointer in the window, to find the row under it again after a
    /// scroll.
    pointer: Option<Point<Pixels>>,
    /// The reading position of the file whose document was replaced by a state without rows
    /// (loading, for example): returned to when its lines come back.
    kept: Option<(SharedString, Position)>,
    /// Whether the header has its close button. A screen that has its own (the file history)
    /// takes it away.
    closable: bool,
    /// Whether the header has the History button. Off by default: the owner that can say where the
    /// history starts turns it on.
    history_button: bool,
}

impl EventEmitter<DiffEvent> for DiffView {}

impl Focusable for DiffView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DiffView {
    /// A view with no document, starting from the window's `choices`.
    pub fn new(choices: SharedChoices, cx: &mut Context<Self>) -> DiffView {
        let now = choices.get();
        DiffView {
            choices,
            document: None,
            body: Rc::new(BodyState::new(layout_of(now.mode), now.word_diff)),
            focus: cx.focus_handle(),
            build: None,
            convert: None,
            pointer: None,
            kept: None,
            closable: true,
            history_button: false,
        }
    }

    /// Shows the History button in the header or not (not shown by default). Pressing it emits
    /// [`DiffEvent::HistoryRequested`].
    pub fn set_history_button(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.history_button != on {
            self.history_button = on;
            cx.notify();
        }
    }

    /// Shows the close button of the header or not (shown by default).
    pub fn set_closable(&mut self, closable: bool, cx: &mut Context<Self>) {
        if self.closable != closable {
            self.closable = closable;
            cx.notify();
        }
    }

    /// Fills [`DiffView::painted`] every frame (off by default: it costs a little per frame).
    /// For tests and for debugging.
    pub fn record_painted(&mut self, on: bool) {
        self.body.set_recording(on);
    }

    /// Shows `document`, replacing the one before. The shaped text and the marks of the old one
    /// are dropped. When the new document is of the same file (another whitespace option, a
    /// reload, a state like "loading" in between), the line that was at the top of the view stays
    /// there; a document of another file starts at the top.
    pub fn set_document(&mut self, document: DiffDocument, cx: &mut Context<Self>) {
        let mut document = document;
        // A pending conversion belongs to the document before.
        self.convert = None;
        let path = document.header.path.clone();
        let same_file = self
            .document
            .as_ref()
            .is_some_and(|d| d.header.path == path);
        let position = if same_file {
            self.body.position().or_else(|| {
                self.kept
                    .as_ref()
                    .filter(|(kept_path, _)| *kept_path == path)
                    .map(|(_, position)| *position)
            })
        } else {
            None
        };
        self.body.set_controls(document.header.has_write_controls());
        let mut waiting = false;
        match &mut document.body {
            DiffBody::Text(text) => {
                let context = text.options().context;
                let wanted = self.wanted_context(context);
                if wanted != context && is_large(text) {
                    // Brought to the right form away from the UI thread, below.
                    waiting = true;
                    self.kept = position.map(|position| (path, position));
                    self.body.set_text(None, None);
                } else {
                    if wanted != context {
                        *text = text.with_context(wanted);
                    }
                    self.kept = None;
                    self.body.set_text(Some(text.clone()), position);
                }
            }
            _ => {
                self.kept = position.map(|position| (path, position));
                self.body.set_text(None, None);
            }
        }
        self.document = Some(document);
        if waiting {
            self.retarget(cx);
        } else {
            self.apply_layout(cx);
        }
        cx.notify();
    }

    /// Brings the text of the document to the context the "whole file" choice asks for. A small
    /// diff is done at once; for a large one the copy of the line tables is made in the
    /// background, the rows painted so far stay meanwhile, and the answer is dropped if the
    /// document or the choice changed in the meantime.
    fn retarget(&mut self, cx: &mut Context<Self>) {
        self.convert = None;
        let Some(DiffDocument {
            body: DiffBody::Text(text),
            ..
        }) = &self.document
        else {
            return;
        };
        let text = text.clone();
        let current = text.options().context;
        let wanted = self.wanted_context(current);
        if wanted == current {
            if !self.body.has_text() {
                self.use_text(text, cx);
            }
        } else if is_large(&text) {
            let job = cx.background_spawn(async move { text.with_context(wanted) });
            self.convert = Some(cx.spawn(async move |this, cx| {
                let converted = job.await;
                this.update(cx, |this, cx| {
                    this.convert = None;
                    this.use_text(converted, cx);
                })
                .ok();
            }));
        } else {
            self.use_text(text.with_context(wanted), cx);
        }
    }

    /// Shows `text` (the text of the document in another context) from now on: in place when
    /// rows are painted, as the first rows of the document when they are not.
    fn use_text(&mut self, text: TextDiff, cx: &mut Context<Self>) {
        let Some(document) = &mut self.document else {
            return;
        };
        document.body = DiffBody::Text(text.clone());
        if self.body.has_text() {
            self.body.set_context(text);
        } else {
            let path = document.header.path.clone();
            let position = self
                .kept
                .take()
                .filter(|(kept_path, _)| *kept_path == path)
                .map(|(_, position)| position);
            self.body.set_text(Some(text), position);
        }
        self.apply_layout(cx);
        cx.notify();
    }

    /// The context a text diff with `current` is shown with, given the "whole file" choice: with
    /// the choice on, every line with the hunk headers; with it off, the form the choice made
    /// (whole file with headers) goes back to the usual context, and any other context the owner
    /// computed is kept.
    fn wanted_context(&self, current: DiffContext) -> DiffContext {
        if self.choices.get().whole_file {
            DiffContext::WholeFileWithHeaders
        } else if current == DiffContext::WholeFileWithHeaders {
            DiffContext::Lines(DEFAULT_CONTEXT_LINES)
        } else {
            current
        }
    }

    /// Asks the body for the layout of the current mode: it is installed at once, or built in the
    /// background for a large diff and installed when it is ready (the rows painted so far stay
    /// meanwhile, and the reading position is carried over).
    fn apply_layout(&mut self, cx: &mut Context<Self>) {
        match self.body.request(layout_of(self.choices.get().mode)) {
            Request::Ready | Request::Waiting => {}
            Request::Build(job) => {
                let built = cx.background_spawn(async move { job.run() });
                self.build = Some(cx.spawn(async move |this, cx| {
                    let (generation, map) = built.await;
                    this.update(cx, |this, cx| {
                        this.body.install(generation, map);
                        this.build = None;
                        cx.notify();
                    })
                    .ok();
                }));
            }
        }
        cx.notify();
    }

    /// Whether the layout of the current mode is being built in the background.
    pub fn is_building(&self) -> bool {
        self.body.is_building()
    }

    /// The document shown.
    pub fn document(&self) -> Option<&DiffDocument> {
        self.document.as_ref()
    }

    /// The view choices now.
    pub fn choices(&self) -> DiffChoices {
        self.choices.get()
    }

    /// Switches the layout, keeping the line at the top of the view at the top: unified, split
    /// and inline need no new document. Emits [`DiffEvent::ModeChanged`].
    pub fn set_mode(&mut self, mode: DiffMode, cx: &mut Context<Self>) {
        let mut choices = self.choices.get();
        if choices.mode == mode {
            return;
        }
        choices.mode = mode;
        self.choices.set(choices);
        self.apply_layout(cx);
        cx.emit(DiffEvent::ModeChanged(mode));
        cx.notify();
    }

    /// Switches "word diff": the word-level marks are drawn or not (in the inline layout they
    /// always are). The rows do not move and nothing is shaped again. Emits
    /// [`DiffEvent::WordDiffChanged`].
    pub fn set_word_diff(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut choices = self.choices.get();
        if choices.word_diff == on {
            return;
        }
        choices.word_diff = on;
        self.choices.set(choices);
        self.body.set_words(choices.word_diff);
        cx.emit(DiffEvent::WordDiffChanged(on));
        cx.notify();
    }

    /// Switches "ignore whitespace". Emits [`DiffEvent::IgnoreWhitespaceChanged`]; the owner
    /// computes the diff again.
    pub fn set_ignore_whitespace(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut choices = self.choices.get();
        if choices.ignore_whitespace == on {
            return;
        }
        choices.ignore_whitespace = on;
        self.choices.set(choices);
        cx.emit(DiffEvent::IgnoreWhitespaceChanged(on));
        cx.notify();
    }

    /// Switches "whole file" against "hunks": every line of the file, with the hunk headers
    /// where the changes are, or the hunks with 3 lines of context. No new diff is computed: the
    /// row table of the diff is changed in place (a few microseconds), the layouts are built
    /// again (at once for a small diff, in the background for a large one) and the line at the
    /// top of the view stays at the top. Emits [`DiffEvent::WholeFileChanged`] so that the owner
    /// knows; it has nothing to answer.
    pub fn set_whole_file(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut choices = self.choices.get();
        if choices.whole_file == on {
            return;
        }
        choices.whole_file = on;
        self.choices.set(choices);
        self.retarget(cx);
        cx.emit(DiffEvent::WholeFileChanged(on));
        cx.notify();
    }

    /// Sets the MD5 of a side of the binary file shown (nothing happens for another document).
    pub fn set_md5(&mut self, side: Side, state: Md5State, cx: &mut Context<Self>) {
        if let Some(DiffDocument {
            body: DiffBody::Binary(binary),
            ..
        }) = &mut self.document
        {
            if binary.set_md5(side, state) {
                cx.notify();
            }
        }
    }

    /// The number of rows in the layout shown (0 with no text diff).
    pub fn row_count(&self) -> u32 {
        self.body.row_count()
    }

    /// Pixels scrolled down.
    pub fn scroll_top(&self) -> f64 {
        self.body.scroll.top()
    }

    /// Pixels scrolled right.
    pub fn scroll_left(&self) -> f64 {
        self.body.scroll.left()
    }

    /// Scrolls so that `row` is the first row shown (as far as the end of the diff allows).
    pub fn scroll_to_row(&mut self, row: u32, cx: &mut Context<Self>) {
        self.body.scroll_to_row(row);
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Scrolls by `(right, down)` pixels, inside the content.
    pub fn scroll_by(&mut self, right: f64, down: f64, cx: &mut Context<Self>) {
        if self.body.scroll.scroll_by(right, down) {
            self.refresh_hover(cx);
            cx.notify();
        }
    }

    /// What a scroll key does: the page is the viewport less a line, the ends are the first and
    /// the last row.
    pub fn scroll_key(&mut self, key: Scroll, cx: &mut Context<Self>) {
        match key {
            Scroll::PageUp => {
                let page = self.page();
                self.scroll_by(0., -page, cx)
            }
            Scroll::PageDown => {
                let page = self.page();
                self.scroll_by(0., page, cx)
            }
            Scroll::Start => self.scroll_by(-1e12, -1e12, cx),
            Scroll::End => self.scroll_by(0., 1e12, cx),
        }
    }

    /// The row under the pointer, again: rows moved under it.
    fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        if let Some(position) = self.pointer {
            self.hover_at(position, cx);
        }
    }

    /// What the last frame painted.
    pub fn painted(&self) -> Ref<'_, PaintedBody> {
        self.body.painted()
    }

    /// The row under the pointer and whether the pointer is in the right half of a split row.
    pub fn hovered_row(&self) -> Option<(u32, bool)> {
        self.body.hover()
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(DiffEvent::CloseRequested);
    }

    fn page(&self) -> f64 {
        f64::from(self.body.scroll.viewport().1).max(2. * LINE_H) - LINE_H
    }

    fn on_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let (width, height) = self.body.scroll.viewport();
        let delta = event
            .delta
            .pixel_delta(px(LINE_H as f32), size(px(width), px(height)));
        let (mut dx, mut dy) = (f64::from(f32::from(delta.x)), f64::from(f32::from(delta.y)));
        if event.modifiers.shift && dx == 0. {
            (dx, dy) = (dy, 0.);
        }
        // The wheel reports how far the content moved: scrolling down is a negative delta.
        self.scroll_by(-dx, -dy, cx);
    }

    fn hover_at(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.pointer = Some(position);
        let (origin_x, origin_y) = self.body.origin();
        let y = f32::from(position.y) - origin_y;
        let x = f32::from(position.x) - origin_x;
        let right = self.body.shown_layout() == Some(Layout::Split)
            && x >= (self.body.scroll.viewport().0 / 2.).floor();
        let hover = self.body.row_at(y).map(|row| (row, right));
        if self.body.set_hover(hover) {
            cx.notify();
        }
    }

    fn compute_md5(&mut self, side: Side, cx: &mut Context<Self>) {
        let Some(DiffDocument {
            body: DiffBody::Binary(binary),
            ..
        }) = &mut self.document
        else {
            return;
        };
        if matches!(
            binary.side(side).map(|s| &s.md5),
            Some(Md5State::NotComputed | Md5State::Failed(_))
        ) {
            binary.set_md5(side, Md5State::Computing);
            cx.emit(DiffEvent::ComputeMd5(side));
            cx.notify();
        }
    }
}

// ---- Building blocks ------------------------------------------------------------------------

fn muted() -> Hsla {
    theme::muted().into()
}

/// A text button of the header or of a panel, without behaviour: the caller makes it clickable
/// (an id, a cursor and a handler) or dims it.
fn button_shell(selector: &'static str) -> gpui::Div {
    div()
        .debug_selector(move || selector.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .text_size(px(12.))
}

/// One button of a segmented control. `None` for the handler draws it disabled.
pub(crate) fn segment(
    selector: &'static str,
    label: &'static str,
    selected: bool,
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> gpui::AnyElement {
    let base = button_shell(selector)
        .h(px(26.))
        .px(px(12.))
        .rounded(px(5.))
        .bg(if selected {
            Hsla::from(theme::chip())
        } else {
            gpui::transparent_black()
        })
        .text_color(if selected {
            Hsla::from(theme::text())
        } else {
            muted()
        })
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .child(label);
    match on_click {
        Some(handler) => base
            .id(selector)
            .cursor_pointer()
            .hover(|style| style.bg(gpui::white().opacity(0.05)))
            .on_click(handler)
            .into_any_element(),
        None => dimmed(base).into_any_element(),
    }
}

pub(crate) fn segmented(children: Vec<gpui::AnyElement>) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(7.))
        .bg(theme::background())
        .border_1()
        .border_color(theme::border())
        .children(children)
}

/// A labelled check box. `None` for the handler draws it disabled.
pub(crate) fn checkbox(
    selector: &'static str,
    label: &'static str,
    checked: bool,
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> gpui::AnyElement {
    let tick = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(14.))
        .rounded(px(3.))
        .border_1()
        .border_color(if checked {
            theme::accent()
        } else {
            theme::input_border()
        })
        .bg(if checked {
            Hsla::from(theme::accent())
        } else {
            Hsla::from(theme::background())
        })
        .text_color(theme::on_accent())
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        // Tests see which tick is drawn. Both states build one string, so a frame allocates the
        // same whether the box is checked or not.
        .debug_selector(move || {
            format!(
                "{selector}-{}",
                if checked { "checked" } else { "unchecked" }
            )
        })
        .child(if checked { "\u{2713}" } else { "" });
    let base = div()
        .debug_selector(move || selector.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .child(tick)
        .child(label);
    match on_click {
        Some(handler) => base
            .id(selector)
            .cursor_pointer()
            .on_click(handler)
            .into_any_element(),
        None => dimmed(base).into_any_element(),
    }
}

pub(crate) fn status_colour(status: ChangeStatus) -> gpui::Rgba {
    match status {
        ChangeStatus::Added => theme::diff_added_mark(),
        ChangeStatus::Modified => theme::diff_changed_mark(),
        ChangeStatus::Deleted => theme::lane_color(4),
        ChangeStatus::Renamed => theme::lane_color(1),
        ChangeStatus::Copied => theme::lane_color(0),
        ChangeStatus::TypeChanged => theme::lane_color(6),
    }
}

fn status_glyph(status: ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => "+",
        ChangeStatus::Modified => "\u{2022}",
        ChangeStatus::Deleted => "\u{2212}",
        ChangeStatus::Renamed => "\u{2192}",
        ChangeStatus::Copied => "=",
        ChangeStatus::TypeChanged => "~",
    }
}

/// The path split at its last slash: the folders (quiet) and the file name (bold).
fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(at) => path.split_at(at + 1),
        None => ("", path),
    }
}

/// The History button of the header: a clock and the word, in the style of the other buttons.
fn history_button(cx: &mut Context<DiffView>) -> impl IntoElement {
    button_shell("diff-history")
        .id("diff-history")
        .gap(px(6.))
        .h(px(28.))
        .px(px(10.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme::border())
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffEvent::HistoryRequested)))
        .child(crate::shell::history_icon::history_icon(theme::text()))
        .child("History")
}

fn file_header(
    header: &DiffHeader,
    closable: bool,
    history: bool,
    cx: &mut Context<DiffView>,
) -> gpui::Div {
    let tone = status_colour(header.status);
    let (folders, name) = split_path(&header.path);
    // The identity takes what the buttons leave, never less than 240 px (the buttons wrap to the
    // next line first), and clips what does not fit: a long path cannot run under the buttons.
    let identity = div()
        .flex()
        .flex_1()
        .items_center()
        .gap(px(8.))
        .min_w(px(240.))
        .overflow_hidden()
        .child(
            div()
                .debug_selector(|| "diff-status".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(14.))
                .rounded(px(3.))
                .border_1()
                .border_color(tone)
                .text_color(tone)
                .text_size(px(10.))
                .font_weight(FontWeight::BOLD)
                .child(status_glyph(header.status)),
        )
        .when_some(header.old_path.clone(), |row, old| {
            row.child(
                div()
                    .debug_selector(|| "diff-old-path".into())
                    .min_w_0()
                    .flex_shrink(1.)
                    .truncate()
                    .text_color(muted())
                    .child(format!("{old} \u{2192}")),
            )
        })
        .child(
            div()
                .debug_selector(|| "diff-path".into())
                .flex()
                .min_w_0()
                .overflow_hidden()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(muted())
                        .child(folders.to_string()),
                )
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.to_string()),
                ),
        )
        .when_some(header.stats, |row, stats| {
            row.child(
                div()
                    .debug_selector(|| "diff-stats".into())
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .text_color(theme::diff_added_mark())
                            .child(format!("+{}", stats.added)),
                    )
                    .child(
                        div()
                            .text_color(theme::danger())
                            .child(format!("\u{2212}{}", stats.removed)),
                    ),
            )
        })
        .child(
            div()
                .debug_selector(|| "diff-status-label".into())
                .flex_none()
                .h(px(20.))
                .px(px(7.))
                .rounded(px(5.))
                .bg(theme::chip())
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(20.))
                .child(header.status.label()),
        );
    let controls = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .when(header.has_write_controls(), |controls| {
            controls
                .child(dimmed(
                    button_shell("diff-discard")
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(px(6.))
                        .text_color(theme::danger())
                        .font_weight(FontWeight::MEDIUM)
                        .child("Discard"),
                ))
                .child(dimmed(
                    button_shell("diff-stage")
                        .h(px(28.))
                        .px(px(11.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme::accent())
                        .text_color(theme::accent())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Stage file"),
                ))
                .child(div().w(px(1.)).h(px(22.)).mx(px(4.)).bg(theme::border()))
        })
        .when(history, |controls| controls.child(history_button(cx)))
        .when(closable, |controls| {
            controls.child(
                div()
                    .id("diff-close")
                    .debug_selector(|| "diff-close".into())
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded(px(7.))
                    .text_size(px(15.))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::chip()))
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                    .child("\u{2715}"),
            )
        });
    div()
        .debug_selector(|| "diff-header".into())
        .flex()
        .flex_wrap()
        .flex_none()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(6.))
        .py(px(4.))
        .min_h(px(46.))
        .pl(px(14.))
        .pr(px(8.))
        .bg(theme::diff_header())
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(13.))
        .child(identity)
        .child(controls)
}

fn option_bar(choices: DiffChoices, cx: &mut Context<DiffView>) -> gpui::Div {
    let modes = segmented(vec![
        segment(
            "diff-mode-unified",
            "Unified",
            choices.mode == DiffMode::Unified,
            Some(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Unified, cx))),
        ),
        segment(
            "diff-mode-split",
            "Split",
            choices.mode == DiffMode::Split,
            Some(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Split, cx))),
        ),
        segment(
            "diff-mode-inline",
            "Inline",
            choices.mode == DiffMode::Inline,
            Some(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Inline, cx))),
        ),
    ]);
    let spans = segmented(vec![
        segment(
            "diff-span-hunks",
            "Hunks",
            !choices.whole_file,
            Some(cx.listener(|this, _, _, cx| this.set_whole_file(false, cx))),
        ),
        segment(
            "diff-span-whole",
            "Whole file",
            choices.whole_file,
            Some(cx.listener(|this, _, _, cx| this.set_whole_file(true, cx))),
        ),
    ]);
    let ignore = !choices.ignore_whitespace;
    let word = choices.word_diff;
    div()
        .flex()
        .flex_wrap()
        .flex_none()
        .items_center()
        .gap_x(px(18.))
        .gap_y(px(6.))
        .py(px(4.))
        .min_h(px(42.))
        .px(px(14.))
        .bg(theme::diff_header())
        .border_b_1()
        .border_color(theme::border())
        .child(modes)
        // In the inline layout the marks are always on: the box is checked and locked, as in the
        // mockup.
        .child(if choices.mode == DiffMode::Inline {
            checkbox(
                "diff-word-diff",
                "Word diff",
                true,
                None::<fn(&ClickEvent, &mut Window, &mut App)>,
            )
        } else {
            checkbox(
                "diff-word-diff",
                "Word diff",
                choices.word_diff,
                Some(cx.listener(move |this, _, _, cx| this.set_word_diff(!word, cx))),
            )
        })
        .child(checkbox(
            "diff-ignore-whitespace",
            "Ignore whitespace",
            choices.ignore_whitespace,
            Some(cx.listener(move |this, _, _, cx| this.set_ignore_whitespace(ignore, cx))),
        ))
        .child(spans)
}

// ---- The panels of the states without lines ---------------------------------------------------

pub(crate) fn panel(selector: &'static str) -> gpui::Div {
    div()
        .debug_selector(move || selector.into())
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .p(px(24.))
        .text_size(px(13.))
}

pub(crate) fn title(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub(crate) fn quiet(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(12.5))
        .text_color(muted())
        .child(text.into())
}

fn simple_panel(selector: &'static str, text: impl Into<SharedString>) -> gpui::Div {
    panel(selector).child(quiet(text))
}

/// A button of a panel that does something.
pub(crate) fn action_button(
    selector: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    button_shell(selector)
        .id(selector)
        .h(px(28.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme::accent())
        .text_color(theme::accent())
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.bg(Hsla::from(theme::accent()).opacity(0.12)))
        .on_click(on_click)
        .child(label)
}

fn too_large_panel(large: &TooLargeDiff, cx: &mut Context<DiffView>) -> gpui::Div {
    panel("diff-state-too-large")
        .child(title(messages::too_large_title(large)))
        .children(messages::too_large_lines(large).into_iter().map(quiet))
        .when(large.forcible, |panel| {
            panel.child(action_button(
                "diff-load-anyway",
                "Load anyway",
                cx.listener(|_, _, _, cx| cx.emit(DiffEvent::LoadAnyway)),
            ))
        })
}

/// The row of one fact about one side of a binary file.
fn fact(label: &'static str, value: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(24.))
        .child(
            div()
                .flex_none()
                .w(px(64.))
                .text_size(px(12.))
                .text_color(muted())
                .child(label),
        )
        .child(value)
}

fn mono(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .min_w_0()
        .truncate()
        .font_family(theme::MONO)
        .text_size(px(12.))
        .child(text.into())
}

fn binary_side(binary: &BinaryDiff, side: Side, cx: &mut Context<DiffView>) -> Option<gpui::Div> {
    let found = binary.side(side)?;
    let (hash_copy, md5_copy, md5_button, card) = match side {
        Side::Old => (
            "diff-copy-old-hash",
            "diff-copy-old-md5",
            "diff-md5-old",
            "diff-binary-old",
        ),
        Side::New => (
            "diff-copy-new-hash",
            "diff-copy-new-md5",
            "diff-md5-new",
            "diff-binary-new",
        ),
    };
    let hash = match &found.blob {
        Some(id) => {
            let hex = id.to_hex().as_str().to_string();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(mono(hex.clone()))
                .child(copy_button(hash_copy, hex))
                .into_any_element()
        }
        None => quiet("none yet: the file is not in Git").into_any_element(),
    };
    let md5 = match &found.md5 {
        Md5State::NotComputed => action_button(md5_button, "Compute MD5", {
            cx.listener(move |this, _, _, cx| this.compute_md5(side, cx))
        })
        .into_any_element(),
        Md5State::Computing => quiet("Computing\u{2026}").into_any_element(),
        Md5State::Digest(digest) => {
            let hex = digest.to_hex();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(mono(hex.clone()))
                .child(copy_button(md5_copy, hex))
                .into_any_element()
        }
        Md5State::Failed(why) => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::danger())
                    .child(why.clone()),
            )
            .child(action_button(md5_button, "Try again", {
                cx.listener(move |this, _, _, cx| this.compute_md5(side, cx))
            }))
            .into_any_element(),
    };
    Some(
        div()
            .debug_selector(move || card.into())
            .flex()
            .flex_col()
            .gap(px(4.))
            .w_full()
            .max_w(px(640.))
            .p(px(14.))
            .rounded(px(8.))
            .bg(theme::form())
            .border_1()
            .border_color(theme::border())
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(messages::binary_side_line(binary, side)),
            )
            .child(fact("Git hash", hash))
            .child(fact("MD5", md5)),
    )
}

fn binary_panel(binary: &BinaryDiff, cx: &mut Context<DiffView>) -> gpui::Div {
    panel("diff-state-binary")
        .child(title(messages::binary_title(binary)))
        .child(quiet("A binary file cannot be shown as lines."))
        .children(binary_side(binary, Side::Old, cx))
        .children(binary_side(binary, Side::New, cx))
}

fn error_panel(message: &SharedString) -> gpui::Div {
    panel("diff-state-error")
        .child(title("This diff could not be shown"))
        .child(
            div()
                .max_w(px(640.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(theme::diff_removed())
                .border_1()
                .border_color(theme::error_border())
                .text_size(px(12.5))
                .child(message.clone()),
        )
}

impl Render for DiffView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = self.choices.get();
        let root = div()
            .debug_selector(|| "diff-view".into())
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::centre())
            .text_color(theme::text())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &CloseDiff, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll_by(0., -LINE_H, cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll_by(0., LINE_H, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.scroll_key(Scroll::PageUp, cx)))
            .on_action(
                cx.listener(|this, _: &PageDown, _, cx| this.scroll_key(Scroll::PageDown, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ScrollToStart, _, cx| this.scroll_key(Scroll::Start, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ScrollToEnd, _, cx| this.scroll_key(Scroll::End, cx)),
            );
        let Some(document) = &self.document else {
            return root;
        };
        let header = file_header(&document.header, self.closable, self.history_button, cx);
        let (show_options, content) = match &document.body {
            DiffBody::Text(text) => {
                if !self.body.has_rows() && (self.convert.is_some() || self.body.is_building()) {
                    (
                        true,
                        simple_panel("diff-state-preparing", "Preparing the diff\u{2026}"),
                    )
                } else if self.body.has_rows() && self.body.row_count() == 0 {
                    (
                        true,
                        simple_panel("diff-state-empty", messages::no_rows_line(text)),
                    )
                } else {
                    (true, self.text_body(cx))
                }
            }
            DiffBody::Loading => (
                true,
                simple_panel("diff-state-loading", "Loading the diff\u{2026}"),
            ),
            DiffBody::Binary(binary) => (false, binary_panel(binary, cx)),
            DiffBody::TooLarge(large) => (false, too_large_panel(large, cx)),
            DiffBody::Submodule(submodule) => (
                false,
                panel("diff-state-submodule")
                    .child(title(messages::submodule_line(submodule)))
                    .child(quiet(
                        "The contents of a submodule are in its own repository.",
                    )),
            ),
            DiffBody::Unchanged(reason) => (
                reason.is_whitespace(),
                simple_panel("diff-state-unchanged", messages::unchanged_line(reason)),
            ),
            DiffBody::Error(message) => (false, error_panel(message)),
            DiffBody::Missing => (
                false,
                simple_panel("diff-state-missing", messages::MISSING_LINE),
            ),
            DiffBody::Unavailable(text) => {
                (false, simple_panel("diff-state-unavailable", text.clone()))
            }
        };
        root.child(header)
            .when(show_options, |root| root.child(option_bar(choices, cx)))
            .child(content)
    }
}

impl DiffView {
    /// The body of a text diff: the rows, painted by one canvas, with the wheel, the hover of
    /// the row under the pointer and the two scrollbars.
    fn text_body(&self, cx: &mut Context<Self>) -> gpui::Div {
        let scroll = Rc::clone(&self.body.scroll);
        div().flex().flex_col().flex_1().min_h_0().child(
            div()
                .id("diff-body")
                .debug_selector(|| "diff-body".into())
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .on_scroll(
                    cx.listener(|this, event: &ScrollEvent, _, cx| this.on_scroll(event, cx)),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    this.hover_at(event.position, cx)
                }))
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if !hovered {
                        this.pointer = None;
                        if this.body.set_hover(None) {
                            cx.notify();
                        }
                    }
                }))
                .child(body_canvas(Rc::clone(&self.body)))
                .child(scrollbar(Axis::Vertical, Rc::clone(&scroll)))
                .child(scrollbar(Axis::Horizontal, scroll)),
        )
    }
}
