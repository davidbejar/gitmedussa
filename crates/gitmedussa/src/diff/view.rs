//! The diff view entity.

use super::body::PaintedBody;
use super::choices::{DiffChoices, DiffMode, SharedChoices};
use super::model::{DiffDocument, Md5State, Side};
use gpui::{
    actions, div, prelude::*, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    KeyBinding, Render, Window,
};
use std::cell::Ref;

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
}

/// The diff view of one file. A pure view over the [`DiffDocument`] it is given.
pub struct DiffView {
    choices: SharedChoices,
    document: Option<DiffDocument>,
    focus: FocusHandle,
    painted: std::cell::RefCell<PaintedBody>,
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
        DiffView {
            choices,
            document: None,
            focus: cx.focus_handle(),
            painted: Default::default(),
        }
    }

    /// Shows `document`, replacing the one before.
    pub fn set_document(&mut self, document: DiffDocument, cx: &mut Context<Self>) {
        self.document = Some(document);
        cx.notify();
    }

    /// The document shown.
    pub fn document(&self) -> Option<&DiffDocument> {
        self.document.as_ref()
    }

    /// The view choices now.
    pub fn choices(&self) -> DiffChoices {
        self.choices.get()
    }

    /// Switches the layout.
    pub fn set_mode(&mut self, mode: DiffMode, cx: &mut Context<Self>) {
        let _ = (mode, cx);
    }

    /// Switches "ignore whitespace".
    pub fn set_ignore_whitespace(&mut self, on: bool, cx: &mut Context<Self>) {
        let _ = (on, cx);
    }

    /// Switches "whole file".
    pub fn set_whole_file(&mut self, on: bool, cx: &mut Context<Self>) {
        let _ = (on, cx);
    }

    /// Sets the MD5 of a side of a binary file.
    pub fn set_md5(&mut self, side: Side, state: Md5State, cx: &mut Context<Self>) {
        let _ = (side, state, cx);
    }

    /// The number of rows in the layout shown (0 with no text diff).
    pub fn row_count(&self) -> u32 {
        0
    }

    /// Pixels scrolled down.
    pub fn scroll_top(&self) -> f64 {
        0.
    }

    /// Pixels scrolled right.
    pub fn scroll_left(&self) -> f64 {
        0.
    }

    /// Scrolls so that `row` is the first row shown.
    pub fn scroll_to_row(&mut self, row: u32, cx: &mut Context<Self>) {
        let _ = (row, cx);
    }

    /// Scrolls by `(right, down)` pixels.
    pub fn scroll_by(&mut self, right: f64, down: f64, cx: &mut Context<Self>) {
        let _ = (right, down, cx);
    }

    /// What the last frame painted.
    pub fn painted(&self) -> Ref<'_, PaintedBody> {
        self.painted.borrow()
    }
}

impl Render for DiffView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().debug_selector(|| "diff-view".into()).size_full()
    }
}
