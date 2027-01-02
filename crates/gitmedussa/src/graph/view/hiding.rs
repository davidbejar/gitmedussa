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
//!   [`RefreshEvent::RowsMoved`] tells whoever holds rows of it (the details panel, its row and
//!   its parents' rows, which move even when its own row does not); one that is hidden is
//!   deselected, with [`SelectionChanged`]`(None)`;
//! - a selection of several keeps its commits that stay shown, at their new rows, and loses those
//!   that are hidden; fewer than two left is one commit or none ([`SelectionChanged`] when it
//!   changed);
//! - the anchor row (the selected commit when it is on screen, else the top row; the row at the
//!   scroll position when no frame was drawn since the rows last changed) keeps its place on
//!   screen when it stays shown; when it is hidden, the first shown row after it (or, failing
//!   that, before it among the rows that were on screen) takes that place;
//! - the search starts again on the rows shown;
//! - while the rows are frozen by a rebuild, the frozen copy stays and the new load is searched
//!   again for the anchor; while branches are hidden, a rebuild stays frozen until the new load's
//!   refs say which rows are shown.

use super::picked::RowSet;
use super::{GraphView, RefreshEvent, Selection, SelectionChanged, row_text, unix_now};
use crate::graph::geometry::{Item, ROW_H};
use crate::graph::hover_zone::row_under;
use gitmedussa_core::{CommitRows, GitRef, HiddenRefs, ObjectId, RowIndex, ShownRows};
use gpui::{Context, EventEmitter};

/// Emitted when the hidden branches or the rows shown change: by [`GraphView::hide`] and the
/// other calls of this module, and when new refs drop a deleted branch from the hidden set or
/// move the rows shown. The left panel redraws its eye icons on it; the details panel can ask
/// [`GraphView::is_commit_visible`] again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibilityChanged;

impl EventEmitter<VisibilityChanged> for GraphView {}
impl EventEmitter<crate::shell::branch_visibility::BranchMenuRequested> for GraphView {}
impl EventEmitter<crate::shell::branch_visibility::RowMenuRequested> for GraphView {}

/// Where the view stood before the rows shown may change, by table row, which a change of the
/// rows shown does not move.
pub(super) struct Standing {
    /// The session's hidden-set version and shown-rows epoch.
    versions: (u32, u32),
    /// The selected commit: its row then and its table row.
    selected: Option<(RowIndex, RowIndex)>,
    /// The table rows of a selection of several, and of its anchor and its row last clicked;
    /// `None` without such a selection.
    picked: Option<(RowSet, Option<RowIndex>, Option<RowIndex>)>,
    anchor: Option<Anchor>,
}

/// The row that keeps its place on screen.
struct Anchor {
    /// Its table row.
    table: RowIndex,
    /// The table rows of the first and the last row on screen.
    first: RowIndex,
    last: RowIndex,
    /// How far below the top of the list's view its top was, in pixels.
    on_screen: f32,
}

impl GraphView {
    /// Hides the branch `branch` (a local or remote-tracking branch; anything else is refused):
    /// its label is not drawn, and every commit that no other shown branch, no tag, no stash and
    /// not `HEAD` reaches leaves the graph, one that no ref reaches included (DES-0161). True when
    /// it was not hidden before.
    pub fn hide(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, _| hidden.insert(branch))
    }

    /// Hides every branch of `branches` at once (a whole remote: its branches as the left panel
    /// lists them). True when any was not hidden before.
    pub fn hide_all(&mut self, branches: &[GitRef], cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, _| {
            // Every branch, not only up to the first that was not hidden yet.
            branches
                .iter()
                .filter(|branch| hidden.insert(branch))
                .count()
                > 0
        })
    }

    /// Shows every branch of `branches` again at once (a whole remote). True when any was hidden.
    pub fn unhide_all(&mut self, branches: &[GitRef], cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, _| {
            // Every branch, not only up to the first that was hidden.
            branches
                .iter()
                .filter(|branch| hidden.remove(branch))
                .count()
                > 0
        })
    }

    /// The hidden branches, by kind and name (`main`, `origin/main`), in a stable order.
    pub fn hidden_branches(&self) -> Vec<(gitmedussa_core::RefKind, String)> {
        self.session.as_ref().map_or_else(Vec::new, |session| {
            session
                .hidden()
                .iter()
                .map(|(kind, name)| (kind, name.to_string()))
                .collect()
        })
    }

    /// A right-click on the label of the branch `name` (of `kind`) at `position`: asks for the
    /// menu of Hide, Solo and Show all. Nothing for a ref that is no branch or is not listed.
    pub(crate) fn request_branch_menu(
        &mut self,
        kind: gitmedussa_core::RefKind,
        name: &str,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(branch) = self
            .refs()
            .iter()
            .find(|r| r.kind == kind && r.name == name && HiddenRefs::can_hide(r))
            .cloned()
        else {
            return;
        };
        cx.emit(crate::shell::branch_visibility::BranchMenuRequested { position, branch });
    }

    /// A right-click at `position` (in the window) over the view: on a commit row, asks for the
    /// menu of Hide and Solo for the branches at that commit (DES-0157), hidden ones included.
    /// Nothing on the uncommitted-changes row, on a stash row, outside the rows, and while the
    /// rows are frozen by a rebuild (their refs may not be known yet). The row is found from
    /// geometry, and the branches are looked up only now. True when it asked for the menu.
    pub(super) fn row_menu_at(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        drawn_rows: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.frozen.is_some() {
            return false;
        }
        let (area, contents) = {
            let list = self.scroll.0.borrow();
            let contents = list
                .last_item_size
                .map(|size| f32::from(size.contents.height));
            (list.base_handle.bounds(), contents)
        };
        let local = position - area.origin;
        let (x, y) = (f32::from(local.x), f32::from(local.y));
        if !(0.0..f32::from(area.size.width)).contains(&x) || y >= f32::from(area.size.height) {
            return false;
        }
        // From the frame the press was on: its rows, and the height the list measured them at.
        let Some(index) = row_under(y, self.scroll_top(), contents, drawn_rows) else {
            return false;
        };
        if index >= self.list_len() {
            return false;
        }
        let Item::Commit(row) = self.list_map().item(index) else {
            return false;
        };
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        let (store, _) = session.parts();
        let Some(id) = store.commit(row).map(|commit| commit.id) else {
            return false;
        };
        let is_stash = row_text(&None, &mut self.texts, &store, row, unix_now())
            .is_some_and(|text| text.is_stash);
        if is_stash {
            return false;
        }
        let branches = self
            .refs()
            .iter()
            .filter(|r| r.target == id && HiddenRefs::can_hide(r))
            .map(|r| (r.clone(), self.is_hidden(r)))
            .collect();
        self.hover_clear(true, cx);
        cx.emit(crate::shell::branch_visibility::RowMenuRequested { position, branches });
        true
    }

    /// Shows the branch `branch` again. True when it was hidden.
    pub fn unhide(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, _| hidden.remove(branch))
    }

    /// Shows `branch` alone: every other local and remote-tracking branch is hidden, `branch` is
    /// shown. A branch made later is shown. The tags keep no commits shown until nothing is hidden
    /// any more ([`HiddenRefs::solo`]). True when the hidden set changed.
    pub fn solo(&mut self, branch: &GitRef, cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, refs| hidden.solo(refs, branch))
    }

    /// Shows every branch. True when one was hidden.
    pub fn show_all(&mut self, cx: &mut Context<Self>) -> bool {
        self.change_hidden(cx, |hidden, _| hidden.clear())
    }

    /// True when the branch `branch` is hidden.
    pub fn is_hidden(&self, branch: &GitRef) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.hidden().contains(branch))
    }

    /// How many branches are hidden.
    pub fn hidden_count(&self) -> usize {
        self.session
            .as_ref()
            .map_or(0, |session| session.hidden().len())
    }

    /// The number of commits shown, the stash rows left out: on the basis of
    /// [`GraphView::commit_count`], which counts the commits loaded.
    pub fn shown_commit_count(&self) -> u32 {
        self.commit_counts().1
    }

    /// True when the commit `id` is loaded and shown in the graph.
    pub fn is_commit_visible(&self, id: &ObjectId) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.is_commit_visible(id))
    }

    /// True when the commit `id` is loaded but hidden: nothing shown reaches it. A jump to it
    /// ([`GraphView::select_commit_id`]) does nothing; the caller can say so and offer to show the
    /// branches.
    pub fn is_commit_hidden(&self, id: &ObjectId) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.is_commit_hidden(id))
    }

    /// Changes the hidden set with `change` (given the set and every ref; it says whether it
    /// changed the set), and keeps the view's place. True when the hidden set changed.
    fn change_hidden(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut HiddenRefs, &[GitRef]) -> bool,
    ) -> bool {
        let Some(standing) = self.standing() else {
            return false;
        };
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        let mut hidden = session.hidden().clone();
        if !change(&mut hidden, session.refs()) {
            return false;
        }
        let changed = session.set_hidden(hidden);
        self.after_shown_change(standing, cx);
        changed
    }

    /// Where the view stands now; `None` without a session.
    pub(super) fn standing(&self) -> Option<Standing> {
        let session = self.session.as_ref()?;
        let versions = (session.hidden_version(), session.shown_epoch());
        if self.frozen.is_some() {
            // The frozen copy is drawn and kept as it is; see `after_shown_change`.
            return Some(Standing {
                versions,
                selected: None,
                picked: None,
                anchor: None,
            });
        }
        let rows = session.rows();
        let selected = match self.selected {
            Some(Selection::Commit(row)) => rows.table_row(row).map(|table| (row, table)),
            _ => None,
        };
        let (first, len) = {
            let painted = self.painted.borrow();
            (painted.first, painted.window.len() as RowIndex)
        };
        let last = (first + len)
            .min(rows.row_count())
            .checked_sub(1)
            .filter(|&last| len > 0 && last >= first);
        let anchor = match last {
            Some(last) => {
                let row = selected
                    .map(|(row, _)| row)
                    .filter(|row| (first..=last).contains(row))
                    .unwrap_or(first);
                self.painted_anchor(rows, row, first..=last)
            }
            None => self.top_anchor(rows),
        };
        let picked = (!self.picked.is_empty()).then(|| {
            (
                self.picked.map(|row| rows.table_row(row)),
                self.anchor.and_then(|row| rows.table_row(row)),
                self.last_clicked.and_then(|row| rows.table_row(row)),
            )
        });
        Some(Standing {
            versions,
            selected,
            picked,
            anchor,
        })
    }

    /// The anchor `row`, among the rows `painted` drawn by the last frame.
    fn painted_anchor(
        &self,
        rows: ShownRows<'_>,
        row: RowIndex,
        painted: std::ops::RangeInclusive<RowIndex>,
    ) -> Option<Anchor> {
        Some(Anchor {
            table: rows.table_row(row)?,
            first: rows.table_row(*painted.start())?,
            last: rows.table_row(*painted.end())?,
            on_screen: self.list_map().index_of(row) as f32 * ROW_H - self.scroll_top(),
        })
    }

    /// The anchor when no rows were drawn since the rows shown last changed: the row at the scroll
    /// position (as set, not as last drawn).
    fn top_anchor(&self, rows: ShownRows<'_>) -> Option<Anchor> {
        let top = (-f32::from(self.scroll.0.borrow().base_handle.offset().y)).max(0.);
        let map = self.list_map();
        let row = match map.item((top / ROW_H) as usize) {
            Item::Commit(row) => row,
            Item::Wip => 0,
        };
        let row = row.min(rows.row_count().checked_sub(1)?);
        let table = rows.table_row(row)?;
        Some(Anchor {
            table,
            first: table,
            last: table,
            on_screen: map.index_of(row) as f32 * ROW_H - top,
        })
    }

    /// After something that may have changed the hidden set or the rows shown (an API call above,
    /// a drain, new refs): when the rows shown changed, the view keeps its place by commit (see
    /// the module documentation); when anything changed, [`VisibilityChanged`] is emitted.
    pub(super) fn after_shown_change(&mut self, standing: Standing, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let versions = (session.hidden_version(), session.shown_epoch());
        if versions == standing.versions {
            return;
        }
        // The labels drawn change with the hidden set, even when the rows do not.
        self.texts.clear();
        if versions.1 != standing.versions.1 {
            self.rows_reshown(standing, cx);
        }
        cx.emit(VisibilityChanged);
        cx.notify();
    }

    /// The rows shown changed: every row index the view holds is taken again from its commit.
    fn rows_reshown(&mut self, standing: Standing, cx: &mut Context<Self>) {
        self.search.restart();
        if self.wanted.is_some() {
            self.wanted_from = 0;
        }
        // A frozen graph draws the old rows (their lanes, their uncommitted row) until the thaw;
        // only where its commits are in the new rows is looked for again.
        if let Some(frozen) = self.frozen.as_mut() {
            frozen.search_again();
            return;
        }
        {
            let mut painted = self.painted.borrow_mut();
            painted.window.clear();
            painted.first = 0;
        }
        self.marks.clear();
        self.head = None;
        self.place = None;
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let rows = session.rows();
        let selected = standing.selected.map(|(_, table)| rows.shown_row(table));
        let shown = |row: RowIndex| rows.shown_row(row);
        let picked = standing.picked.map(|(table, anchor, last)| {
            (
                table.map(shown),
                anchor.and_then(shown),
                last.and_then(shown),
            )
        });
        let anchor = standing
            .anchor
            .and_then(|anchor| Some((landmark(rows, &anchor)?, anchor.on_screen)));
        if picked.is_none() {
            // Not a selection of several: the rows a Shift-click would start from are old rows
            // (one selected commit is the anchor wherever it now is).
            (self.anchor, self.last_clicked) = (None, None);
        }
        match selected {
            Some(Some(row)) => {
                // Its parents' rows moved even when its own did not.
                self.selected = Some(Selection::Commit(row));
                cx.emit(RefreshEvent::RowsMoved);
            }
            Some(None) => {
                self.selected = None;
                self.drop_wanted();
                cx.emit(SelectionChanged(None));
            }
            _ => {}
        }
        // A selection of several keeps its commits that stay shown, at their new rows.
        if let Some((set, anchor, last)) = picked {
            self.anchor = anchor;
            self.last_clicked = last;
            self.picked.clear();
            self.take_picked(set, cx);
        }
        if let Some((row, on_screen)) = anchor {
            let top = (self.list_map().index_of(row) as f32 * ROW_H - on_screen).max(0.);
            let base = self.scroll.0.borrow().base_handle.clone();
            let offset = base.offset();
            base.set_offset(gpui::point(offset.x, gpui::px(-top)));
        }
        self.resolve_head();
    }
}

/// The row of `rows` that takes the anchor's place: the anchor when it is shown; else the first
/// shown row after it, when it was on screen; else the last shown row before it, when it was on
/// screen; else the first shown row after it (the last row when there is none). `None` when no
/// row is shown.
fn landmark(rows: ShownRows<'_>, anchor: &Anchor) -> Option<RowIndex> {
    if let Some(row) = rows.shown_row(anchor.table) {
        return Some(row);
    }
    let count = rows.row_count();
    let last = count.checked_sub(1)?;
    let next = rows
        .visible()
        .map_or(count, |visible| visible.shown_at_or_after(anchor.table));
    if rows
        .table_row(next)
        .is_some_and(|table| table <= anchor.last)
    {
        return Some(next);
    }
    let before = next.checked_sub(1);
    if let Some(before) = before.filter(|&row| {
        rows.table_row(row)
            .is_some_and(|table| table >= anchor.first)
    }) {
        return Some(before);
    }
    Some(next.min(last))
}
