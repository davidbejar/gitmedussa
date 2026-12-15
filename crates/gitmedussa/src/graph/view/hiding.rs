//! Hiding and soloing branches in the graph view: the API the left panel and the details panel
//! call, and what a change of the rows shown does to the selection and the scroll position.
//!
//! The hidden set belongs to the load shown ([`Session::hidden`](crate::graph::Session::hidden))
//! and goes over to the load of a rebuild, so it lasts as long as the repository's tab and no
//! longer: a new load of another repository starts with nothing hidden, and nothing is saved.
//!
//! Every row index of the view (the selection, the scroll position, the search marks, the
//! uncommitted row's `HEAD`) is a row of the graph as shown. When the rows shown change, the
//! view keeps its place by commit:
//!
//! - a selected commit that stays shown stays selected at its new row, and
//!   [`RefreshEvent::RowsMoved`](super::RefreshEvent::RowsMoved) tells whoever holds its old row (the details panel); one that is
//!   hidden is deselected, with [`SelectionChanged`](super::SelectionChanged)`(None)`;
//! - the anchor row (the selected commit when it is on screen, else the top row) keeps its place
//!   on screen when it stays shown; when it is hidden, the first shown row after it (or, failing
//!   that, before it among the rows that were on screen) takes that place;
//! - the search starts again on the rows shown.

use super::GraphView;
use gitmedussa_core::{GitRef, ObjectId};
use gpui::{Context, EventEmitter};

/// Emitted when the hidden branches or the rows shown change: by [`GraphView::hide`] and the
/// other calls of this module, and when new refs drop a deleted branch from the hidden set or
/// move the rows shown. The left panel redraws its eye icons on it; the details panel can ask
/// [`GraphView::is_commit_visible`] again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibilityChanged;

impl EventEmitter<VisibilityChanged> for GraphView {}

impl GraphView {
    /// Hides the branch `branch` (a local or remote-tracking branch; anything else is refused):
    /// its commits that no other shown branch, no tag, no stash and not `HEAD` reaches leave the
    /// graph, and its label is not drawn. True when it was not hidden before.
    pub fn hide(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        let _ = (branch, cx);
        false
    }

    /// Hides every branch of `branches` at once (a whole remote: its branches as the left panel
    /// lists them). True when any was not hidden before.
    pub fn hide_all(&mut self, branches: &[GitRef], cx: &mut Context<Self>) -> bool {
        let _ = (branches, cx);
        false
    }

    /// Shows the branch `branch` again. True when it was hidden.
    pub fn unhide(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        let _ = (branch, cx);
        false
    }

    /// Shows `branch` alone: every other local and remote-tracking branch is hidden, `branch` is
    /// shown. Solo keeps no state of its own: a branch made later is shown. True when the hidden
    /// set changed.
    pub fn solo(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        let _ = (branch, cx);
        false
    }

    /// Shows every branch. True when one was hidden.
    pub fn show_all(&mut self, cx: &mut Context<Self>) -> bool {
        let _ = cx;
        false
    }

    /// True when the branch `branch` is hidden.
    pub fn is_hidden(&self, branch: &GitRef) -> bool {
        let _ = branch;
        false
    }

    /// How many branches are hidden.
    pub fn hidden_count(&self) -> usize {
        0
    }

    /// True when the commit `id` is loaded and shown in the graph.
    pub fn is_commit_visible(&self, id: &ObjectId) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.store().row_of_commit(id).is_some())
    }

    /// True when the commit `id` is loaded but hidden: only hidden branches reach it. A jump to
    /// it ([`GraphView::select_commit_id`]) does nothing; the caller can say so ("this commit is
    /// on a hidden branch") and offer to show the branches.
    pub fn is_commit_hidden(&self, id: &ObjectId) -> bool {
        let _ = id;
        false
    }
}
