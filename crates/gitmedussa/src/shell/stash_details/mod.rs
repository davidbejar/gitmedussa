//! The right panel while a stash row is selected: the stash's message, date and branch, and one
//! list of every file it holds.

pub mod model;

use crate::shell::commit_details::FileLayout;
use crate::shell::uncommitted::WorkTreePort;
use gitmedussa_core::{FileRequest, ObjectId, Stash};
use gpui::{div, Context, EventEmitter, IntoElement, ParentElement, Render, Styled, Window};
use std::sync::Arc;

/// The user chose a file of the list: its diff should open.
#[derive(Clone, Debug)]
pub struct StashFileChosen {
    /// The entry's place in the list.
    pub entry: usize,
    /// The commit the file is asked of: the stash, or its commit of untracked files.
    pub commit: ObjectId,
    /// What its diff is asked with.
    pub request: FileRequest,
    /// For a rename, the path before.
    pub old_path: Option<Box<[u8]>>,
}

/// The user pressed the mouse in the panel, on anything: the owner gives the keys back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StashPressed;

/// The right panel's content for a selected stash.
pub struct StashPanel {}

impl EventEmitter<StashFileChosen> for StashPanel {}
impl EventEmitter<StashPressed> for StashPanel {}

impl StashPanel {
    /// A panel with nothing to show.
    pub fn new(_cx: &mut Context<Self>) -> StashPanel {
        StashPanel {}
    }

    /// Gives the panel the port of the repository now open (or `None`).
    pub fn set_port(&mut self, _port: Option<Arc<dyn WorkTreePort>>, _cx: &mut Context<Self>) {}

    /// Shows `stash`, reading its files in the background; the date is in the zone of
    /// `utc_offset_minutes`.
    pub fn show(&mut self, _stash: Stash, _utc_offset_minutes: i16, _cx: &mut Context<Self>) {}

    /// Shows nothing and forgets the stash.
    pub fn clear(&mut self, _cx: &mut Context<Self>) {}

    /// Marks no file: the diff was closed.
    pub fn clear_selection(&mut self, _cx: &mut Context<Self>) {}

    /// The stash shown.
    pub fn shown_stash(&self) -> Option<&Stash> {
        None
    }

    /// The message, the date and the branch shown.
    pub fn header_text(&self) -> Option<(String, String, String)> {
        None
    }

    /// "3 files".
    pub fn total_text(&self) -> String {
        String::new()
    }

    /// The paths of the entries listed, in order.
    pub fn entry_paths(&self) -> Vec<String> {
        Vec::new()
    }

    /// What stands in place of the list: it is being read, or could not be.
    pub fn files_note(&self) -> Option<&'static str> {
        None
    }

    /// "and N more", when the list is cut.
    pub fn more_text(&self) -> Option<String> {
        None
    }

    /// The entry whose diff is open.
    pub fn selected_entry(&self) -> Option<usize> {
        None
    }

    /// The rows of the list.
    pub fn row_count(&self) -> usize {
        0
    }

    /// The layout of the list.
    pub fn layout(&self) -> FileLayout {
        FileLayout::Path
    }
}

impl Render for StashPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}
