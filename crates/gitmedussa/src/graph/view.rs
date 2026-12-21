//! The graph view: the long-lived entity in the centre slot. It owns the [`Session`] of the
//! current load and replaces it as a whole when another repository is opened.
//!
//! Drawing a frame touches only the visible rows: `uniform_list` asks for the rows in view, the
//! lane geometry of those rows is filled into one reused buffer, and their text comes from a
//! small cache (see [`super::rowtext`]). Nothing in `render` is proportional to the number of
//! commits.

use super::columns::{
    budget, budget_in, fit_labels, Budget, Chosen, Divider, Lanes, Mode, MORE_W, RIGHT_PAD,
};
use super::geometry::{lane_center, node_square, vertical_line, Item, ListMap, NODE, ROW_H};
use super::paint;
use super::rowtext::{LabelText, RowText, TextCache};
use super::scrollbar_view::{scrollbar, ScrollbarState};
use super::search::{GraphSearch, RowMark};
use super::session::{LoadStatus, Session};
use super::snake::{bottom_y, snake_head, snake_marker};
use super::stash_snake::{self, Side};
use super::summary::{CommitSummary, ParentLink};
use super::tail::{across_piece, down_piece, head_distance, row_distance, taper_len};
use super::uncommitted::{
    drawn_place, link_of_commit_row, row_parts, CountKind, HeadPos, Link, UncommittedPlace,
    UncommittedSummary, ROW_LABEL,
};
use crate::theme;
use gitmedussa_core::{CommitGraph, CommitRows, GraphLayout, RefKind, RowIndex, RowWindow};
use gpui::{
    actions, canvas, div, prelude::*, px, uniform_list, AnyElement, App, Context, DragMoveEvent,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyBinding, Modifiers, MouseButton,
    Render, ScrollStrategy, SharedString, Task, UniformListScrollHandle, Window,
};
use std::cell::{Cell, Ref, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::task::Poll;
use std::time::{SystemTime, UNIX_EPOCH};

mod edges;
use edges::{divider_strip, edges_layer, DividerDrag, ALL_DIVIDERS};
mod hiding;
pub use hiding::VisibilityChanged;
mod hover;
pub use hover::PeekWanted;
mod narrow;
mod picked;
mod refresh;
mod searching;

/// The column widths the user chose by dragging, kept by the window and shared by the graph
/// views of its repositories: they are one choice for the whole window, not one per repository.
pub(crate) type SharedColumns = Rc<Cell<Chosen>>;

actions!(graph_view, [CloseOpenDiff]);

/// A key that moves the selection over the list rows. One action with data for all of them, so
/// that the view registers one listener for the six keys: every listener is an allocation in
/// every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, gpui::Action)]
#[action(namespace = graph_view, no_json)]
pub struct MoveSelection(pub Jump);

/// Where a [`MoveSelection`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    /// The row above (newer).
    Previous,
    /// The row below (older).
    Next,
    /// The first row.
    First,
    /// The last row.
    Last,
    /// A page up.
    PageUp,
    /// A page down.
    PageDown,
}

/// The key that selects the first row of the graph besides Home: Cmd+Up on macOS, Ctrl+Home
/// elsewhere (DES-0139). A function of the platform so that a test can read both.
const fn first_row_key(mac: bool) -> &'static str {
    if mac {
        "cmd-up"
    } else {
        "ctrl-home"
    }
}

/// The key that selects the last row of the graph besides End: Cmd+Down on macOS, Ctrl+End
/// elsewhere (DES-0139).
const fn last_row_key(mac: bool) -> &'static str {
    if mac {
        "cmd-down"
    } else {
        "ctrl-end"
    }
}

const FIRST_ROW_KEY: &str = first_row_key(cfg!(target_os = "macos"));
const LAST_ROW_KEY: &str = last_row_key(cfg!(target_os = "macos"));

/// Binds the keys of the graph view: up and down move the selection, and Escape closes the diff
/// beside the one-column graph or, in the full graph, clears the selection. Call once at start-up
/// (and in tests).
pub fn bind_keys(cx: &mut App) {
    // The keys of the file lists and the diff's Left key travel with the graph's: every window
    // that binds one needs the other.
    crate::shell::file_list::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new("up", MoveSelection(Jump::Previous), Some(KEY_CONTEXT)),
        KeyBinding::new("down", MoveSelection(Jump::Next), Some(KEY_CONTEXT)),
        KeyBinding::new("k", MoveSelection(Jump::Previous), Some(KEY_CONTEXT)),
        KeyBinding::new("j", MoveSelection(Jump::Next), Some(KEY_CONTEXT)),
        KeyBinding::new("home", MoveSelection(Jump::First), Some(KEY_CONTEXT)),
        KeyBinding::new(FIRST_ROW_KEY, MoveSelection(Jump::First), Some(KEY_CONTEXT)),
        KeyBinding::new("end", MoveSelection(Jump::Last), Some(KEY_CONTEXT)),
        KeyBinding::new(LAST_ROW_KEY, MoveSelection(Jump::Last), Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", MoveSelection(Jump::PageUp), Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", MoveSelection(Jump::PageDown), Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseOpenDiff, Some(KEY_CONTEXT)),
    ]);
}

const KEY_CONTEXT: &str = "GraphView";

/// How a key moves the selection over the list rows.
#[derive(Clone, Copy)]
enum Move {
    By(isize),
    First,
    Last,
}

/// Emitted once for every drain of the loader's channel that changed something, and when a new
/// load starts: the owner of the status bar reads the view's counters and status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphEvent;

/// Emitted whenever the selected row changes: by a click, by the keys, or by
/// [`GraphView::select_commit_row`]. Not emitted when the selection is set to what it was. The
/// owner of the commit details panel listens to it. With several commits selected it carries
/// [`Selection::Several`]: the two ends and the count, which change with every commit added or
/// taken out (a listener that compares the ends' commits can tell a change of the count alone). A reload or [`GraphView::stop`] drops the
/// selection without emitting it: whoever does that resets what depends on it itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionChanged(pub Option<Selection>);

impl EventEmitter<SelectionChanged> for GraphView {}

/// Emitted when the user presses Escape in the one-column graph: the diff beside it should close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffCloseRequested;

impl EventEmitter<DiffCloseRequested> for GraphView {}

/// The rows of lane geometry the last frame was painted from: one reused buffer, refilled for
/// the visible range every frame.
#[derive(Debug, Default)]
pub struct PaintedRows {
    /// The row of the commit list that is the first row of `window`.
    pub first: RowIndex,
    /// The geometry of the visible commit rows.
    pub window: RowWindow,
}

/// What a refresh did to the view, for whoever runs the refreshes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefreshEvent {
    /// The history was the same: only the labels changed.
    Labels,
    /// The history differs after rows that were compared and dropped: the owner starts a new
    /// load and gives it to [`GraphView::rebuild`]. The view is unchanged.
    Restart,
    /// The load said nothing may be built from it: the view is unchanged, and the next signal
    /// compares again.
    Retry,
    /// The refresh's load failed. A comparison leaves the view unchanged; a rebuild keeps the
    /// rows it loaded.
    Failed(gitmedussa_core::Error),
    /// The selected commit is at another row of the new graph. The selection was not changed,
    /// so [`SelectionChanged`] is not emitted: whoever holds rows of the old graph (the details
    /// panel) takes them again from the commit's id.
    RowsMoved,
    /// The selected commit is not in the new graph: `HEAD`'s commit is selected instead.
    SelectedGone,
    /// The load of a rebuild ended.
    Rebuilt,
}

impl EventEmitter<RefreshEvent> for GraphView {}

/// The selected row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// The work-tree placeholder row.
    Wip,
    /// The commit at this row.
    Commit(RowIndex),
    /// Two or more commits, picked with Cmd-click (Ctrl-click) or Shift-click: the details show
    /// the diff between the two ends.
    Several(Comparison),
}

/// A selection of two or more commit rows, by its ends: the rows of the graph as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// The selected row lowest on screen (the largest row index): the oldest end.
    pub oldest: RowIndex,
    /// The selected row highest on screen (the smallest row index): the newest end.
    pub newest: RowIndex,
    /// How many rows are selected, the ends included.
    pub count: u32,
}

/// A callback that runs once, with the app, after a frame.
type Hook = Box<dyn FnOnce(&mut App)>;

/// Emitted when a change of the column widths is final: a drag of an edge between two columns
/// ended, or a double-click put columns back. Never while a drag moves. The window saves on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnsSettled;

impl EventEmitter<ColumnsSettled> for GraphView {}

/// The commit graph view.
pub struct GraphView {
    session: Option<Session>,
    /// The foreground task that drains the session's channel. Dropped (cancelled) with the
    /// session it belongs to: both are replaced in one assignment.
    drain_task: Option<Task<()>>,
    /// The refs version the cached label text was made for.
    refs_seen: u32,
    scroll: UniformListScrollHandle,
    scrollbar: Rc<ScrollbarState>,
    texts: TextCache,
    /// The column widths the user chose by dragging: the window's, shared by the graph views of
    /// all its repositories (see [`SharedColumns`]). Read once per frame, in `plan`.
    chosen: SharedColumns,
    /// The edge between two columns a drag is on, from its first move until the pointer is
    /// released.
    held: Option<Divider>,
    /// The edge the pointer was over when the last frame was painted (see [`edges`]).
    hovered_edge: Rc<Cell<Option<Divider>>>,
    /// The edge the last left press was on (see [`edges`]).
    pressed_edge: Rc<Cell<Option<Divider>>>,
    /// The widths as they were before the change in progress began (a drag, a reset); `None` when
    /// nothing has changed since the last [`ColumnsSettled`].
    columns_before: Option<Chosen>,
    /// The edge of the one-column graph is being dragged (it shows the held line).
    narrow_held: bool,
    /// How the centre's width is shared out, worked out at the start of every frame.
    budget: Budget,
    /// The width of the view as the last frame measured it; 0 until the first frame has.
    measured_width: Rc<Cell<f32>>,
    /// The width the layout (wide or compact) is chosen from: the centre the right panel leaves
    /// while it is open, as the window says; 0 until it has, and then the measured width counts.
    layout_width: Cell<f32>,
    /// What the row canvases paint from; see [`PaintedRows`].
    painted: Rc<RefCell<PaintedRows>>,
    focus: FocusHandle,
    selected: Option<Selection>,
    /// The row a press has just ended the selection of: the second press of the same double click
    /// is ignored instead of selecting it again.
    ended_by_press: Option<Selection>,
    /// The commit rows of a selection of two or more (see [`picked`]); empty otherwise, so the
    /// check of a drawn row costs nothing more than before while one row or none is selected.
    picked: picked::RowSet,
    /// The commit row a Shift-click selects from: the last commit plainly clicked, Cmd-clicked or
    /// moved to by the keys.
    anchor: Option<RowIndex>,
    /// The commit row last clicked, with or without a modifier: Up and Down go on from it.
    last_clicked: Option<RowIndex>,
    /// A reused buffer for the one-row layout window of a summary.
    summary_window: RowWindow,
    first_rows_hooks: Vec<Hook>,
    /// Whether the view is drawn as the one-column graph beside an open diff (see
    /// [`narrow`]); set by the window.
    narrow: bool,
    /// The uncommitted state the row is drawn from; `None` when the work tree is clean, not read
    /// yet, or there is none.
    uncommitted: Option<UncommittedSummary>,
    /// Where `HEAD`'s commit is, once it is loaded; worked out when the state or the rows change,
    /// never per frame.
    head: Option<HeadPos>,
    /// Where the uncommitted row's snake head and link are drawn; worked out with `head`.
    place: Option<UncommittedPlace>,
    /// A refresh's comparison, and the task that takes its events.
    checking: Option<Session>,
    check_task: Option<Task<()>>,
    /// The visible rows before a rebuild, drawn until the new load reaches them (see
    /// [`refresh`]).
    frozen: Option<refresh::Frozen>,
    /// True from a rebuild until its load ends.
    rebuilding: bool,
    /// The refs versions of the loads of this repository before the one shown, so that
    /// [`GraphView::refs_version`] only grows across a rebuild.
    refs_base: u32,
    /// A commit to select once the new graph has it, and the first row not searched for it.
    wanted: Option<refresh::Wanted>,
    wanted_from: RowIndex,
    /// The commits of a selection of several before a rebuild, selected again when its load ends.
    wanted_several: Option<refresh::WantedSeveral>,
    /// True while the details panel's summary holds rows of the graph before a rebuild.
    summary_stale: bool,
    /// See [`GraphView::stashes_epoch`], and the session's stash list version it was last made
    /// for.
    stashes_epoch: u32,
    /// Counts the loads that replaced the rows: a start and a rebuild.
    generation: u32,
    stashes_seen: u32,
    /// The commit search of this view (see [`searching`]); it holds nothing without a query.
    search: GraphSearch,
    /// How the last planned commit rows are marked by the search; filled only while a search is
    /// active, in one reused buffer.
    marks: Vec<(RowIndex, RowMark)>,
    /// The tooltip over avatars and the "+N" chip (see [`hover`]).
    hover: hover::Hover,
}

impl EventEmitter<GraphEvent> for GraphView {}

impl Focusable for GraphView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl GraphView {
    /// An empty view with the column widths of `columns`, which it shares (the window's).
    pub(crate) fn with_columns(columns: SharedColumns, cx: &mut Context<Self>) -> GraphView {
        GraphView {
            chosen: columns,
            ..GraphView::new(cx)
        }
    }

    /// An empty view, showing no repository.
    pub fn new(cx: &mut Context<Self>) -> GraphView {
        GraphView {
            session: None,
            drain_task: None,
            refs_seen: 0,
            scroll: UniformListScrollHandle::new(),
            scrollbar: Rc::default(),
            texts: TextCache::default(),
            chosen: SharedColumns::default(),
            held: None,
            hovered_edge: Rc::default(),
            pressed_edge: Rc::default(),
            columns_before: None,
            narrow_held: false,
            budget: budget(0., 0, &Chosen::default()),
            measured_width: Rc::default(),
            layout_width: Cell::new(0.),
            painted: Rc::default(),
            focus: cx.focus_handle(),
            selected: None,
            ended_by_press: None,
            picked: picked::RowSet::default(),
            anchor: None,
            last_clicked: None,
            summary_window: RowWindow::new(),
            first_rows_hooks: Vec::new(),
            narrow: false,
            uncommitted: None,
            head: None,
            place: None,
            checking: None,
            check_task: None,
            frozen: None,
            rebuilding: false,
            refs_base: 0,
            wanted: None,
            wanted_from: 0,
            wanted_several: None,
            summary_stale: false,
            stashes_epoch: 0,
            generation: 0,
            stashes_seen: 0,
            search: GraphSearch::default(),
            marks: Vec::new(),
            hover: hover::Hover::default(),
        }
    }

    /// Shows the load of `session`, replacing the one before as a whole: its loader is stopped
    /// (its handle and receiver are dropped) and its task cancelled. The scroll position and the
    /// selection start over; the graph column width the user chose stays, and so do hooks that
    /// have not fired yet.
    ///
    /// What is already queued is applied at once, without waiting, so that a load started before
    /// the window existed has its first rows in the first frame.
    pub fn start(&mut self, mut session: Session, cx: &mut Context<Self>) {
        self.hover_clear(false, cx);
        self.clear();
        session.drain_now();
        self.refs_seen = session.refs_version();
        self.stashes_seen = session.stashes_version();
        self.stashes_epoch += 1;
        let still_open = session.is_open();
        self.session = Some(session);
        if still_open {
            self.spawn_drain(cx);
        }
        cx.emit(GraphEvent);
        cx.notify();
    }

    /// Starts the task that takes the session's events as they come.
    fn spawn_drain(&mut self, cx: &mut Context<Self>) {
        self.drain_task = Some(cx.spawn(async move |this, cx| {
            std::future::poll_fn(|task_cx| {
                match this.update(cx, |view, cx| view.poll_session(task_cx, cx)) {
                    Ok(poll) => poll,
                    Err(_) => Poll::Ready(()),
                }
            })
            .await
        }));
    }

    /// Stops showing a repository: the session's loader is stopped (its `git` process is killed
    /// and the channel closed, so a late event is dropped) and the session, the task, the scroll
    /// position, the selection and the cached texts are gone. Emits nothing: the owner that calls
    /// it resets what it shows itself.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.hover_clear(false, cx);
        self.clear();
        cx.notify();
    }

    /// Cancels the drain task first (it must not run against what comes next), then stops and
    /// drops the session.
    fn clear(&mut self) {
        self.generation += 1;
        self.drain_task = None;
        self.check_task = None;
        if let Some(mut check) = self.checking.take() {
            check.stop();
        }
        self.frozen = None;
        self.rebuilding = false;
        self.refs_base = 0;
        self.wanted = None;
        self.wanted_several = None;
        self.wanted_from = 0;
        self.summary_stale = false;
        if let Some(mut session) = self.session.take() {
            session.stop();
        }
        self.scroll = UniformListScrollHandle::new();
        self.scrollbar = Rc::default();
        self.texts.clear();
        self.selected = None;
        self.forget_picked();
        self.uncommitted = None;
        self.head = None;
        self.place = None;
        self.stashes_seen = 0;
        self.stashes_epoch += 1;
        self.search.restart();
        self.marks.clear();
    }

    /// Applies what is queued and registers the task's waker for the next event. `Ready` when
    /// the load has ended.
    fn poll_session(
        &mut self,
        task_cx: &mut std::task::Context<'_>,
        cx: &mut Context<Self>,
    ) -> Poll<()> {
        // Refs that come or change while branches are hidden can change the rows shown.
        let hiding = self
            .session
            .as_ref()
            .is_some_and(|session| !session.hidden().is_empty());
        let standing = if hiding { self.standing() } else { None };
        let Some(session) = self.session.as_mut() else {
            return Poll::Ready(());
        };
        let drained = session.drain(task_cx);
        let refs = session.refs_version();
        let stashes = session.stashes_version();
        let open = session.is_open();
        if drained {
            if stashes != self.stashes_seen {
                self.stashes_seen = stashes;
                self.stashes_epoch += 1;
            }
            if refs != self.refs_seen {
                self.refs_seen = refs;
                self.texts.clear();
            }
            if let Some(standing) = standing {
                self.after_shown_change(standing, cx);
            }
            if self.rebuilding || self.wanted.is_some() {
                self.after_drain(cx);
            }
            if self.uncommitted.is_some() && self.head.is_none() && self.frozen.is_none() {
                self.resolve_head();
            }
            cx.emit(GraphEvent);
            cx.notify();
        }
        if open {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }

    /// A number that changes whenever a load replaces the rows (a start, a rebuild): rows that
    /// are only appended do not change it, and an appended row never changes the lane of a row
    /// above it.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// True while the loader can still add rows.
    pub fn is_loading(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.is_open())
    }

    /// The number of commit rows of the graph: the commits loaded so far, less the hidden ones.
    pub fn row_count(&self) -> u32 {
        self.session.as_ref().map_or(0, |s| s.rows().row_count())
    }

    /// The stashes the loader announced, newest first; empty when there are none.
    pub fn stashes(&self) -> &[gitmedussa_core::Stash] {
        self.session.as_ref().map_or(&[], |s| s.stashes())
    }

    /// A number that changes whenever the stash list to show may have changed: a load starts or
    /// stops, or the loader announced stashes. It never goes back to an earlier value.
    pub fn stashes_epoch(&self) -> u32 {
        self.stashes_epoch
    }

    /// True when `id` is one of the stashes and has no row among the loaded rows.
    pub fn stash_is_unplaced(&self, id: &gitmedussa_core::ObjectId) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        session.stashes().iter().any(|stash| stash.id == *id)
            && session.store().row_of_commit(id).is_none()
    }

    /// The number of commits loaded so far, the stash rows left out (hidden commits counted).
    pub fn commit_count(&self) -> u32 {
        self.commit_counts().0
    }

    /// The commits loaded and the commits shown, the stash rows left out of both. Each stash is
    /// looked up once (a stash is no ref's target, so the lookup scans the loaded ids): the status
    /// bar asks for both on every drain, and hiding must not double that scan.
    pub(crate) fn commit_counts(&self) -> (u32, u32) {
        let Some(session) = self.session.as_ref() else {
            return (0, 0);
        };
        let store = session.store();
        let rows = session.rows();
        let (mut loaded_stashes, mut shown_stashes) = (0u32, 0u32);
        for stash in session.stashes() {
            if let Some(row) = store.row_of_commit(&stash.id) {
                loaded_stashes += 1;
                shown_stashes += u32::from(rows.shown_row(row).is_some());
            }
        }
        (
            store.row_count().saturating_sub(loaded_stashes),
            rows.row_count().saturating_sub(shown_stashes),
        )
    }

    /// True once the loader has said it finished.
    pub fn load_finished(&self) -> bool {
        matches!(self.load_status(), LoadStatus::Finished { .. })
    }

    /// True when the load shown ended without deciding which commits are stash helpers: its
    /// rows may differ from another load of the same repository.
    pub fn stashes_unresolved(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(Session::stashes_unresolved)
    }

    /// Where the load stands. `Loading` when there is no session yet.
    pub fn load_status(&self) -> &LoadStatus {
        const LOADING: LoadStatus = LoadStatus::Loading;
        self.session.as_ref().map_or(&LOADING, |s| s.status())
    }

    /// True when the repository has no commit-graph file (the first rows come late). The window
    /// shows its hint only when the history is also large (`COMMIT_GRAPH_HINT_MIN_COMMITS`).
    pub fn commit_graph_missing(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|s| s.info())
            .is_some_and(|info| info.commit_graph == CommitGraph::Missing)
    }

    /// What the repository is on, for the toolbar and status bar; see [`Session::head_label`].
    pub fn head_label(&self) -> Option<&str> {
        self.session.as_ref().and_then(|s| s.head_label())
    }

    /// The top folder of the work tree that names the repository, once the loader has said so:
    /// the work tree the opened folder is inside of (and that claims this git dir). `None`
    /// before that, for a bare repository, and when `core.worktree` names a folder elsewhere: the
    /// repository is then named, saved and opened again by the folder that was opened. The
    /// loader's own `work_tree` stays what the watcher is given.
    pub fn work_tree(&self) -> Option<&std::path::Path> {
        self.session
            .as_ref()
            .and_then(|s| s.info())
            .filter(|info| info.opened_inside_work_tree)
            .and_then(|info| info.work_tree.as_deref())
    }

    /// Whether the uncommitted-changes row is shown: a dirty state was set.
    pub fn has_wip_row(&self) -> bool {
        self.uncommitted.is_some()
    }

    /// Shows the uncommitted-changes row for `summary`, or removes it (`None`, or a clean state).
    ///
    /// The row is the first list row and moves no commit data. When it comes or goes while the list
    /// is scrolled, the scroll position moves by one row, so that the commits stay where they are
    /// on screen. When it goes while it is selected, the selection moves to `HEAD`'s commit (or to
    /// nothing, with no `HEAD` row) and [`SelectionChanged`] is emitted.
    pub fn set_uncommitted(&mut self, summary: Option<UncommittedSummary>, cx: &mut Context<Self>) {
        let summary = summary.filter(|summary| !summary.is_clean());
        if summary == self.uncommitted {
            return;
        }
        let had = self.uncommitted.is_some();
        let head_changed = summary.map(|s| s.head) != self.uncommitted.map(|s| s.head);
        let old_head = self.head;
        self.uncommitted = summary;
        if self.frozen.is_some() {
            // The frozen rows keep their own list rows; the end of the freeze places the row.
            if self.uncommitted.is_none() && self.selected == Some(Selection::Wip) {
                self.selected = None;
                cx.emit(SelectionChanged(None));
            }
            cx.notify();
            return;
        }
        if head_changed {
            self.head = None;
        }
        self.resolve_head();
        let has = self.uncommitted.is_some();
        if had != has && self.scroll_top() > 0. {
            self.scroll_by(if has { ROW_H } else { -ROW_H }, cx);
        }
        if !has && self.selected == Some(Selection::Wip) {
            self.selected = old_head.map(|head| Selection::Commit(head.row));
            cx.emit(SelectionChanged(self.selected));
        }
        cx.notify();
    }

    /// Finds `HEAD`'s commit among the loaded rows and places the uncommitted row's snake head.
    fn resolve_head(&mut self) {
        self.find_head();
        self.place_wip();
    }

    /// Works out the column of the snake head and the link. `HEAD` at the first commit row keeps
    /// its own lane. Otherwise the column is right of every lane the rows above `HEAD` use (exact,
    /// from a checkpoint and a short replay, see `LaneLayout::max_width_through`), so the tail
    /// line crosses no commit line; while `HEAD` is not loaded it is right of every lane loaded so
    /// far. Once placed for a `HEAD`, the column stays.
    fn place_wip(&mut self) {
        let Some(summary) = self.uncommitted else {
            self.place = None;
            return;
        };
        if let (Some(head), Some(place)) = (self.head, self.place) {
            if place.head == Some(head) {
                return;
            }
        }
        let pending = summary.head.is_some() && self.head.is_none();
        let cap = |lanes: u32| lanes.min(u32::from(gitmedussa_core::MAX_LANE)) as u16;
        let column = match (self.head, self.session.as_mut()) {
            (Some(head), _) if head.row == 0 => head.lane,
            (Some(head), Some(session)) => cap(session.layout().max_width_through(head.row)),
            (Some(head), None) => head.lane,
            (None, Some(session)) => cap(session.max_width()),
            (None, None) => 0,
        };
        self.place = Some(UncommittedPlace {
            column,
            head: self.head,
            pending,
        });
    }

    /// Finds `HEAD`'s commit among the loaded rows and the lane of its node.
    fn find_head(&mut self) {
        let Some(id) = self.uncommitted.and_then(|u| u.head) else {
            self.head = None;
            return;
        };
        if self.head.is_some() {
            return;
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let (store, layout) = session.parts();
        let Some(row) = store.row_of_commit(&id) else {
            return;
        };
        layout.fill_window(row..row + 1, &mut self.summary_window);
        if let Some(node) = self.summary_window.get(0) {
            self.head = Some(HeadPos {
                row,
                lane: node.node_lane,
                color: node.node_color,
            });
        }
    }

    /// Where the uncommitted row's snake head and link are drawn; `None` without the row.
    pub fn uncommitted_place(&self) -> Option<UncommittedPlace> {
        self.place
    }

    /// What the uncommitted-changes row is drawn from, when it is shown.
    pub fn uncommitted(&self) -> Option<&UncommittedSummary> {
        self.uncommitted.as_ref()
    }

    /// The lane geometry the last frame was painted from, for checking it (`check_window`) in
    /// tests and for debugging.
    pub fn painted_rows(&self) -> Ref<'_, PaintedRows> {
        self.painted.borrow()
    }

    /// The selected row, if any.
    pub fn selection(&self) -> Option<Selection> {
        self.selected
    }

    /// Whether commit row `row` is selected, alone or among several.
    pub fn is_row_selected(&self, row: RowIndex) -> bool {
        row_selected(self.selected, &self.picked, row)
    }

    /// The refs of the open repository as the loader reported them (the left panel reads its
    /// input here). Empty until they are known, and when no repository is shown.
    pub fn refs(&self) -> &[gitmedussa_core::GitRef] {
        self.session.as_ref().map_or(&[], |s| s.refs())
    }

    /// How many times refs were set in the current load; 0 before the first. Starts again at 0
    /// with each load.
    pub fn refs_version(&self) -> u32 {
        self.refs_base + self.session.as_ref().map_or(0, |s| s.refs_version())
    }

    /// The id of the selected commit, if a commit (not the work-tree row) is selected.
    pub fn selected_commit_id(&self) -> Option<gitmedussa_core::ObjectId> {
        if self.frozen.is_some() {
            return self.wanted.map(|wanted| wanted.id);
        }
        let Some(Selection::Commit(row)) = self.selected else {
            return None;
        };
        self.session
            .as_ref()?
            .rows()
            .commit(row)
            .map(|commit| commit.id)
    }

    /// Selects the commit `id` as a click on its row would: scrolls it into view, shows its
    /// details and gives the graph the keyboard. Returns false and changes nothing when the
    /// commit is not among the loaded rows (yet), or is hidden ([`GraphView::is_commit_hidden`]).
    pub fn select_commit_id(
        &mut self,
        id: &gitmedussa_core::ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.frozen.is_some() {
            self.jump_while_frozen(id, window, cx);
            return true;
        }
        let Some(row) = self
            .session
            .as_ref()
            .and_then(|session| session.rows().row_of_commit(id))
        else {
            return false;
        };
        self.select_commit_row(row, window, cx);
        true
    }

    /// Selects the uncommitted-changes row as a click on it would: scrolls to the top, where it
    /// is, and gives the graph the keyboard. False, and nothing changes, when there is no such
    /// row (a clean work tree) or the rows are frozen.
    pub fn select_wip(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.frozen.is_some() || self.uncommitted.is_none() {
            return false;
        }
        self.select_with(Selection::Wip, Some(window), cx);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        true
    }

    /// What the details panel shows at once about the commit at `row`; `None` when `row` is not
    /// loaded. Looks for the parents among the loaded rows below it (the loader puts parents below
    /// their children), so it costs a scan of those rows when a parent is far away or not loaded.
    pub fn commit_summary(&mut self, row: RowIndex) -> Option<CommitSummary> {
        let session = self.session.as_mut()?;
        let (store, layout) = session.parts();
        let commit = store.commit(row)?;
        let mut summary = CommitSummary {
            row,
            id: commit.id,
            parents: commit
                .parents
                .iter()
                .map(|&id| ParentLink {
                    id,
                    row: None,
                    subject: None,
                })
                .collect(),
            author_name: commit.author_name.to_string().into(),
            author_email: commit.author_email.to_string().into(),
            author_time: commit.author_time,
            author_utc_offset_minutes: commit.author_utc_offset_minutes,
            subject: commit.subject.to_string().into(),
            is_stash: store.labels(row).iter().any(|l| l.kind == RefKind::Stash),
            lane_color: 0,
            scanned_rows: row + 1,
        };
        locate_parents(&store, &mut summary);
        layout.fill_window(row..row + 1, &mut self.summary_window);
        summary.lane_color = self.summary_window.get(0).map_or(0, |r| r.node_color);
        Some(summary)
    }

    /// The lane colour (`0xRRGGBB`) the graph draws each commit of `wanted` in, as the rows shown
    /// now lay it out; a commit that is not loaded, is hidden or reached by no ref is not in the
    /// answer. One pass over the loaded ids and one single-row lane replay per commit found
    /// (the rows ascending, so the replay goes on from the last): meant to be asked when the
    /// blame's commits or the graph's rows change, never per frame.
    pub fn lane_colours_of(
        &mut self,
        wanted: &gitmedussa_core::IdSet,
    ) -> std::collections::HashMap<gitmedussa_core::ObjectId, u32> {
        let mut colours = std::collections::HashMap::with_capacity(wanted.len());
        let Some(session) = self.session.as_mut() else {
            return colours;
        };
        let (store, layout) = session.parts();
        for (row, id) in store.rows_of_commits(wanted) {
            layout.fill_window(row..row + 1, &mut self.summary_window);
            if let Some(node) = self.summary_window.get(0) {
                colours.insert(id, theme::lane_rgb(node.node_color));
            }
        }
        colours
    }

    /// Looks again for the parents of `summary` that were not found, among the rows loaded since.
    /// True when one was found.
    pub fn resolve_parents(&self, summary: &mut CommitSummary) -> bool {
        if self.frozen.is_some() || self.summary_stale {
            return false; // the summary's rows belong to the graph before a rebuild
        }
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        locate_parents(&session.rows(), summary)
    }

    /// Selects the commit at `row`, scrolls it into view and gives the graph the keyboard (so
    /// that the arrow keys go on from there). Does nothing when `row` is not loaded. A row
    /// that is on screen stays where it is; one that is not is put in the middle.
    pub fn select_commit_row(
        &mut self,
        row: RowIndex,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_row(row, Some(window), cx);
    }

    /// [`GraphView::select_commit_row`] without taking the keyboard: whoever has it keeps it (the
    /// search box, which steps through the matches with Enter).
    pub fn select_commit_row_keeping_focus(&mut self, row: RowIndex, cx: &mut Context<Self>) {
        self.go_to_row(row, None, cx);
    }

    /// Selects commit `row` and scrolls it into view; gives the graph the keyboard when `window`
    /// is given.
    fn go_to_row(&mut self, row: RowIndex, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if row >= self.row_count() || self.frozen.is_some() {
            return;
        }
        let on_screen = {
            let painted = self.painted.borrow();
            row >= painted.first && row - painted.first < painted.window.len() as RowIndex
        };
        let strategy = if on_screen {
            ScrollStrategy::Nearest
        } else {
            ScrollStrategy::Center
        };
        let index = self.list_map().index_of(row);
        self.select_with(Selection::Commit(row), window, cx);
        self.scroll.scroll_to_item(index, strategy);
    }

    /// The scroll position of the list: how far the first row is above the top, in pixels
    /// (zero at the top).
    pub fn scroll_top(&self) -> f32 {
        let base = self.scroll.0.borrow().base_handle.clone();
        let max = f32::from(base.max_offset().y).max(0.);
        (-f32::from(base.offset().y)).max(0.).min(max)
    }

    /// Scrolls so that commit `row` is the first row of the list (as far as the end of the list
    /// allows).
    pub fn scroll_to_row(&mut self, row: RowIndex, cx: &mut Context<Self>) {
        let index = self.list_map().index_of(row);
        self.scroll
            .scroll_to_item_strict(index, ScrollStrategy::Top);
        cx.notify();
    }

    /// Scrolls by `pixels` (positive is down); the list keeps the position inside its content.
    pub fn scroll_by(&mut self, pixels: f32, cx: &mut Context<Self>) {
        let base = self.scroll.0.borrow().base_handle.clone();
        let offset = base.offset();
        let top = (-f32::from(offset.y) + pixels).max(0.);
        base.set_offset(gpui::point(offset.x, px(-top)));
        cx.notify();
    }

    /// The scrollbar thumb as the last frame drew it: distance from the top of the track and
    /// length, in pixels; `None` when nothing scrolls.
    pub fn scrollbar_thumb(&self) -> Option<(f32, f32)> {
        self.scrollbar.thumb()
    }

    /// Runs `callback` once, after the first frame that has at least one commit row has been
    /// presented. Works before rows exist and across reloads.
    ///
    /// Arm it once the window has drawn its first frame (the application arms it from the wiring
    /// it gives `open_main_window_with_options`, which runs right after that draw), never inside
    /// the open's build: the draw inside the open is never presented. It asks for another draw, so
    /// a window that already has rows runs the callback after the next presented frame.
    pub fn on_first_rows_presented(
        &mut self,
        cx: &mut Context<Self>,
        callback: impl FnOnce(&mut App) + 'static,
    ) {
        self.first_rows_hooks.push(Box::new(callback));
        cx.notify();
    }

    fn list_map(&self) -> ListMap {
        match &self.frozen {
            Some(frozen) => frozen.map,
            None => ListMap {
                has_wip: self.has_wip_row(),
            },
        }
    }

    /// The number of list rows: the frozen graph's while frozen.
    fn list_len(&self) -> usize {
        match &self.frozen {
            Some(frozen) => frozen.len,
            None => self.list_map().len(self.row_count()),
        }
    }

    /// The width of the graph column as the last frame drew it: what the user dragged it to,
    /// else what the lanes loaded so far need, capped and cut to the room the centre has.
    pub fn graph_column_width(&self) -> f32 {
        self.budget.graph
    }

    /// How the centre was shared out in the last frame.
    pub fn column_budget(&self) -> Budget {
        self.budget
    }

    /// The lanes the graph column has to show: the widest row, and, apart, the lanes up to the
    /// uncommitted row's column once `HEAD`'s row is placed. That column lets the column grow
    /// to the graph column's automatic cap (`GRAPH_AUTO_MAX`).
    ///
    /// While `HEAD` is not loaded the snake's column is the widest row loaded so far; it counts
    /// among the history's lanes, so the graph is not widened and narrowed again as batches come
    /// in, and grows once when `HEAD`'s row is in.
    fn lanes(&self) -> Lanes {
        let widest = match &self.frozen {
            Some(frozen) => frozen.lanes,
            None => self.session.as_ref().map_or(0, |s| s.max_width()),
        };
        let column = |place: UncommittedPlace| u32::from(place.column) + 1;
        match self.place {
            Some(place) if place.head.is_some() => Lanes {
                history: widest,
                marker: column(place),
            },
            Some(place) => Lanes {
                history: widest.max(column(place)),
                marker: 0,
            },
            None => Lanes {
                history: widest,
                marker: 0,
            },
        }
    }

    /// The width the view is about to be drawn at, from the window that lays it out: the next
    /// frame shares it out without waiting for its own measurement. A wrong value costs one more
    /// draw, as before: the frame's measuring canvas corrects it. `layout` is the width the
    /// centre has while the right panel is open, which chooses the layout, so that collapsing the
    /// panel does not switch it.
    pub(crate) fn expect_width(&self, width: f32, layout: f32) {
        self.measured_width.set(width);
        self.layout_width.set(layout);
    }

    /// Works out the budget for this frame: from the width the last frame measured, or, before
    /// there is one, from the window less the left panel at its default width and the strip of
    /// the right panel, which is collapsed at start (nothing is selected). The layout is chosen
    /// from the width the window gave (see [`GraphView::expect_width`]), else from the window less
    /// both panels at their default widths.
    fn plan(&mut self, window: &Window) {
        use crate::shell::panels::{LEFT_DEFAULT, RIGHT_DEFAULT, STRIP_W};
        let viewport = f32::from(window.viewport_size().width);
        let measured = self.measured_width.get();
        let layout = match self.layout_width.get() {
            given if given > 0. => given,
            _ => viewport - LEFT_DEFAULT - RIGHT_DEFAULT,
        };
        let centre = if measured > 0. {
            measured
        } else {
            let guess = viewport - LEFT_DEFAULT - STRIP_W;
            // Taken as measured: the frame's measuring canvas asks for another draw only when
            // the real width differs from the guess.
            self.measured_width.set(guess);
            guess
        };
        let lanes = self.lanes();
        self.budget = budget_in(layout, centre, lanes, &self.chosen.get());
    }

    /// Makes `selection` the selected row and takes the keyboard.
    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.select_with(selection, Some(window), cx);
    }

    /// Makes `selection` the selected row; takes the keyboard when `window` is given.
    fn select_with(
        &mut self,
        selection: Selection,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(frozen) = self.frozen.as_mut() {
            frozen.selected = None;
        }
        self.drop_wanted();
        self.picked.clear();
        let row = match selection {
            Selection::Commit(row) => Some(row),
            _ => None,
        };
        (self.anchor, self.last_clicked) = (row, row);
        let changed = self.selected != Some(selection);
        self.selected = Some(selection);
        if let Some(window) = window {
            window.focus(&self.focus, cx);
        }
        if changed {
            cx.emit(SelectionChanged(self.selected));
        }
        cx.notify();
    }

    /// Clears the selection (Escape in the full graph, a click on the selected row) and keeps the
    /// keyboard. Does nothing with nothing selected, and while the rows are frozen (as the arrow
    /// keys): the selection there is a commit still looked for in the new load.
    fn clear_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if self.frozen.is_some() || self.selected.is_none() {
            return;
        }
        self.drop_wanted();
        self.selected = None;
        self.forget_picked();
        cx.emit(SelectionChanged(None));
        cx.notify();
    }

    /// A press on the row of `selection`, the `click_count`th of a run of clicks. The selected
    /// row's first press ends the selection: in the full graph it clears it, in the one-column
    /// graph it closes the diff beside it first (as Escape does). The second press of a double
    /// click on that row is ignored, so the double click ends the selection once. Any other row is
    /// selected.
    ///
    /// With Cmd (Ctrl on Windows) the press adds the commit to the selection or takes it out;
    /// with Shift it selects the commit rows from the anchor to it. Either counts every press of
    /// a run of clicks, and the uncommitted row never joins: a Shift range to it ends at the first
    /// commit row, a Cmd press on it does nothing.
    fn press_row(
        &mut self,
        selection: Selection,
        click_count: usize,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hover_clear(true, cx);
        let ended = self.ended_by_press.take();
        if modifiers.shift || modifiers.secondary(cx) {
            let row = match selection {
                Selection::Commit(row) => Some(row),
                Selection::Wip if modifiers.shift && self.row_count() > 0 => Some(0),
                _ => None,
            };
            // One selected commit is the anchor wherever it now is: a rebuild, a hide and the
            // uncommitted row's going move it without a click.
            let anchor = match self.selected {
                Some(Selection::Commit(only)) => Some(only),
                _ => self.anchor,
            };
            match (row, anchor) {
                (Some(row), Some(anchor)) if modifiers.shift => self.pick_range(anchor, row, cx),
                (Some(row), _) if !modifiers.shift => self.toggle_row(row, cx),
                (None, _) => {}
                _ => {
                    self.select(selection, window, cx);
                    return;
                }
            }
            window.focus(&self.focus, cx);
            return;
        }
        if click_count > 1 && ended == Some(selection) {
            return;
        }
        if self.selected != Some(selection) || click_count > 1 {
            self.select(selection, window, cx);
        } else if self.narrow {
            self.ended_by_press = Some(selection);
            window.focus(&self.focus, cx);
            cx.emit(DiffCloseRequested);
        } else {
            self.ended_by_press = Some(selection);
            self.clear_selection(window, cx);
        }
    }

    /// Moves the selection `delta` list rows, keeping it in view. With nothing selected, the
    /// first list row is selected.
    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.move_selection_to(Move::By(delta), cx);
    }

    /// Moves the selection as `movement` says over the list rows, keeping it in view. With
    /// nothing selected a move by rows and the first-row key select the first list row. Constant
    /// work: the list map knows the rows shown, and nothing is scanned.
    fn move_selection_to(&mut self, movement: Move, cx: &mut Context<Self>) {
        if self.frozen.is_some() {
            return; // the rows on screen are not the rows of the store
        }
        let map = self.list_map();
        let len = map.len(self.row_count());
        if len == 0 {
            return;
        }
        let current = self.selected.map(|selection| match selection {
            Selection::Wip => 0,
            Selection::Commit(row) => map.index_of(row),
            Selection::Several(_) => self.last_clicked.map_or(0, |row| map.index_of(row)),
        });
        let last = len - 1;
        let next = match (movement, current) {
            (Move::Last, _) => last,
            (Move::First, _) | (Move::By(_), None) => 0,
            (Move::By(delta), Some(index)) => {
                (index as isize + delta).clamp(0, last as isize) as usize
            }
        };
        let selection = match map.item(next) {
            Item::Wip => Selection::Wip,
            Item::Commit(row) => Selection::Commit(row),
        };
        self.drop_wanted();
        self.picked.clear();
        let row = match selection {
            Selection::Commit(row) => Some(row),
            _ => None,
        };
        (self.anchor, self.last_clicked) = (row, row);
        let changed = self.selected != Some(selection);
        self.selected = Some(selection);
        self.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        if changed {
            cx.emit(SelectionChanged(self.selected));
        }
        cx.notify();
    }

    /// How many rows a page key moves: the rows in view, less one so that one stays in common.
    fn page_rows(&self) -> isize {
        let height = f32::from(self.scroll.0.borrow().base_handle.bounds().size.height);
        ((height / ROW_H).floor() as isize - 1).max(1)
    }

    /// A Cmd-press on commit `row`: it joins the selection, or leaves it when it was in it. The
    /// uncommitted row, when selected, leaves it.
    fn toggle_row(&mut self, row: RowIndex, cx: &mut Context<Self>) {
        let mut set = std::mem::take(&mut self.picked);
        if let Some(Selection::Commit(only)) = self.selected {
            set.insert(only);
        }
        if set.contains(row) {
            set.remove(row);
        } else {
            set.insert(row);
        }
        (self.anchor, self.last_clicked) = (Some(row), Some(row));
        self.take_picked(set, cx);
    }

    /// A Shift-press on commit `row`: the selection becomes the commit rows from `anchor` to it.
    /// One range, whatever its length.
    fn pick_range(&mut self, anchor: RowIndex, row: RowIndex, cx: &mut Context<Self>) {
        let mut set = std::mem::take(&mut self.picked);
        set.clear();
        set.insert_range(anchor.min(row)..anchor.max(row) + 1);
        self.last_clicked = Some(row);
        self.take_picked(set, cx);
    }

    /// Makes the commit rows of `set` the selection: none, one commit, or a comparison of its two
    /// ends; emits [`SelectionChanged`] when that differs from before.
    fn take_picked(&mut self, mut set: picked::RowSet, cx: &mut Context<Self>) {
        self.drop_wanted();
        let selection = match (set.first(), set.last()) {
            (Some(newest), Some(oldest)) if set.len() > 1 => Some(Selection::Several(Comparison {
                oldest,
                newest,
                count: set.len() as u32,
            })),
            (Some(only), _) => Some(Selection::Commit(only)),
            _ => None,
        };
        if !matches!(selection, Some(Selection::Several(_))) {
            set.clear();
        }
        self.picked = set;
        let changed = self.selected != selection;
        self.selected = selection;
        if changed {
            cx.emit(SelectionChanged(selection));
        }
        cx.notify();
    }

    /// Forgets the rows of a selection of several, and where a Shift-click would start.
    fn forget_picked(&mut self) {
        self.picked.clear();
        self.anchor = None;
        self.last_clicked = None;
    }

    /// The user chose a row: a commit still wanted from before a rebuild is no longer looked
    /// for, and the summary is the new row's.
    fn drop_wanted(&mut self) {
        self.wanted = None;
        self.wanted_several = None;
        self.summary_stale = false;
    }

    /// A [`MoveSelection`] key.
    fn jump(&mut self, jump: &MoveSelection, _window: &mut Window, cx: &mut Context<Self>) {
        match jump.0 {
            Jump::Previous => self.move_selection(-1, cx),
            Jump::Next => self.move_selection(1, cx),
            Jump::First => self.move_selection_to(Move::First, cx),
            Jump::Last => self.move_selection_to(Move::Last, cx),
            Jump::PageUp => self.move_selection(-self.page_rows(), cx),
            Jump::PageDown => self.move_selection(self.page_rows(), cx),
        }
    }

    /// The rows of the list for `range` (list indices). `scale` is the window's scale factor.
    fn rows(
        &mut self,
        range: Range<usize>,
        now: i64,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let plan = self.budget;
        let map = self.list_map();
        let Some(session) = self.session.as_mut() else {
            return Vec::new();
        };
        // The lane geometry of the commit rows in `range`, into the one reused buffer. The list
        // calls this more than once per frame (it measures one row first); the last call, for
        // the visible rows, is the one the canvases paint from.
        // While frozen it keeps the geometry of the frozen rows, which the last frame painted.
        let (store, layout) = session.parts();
        if self.frozen.is_none() {
            let rows = map.commit_rows(range.clone(), store.row_count());
            let mut painted = self.painted.borrow_mut();
            painted.first = rows.start;
            layout.fill_window(rows, &mut painted.window);
        }
        // The search marks rows only while it has a query and the rows are the store's.
        let searching = self.frozen.is_none() && self.search.is_active();
        self.marks.clear();
        let hoverable = !self.scrollbar.dragging();
        let place = self.place.filter(|_| map.has_wip);
        let head = place.and_then(|place| place.head);
        let head_row = head.map(|h| h.row);
        let pending = place.is_some_and(|place| place.pending);
        // The snake and its tail are in their real lane; the cell clips what lies beyond it.
        let drawn = place.map(|place| drawn_place(&place));
        let link_x = drawn.map_or(0., |drawn| lane_center(drawn.marker));
        let link_color = head.map_or(theme::muted(), |h| theme::lane_color(h.color));
        let snake_bottom = bottom_y(scale);
        // How far the tail takes to narrow: it is thin where it reaches the commit's circle.
        let across_len = drawn
            .and_then(|drawn| drawn.across)
            .map_or(0., |(marker, lane)| {
                (lane_center(marker) - lane_center(lane)).abs()
            });
        let taper = taper_len(head.map(|h| head_distance(h.row, snake_bottom, across_len)));
        let view = cx.weak_entity();
        let mut elements = Vec::with_capacity(range.len());
        for index in range {
            let element = match map.item(index) {
                Item::Wip => {
                    let selected = self.selected == Some(Selection::Wip);
                    let Some(summary) = self.uncommitted else {
                        continue;
                    };
                    wip_row(&plan, &summary, place, selected, (scale, taper))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                this.press_row(
                                    Selection::Wip,
                                    event.click_count,
                                    event.modifiers,
                                    window,
                                    cx,
                                )
                            }),
                        )
                        .into_any_element()
                }
                Item::Commit(row) => {
                    match row_text(&self.frozen, &mut self.texts, &store, row, now) {
                        Some(text) => {
                            let node = {
                                let painted = self.painted.borrow();
                                row.checked_sub(painted.first)
                                    .and_then(|i| painted.window.get(i as usize))
                                    .map(|r| Node {
                                        lane: r.node_lane,
                                        color: r.node_color,
                                        merge: r.is_merge,
                                        // Only a stash row leans, and it is the only one that
                                        // needs its neighbours.
                                        turn: if text.is_stash {
                                            stash_snake::turn(r.node_lane, r.edges, text.stash_no)
                                        } else {
                                            Side::Right
                                        },
                                    })
                            };
                            let selected = match &self.frozen {
                                Some(frozen) => frozen.selected == Some(row),
                                None => row_selected(self.selected, &self.picked, row),
                            };
                            let mark = if searching {
                                let mark = self.search.mark(store, row);
                                self.marks.push((row, mark));
                                mark
                            } else {
                                RowMark::Plain
                            };
                            commit_row(&CommitRow {
                                row,
                                mark,
                                text: &text,
                                plan,
                                painted: &self.painted,
                                node,
                                selected,
                                hoverable,
                                scale,
                                link: link_of_commit_row(row, head_row, pending),
                                link_x,
                                link_color,
                                // The uncommitted row is list item 0, so commit row `row` is item
                                // `row + 1`.
                                link_d: row_distance(row as usize + 1, snake_bottom),
                                taper,
                                view: &view,
                                link_across: drawn
                                    .and_then(|drawn| drawn.across)
                                    .filter(|_| head_row == Some(row))
                                    .map(|(marker, lane)| (lane_center(marker), lane_center(lane))),
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(
                                    move |this, event: &gpui::MouseDownEvent, window, cx| {
                                        this.click_commit(
                                            row,
                                            event.click_count,
                                            event.modifiers,
                                            window,
                                            cx,
                                        )
                                    },
                                ),
                            )
                            .into_any_element()
                        }
                        None => blank_row(row).into_any_element(),
                    }
                }
            };
            elements.push(element);
        }
        elements
    }
}

/// Whether commit row `row` is selected, alone (`selected`) or among several (`picked`, empty
/// otherwise, so that a single selection costs one comparison as before).
fn row_selected(selected: Option<Selection>, picked: &picked::RowSet, row: RowIndex) -> bool {
    selected == Some(Selection::Commit(row)) || picked.contains(row)
}

/// The text of commit row `row`: from the frozen copy while there is one (`None` outside it),
/// else from the store through the cache.
fn row_text(
    frozen: &Option<refresh::Frozen>,
    texts: &mut TextCache,
    store: &impl CommitRows,
    row: RowIndex,
    now: i64,
) -> Option<Rc<RowText>> {
    match frozen {
        Some(frozen) => frozen.text(row).cloned(),
        None => {
            let commit = store.commit(row)?;
            Some(texts.get(row, &commit, store.labels(row), now))
        }
    }
}

/// Looks for the parents of `summary` that have no row yet among the rows loaded since its last
/// search, and records how far it looked. True when it found one.
fn locate_parents(store: &impl CommitRows, summary: &mut CommitSummary) -> bool {
    let end = store.row_count();
    let mut missing = summary.parents.iter().filter(|p| p.row.is_none()).count();
    let mut found = false;
    let mut row = summary.scanned_rows;
    while row < end && missing > 0 {
        if let Some(commit) = store.commit(row) {
            for parent in summary.parents.iter_mut().filter(|p| p.row.is_none()) {
                if parent.id == commit.id {
                    parent.row = Some(row);
                    parent.subject = Some(commit.subject.to_string().into());
                    missing -= 1;
                    found = true;
                }
            }
        }
        row += 1;
    }
    summary.scanned_rows = summary.scanned_rows.max(end);
    found
}

/// Seconds since 1970 now.
pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Render for GraphView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.narrow {
            self.render_narrow(cx).into_any_element()
        } else {
            self.render_full(window, cx).into_any_element()
        }
    }
}

impl GraphView {
    fn render_full(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hover_validate(cx);
        self.plan(window);
        let plan = self.budget;
        let held = self.held;
        let measured = Rc::clone(&self.measured_width);
        let hover_view = cx.weak_entity();
        let len = self.list_len();
        if self.row_count() > 0 && !self.first_rows_hooks.is_empty() {
            // Deferred effects run after the frame has been presented (GPUI rules A6).
            for hook in self.first_rows_hooks.drain(..) {
                cx.defer(hook);
            }
        }
        let list = uniform_list(
            "graph-rows",
            len,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                this.rows(range, unix_now(), window.scale_factor(), cx)
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .debug_selector(|| "graph-view".into())
            .size_full()
            .flex()
            .flex_col()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::jump))
            .on_action(
                cx.listener(|this, _: &CloseOpenDiff, window, cx| this.clear_selection(window, cx)),
            )
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DividerDrag>, _window, cx| {
                    let DividerDrag(divider) = *event.drag(cx);
                    let x = f32::from(event.event.position.x - event.bounds.left());
                    this.drag_divider(divider, x, cx)
                }),
            )
            .child(
                // Measures the view: a change of width makes the next frame share it out again.
                // It also holds the tooltip's listeners, which cost no element of their own.
                canvas(
                    move |bounds, window, cx| {
                        let width = f32::from(bounds.size.width);
                        if (measured.get() - width).abs() > 0.5 {
                            measured.set(width);
                            let view = window.current_view();
                            cx.defer(move |cx| cx.notify(view));
                        }
                        GraphView::hover_hitbox(bounds, window)
                    },
                    move |_, hitbox, window, cx| {
                        GraphView::hover_listen(hitbox, hover_view, window, cx)
                    },
                )
                .absolute()
                .size_full(),
            )
            .when(plan.mode == Mode::Wide, |view| view.child(header(&plan)))
            .child(
                div()
                    .debug_selector(|| "graph-list".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(scrollbar(self.scroll.clone(), Rc::clone(&self.scrollbar))),
            )
            // One strip per divider, over the header and the list: never one per row.
            .children(ALL_DIVIDERS.into_iter().filter_map(|divider| {
                plan.divider_x(divider)
                    .map(|x| divider_strip(divider, plan.mode, x))
            }))
            // The line of the edge under the pointer, and the release, for all the strips.
            .child(edges_layer(
                plan,
                held,
                Rc::clone(&self.hovered_edge),
                Rc::clone(&self.pressed_edge),
                self.list_map()
                    .has_wip
                    .then(|| self.scroll.0.borrow().base_handle.clone()),
                cx.weak_entity(),
            ))
            .children(self.hover_tip())
    }
}

/// A header cell of the given width.
fn header_cell(
    selector: &'static str,
    label: &'static str,
    width: Option<f32>,
    pad_left: f32,
) -> gpui::Div {
    let cell = div()
        .debug_selector(move || selector.into())
        .flex()
        .items_center()
        .h_full()
        .pl(px(pad_left))
        .whitespace_nowrap()
        .overflow_hidden()
        .child(label);
    match width {
        Some(width) => cell.flex_none().w(px(width)),
        None => cell.flex_1().min_w_0(),
    }
}

fn header(plan: &Budget) -> impl IntoElement {
    div()
        .debug_selector(|| "graph-header".into())
        .flex()
        .flex_none()
        .items_center()
        .h(px(30.))
        .bg(theme::centre())
        .border_b_1()
        .border_color(theme::border())
        .text_color(theme::muted())
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(header_cell(
            "graph-header-branch-tag",
            "Branch / tag",
            Some(plan.labels),
            12.,
        ))
        .child(header_cell(
            "graph-header-graph",
            "Graph",
            Some(plan.graph),
            8.,
        ))
        .child(header_cell(
            "graph-header-message",
            "Commit message",
            None,
            12.,
        ))
        .child(header_cell(
            "graph-header-author",
            "Author",
            Some(plan.author),
            8.,
        ))
        .child(header_cell(
            "graph-header-date",
            "Date",
            Some(plan.date),
            8.,
        ))
        .child(header_cell("graph-header-sha", "SHA", Some(plan.sha), 8.))
        .child(div().flex_none().w(px(RIGHT_PAD)))
}

/// The empty shell of a row of the list: the height of every row.
fn row_shell() -> gpui::Div {
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(ROW_H))
        .text_size(px(12.5))
}

/// The accent wash of the selected row.
fn selected_background() -> Hsla {
    Hsla::from(theme::accent()).opacity(0.17)
}

/// The accent wash of a row that matches the search: fainter than the selected row's, so that the
/// selected match still stands out.
fn match_background() -> Hsla {
    Hsla::from(theme::accent()).opacity(0.10)
}

/// How much of a row shows when the search does not match it (the mockup's 0.32).
const DIM_OPACITY: f32 = 0.32;

/// Marks `row` as the search says: a match is washed, a non-match is dimmed. The selected row is
/// neither washed nor dimmed, so that it stays as readable as without a search.
fn searched<E: Styled>(row: E, mark: RowMark, selected: bool) -> E {
    match mark {
        RowMark::Match if !selected => row.bg(match_background()),
        RowMark::Dim if !selected => row.opacity(DIM_OPACITY),
        _ => row,
    }
}

fn blank_row(row: RowIndex) -> impl IntoElement {
    row_shell().debug_selector(move || format!("graph-row-{row}"))
}

/// The colour of a count of the uncommitted row.
fn count_color(kind: CountKind) -> gpui::Rgba {
    match kind {
        CountKind::Staged => theme::added(),
        CountKind::Unstaged => theme::modified(),
        CountKind::Untracked => theme::renamed(),
    }
}

/// The selector of a count of the uncommitted row.
fn count_selector(kind: CountKind) -> &'static str {
    match kind {
        CountKind::Staged => "wip-count-staged",
        CountKind::Unstaged => "wip-count-unstaged",
        CountKind::Untracked => "wip-count-untracked",
    }
}

/// A small tag in front of a row's text: the "WIP" of the uncommitted-changes row and the "STASH"
/// of a stash row. One shape, so the two read as a family. The text is a static string.
fn badge(text: &'static str) -> gpui::Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(theme::chip())
        .text_color(theme::text())
        .font_family(theme::MONO)
        .text_size(px(11.))
        .child(text)
}

/// The uncommitted-changes row: a snake head in the lane of `HEAD`, the tail from its flat bottom
/// down to `HEAD`, a "WIP" tag, the notice of an operation in progress, the label and the counts.
fn wip_row(
    plan: &Budget,
    summary: &UncommittedSummary,
    place: Option<UncommittedPlace>,
    selected: bool,
    (scale, taper): (f32, f64),
) -> gpui::Div {
    let graph_w = plan.graph;
    let head = place.and_then(|place| place.head);
    let lane = place.map_or(0, |place| drawn_place(&place).marker);
    let linked = place.is_some_and(|place| place.head.is_some() || place.pending);
    let color: gpui::Rgba = head.map_or(theme::muted(), |h| theme::lane_color(h.color));
    let snake = snake_head(lane_center(lane), scale);
    let parts = row_parts(summary);
    row_shell()
        .debug_selector(|| "wip-row".into())
        .when(selected, |row| row.bg(selected_background()))
        .child(div().flex_none().w(px(plan.labels)))
        .child(
            div()
                .relative()
                .flex_none()
                .w(px(graph_w))
                .h(px(ROW_H))
                .overflow_hidden()
                .when(linked, |cell| {
                    cell.child(down_piece(
                        || "wip-link".into(),
                        lane_center(lane),
                        (snake.bottom, ROW_H - snake.bottom),
                        (0., taper),
                        color,
                    ))
                })
                .child(snake_marker(snake, color, "wip-node", "wip-snake")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(badge("WIP").debug_selector(|| "wip-badge".into()))
                .children(parts.notice.map(|notice| {
                    div()
                        .debug_selector(|| "wip-notice".into())
                        .flex_none()
                        .text_color(theme::modified())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(notice)
                }))
                .child(
                    div()
                        .debug_selector(|| "wip-label".into())
                        .min_w_0()
                        .truncate()
                        .italic()
                        .text_color(theme::muted())
                        .child(ROW_LABEL),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(6.))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .children(parts.counts.into_iter().map(|count| {
                            div()
                                .debug_selector(move || count_selector(count.kind).into())
                                .text_color(count_color(count.kind))
                                .child(count.text)
                        })),
                ),
        )
}

/// Where a row's node is, from the lane layout.
struct Node {
    lane: u16,
    color: u8,
    merge: bool,
    /// The side the head of a stash's snake leans to.
    turn: Side,
}

/// What a commit row is made from.
struct CommitRow<'a> {
    row: RowIndex,
    /// What the search says of the row.
    mark: RowMark,
    text: &'a Rc<RowText>,
    plan: Budget,
    painted: &'a Rc<RefCell<PaintedRows>>,
    node: Option<Node>,
    selected: bool,
    /// Whether the row tints under the pointer: not while the scrollbar thumb is held.
    hoverable: bool,
    scale: f32,
    /// The halves of the row the tail from the uncommitted row crosses, the x of the line
    /// and its colour.
    link: Link,
    link_x: f32,
    link_color: gpui::Rgba,
    /// The distance along the tail from the snake head to the top of this row.
    link_d: f64,
    /// The length over which the tail narrows, see [`taper_len`].
    taper: f64,
    /// In `HEAD`'s row, when the link comes down in a column of its own: the x of the column
    /// and of `HEAD`'s lane, joined by the tail across the row.
    link_across: Option<(f32, f32)>,
    /// The view, for the right-click on a branch label.
    view: &'a gpui::WeakEntity<GraphView>,
}

fn commit_row(p: &CommitRow<'_>) -> gpui::Stateful<gpui::Div> {
    let row = p.row;
    let text = p.text;
    let graph_w = p.plan.graph;
    let painted = Rc::clone(p.painted);
    let labelled = !text.labels.is_empty();
    let lane_color: Hsla = p
        .node
        .as_ref()
        .map_or(theme::muted(), |n| theme::lane_color(n.color))
        .into();
    let node_x = p.node.as_ref().map_or(0., |n| lane_center(n.lane));
    // The wash from the node to the right edge, in the lane colour (clipped to the graph column
    // when the node lies beyond it).
    let wash_left = p.plan.labels + node_x.min(graph_w);
    let avatar = p
        .node
        .as_ref()
        .filter(|n| !n.merge && !text.is_stash && lane_center(n.lane) - NODE / 2. < graph_w)
        .map(|n| node_square(n.lane, NODE, p.scale));
    // A stash is a tiny snake in the lane colour leaning out of its lane, built from the shape
    // shared by all stash rows at this scale and side. It is drawn when its box reaches into the
    // column; the column clips what lies beyond.
    let stash_mark = p
        .node
        .as_ref()
        .filter(|_| text.is_stash)
        .map(|n| {
            let shape = stash_snake::tiny_for(p.scale, n.turn);
            let line = vertical_line(n.lane, 0., ROW_H, false, p.scale);
            let place = stash_snake::tiny_box(line.x + line.w / 2., &shape, p.scale);
            (shape, place)
        })
        .filter(|(_, place)| place.rect.x < graph_w);
    let stash_top = stash_mark.as_ref().map(|(shape, _)| shape.line_top);
    row_shell()
        .id(("graph-row", row as usize))
        .debug_selector(move || format!("graph-row-{row}"))
        .when(p.selected, |r| r.bg(selected_background()))
        .map(|r| searched(r, p.mark, p.selected))
        .when(!p.selected && p.hoverable, |r| {
            r.hover(|style| style.bg(Hsla::from(theme::text()).opacity(0.04)))
        })
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(wash_left))
                .right_0()
                .bg(lane_color.opacity(0.075)),
        )
        .child(labels_cell(row, text, lane_color, p.plan.labels, p.view))
        .child(
            div()
                .debug_selector(move || format!("graph-row-{row}-graph"))
                .relative()
                .overflow_hidden()
                .flex_none()
                .w(px(graph_w))
                .h(px(ROW_H))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            paint::paint_row(
                                &painted.borrow(),
                                row,
                                graph_w,
                                labelled,
                                stash_top,
                                bounds,
                                window,
                            )
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                .when(p.link.up, |cell| {
                    cell.child(down_piece(
                        move || format!("graph-row-{row}-link-up"),
                        p.link_x,
                        (0., ROW_H / 2.),
                        (p.link_d, p.taper),
                        p.link_color,
                    ))
                })
                .when(p.link.down, |cell| {
                    cell.child(down_piece(
                        move || format!("graph-row-{row}-link-down"),
                        p.link_x,
                        (ROW_H / 2., ROW_H / 2.),
                        (p.link_d + f64::from(ROW_H / 2.), p.taper),
                        p.link_color,
                    ))
                })
                .when_some(p.link_across, |cell, span| {
                    cell.child(across_piece(
                        move || format!("graph-row-{row}-link-across"),
                        span,
                        (p.link_d + f64::from(ROW_H / 2.), p.taper),
                        p.link_color,
                    ))
                })
                .when_some(stash_mark, |cell, (shape, place)| {
                    cell.child(stash_snake::tiny_marker(
                        shape,
                        place,
                        lane_color.into(),
                        move || format!("graph-row-{row}-stash"),
                        move || format!("graph-row-{row}-stash-head"),
                    ))
                })
                .when_some(avatar, |cell, square| {
                    cell.child(
                        div()
                            .debug_selector(move || format!("graph-row-{row}-avatar"))
                            .absolute()
                            .left(px(square.x))
                            .top(px(square.y))
                            .size(px(square.w))
                            .p(px(1.5))
                            .rounded_full()
                            .border_2()
                            .border_color(lane_color)
                            .bg(theme::centre())
                            .child(initials_disc(
                                &text.initials,
                                text.avatar,
                                square.w - 7.,
                                9.5,
                            )),
                    )
                }),
        )
        .child({
            let message = div()
                .debug_selector(move || format!("graph-row-{row}-message"))
                .flex_1()
                .min_w_0()
                .pl(px(12.))
                .text_color(
                    if p.node.as_ref().is_some_and(|n| n.merge) || text.is_stash {
                        theme::muted()
                    } else {
                        theme::text()
                    },
                );
            if text.is_stash {
                // The badge first, then the message, which still truncates with an ellipsis.
                message
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        badge("STASH")
                            .debug_selector(move || format!("graph-row-{row}-stash-badge")),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("graph-row-{row}-subject"))
                            .min_w_0()
                            .truncate()
                            .child(text.subject.clone()),
                    )
            } else {
                message.truncate().child(text.subject.clone())
            }
        })
        .children(match p.plan.mode {
            Mode::Wide => Some(wide_cells(row, text, &p.plan)),
            Mode::Compact => None,
        })
        .when(p.plan.mode == Mode::Compact, |r| {
            r.child(meta_cell(row, text, &p.plan))
        })
        .child(div().flex_none().w(px(RIGHT_PAD)))
}

/// The author, date and SHA cells of the wide layout, one after the other.
fn wide_cells(row: RowIndex, text: &RowText, plan: &Budget) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .w(px(plan.meta))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.))
                .debug_selector(move || format!("graph-row-{row}-author"))
                .w(px(plan.author))
                .pl(px(8.))
                .text_color(theme::muted())
                .text_size(px(12.))
                .child(
                    initials_disc(&text.initials, text.avatar, 18., 8.)
                        .debug_selector(move || format!("graph-row-{row}-author-avatar")),
                )
                .child(div().min_w_0().truncate().child(text.author.clone())),
        )
        .child(
            div()
                .flex_none()
                .debug_selector(move || format!("graph-row-{row}-date"))
                .w(px(plan.date))
                .pl(px(8.))
                .truncate()
                .text_color(theme::muted())
                .text_size(px(12.))
                .child(text.date.clone()),
        )
        .child(sha_cell(row, &text.sha, plan.sha))
}

/// The SHA cell of the wide layout. It never wraps: a column narrower than the hash clips it.
fn sha_cell(row: RowIndex, sha: &SharedString, width: f32) -> gpui::Div {
    div()
        .flex_none()
        .debug_selector(move || format!("graph-row-{row}-sha"))
        .w(px(width))
        .pl(px(8.))
        .whitespace_nowrap()
        .overflow_hidden()
        .font_family(theme::MONO)
        .text_size(px(11.5))
        .text_color(theme::muted())
        .child(sha.clone())
}

/// The one column that author, date and SHA collapse into in the compact layout: the relative
/// date, right-aligned, as the mockup draws it.
fn meta_cell(row: RowIndex, text: &RowText, plan: &Budget) -> gpui::Div {
    div()
        .debug_selector(move || format!("graph-row-{row}-meta"))
        .flex_none()
        .w(px(plan.meta))
        .truncate()
        .text_align(gpui::TextAlign::Right)
        .text_color(theme::muted())
        .text_size(px(12.))
        .child(text.date.clone())
}

/// A round disc of `size` pixels in `colour` with the initials on it.
fn initials_disc(initials: &SharedString, colour: u32, size: f32, font: f32) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(gpui::rgb(colour))
        .text_color(gpui::white())
        .text_size(px(font))
        .font_weight(FontWeight::BOLD)
        .line_height(px(font + 1.))
        .child(initials.clone())
}

/// The label column of a row: the chips that fit and, when some do not, a "+N" chip.
fn labels_cell(
    row: RowIndex,
    text: &RowText,
    lane_color: Hsla,
    width: f32,
    view: &gpui::WeakEntity<GraphView>,
) -> gpui::Div {
    const PAD: f32 = 8.;
    let fit = fit_labels(&text.label_widths, width - 2. * PAD);
    let last = fit.shown.saturating_sub(1);
    div()
        .debug_selector(move || format!("graph-row-{row}-labels"))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .w(px(width))
        .px(px(PAD))
        .overflow_hidden()
        .children(
            text.labels[..fit.shown]
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let width = if i == last {
                        label.width.min(fit.last_max)
                    } else {
                        label.width
                    };
                    label_chip(row, i, label, width, lane_color, view)
                }),
        )
        .when(fit.hidden > 0, |cell| {
            cell.child(
                div()
                    .debug_selector(move || format!("graph-row-{row}-more"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(MORE_W))
                    .h(px(20.))
                    .rounded(px(5.))
                    .bg(theme::chip())
                    .text_color(theme::muted())
                    .text_size(px(11.))
                    .child(format!("+{}", fit.hidden)),
            )
        })
}

fn label_chip(
    row: RowIndex,
    index: usize,
    label: &LabelText,
    width: f32,
    lane_color: Hsla,
    view: &gpui::WeakEntity<GraphView>,
) -> gpui::Div {
    let branch = matches!(label.kind, RefKind::LocalBranch | RefKind::RemoteBranch);
    let (view, kind, name) = (view.clone(), label.kind, label.name.clone());
    // The text is cut in the middle for the chip's width (DES-0159); the tooltip keeps the name.
    chip(label, label.shown(width), width, lane_color)
        .debug_selector(move || format!("graph-row-{row}-label-{index}"))
        .when(branch, |chip| {
            // A right-click on a branch label asks for the menu of Hide, Solo and Show all.
            chip.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                view.update(cx, |graph, cx| {
                    graph.request_branch_menu(kind, &name, event.position, cx)
                })
                .ok();
            })
        })
}

/// The look of a label chip, without a place or a handler: the graph's own, which the tooltip of
/// the "+N" chip draws again.
fn chip(label: &LabelText, name: SharedString, width: f32, lane_color: Hsla) -> gpui::Div {
    let filled = label.checked_out || label.kind == RefKind::Head;
    let tag = label.kind == RefKind::Tag;
    let (background, border, text): (Hsla, Hsla, Hsla) = if filled {
        (lane_color, lane_color, theme::on_lane().into())
    } else if tag {
        (
            theme::chip().into(),
            theme::border().into(),
            theme::text().into(),
        )
    } else {
        (
            lane_color.opacity(0.16),
            lane_color.opacity(0.55),
            theme::text().into(),
        )
    };
    div()
        .flex_none()
        .w(px(width))
        .h(px(20.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(border)
        .bg(background)
        .text_color(text)
        .text_size(px(11.5))
        .font_weight(if filled {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .child(div().min_w_0().truncate().child(name))
}

#[cfg(test)]
mod sha_cell_tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, Window};

    /// Two cells with the same text: one at a width that fits it, one far too narrow.
    struct Cells;

    impl Render for Cells {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let sha: SharedString = "abababa".into();
            div()
                .flex()
                .items_start()
                .child(sha_cell(RowIndex::from(1u32), &sha, 80.))
                .child(sha_cell(RowIndex::from(2u32), &sha, 30.))
        }
    }

    #[gpui::test]
    fn a_hash_cell_narrower_than_its_text_stays_one_line(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Cells);
        let one = cx.debug_bounds("graph-row-1-sha").expect("drawn");
        let narrow = cx.debug_bounds("graph-row-2-sha").expect("drawn");
        assert_eq!(narrow.size.width, px(30.));
        assert_eq!(narrow.size.height, one.size.height, "{narrow:?} {one:?}");
    }
}

#[cfg(test)]
mod label_text_tests {
    use super::*;
    use gitmedussa_core::{CommitView, GitRef, ObjectId};
    use gpui::{Context, Render, TestAppContext, Window};

    /// A row with one long branch name, shared by the cell and by the tooltip's chip.
    fn row_text() -> Rc<RowText> {
        let id = ObjectId::from_bytes([7; 20]);
        let commit = CommitView {
            id,
            parents: &[],
            author_name: "Ada",
            author_email: "ada@example.org",
            author_time: 0,
            author_utc_offset_minutes: 0,
            subject: "x",
        };
        let label = GitRef {
            kind: RefKind::RemoteBranch,
            name: "origin/feature/selection-hide-solo".into(),
            target: id,
            is_checked_out: false,
        };
        Rc::new(RowText::build(&commit, &[label], 0))
    }

    struct Cell {
        text: Rc<RowText>,
        tooltip: bool,
    }

    impl Render for Cell {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let lane: Hsla = theme::lane_color(1).into();
            if self.tooltip {
                // What the tooltip of the "+N" chip draws.
                let label = &self.text.labels[0];
                chip(label, label.name.clone(), label.width, lane).into_any_element()
            } else {
                let view = gpui::WeakEntity::new_invalid();
                labels_cell(1, &self.text, lane, 100., &view).into_any_element()
            }
        }
    }

    #[gpui::test]
    fn a_chip_in_the_labels_column_shows_its_name_cut_for_its_width(cx: &mut TestAppContext) {
        let text = row_text();
        let (_, cx) = cx.add_window_view(|_, _| Cell {
            text: Rc::clone(&text),
            tooltip: false,
        });
        cx.run_until_parked();
        // The column is 100 wide, 84 inside its padding: room for 10 characters.
        assert_eq!(text.labels[0].cut_budget(), Some(10));
        assert_eq!(&*text.labels[0].name, "origin/feature/selection-hide-solo");
    }

    #[gpui::test]
    fn the_chip_of_the_tooltip_shows_the_whole_name(cx: &mut TestAppContext) {
        let text = row_text();
        let (_, cx) = cx.add_window_view(|_, _| Cell {
            text: Rc::clone(&text),
            tooltip: true,
        });
        cx.run_until_parked();
        assert_eq!(text.labels[0].cut_budget(), None, "nothing was cut for it");
    }
}

#[cfg(test)]
mod row_key_tests {
    use super::{first_row_key, last_row_key};
    use gpui::Keystroke;

    #[test]
    fn the_first_and_last_row_keys_are_cmd_up_and_down_on_a_mac_and_ctrl_home_and_end_elsewhere() {
        assert_eq!(first_row_key(true), "cmd-up");
        assert_eq!(last_row_key(true), "cmd-down");
        assert_eq!(first_row_key(false), "ctrl-home");
        assert_eq!(last_row_key(false), "ctrl-end");
    }

    #[test]
    fn every_platform_spelling_parses_and_carries_a_modifier() {
        for mac in [true, false] {
            for key in [first_row_key(mac), last_row_key(mac)] {
                let stroke = Keystroke::parse(key).unwrap_or_else(|e| panic!("{key}: {e}"));
                assert!(stroke.modifiers.modified(), "{key} has a modifier");
            }
        }
    }
}
