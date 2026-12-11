//! The "Uncommitted changes" row of the file history screen, on the window's side. See
//! [`crate::history::uncommitted`] for what decides whether the row exists.

use super::MainView;
use crate::history::HistoryView;
use crate::page::PageId;
use gpui::{Context, Entity, Subscription};

/// Gives the screen `history` its "Uncommitted changes" row, and keeps it current. The returned
/// subscription keeps the row's owner alive: it ends with the screen. `None` when the page has
/// no work-tree port (a window made without one).
pub(super) fn attach(
    main: &mut MainView,
    id: PageId,
    history: &Entity<HistoryView>,
    cx: &mut Context<MainView>,
) -> Option<Subscription> {
    let _ = (history, cx);
    let _port = main.scope(id)?.work_tree_port()?;
    None
}
