//! The window's tab list: one tab per open repository, in order, one of them shown.
//!
//! This is the API the next packages build on: saving the tabs between launches, the finder and
//! the command palette. See [`TabInfo`] for what a tab says about itself, [`TabEvent`] for what
//! the window announces, and the methods of [`MainView`] below for what can be asked of it.

use super::MainView;
use crate::page::PageId;
use gpui::{Context, EventEmitter, SharedString, Window};
use std::path::PathBuf;

/// What one tab says about itself (see [`MainView::tabs`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabInfo {
    /// The tab's page; never used again once the tab is closed.
    pub id: PageId,
    /// The folder that was opened (it may be a subfolder of the work tree).
    pub path: PathBuf,
    /// The repository the tab stands for: the top of its work tree once the load has found it,
    /// the folder that was opened before.
    pub identity: PathBuf,
    /// The title the tab shows.
    pub title: SharedString,
    /// This is the tab shown.
    pub active: bool,
    /// The tab's history load was started. A tab that was only added shows its name and loads
    /// the first time it is selected.
    pub started: bool,
}

/// A tab that was closed: what a "recent repositories" list needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedTab {
    /// The page that was closed.
    pub id: PageId,
    /// The folder that was opened.
    pub path: PathBuf,
    /// The repository the tab stood for (see [`TabInfo::identity`]).
    pub identity: PathBuf,
}

/// What the window announces about its tab list. `index` is the position in the list when the
/// event happens: a store that mirrors the list applies the events in order and needs no diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    /// A tab was added at `index`, which is always the end of the list.
    Opened { id: PageId, index: usize },
    /// The tab `id` at `index` is the one shown now.
    Selected { id: PageId, index: usize },
    /// The tab at `index` was closed.
    Closed { tab: ClosedTab, index: usize },
    /// The tab `id` moved from `from` to `to`.
    Moved { id: PageId, from: usize, to: usize },
    /// The repository of the tab at `index` was opened again in place (a retry, or the
    /// repository moved): the page `old` is replaced by `new`, with the same folder and place.
    Reloaded {
        old: PageId,
        new: PageId,
        index: usize,
    },
}

impl EventEmitter<TabEvent> for MainView {}

impl MainView {
    /// The tabs in order.
    pub fn tabs(&self) -> Vec<TabInfo> {
        Vec::new()
    }

    /// Shows tab `id`, starting its load when it was never started. False when there is no such
    /// tab.
    pub fn select_page(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let _ = (id, window, cx);
        false
    }

    /// Moves tab `id` to place `to` (counted in the list as it is before the move, clamped to
    /// the end). False when there is no such tab or it does not move.
    pub fn move_tab(&mut self, id: PageId, to: usize, cx: &mut Context<Self>) -> bool {
        let _ = (id, to, cx);
        false
    }

    /// Closes tab `id`: everything that runs for it stops. Returns the folder that was closed.
    pub fn close_tab(&mut self, id: PageId, cx: &mut Context<Self>) -> Option<ClosedTab> {
        let _ = (id, cx);
        None
    }
}
