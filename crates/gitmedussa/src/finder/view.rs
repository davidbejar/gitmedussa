//! The finder's view: the panel with the query box, the grouped results and the key legend.

use super::model::Model;
use super::source::{Entry, EntryId, FinderMode};
use crate::shell::text_input::TextInput;
use gpui::{
    actions, div, App, AppContext as _, Context, Entity, EventEmitter, IntoElement, Render,
    ScrollHandle, Window,
};
use std::ops::Range;

actions!(
    finder,
    [
        /// Cmd/Ctrl+P: open the finder with everything in one box, or close it.
        OpenFinder,
        /// Cmd/Ctrl+Shift+P: open the finder with commands only, or close it.
        OpenFinderCommands,
        /// Page Up in the finder's list.
        PageUp,
        /// Page Down in the finder's list.
        PageDown
    ]
);

/// Binds the keys that open the finder, and the list's page keys.
pub fn bind_finder_keys(cx: &mut App) {
    let _ = cx;
}

/// What the finder tells its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinderEvent {
    /// The entry with this id was run (by Enter or a click). The finder is done: the owner closes
    /// it and acts.
    Run(EntryId),
    /// The user closed the finder without running anything (Escape).
    Closed,
}

impl EventEmitter<FinderEvent> for FinderView {}

/// The finder's panel.
pub struct FinderView {
    model: Model,
    mode: FinderMode,
    input: Entity<TextInput>,
    scroll: ScrollHandle,
}

impl FinderView {
    /// A finder over `entries`, for the empty query.
    pub fn new(entries: Vec<Entry>, mode: FinderMode, cx: &mut Context<Self>) -> Self {
        FinderView {
            model: Model::new(entries),
            mode,
            input: cx.new(TextInput::new),
            scroll: ScrollHandle::new(),
        }
    }

    /// The mode it was opened in.
    pub fn mode(&self) -> FinderMode {
        self.mode
    }

    /// Gives the keyboard to the query box.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let _ = (window, cx);
    }

    /// The query as typed.
    pub fn query(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    /// The labels of the rows, top to bottom.
    pub fn row_labels(&self) -> Vec<String> {
        Vec::new()
    }

    /// The titles of the groups with their counts.
    pub fn group_counts(&self) -> Vec<(String, usize)> {
        Vec::new()
    }

    /// The selected row's label.
    pub fn selected_label(&self) -> Option<String> {
        None
    }

    /// The matched byte ranges of a row's label.
    pub fn emphasis(&self, row: usize) -> Vec<Range<usize>> {
        let _ = row;
        Vec::new()
    }

    /// How far the list is scrolled down, in pixels.
    pub fn scroll_offset(&self) -> f32 {
        0.
    }

    /// What the list says when it has no rows: a title and a hint.
    pub fn empty_message(&self, cx: &App) -> Option<(String, String)> {
        let _ = cx;
        None
    }

    /// The footer's status text.
    pub fn status(&self) -> String {
        String::new()
    }
}

impl Render for FinderView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
