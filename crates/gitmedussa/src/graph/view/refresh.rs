//! A refresh of the graph that is shown: the comparison of a new history load with the rows
//! shown, the labels-only change, and the rebuild.
//!
//! A rebuild swaps the session at once: the old store is dropped and every row index the view
//! held is turned into a commit id or forgotten. What the user sees does not jump: the visible
//! rows are kept as a frozen copy (their text, their ids, and the lane geometry the last frame
//! painted) and drawn instead of the new store until the new load has the anchor row (the
//! selected commit when it is on screen, else the top visible commit) and a screen of rows below
//! it. Then the anchor is put back where it is on screen and the frozen copy goes. While frozen:
//!
//! - scrolling moves the frozen rows; rows outside the copy are drawn blank, and the end of the
//!   freeze keeps the anchor where the scrolling put it;
//! - a click on a frozen row selects its commit once the new load has it;
//! - the up and down keys do nothing;
//! - a jump (a ref in the left panel, a parent in the details) selects its commit once loaded.
//!
//! No frame draws an old row index from the new store, and no old row index leaves the view.

use super::{GraphEvent, GraphView, RefreshEvent, Selection, SelectionChanged};
use crate::graph::geometry::{ListMap, ROW_H};
use crate::graph::rowtext::RowText;
use crate::graph::session::{Checked, LoadStatus, Session};
use gitmedussa_core::{CommitRows, GitRef, ObjectId, RefKind, RowIndex, Stash};
use gpui::{Context, ScrollStrategy, Window};
use std::collections::HashMap;
use std::rc::Rc;
use std::task::Poll;

/// The visible rows of the graph before a rebuild, drawn until the new load reaches the anchor.
pub(super) struct Frozen {
    /// The old row of the first frozen row.
    pub(super) first: RowIndex,
    pub(super) ids: Vec<ObjectId>,
    pub(super) texts: Vec<Rc<RowText>>,
    /// The list rows of the old graph: its mapping and its length.
    pub(super) map: ListMap,
    pub(super) len: usize,
    /// The widest row of the old graph, in lanes.
    pub(super) lanes: u32,
    /// The old row drawn as selected.
    pub(super) selected: Option<RowIndex>,
    /// The index in `ids` of the anchor.
    anchor: usize,
    /// Where each frozen commit is in the new graph, once found.
    found: Vec<Option<RowIndex>>,
    /// The frozen ids, to their index in `ids`.
    index: HashMap<ObjectId, usize>,
    /// The first row of the new graph not searched yet.
    searched: RowIndex,
}

impl Frozen {
    /// The text of old row `row`, when it is one of the frozen rows.
    pub(super) fn text(&self, row: RowIndex) -> Option<&Rc<RowText>> {
        self.texts.get(row.checked_sub(self.first)? as usize)
    }

    fn id(&self, row: RowIndex) -> Option<ObjectId> {
        self.ids.get(row.checked_sub(self.first)? as usize).copied()
    }

    /// Looks for the frozen commits among the rows of `store` loaded since the last search.
    fn search(&mut self, store: &impl CommitRows) {
        let end = store.row_count();
        for row in self.searched..end {
            if let Some(commit) = store.commit(row) {
                if let Some(&i) = self.index.get(&commit.id) {
                    self.found[i].get_or_insert(row);
                }
            }
        }
        self.searched = end;
    }

    /// Forgets where the frozen commits were found: the rows of the new graph changed (branches
    /// were hidden or shown).
    pub(super) fn search_again(&mut self) {
        self.found.fill(None);
        self.searched = 0;
    }

    /// The anchor, else the frozen commit nearest to it that was found: its index in `ids` and
    /// its row in the new graph.
    fn landmark(&self) -> Option<(usize, RowIndex)> {
        let n = self.ids.len();
        (0..n)
            .flat_map(|d| [self.anchor.checked_sub(d), Some(self.anchor + d)])
            .flatten()
            .filter(|&i| i < n)
            .find_map(|i| self.found[i].map(|row| (i, row)))
    }
}

/// The commits of a selection of several before a rebuild, by id: selected again at their rows of
/// the new graph once its load ends; those it does not have leave the selection.
#[derive(Clone, Debug)]
pub(super) struct WantedSeveral {
    ids: Vec<ObjectId>,
    anchor: Option<ObjectId>,
    last: Option<ObjectId>,
}

/// A commit to select once the new graph has it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wanted {
    pub(super) id: ObjectId,
    /// It was selected before the rebuild: finding it changes no selection.
    pub(super) kept: bool,
    /// Scroll it into view once found (a jump).
    pub(super) scroll: bool,
}

impl GraphView {
    /// Compares the load of `session` (a refresh's history load) with the rows shown, keeping
    /// none of its rows, and changes the view as it says: the labels only, or a rebuild from
    /// the same load. Emits [`RefreshEvent`]. False, and `session` dropped, when the rows shown
    /// are still loading or another refresh runs.
    pub fn check(&mut self, mut session: Session, cx: &mut Context<Self>) -> bool {
        let shown_done = self.session.as_ref().is_some_and(|s| !s.is_open());
        if self.checking.is_some() || self.rebuilding || !shown_done {
            session.stop();
            return false;
        }
        session.begin_check();
        self.checking = Some(session);
        let mut noop = std::task::Context::from_waker(std::task::Waker::noop());
        if self.poll_check(&mut noop, cx).is_pending() {
            self.check_task = Some(cx.spawn(async move |this, cx| {
                std::future::poll_fn(|task_cx| {
                    match this.update(cx, |view, cx| view.poll_check(task_cx, cx)) {
                        Ok(poll) => poll,
                        Err(_) => Poll::Ready(()),
                    }
                })
                .await
            }));
        }
        true
    }

    /// Takes what the comparison has queued. `Ready` once it has said how the view changes.
    fn poll_check(
        &mut self,
        task_cx: &mut std::task::Context<'_>,
        cx: &mut Context<Self>,
    ) -> Poll<()> {
        let (Some(check), Some(shown)) = (self.checking.as_mut(), self.session.as_ref()) else {
            return Poll::Ready(());
        };
        let outcome = check.drain_check(shown.store(), task_cx);
        if matches!(outcome, Checked::Pending) {
            return Poll::Pending;
        }
        let session = self.checking.take();
        match outcome {
            Checked::Pending => {}
            Checked::Labels { refs, stashes } => {
                self.put_refs(refs, stashes, cx);
                cx.emit(RefreshEvent::Labels);
            }
            Checked::Rebuild => {
                if let Some(session) = session {
                    self.rebuild(session, cx);
                }
            }
            Checked::Restart => cx.emit(RefreshEvent::Restart),
            Checked::Retry => cx.emit(RefreshEvent::Retry),
            Checked::Failed(error) => cx.emit(RefreshEvent::Failed(error)),
        }
        Poll::Ready(())
    }

    /// Puts new refs on the rows shown.
    fn put_refs(&mut self, refs: Vec<GitRef>, stashes: Vec<Stash>, cx: &mut Context<Self>) {
        // New refs can drop a hidden branch that was deleted, or move the rows shown.
        let standing = self.standing();
        let Some(session) = self.session.as_mut() else {
            return;
        };
        // Like with like: the session's refs hold a label per stash, the load's listing none.
        let listed: Vec<GitRef> = session
            .refs()
            .iter()
            .filter(|r| r.kind != RefKind::Stash)
            .cloned()
            .collect();
        let refs_moved = !gitmedussa_core::refresh::same_refs(&listed, &refs);
        let stashes_moved = session.stashes() != stashes.as_slice();
        if !refs_moved && !stashes_moved {
            return; // nothing moved: nothing is rebuilt or redrawn
        }
        if stashes_moved {
            session.set_stashes(stashes);
            self.stashes_seen = session.stashes_version();
            self.stashes_epoch += 1;
        }
        if refs_moved {
            session.set_refs(refs);
        }
        self.refs_seen = session.refs_version();
        self.texts.clear();
        if let Some(standing) = standing {
            self.after_shown_change(standing, cx);
        }
        cx.emit(GraphEvent);
        cx.notify();
    }

    /// Shows the load of `session` as the new graph of the same repository. The visible rows
    /// stay frozen as they were until the new load reaches the row the user's place is anchored
    /// to; the selection, the scroll position and the uncommitted row are kept.
    pub fn rebuild(&mut self, mut session: Session, cx: &mut Context<Self>) {
        self.checking = None;
        self.check_task = None;
        self.drain_task = None;
        let mut hidden_before = None;
        if let Some(mut old) = self.session.take() {
            // The hidden branches stay hidden in the new graph of the same repository.
            session.set_hidden(old.hidden().clone());
            hidden_before = Some(old.hidden().clone());
            let kept = match self.selected {
                Some(Selection::Commit(row)) => old.rows().commit(row).map(|c| (row, c.id)),
                _ => None,
            };
            if let Some(Selection::Several(comparison)) = self.selected {
                // Converted to ids once, here; the rows of the old graph mean nothing after, so
                // nothing is selected until the load ends (as for one commit kept): a Shift-click
                // or a key meanwhile never starts from an old row.
                let rows = old.rows();
                let id = |row: RowIndex| rows.commit(row).map(|c| c.id);
                self.wanted_several = Some(WantedSeveral {
                    ids: self.picked.rows().filter_map(id).collect(),
                    anchor: self.anchor.and_then(id),
                    last: self.last_clicked.and_then(id),
                });
                self.frozen = self.freeze(&mut old, Some(comparison.newest));
                self.selected = None;
                self.summary_stale = true;
            } else {
                self.frozen = self.freeze(&mut old, kept.map(|(row, _)| row));
            }
            // The rows a Shift-click starts from and Up and Down go on from are the old graph's.
            self.forget_picked();
            if let Some((_, id)) = kept {
                self.selected = None;
                self.summary_stale = true;
                self.wanted = Some(Wanted {
                    id,
                    kept: true,
                    scroll: false,
                });
            }
            self.refs_base += old.refs_version();
            old.stop();
        }
        self.generation += 1;
        self.wanted_from = 0;
        self.texts.clear();
        self.rebuilding = true;
        session.drain_now();
        self.refs_seen = session.refs_version();
        self.stashes_seen = session.stashes_version();
        self.stashes_epoch += 1;
        // The new load's refs may have dropped a deleted branch from the hidden set.
        let hidden_changed = hidden_before.is_some_and(|before| &before != session.hidden());
        self.session = Some(session);
        self.after_drain(cx);
        if self.session.as_ref().is_some_and(Session::is_open) {
            self.spawn_drain(cx);
        }
        if hidden_changed {
            cx.emit(super::VisibilityChanged);
        }
        cx.emit(GraphEvent);
        cx.notify();
    }

    /// A frozen copy of the rows the last frame drew from `old`; `None` when none was drawn.
    fn freeze(&mut self, old: &mut Session, selected: Option<RowIndex>) -> Option<Frozen> {
        let (first, n) = {
            let painted = self.painted.borrow();
            (painted.first, painted.window.len() as RowIndex)
        };
        let now = super::unix_now();
        let store = old.rows();
        let mut ids = Vec::with_capacity(n as usize);
        let mut texts = Vec::with_capacity(n as usize);
        for row in first..first + n {
            let Some(commit) = store.commit(row) else {
                break;
            };
            ids.push(commit.id);
            texts.push(self.texts.get(row, &commit, store.labels(row), now));
        }
        if ids.is_empty() {
            return None;
        }
        let anchor = selected
            .and_then(|row| row.checked_sub(first))
            .map(|i| i as usize)
            .filter(|&i| i < ids.len())
            .unwrap_or(0);
        let index = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        Some(Frozen {
            first,
            found: vec![None; ids.len()],
            ids,
            texts,
            map: self.list_map(),
            len: self.list_map().len(store.row_count()),
            lanes: self.lanes().history,
            selected,
            anchor,
            index,
            searched: 0,
        })
    }

    /// After rows came in: ends the freeze when the anchor is in, selects a wanted commit, and
    /// says when a rebuild's load ended.
    pub(super) fn after_drain(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let open = session.is_open();
        if let Some(frozen) = self.frozen.as_mut() {
            frozen.search(&session.rows());
            let loaded = session.rows().row_count();
            let ready = frozen.found[frozen.anchor]
                .is_some_and(|row| row + frozen.ids.len() as RowIndex <= loaded);
            // While branches are hidden, the rows shown are known only with the refs.
            let shown_known = session.refs_known() || session.hidden().is_empty();
            if (ready && shown_known) || !open {
                self.thaw(cx);
            }
        }
        if self.frozen.is_none() {
            self.find_wanted(open, cx);
            if !open {
                self.find_wanted_several(cx);
            }
        }
        if self.rebuilding && !open {
            self.rebuilding = false;
            let failed = match self.session.as_ref().map(Session::status) {
                Some(LoadStatus::Failed(error)) => Some(error.clone()),
                _ => None,
            };
            let unresolved = self
                .session
                .as_ref()
                .is_some_and(Session::stashes_unresolved);
            cx.emit(match failed {
                Some(error) => RefreshEvent::Failed(error),
                None => RefreshEvent::Rebuilt,
            });
            if unresolved {
                cx.emit(RefreshEvent::Retry);
            }
        }
    }

    /// Ends the freeze: the anchor (or the frozen commit nearest to it) goes back where it is on
    /// screen now, and the uncommitted row is placed again in the new graph.
    fn thaw(&mut self, cx: &mut Context<Self>) {
        let Some(frozen) = self.frozen.take() else {
            return;
        };
        if let Some((i, row)) = frozen.landmark() {
            let old_index = frozen.map.index_of(frozen.first + i as RowIndex);
            let on_screen = old_index as f32 * ROW_H - self.scroll_top();
            let new_index = self.list_map().index_of(row);
            let top = (new_index as f32 * ROW_H - on_screen).max(0.);
            let base = self.scroll.0.borrow().base_handle.clone();
            let offset = base.offset();
            base.set_offset(gpui::point(offset.x, gpui::px(-top)));
        }
        self.head = None;
        self.place = None;
        self.resolve_head();
        cx.notify();
    }

    /// Selects again the commits of a selection of several that the ended load has, at their new
    /// rows, and emits [`SelectionChanged`] (`None` when it has none of them). A load that failed
    /// part way may not have reached them: they stay wanted, for the next refresh.
    fn find_wanted_several(&mut self, cx: &mut Context<Self>) {
        let failed = self
            .session
            .as_ref()
            .is_some_and(|session| matches!(session.status(), LoadStatus::Failed(_)));
        if failed {
            return;
        }
        let (Some(wanted), Some(session)) = (self.wanted_several.take(), self.session.as_ref())
        else {
            return;
        };
        // One pass over the new rows against a set of the ids: a lookup by id scans the rows
        // (`row_of_commit`), which for every id of a long range would be quadratic.
        let rows = session.rows();
        let ids: std::collections::HashSet<ObjectId> = wanted.ids.into_iter().collect();
        let mut set = super::picked::RowSet::default();
        let (mut anchor, mut last) = (None, None);
        for row in 0..rows.row_count() {
            let Some(id) = rows.commit(row).map(|c| c.id) else {
                continue;
            };
            if ids.contains(&id) {
                set.insert(row);
            }
            if wanted.anchor == Some(id) {
                anchor = Some(row);
            }
            if wanted.last == Some(id) {
                last = Some(row);
            }
        }
        self.anchor = anchor;
        self.last_clicked = last;
        self.take_picked(set, cx);
        if self.selected.is_none() {
            // Nothing was selected while the load ran: `take_picked` saw no change to tell.
            cx.emit(SelectionChanged(None));
        }
    }

    /// Selects the wanted commit once it is loaded; when the load ended without it, selects
    /// `HEAD`'s commit.
    fn find_wanted(&mut self, open: bool, cx: &mut Context<Self>) {
        let (Some(wanted), Some(session)) = (self.wanted, self.session.as_ref()) else {
            return;
        };
        let store = session.rows();
        let end = store.row_count();
        let found = (self.wanted_from..end)
            .find(|&row| store.commit(row).is_some_and(|c| c.id == wanted.id));
        self.wanted_from = end;
        match found {
            Some(row) => {
                self.wanted = None;
                self.selected = Some(Selection::Commit(row));
                if wanted.scroll {
                    let index = self.list_map().index_of(row);
                    self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
                }
                self.summary_stale = false;
                if wanted.kept {
                    cx.emit(RefreshEvent::RowsMoved);
                } else {
                    cx.emit(SelectionChanged(self.selected));
                }
                cx.notify();
            }
            // A load that failed part way may not have reached it: it stays wanted, for the
            // next refresh, and nothing is said to be gone.
            None if !open && matches!(session.status(), LoadStatus::Failed(_)) => {}
            None if !open => {
                self.wanted = None;
                self.summary_stale = false;
                self.selected = head_row(&store).map(Selection::Commit);
                cx.emit(SelectionChanged(self.selected));
                if wanted.kept {
                    cx.emit(RefreshEvent::SelectedGone);
                }
                cx.notify();
            }
            None => {}
        }
    }

    /// A press on commit row `row`, the `click_count`th of a run of clicks: see `press_row`; on
    /// a frozen row a plain press selects its commit once loaded, and a Cmd- or Shift-press does
    /// nothing.
    pub(super) fn click_commit(
        &mut self,
        row: RowIndex,
        click_count: usize,
        modifiers: gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.frozen.is_none() {
            self.press_row(Selection::Commit(row), click_count, modifiers, window, cx);
            return;
        }
        // A Cmd- or Shift-click on a picture of the old rows changes nothing: the rows it would
        // add are not loaded yet, and the selection it would add to is kept by commit.
        let modified = modifiers.shift || modifiers.secondary(cx);
        let Some(frozen) = self.frozen.as_mut().filter(|_| !modified) else {
            window.focus(&self.focus, cx);
            return;
        };
        if let Some(id) = frozen.id(row) {
            frozen.selected = Some(row);
            self.wanted_several = None;
            self.wanted = Some(Wanted {
                id,
                kept: false,
                scroll: false,
            });
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// A jump to `id` during the freeze: kept until the commit is loaded.
    pub(super) fn jump_while_frozen(
        &mut self,
        id: &ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(frozen) = self.frozen.as_mut() {
            frozen.selected = frozen.index.get(id).map(|&i| frozen.first + i as RowIndex);
        }
        self.wanted_several = None;
        self.wanted = Some(Wanted {
            id: *id,
            kept: false,
            scroll: true,
        });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// True while the visible rows are the frozen copy of the graph before a rebuild.
    pub fn is_frozen(&self) -> bool {
        self.frozen.is_some()
    }

    /// True while a comparison or a rebuild's load runs.
    pub fn is_refreshing(&self) -> bool {
        self.checking.is_some() || self.rebuilding
    }
}

/// The row of `HEAD`'s commit among the rows shown, when it is loaded.
fn head_row(store: &gitmedussa_core::ShownRows<'_>) -> Option<RowIndex> {
    let head = store
        .refs()
        .iter()
        .find(|r| r.kind == RefKind::Head || r.is_checked_out)?;
    store.row_of_commit(&head.target)
}
