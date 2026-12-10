//! The main window.

use crate::diff::{DiffEvent, DiffView, SharedChoices};
use crate::graph::{GraphView, RepositoryScope, NARROW_W};
use crate::refresh::RefreshReason;
use crate::shell::collapse::Collapse;
use crate::shell::commit_details::CommitDetailsPanel;
use crate::shell::git_prompt::GitSilence;
use crate::shell::left_panel::{PanelBackend, PanelView};
use crate::shell::panels::Edge;
use crate::shell::stash_details::StashPanel;
use crate::shell::status_note::NoteKind;
use crate::shell::uncommitted::UncommittedPanel;
use crate::shell::{
    git_prompt, left_panel, messages, notices, panels, right_panel, status_bar, status_note,
    tab_bar, toolbar, welcome,
};
use crate::theme;
use futures::StreamExt as _;
use gitmedussa_core::{Error, SilenceAnswer, SilenceEvent, PRODUCT_NAME};
use gpui::PathPromptOptions;
use gpui::{
    actions, div, prelude::*, px, size, AnyView, App, Bounds, ClickEvent, Context, DragMoveEvent,
    Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, Menu, MenuItem, Pixels, Result,
    SharedString, Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

actions!(
    main_window,
    [
        /// File > Open Repository: choose a folder with the system picker and open it in this
        /// window, replacing the repository that is open.
        OpenRepository,
        /// File > Close Repository: close the open repository and return to the welcome screen.
        CloseRepository,
        /// View > Refresh: read the open repository again now. Without a repository nothing
        /// handles it, so the menu item is disabled.
        Refresh,
        /// Quit the application.
        Quit
    ]
);

/// The keys of the manual Refresh: Cmd+R on macOS; Ctrl+R and F5 elsewhere (decided 2026-12-06).
pub fn refresh_keys(macos: bool) -> &'static [&'static str] {
    if macos {
        &["cmd-r"]
    } else {
        &["ctrl-r", "f5"]
    }
}

/// The status bar note of a repository that cannot be watched (decided 2026-12-06). It stays as
/// long as no watcher runs, and gives way to any note of a refresh.
pub const AUTOMATIC_REFRESH_OFF_NOTE: &str =
    "Automatic refresh is off for this repository. Use Refresh.";

/// The status bar note while the catch-up refresh after a lost watch runs (decided 2026-12-10).
/// When that refresh ends and the watch is still lost, [`AUTOMATIC_REFRESH_OFF_NOTE`] shows.
pub const REFRESHING_NOTE: &str = "Refreshing\u{2026}";

/// The status bar note of a selected stash that is not in the rows loaded (decided 2026-12-10).
/// It shows while that stash is the one the user chose and it still has no row.
pub const STASH_UNPLACED_NOTE: &str = "This stash is not in the rows loaded.";

/// The key that opens a repository: Cmd+O on macOS, Ctrl+O elsewhere.
const OPEN_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-o"
} else {
    "ctrl-o"
};

/// Binds the keys of the main window. Call once at start-up (and in tests), before
/// [`install_app_menus`], which shows the keys next to the menu items.
pub fn bind_main_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(OPEN_KEY, OpenRepository, None)]);
    cx.bind_keys(
        refresh_keys(cfg!(target_os = "macos"))
            .iter()
            .map(|key| KeyBinding::new(key, Refresh, None)),
    );
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    }
}

/// Sets the application menu bar: the application menu (with Quit), File (Open Repository,
/// Close Repository) and View (Refresh), and handles Quit. On macOS this is the native menu bar.
/// On Windows GPUI keeps the menus but draws no native menu bar, so there the shortcuts, the "+"
/// button on the tab and the Refresh button of the toolbar do the work of the menu items.
pub fn install_app_menus(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus([
        Menu::new(PRODUCT_NAME).items([MenuItem::action(format!("Quit {PRODUCT_NAME}"), Quit)]),
        Menu::new("File").items([
            MenuItem::action("Open Repository\u{2026}", OpenRepository),
            MenuItem::action("Close Repository", CloseRepository),
        ]),
        Menu::new("View").items([MenuItem::action("Refresh", Refresh)]),
    ]);
}

/// The note of the status bar (see [`MainView::note`]).
#[derive(Clone, Copy)]
enum Note<'a> {
    /// The partial graph is shown: [`messages::HISTORY_INCOMPLETE`], a button back to the page.
    Incomplete,
    /// A note the window keeps: Git's silence or the last refresh's.
    Kept(&'a SharedString),
    /// No watcher runs: [`AUTOMATIC_REFRESH_OFF_NOTE`].
    WatchOff,
    /// A stash the user chose has no row: [`STASH_UNPLACED_NOTE`].
    StashUnplaced,
    /// The catch-up after a lost watch runs: [`REFRESHING_NOTE`].
    Refreshing,
}

impl<'a> Note<'a> {
    fn text(self) -> &'a str {
        match self {
            Note::Incomplete => messages::HISTORY_INCOMPLETE,
            Note::Kept(note) => note.as_ref(),
            Note::WatchOff => AUTOMATIC_REFRESH_OFF_NOTE,
            Note::StashUnplaced => STASH_UNPLACED_NOTE,
            Note::Refreshing => REFRESHING_NOTE,
        }
    }

    fn shared(self) -> SharedString {
        match self {
            Note::Incomplete => SharedString::new_static(messages::HISTORY_INCOMPLETE),
            Note::Kept(note) => note.clone(),
            Note::WatchOff => SharedString::new_static(AUTOMATIC_REFRESH_OFF_NOTE),
            Note::StashUnplaced => SharedString::new_static(STASH_UNPLACED_NOTE),
            Note::Refreshing => SharedString::new_static(REFRESHING_NOTE),
        }
    }
}

/// What runs at the end of a frame, once.
type FrameCallback = Box<dyn FnOnce(&mut App)>;

/// What the window shows when it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartState {
    /// No repository: the welcome screen.
    Welcome,
    /// A repository folder, given on the command line: the first frame is already the repository
    /// frame, in the loading state.
    Repository(PathBuf),
}

impl StartState {
    /// The start state for the folder given on the command line, if any. A relative folder is made
    /// absolute against the current directory, without touching the file system, so that `.`
    /// names a folder.
    pub fn from_command_line(path: Option<PathBuf>) -> StartState {
        match path {
            None => StartState::Welcome,
            Some(path) => StartState::Repository(std::path::absolute(&path).unwrap_or(path)),
        }
    }
}

/// Emitted by [`MainView`] when the user chose a folder to open (with the folder picker).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRequested(pub PathBuf);

/// Which panel handle is being dragged. The payload of the drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelHandle {
    Left,
    Right,
}

/// The window's root view: the Main window of the mockup (tab bar, toolbar, left panel, centre,
/// right panel, status bar) and, in the centre, the welcome screen or a message.
///
/// It is the only view of the shell. The parts in [`crate::shell`] are element functions it
/// calls, so the frame costs no entities. Other packages plug in through the public methods:
///
/// - **start state**: [`open_main_window`] takes a [`StartState`], so a folder given on the
///   command line is in the very first drawn frame;
/// - **open requests**: the folder picker ends in [`MainView::open_repository`], which switches the
///   view to the repository frame in the loading state and emits [`OpenRequested`];
/// - **setters** for what the load reports: [`MainView::show_error`],
///   [`MainView::set_commits_loaded`], [`MainView::set_load_finished`],
///   [`MainView::set_commit_graph_hint_visible`], and [`MainView::show_welcome`];
/// - **centre slot**: [`MainView::set_centre`] puts the graph view in the slot.
///
/// All of them are called on the main thread, from the view's own context.
pub struct MainView {
    /// Armed by [`on_first_frame_presented`]; each runs once, at the end of the next frame.
    on_frame: Vec<FrameCallback>,
    /// The open repository folder; `None` shows the welcome screen.
    repository: Option<PathBuf>,
    /// The tab title and the repository folder as the status bar shows it, built when the
    /// repository changes and not in `render`.
    tab_title: SharedString,
    repository_label: SharedString,
    /// The error shown in place of the centre content.
    error: Option<Error>,
    /// The user chose "Show the rows loaded": the graph of the rows that arrived before `error`
    /// is shown, with a note, in place of the error page. Only ever true while `error` is set.
    partial_shown: bool,
    /// The stash the user chose in the left panel that has no row in the graph, while it has
    /// none and the selection has not moved. It makes the status bar note of that stash.
    unplaced_stash: Option<gitmedussa_core::ObjectId>,
    commits_loaded: usize,
    load_finished: bool,
    /// The status bar text for the commit count, rebuilt when its inputs change.
    status: SharedString,
    hint_visible: bool,
    /// The user closed the hint: it stays hidden until another repository is opened.
    hint_dismissed: bool,
    centre: Option<AnyView>,
    /// The diff view shown in the centre beside the one-column graph, with the subscription that
    /// closes it. Cleared with the centre view whenever the repository changes.
    diff: Option<(Entity<DiffView>, Subscription)>,
    /// The diff view choices of the window (layout, word diff, ignore whitespace, whole file):
    /// owned here, not by the repository, so they outlive every diff view and every repository.
    /// Nothing is written to disk.
    diff_choices: SharedChoices,
    /// The graph view of the window, once the loader is wired in.
    graph: Option<Entity<GraphView>>,
    branch: SharedString,
    left_width: f32,
    right_width: f32,
    /// Whether the right panel is open or collapsed to the strip; `right_width` is kept while it
    /// is collapsed.
    collapse: Collapse,
    /// A folder picker is open: another click does not open a second one.
    picker_open: bool,
    /// Keeps the window's actions (open, close) reachable when nothing inside has the focus, as on
    /// the welcome screen: the root element tracks it.
    focus: FocusHandle,
    /// The root takes the focus at the next frame (at start on the welcome screen, and after a
    /// repository goes away with the view that had it).
    refocus: bool,
    /// What belongs to the open repository; closed when the repository is replaced or closed.
    scope: Option<RepositoryScope>,
    /// The right panel's content: the commit details. Owned by the window, not by the
    /// repository, so what the user chose in it outlives a repository.
    details: Entity<CommitDetailsPanel>,
    /// The right panel's content while the uncommitted-changes row is selected: the three lists.
    uncommitted: Entity<UncommittedPanel>,
    /// Whether the right panel shows `uncommitted` instead of `details`.
    show_uncommitted: bool,
    /// The right panel's content while a stash row is selected.
    stash_panel: Entity<StashPanel>,
    /// Whether the right panel shows `stash_panel`.
    show_stash: bool,
    /// The left panel: the references of the open repository. Owned by the window, which tells it
    /// which repository is open; it keeps what the user folded for each repository.
    panel: Entity<PanelView>,
    /// What the watchdog said about Git not answering: the question and the status bar note.
    silence: GitSilence,
    /// The note of the last automatic refresh, when it has something to say (it failed, the
    /// selected commit is gone); taken away when the next refresh starts.
    refresh_note: Option<SharedString>,
    /// How an answer to the question reaches the watchdog.
    answer: SilenceAnswerFn,
}

impl EventEmitter<OpenRequested> for MainView {}

impl Focusable for MainView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl MainView {
    /// A view that shows `start`. Cheap: it is on the start-up path.
    pub(crate) fn new(start: StartState, cx: &mut Context<Self>) -> Self {
        // A repository given at start hands the focus to the graph view; the welcome screen has
        // nothing to focus, so the root takes it.
        let refocus = start == StartState::Welcome;
        let mut view = MainView {
            on_frame: Vec::new(),
            repository: None,
            tab_title: SharedString::new_static(WELCOME_TITLE),
            repository_label: SharedString::new_static(NO_REPOSITORY),
            error: None,
            partial_shown: false,
            unplaced_stash: None,
            commits_loaded: 0,
            load_finished: false,
            status: SharedString::default(),
            hint_visible: false,
            hint_dismissed: false,
            centre: None,
            diff: None,
            diff_choices: SharedChoices::new(),
            graph: None,
            branch: SharedString::new_static(NO_BRANCH),
            left_width: panels::LEFT_DEFAULT,
            right_width: panels::RIGHT_DEFAULT,
            collapse: Collapse::default(),
            picker_open: false,
            focus: cx.focus_handle(),
            refocus,
            scope: None,
            details: cx.new(CommitDetailsPanel::new),
            uncommitted: cx.new(UncommittedPanel::new),
            show_uncommitted: false,
            stash_panel: cx.new(StashPanel::new),
            show_stash: false,
            panel: cx.new(PanelView::new),
            silence: GitSilence::default(),
            refresh_note: None,
            answer: Rc::new(gitmedussa_core::answer_silence),
        };
        if let StartState::Repository(path) = start {
            view.enter_repository(path.clone());
            view.panel
                .update(cx, |panel, cx| panel.set_repository(Some(path), cx));
        }
        view.rebuild_status();
        view
    }

    /// Switches to the repository frame in the loading state, forgetting everything of the
    /// repository before: error, count, finished flag, hint and centre view.
    fn enter_repository(&mut self, path: PathBuf) {
        self.tab_title = tab_bar::folder_title(&path).into();
        self.repository_label = path.display().to_string().into();
        self.repository = Some(path);
        self.silence.clear_note(); // the note belongs to the repository before
        self.refresh_note = None;
        self.error = None;
        self.partial_shown = false;
        self.unplaced_stash = None;
        self.commits_loaded = 0;
        self.load_finished = false;
        self.hint_visible = false;
        self.hint_dismissed = false;
        self.centre = None;
        self.diff = None;
        self.branch = SharedString::new_static(NO_BRANCH);
        self.show_uncommitted = false;
        self.show_stash = false;
        // The graph starts with nothing selected and says nothing: the panel collapses.
        self.collapse.selection_changed(false);
        self.rebuild_status();
    }

    /// Draws the graph as the one-column graph while a diff is shown beside it, and as the full
    /// graph otherwise. Call after every change of `diff`.
    fn sync_narrow(&self, cx: &mut Context<Self>) {
        let narrow = self.diff.is_some();
        if let Some(graph) = &self.graph {
            graph.update(cx, |graph, cx| graph.set_narrow(narrow, cx));
        }
    }

    fn rebuild_status(&mut self) {
        let loading = !self.load_finished && self.error.is_none();
        self.status =
            status_bar::status_text(self.repository.is_some(), self.commits_loaded, loading).into();
    }

    /// The folder of the open repository, if any.
    pub fn repository_path(&self) -> Option<&Path> {
        self.repository.as_deref()
    }

    /// The title of the tab: the folder name, or "Welcome" with no repository.
    pub fn tab_title(&self) -> &str {
        &self.tab_title
    }

    /// Names the repository by the top of its work tree (what the loader found, at no extra Git
    /// run) instead of the folder that was opened, which may be a subfolder. Cheap to call after
    /// every drain: it redraws only when the name changes.
    pub fn set_work_tree(&mut self, work_tree: Option<&Path>, cx: &mut Context<Self>) {
        let Some(top) = work_tree.filter(|_| self.repository.is_some()) else {
            return;
        };
        let label = top.display().to_string();
        if self.repository_label != label {
            self.tab_title = tab_bar::folder_title(top).into();
            self.repository_label = label.into();
            cx.notify();
        }
    }

    /// The repository folder as the status bar shows it, or "No repository".
    pub fn repository_label(&self) -> &str {
        &self.repository_label
    }

    /// The text the status bar shows about the commits: "Loading commits…", "N commits loaded…"
    /// while loading, "N commits loaded" when the load is finished or stopped by an error, and
    /// "No repository open" on the welcome screen.
    pub fn status_text(&self) -> &str {
        &self.status
    }

    /// What the toolbar and the status bar say the repository is on: a branch name, "HEAD
    /// detached at" and a short id, or "No branch" while that is not known.
    pub fn branch_text(&self) -> &str {
        &self.branch
    }

    /// Sets the branch text (`None` for "No branch"). Cheap to call after every drain: it redraws
    /// only when the text changes. Opening another repository forgets it.
    pub fn set_branch(&mut self, branch: Option<&str>, cx: &mut Context<Self>) {
        let text = branch.unwrap_or(NO_BRANCH);
        if self.branch != text {
            self.branch = text.to_string().into();
            cx.notify();
        }
    }

    /// The error shown in place of the centre content, if any.
    pub fn error(&self) -> Option<&Error> {
        self.error.as_ref()
    }

    /// How many commits the status bar says are loaded.
    pub fn commits_loaded(&self) -> usize {
        self.commits_loaded
    }

    /// Whether the load is finished.
    pub fn load_finished(&self) -> bool {
        self.load_finished
    }

    /// Whether the commit-graph hint is shown.
    pub fn commit_graph_hint_visible(&self) -> bool {
        self.hint_visible
    }

    /// The width of the left panel as the user set it (the default until a drag). It is drawn
    /// narrower when the window is too small for it and the centre's minimum.
    pub fn left_panel_width(&self) -> Pixels {
        px(self.left_width)
    }

    /// The width of the right panel as the user set it; see [`MainView::left_panel_width`].
    pub fn right_panel_width(&self) -> Pixels {
        px(self.right_width)
    }

    /// Whether the right panel is open; collapsed, only the strip at the right edge is drawn.
    pub fn right_panel_open(&self) -> bool {
        self.collapse.is_open()
    }

    /// Opens (`true`) or collapses the right panel as the user does by hand, with a click on the
    /// strip or on the arrow in the panel's header. The choice holds until the selection changes.
    pub fn set_right_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.collapse.choose(open) {
            cx.notify();
        }
    }

    /// The graph's selection changed; `selected` says whether something is selected now. The
    /// panel follows the automatic rule again.
    pub(crate) fn selection_changed(&mut self, selected: bool, cx: &mut Context<Self>) {
        if self.collapse.selection_changed(selected) {
            cx.notify();
        }
    }

    /// The strip or the header arrow was clicked: opens or collapses the panel, and gives the keys
    /// back to the diff when one is shown, else to the graph, so that the arrows and Escape go on
    /// from the selection.
    fn toggle_by_hand(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.set_right_panel_open(open, cx);
        let page = self.error.is_some() && !self.partial_shown;
        let drawn = self.repository.is_some() && !page && self.centre.is_some();
        let focus = match (&self.diff, &self.graph) {
            (Some((diff, _)), _) if drawn => diff.focus_handle(cx),
            (None, Some(graph)) if drawn => graph.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    /// The graph view of this window, when the loader is wired in (see
    /// [`open_main_window_with_loader`](crate::open_main_window_with_loader)). It is the same
    /// entity for every repository the window opens, also while the centre slot is empty.
    pub fn graph(&self) -> Option<Entity<GraphView>> {
        self.graph.clone()
    }

    /// The commit details panel of this window.
    pub fn details(&self) -> Entity<CommitDetailsPanel> {
        self.details.clone()
    }

    /// The uncommitted-changes panel of this window.
    pub fn uncommitted(&self) -> Entity<UncommittedPanel> {
        self.uncommitted.clone()
    }

    /// Shows the uncommitted-changes panel in the right panel (the row is selected) or the commit
    /// details again.
    pub(crate) fn set_uncommitted_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.show_uncommitted != shown {
            self.show_uncommitted = shown;
            cx.notify();
        }
    }

    /// The stash details panel of this window.
    pub fn stash_panel(&self) -> Entity<StashPanel> {
        self.stash_panel.clone()
    }

    /// Shows the stash details panel in the right panel (a stash row is selected) or the commit
    /// details again.
    pub(crate) fn set_stash_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.show_stash != shown {
            self.show_stash = shown;
            cx.notify();
        }
    }

    /// Whether the right panel shows the stash details panel.
    pub fn stash_shown(&self) -> bool {
        self.show_stash
    }

    /// Whether the right panel shows the uncommitted-changes panel.
    pub fn uncommitted_shown(&self) -> bool {
        self.show_uncommitted
    }

    /// The left panel of this window.
    pub fn left_panel(&self) -> Entity<PanelView> {
        self.panel.clone()
    }

    /// Replaces the Git work of the left panel (tests put a stand-in here).
    pub fn set_panel_backend(&mut self, backend: Arc<dyn PanelBackend>, cx: &mut Context<Self>) {
        self.panel.update(cx, |panel, _| panel.set_backend(backend));
    }

    pub(crate) fn set_graph(&mut self, graph: Entity<GraphView>) {
        self.graph = Some(graph);
    }

    /// Whether a view is in the centre slot.
    pub fn has_centre(&self) -> bool {
        self.centre.is_some()
    }

    /// Opens `path` as if the user had chosen it: switches to the repository frame in the loading
    /// state (clearing the error, the count, the hint and the centre view of the repository
    /// before) and emits [`OpenRequested`], which whoever starts the load listens for.
    pub fn open_repository(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.close_scope(cx);
        self.enter_repository(path.clone());
        self.panel
            .update(cx, |panel, cx| panel.set_repository(Some(path.clone()), cx));
        self.sync_narrow(cx);
        cx.emit(OpenRequested(path));
        cx.notify();
    }

    /// Takes in what the watchdog said about Git not answering (see [`GitSilence`]): shows or
    /// removes the question above the centre, or sets the status bar note of a stopped refresh.
    pub fn apply_silence(&mut self, event: SilenceEvent, cx: &mut Context<Self>) {
        if self.silence.apply(event) {
            cx.notify();
        }
    }

    /// The user chose: tells the watchdog and takes the question away at once.
    fn answer_silence(&mut self, answer: SilenceAnswer, cx: &mut Context<Self>) {
        // The commands the strip names: the watchdog applies the answer to those runs only.
        (self.answer)(answer, self.silence.asking());
        if self.silence.answered() {
            cx.notify();
        }
    }

    /// The commands the user is asked about ("Git is not answering. Keep waiting or stop?");
    /// empty when no question is shown.
    pub fn git_question(&self) -> &[String] {
        self.silence.asking()
    }

    /// The status bar note, if any ("Git did not answer. Refresh stopped.").
    pub fn status_note(&self) -> Option<&str> {
        self.note().map(Note::text)
    }

    /// Refreshes the open repository now: everything is read, whether the window allows an
    /// automatic refresh or not, once the refresh running (if any) has ended.
    pub fn refresh_now(&mut self, reason: crate::refresh::RefreshReason, cx: &mut Context<Self>) {
        crate::graph::refresh_now(self, reason, cx);
    }

    /// True when the open repository is not watched (its watcher could not start, or was lost
    /// and could not start again): changes on disk show only after a manual refresh or when the
    /// window comes back.
    pub fn automatic_refresh_off(&self) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|scope| scope.automatic_refresh_off())
    }

    /// Takes the status bar note away. The refresh calls it when it starts again.
    pub fn clear_status_note(&mut self, cx: &mut Context<Self>) {
        let refresh = self.refresh_note.take().is_some();
        if self.silence.clear_note() || refresh {
            cx.notify();
        }
    }

    /// The one status bar note, the most important of those that apply (see
    /// [`status_note::chosen`]). The window draws this and the tests read it: there is no other
    /// place that picks the note. A note hidden by a more important one is not dropped: it shows
    /// when the more important one goes away, because this runs at every frame.
    fn note(&self) -> Option<Note<'_>> {
        match status_note::chosen(self.applying_notes())? {
            NoteKind::HistoryIncomplete => Some(Note::Incomplete),
            NoteKind::GitSilent => self.silence.note().map(Note::Kept),
            NoteKind::RefreshStopped => self.refresh_note.as_ref().map(Note::Kept),
            NoteKind::WatchOff => Some(Note::WatchOff),
            NoteKind::StashUnplaced => Some(Note::StashUnplaced),
            NoteKind::Refreshing => Some(Note::Refreshing),
        }
    }

    /// The notes that apply now. A new note adds its line here and its variant to [`NoteKind`].
    fn applying_notes(&self) -> impl Iterator<Item = NoteKind> + '_ {
        [
            self.partial_shown.then_some(NoteKind::HistoryIncomplete),
            self.silence.note().map(|_| NoteKind::GitSilent),
            self.refresh_note.as_ref().map(|_| NoteKind::RefreshStopped),
            (self.watch_is_missing() && !self.catching_up_after_lost_watch())
                .then_some(NoteKind::WatchOff),
            self.catching_up_after_lost_watch()
                .then_some(NoteKind::Refreshing),
            self.unplaced_stash.map(|_| NoteKind::StashUnplaced),
        ]
        .into_iter()
        .flatten()
    }

    /// True when the open repository's first load has ended and no watcher runs: the note that
    /// automatic refresh is off is due. Before the first load has ended no watcher has been
    /// tried yet. Not while the error page shows: the page is the whole message then.
    fn watch_is_missing(&self) -> bool {
        (self.error.is_none() || self.partial_shown)
            && self
                .scope
                .as_ref()
                .is_some_and(|scope| scope.watch_is_missing())
    }

    /// True when the catch-up refresh after a lost watch runs. Not while the error page shows:
    /// the page is the whole message then. The note stays until that refresh ends, also when
    /// the watch is back before (the end of the refresh redraws the window).
    fn catching_up_after_lost_watch(&self) -> bool {
        (self.error.is_none() || self.partial_shown)
            && self
                .scope
                .as_ref()
                .is_some_and(|scope| scope.catching_up_after_lost_watch())
    }

    /// True when a Refresh can run: a repository is open and its refresh is wired. Without one
    /// the Refresh action has no handler, which greys the menu item.
    fn can_refresh(&self) -> bool {
        self.scope.as_ref().is_some_and(|scope| scope.can_refresh())
    }

    /// Sets the stash the user chose that has no row in the graph, or none. The status bar shows
    /// its note until this is set again.
    pub(crate) fn set_unplaced_stash(
        &mut self,
        id: Option<gitmedussa_core::ObjectId>,
        cx: &mut Context<Self>,
    ) {
        if self.unplaced_stash != id {
            self.unplaced_stash = id;
            cx.notify();
        }
    }

    /// The stash the unplaced note is about, if the note applies.
    pub(crate) fn unplaced_stash(&self) -> Option<gitmedussa_core::ObjectId> {
        self.unplaced_stash
    }

    /// Shows `note` in the status bar until the next refresh starts.
    pub(crate) fn set_refresh_note(&mut self, note: &'static str, cx: &mut Context<Self>) {
        self.refresh_note = Some(SharedString::new_static(note));
        cx.notify();
    }

    /// Replaces how the user's answer reaches the watchdog (the tests record it instead).
    pub fn set_silence_answer(&mut self, answer: SilenceAnswerFn) {
        self.answer = answer;
    }

    /// Feeds the window from the watchdog's events as they arrive on `events`, until the window
    /// is gone.
    pub fn watch_git_silence(
        &mut self,
        events: futures::channel::mpsc::UnboundedReceiver<SilenceEvent>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let mut events = events;
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.apply_silence(event, cx))
                    .is_err()
                {
                    break; // the window is gone
                }
            }
        })
        .detach();
    }

    /// Shows `error` in place of the centre content. The status bar stops saying "loading". When
    /// the partial graph is shown already, it stays: a later error only replaces the record.
    pub fn show_error(&mut self, error: Error, cx: &mut Context<Self>) {
        self.error = Some(error);
        // The graph view, which may have held the focus, is not drawn while the page shows.
        self.refocus |= !self.partial_shown;
        self.rebuild_status();
        cx.notify();
    }

    /// Whether the partial graph is shown in place of the error page ("Show the rows loaded").
    pub fn partial_graph_shown(&self) -> bool {
        self.partial_shown
    }

    /// The note the partial graph carries while it is shown.
    pub fn incomplete_note(&self) -> Option<&'static str> {
        self.partial_shown.then_some(messages::HISTORY_INCOMPLETE)
    }

    /// Whether the error page offers "Show the rows loaded": it does while the page is shown and
    /// at least one row arrived before the failure.
    fn can_show_rows(&self) -> bool {
        self.error.is_some() && !self.partial_shown && self.commits_loaded > 0
    }

    /// Shows the rows that arrived before the error, with the incomplete note, and gives the
    /// graph the keyboard. Does nothing unless the page offers the button.
    fn show_rows_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_show_rows() {
            return;
        }
        self.partial_shown = true;
        if let Some(graph) = &self.graph {
            window.focus(&graph.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Goes back from the partial graph to the error page. The rows are not dropped. The click
    /// that asked for it has put the keys on the window already.
    fn show_error_page(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.partial_shown) {
            cx.notify();
        }
    }

    /// Loads the open repository again, as if its folder was opened again.
    fn retry(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.repository.clone() {
            self.open_repository(path, cx);
        }
    }

    /// Removes the error: the centre content shows again.
    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        self.partial_shown = false;
        if self.error.take().is_some() {
            self.rebuild_status();
            cx.notify();
        }
    }

    /// Sets the number of commits the status bar says are loaded. Cheap to call for every batch:
    /// it redraws only when the number changes.
    pub fn set_commits_loaded(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.commits_loaded != count {
            self.commits_loaded = count;
            self.rebuild_status();
            cx.notify();
        }
    }

    /// Sets whether the load is finished (the status bar then drops its "loading" wording).
    pub fn set_load_finished(&mut self, finished: bool, cx: &mut Context<Self>) {
        if self.load_finished != finished {
            self.load_finished = finished;
            self.rebuild_status();
            cx.notify();
        }
    }

    /// Shows or hides the commit-graph hint (the caller decides: no commit-graph file and a large
    /// history). The user can close it too; after that it stays hidden
    /// (a later `true` does nothing) until another repository is opened.
    pub fn set_commit_graph_hint_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        let visible = visible && !self.hint_dismissed;
        if self.hint_visible != visible {
            self.hint_visible = visible;
            cx.notify();
        }
    }

    /// Closes the open repository and returns to the welcome screen. Does nothing on the welcome
    /// screen. The same as [`MainView::show_welcome`].
    pub fn close_repository(&mut self, cx: &mut Context<Self>) {
        if self.repository.is_some() {
            self.show_welcome(cx);
        }
    }

    /// Hands the window the owner of the repository just opened (see [`RepositoryScope`]).
    pub(crate) fn set_scope(&mut self, scope: RepositoryScope) {
        debug_assert_eq!(Some(scope.path()), self.repository.as_deref());
        self.scope = Some(scope);
    }

    /// What belongs to the open repository, if one is open.
    pub(crate) fn scope(&self) -> Option<&RepositoryScope> {
        self.scope.as_ref()
    }

    /// What belongs to the open repository, to change it.
    pub(crate) fn scope_mut(&mut self) -> Option<&mut RepositoryScope> {
        self.scope.as_mut()
    }

    /// Stops everything of the repository that is going away.
    fn close_scope(&mut self, cx: &mut Context<Self>) {
        if let Some(scope) = self.scope.take() {
            scope.close(cx, &self.uncommitted);
            self.stash_panel
                .update(cx, |panel, cx| panel.set_port(None, cx));
        }
    }

    /// Goes back to the welcome screen, forgetting the repository and stopping everything of it.
    pub fn show_welcome(&mut self, cx: &mut Context<Self>) {
        self.close_scope(cx);
        self.refocus = true;
        self.branch = SharedString::new_static(NO_BRANCH);
        self.repository = None;
        self.tab_title = SharedString::new_static(WELCOME_TITLE);
        self.repository_label = SharedString::new_static(NO_REPOSITORY);
        self.error = None;
        self.partial_shown = false;
        self.commits_loaded = 0;
        self.load_finished = false;
        self.hint_visible = false;
        self.hint_dismissed = false;
        self.centre = None;
        self.diff = None;
        self.show_uncommitted = false;
        self.show_stash = false;
        // The graph stops with nothing selected and says nothing: the panel collapses.
        self.collapse.selection_changed(false);
        self.panel
            .update(cx, |panel, cx| panel.set_repository(None, cx));
        self.sync_narrow(cx);
        self.rebuild_status();
        cx.notify();
    }

    /// Puts `view` in the centre slot (the graph view). It is drawn at the size of the slot, and
    /// hidden while the error page is shown and on the welcome screen (it shows once there is a
    /// repository and no error). [`MainView::open_repository`] empties the slot: set the
    /// view of the new load again after it.
    pub fn set_centre(&mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) {
        self.centre = Some(view.into());
        cx.notify();
    }

    /// The window's diff view choices: every diff view is made from them and writes into them.
    pub fn diff_choices(&self) -> SharedChoices {
        self.diff_choices.clone()
    }

    /// Shows `view` in the centre beside the one-column graph and gives it the keyboard. The diff
    /// goes away again when it asks to be closed, when [`MainView::clear_diff`] is called, and when
    /// the repository changes. An error and the welcome screen are drawn over it.
    pub fn set_diff(
        &mut self,
        view: Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscription =
            cx.subscribe_in(&view, window, |this, _, event: &DiffEvent, window, cx| {
                if *event == DiffEvent::CloseRequested {
                    this.clear_diff(window, cx);
                }
            });
        window.focus(&view.focus_handle(cx), cx);
        self.diff = Some((view, subscription));
        self.sync_narrow(cx);
        cx.notify();
    }

    /// Hides the diff and gives the keyboard back to the graph (or to the window).
    pub fn clear_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.diff.take().is_none() {
            return;
        }
        if let Some(scope) = &mut self.scope {
            scope.diff_closed(cx, &self.uncommitted);
        }
        self.stash_panel
            .update(cx, |panel, cx| panel.clear_selection(cx));
        self.sync_narrow(cx);
        match &self.graph {
            Some(graph) => window.focus(&graph.focus_handle(cx), cx),
            None => window.focus(&self.focus, cx),
        }
        cx.notify();
    }

    /// The diff view shown in the centre, if any.
    pub fn diff_view(&self) -> Option<Entity<DiffView>> {
        self.diff.as_ref().map(|(view, _)| view.clone())
    }

    /// Takes one file reply of the details worker, as the window's reply task does: a reply to
    /// the request of the file shown becomes its document, anything else is dropped. Public so
    /// that a measurement can time exactly the UI thread's part of a reply.
    pub fn take_file_event(&mut self, event: gitmedussa_core::FileEvent, cx: &mut Context<Self>) {
        crate::graph::file_diff::apply_file_event(self, event, cx);
    }

    /// Whether a diff is shown in the centre.
    pub fn has_diff(&self) -> bool {
        self.diff.is_some()
    }

    /// Empties the centre slot.
    pub fn clear_centre(&mut self, cx: &mut Context<Self>) {
        if self.centre.take().is_some() {
            cx.notify();
        }
    }

    /// Opens the system folder picker (one folder). A choice goes to
    /// [`MainView::open_repository`]; cancelling, or the platform failing to show the dialog, does
    /// nothing. While a picker is open another request is ignored.
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        if self.picker_open {
            return;
        }
        self.picker_open = true;
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            // The outer error is a dropped sender, the inner one a platform failure, `None` the
            // user cancelling: none of the three opens anything.
            let chosen = match answer.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) | Ok(Err(_)) | Err(_) => None,
            };
            this.update(cx, |this, cx| {
                this.picker_open = false;
                if let Some(path) = chosen {
                    this.open_repository(path, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Resizes the panel being dragged so that its edge follows the pointer at `pointer_x`, in a
    /// row with these `row` bounds.
    fn drag_panel(
        &mut self,
        handle: PanelHandle,
        pointer_x: Pixels,
        row: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let total = f32::from(row.size.width);
        let (width, slot) = match handle {
            PanelHandle::Left => (
                panels::clamp_left(
                    f32::from(pointer_x - row.left()),
                    total,
                    panels::right_edge(self.collapse.is_open(), self.right_width),
                ),
                &mut self.left_width,
            ),
            PanelHandle::Right => (
                panels::clamp_right(f32::from(row.right() - pointer_x), total, self.left_width),
                &mut self.right_width,
            ),
        };
        if *slot != width {
            *slot = width;
            cx.notify();
        }
    }
}

/// The branch text when none is known.
const NO_BRANCH: &str = "No branch";
/// How the user's answer reaches the watchdog: the answer and the commands the strip named.
pub type SilenceAnswerFn = Rc<dyn Fn(SilenceAnswer, &[String])>;

/// The tab title with no repository.
const WELCOME_TITLE: &str = "Welcome";
/// The status bar's repository text with no repository.
const NO_REPOSITORY: &str = "No repository";

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The panels as drawn: the stored widths, cut when the window is too small for them, and
        // the strip in place of the right panel while it is collapsed.
        let open = self.collapse.is_open();
        let total = f32::from(window.viewport_size().width);
        let (left, right) = panels::drawn_widths(self.left_width, self.right_width, open, total);
        if let Some(graph) = &self.graph {
            // The graph shares out the centre at the width it gets in this frame, not the one it
            // measured in the last: opening or closing the panel draws one frame, not two. Its
            // layout follows the centre the open panel leaves, so collapsing switches no layout.
            let layout = panels::open_centre(self.left_width, self.right_width, total);
            graph.read(cx).expect_width(total - left - right, layout);
        }
        let (left, right) = (px(left), px(right));
        if std::mem::take(&mut self.refocus) {
            window.focus(&self.focus, cx);
        }
        for callback in self.on_frame.drain(..) {
            cx.defer(callback);
        }

        let show_rows = self.can_show_rows().then(|| {
            Box::new(cx.listener(|this, _, window, cx| this.show_rows_loaded(window, cx)))
                as Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>
        });
        let page = self.error.as_ref().filter(|_| !self.partial_shown);
        let content = if let Some(error) = page {
            notices::error_view(
                error,
                cx.listener(|this, _, _window, cx| this.retry(cx)),
                show_rows,
                cx.listener(|this, _, _window, cx| this.choose_folder(cx)),
            )
            .into_any_element()
        } else if self.repository.is_none() {
            welcome::welcome(cx.listener(|this, _, _window, cx| this.choose_folder(cx)))
                .into_any_element()
        } else if let Some((diff, _)) = &self.diff {
            match &self.centre {
                // The one-column graph beside the diff: a fixed strip, the diff takes the rest.
                Some(graph) => div()
                    .flex()
                    .size_full()
                    .child(
                        div()
                            .flex_none()
                            .w(px(NARROW_W))
                            .h_full()
                            .child(graph.clone()),
                    )
                    .child(div().flex_1().min_w_0().h_full().child(diff.clone()))
                    .into_any_element(),
                None => diff.clone().into_any_element(),
            }
        } else if let Some(view) = &self.centre {
            view.clone().into_any_element()
        } else {
            div().into_any_element()
        };

        let centre = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(!self.silence.asking().is_empty(), |column| {
                column.child(git_prompt::git_prompt(
                    self.silence.asking(),
                    cx.listener(|this, _, _window, cx| {
                        this.answer_silence(SilenceAnswer::KeepWaiting, cx)
                    }),
                    cx.listener(|this, _, _window, cx| {
                        this.answer_silence(SilenceAnswer::Stop, cx)
                    }),
                ))
            })
            .when(self.hint_visible, |column| {
                column.child(notices::commit_graph_hint(cx.listener(
                    |this, _, _window, cx| {
                        this.hint_dismissed = true;
                        this.hint_visible = false;
                        cx.notify();
                    },
                )))
            })
            .child(
                div()
                    .debug_selector(|| "centre-slot".into())
                    .flex_1()
                    .min_h_0()
                    .bg(theme::centre())
                    .child(content),
            );

        // The live panel with a repository open; without one, and when it failed to load, the
        // empty panel as before.
        let left_body = if self.repository.is_some() && page.is_none() {
            self.panel.clone().into_any_element()
        } else {
            left_panel::placeholder().into_any_element()
        };
        let main_row = div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<PanelHandle>, _window, cx| {
                    let handle = *event.drag(cx);
                    this.drag_panel(handle, event.event.position.x, event.bounds, cx);
                }),
            )
            .child(left_panel::left_panel(left, left_body))
            .child(centre)
            .map(|row| {
                if !open {
                    // Collapsed, none of the panel's content is built or laid out.
                    return row.child(right_panel::strip(cx.listener(|this, _, window, cx| {
                        this.toggle_by_hand(true, window, cx)
                    })));
                }
                row.child(right_panel::right_panel(
                    right,
                    if self.show_uncommitted {
                        self.uncommitted.clone().into_any_element()
                    } else if self.show_stash {
                        self.stash_panel.clone().into_any_element()
                    } else {
                        self.details.clone().into_any_element()
                    },
                    cx.listener(|this, _, window, cx| this.toggle_by_hand(false, window, cx)),
                ))
                .child(panels::handle(
                    "right-panel-resize",
                    PanelHandle::Right,
                    Edge::Right(right),
                ))
            })
            .child(panels::handle(
                "left-panel-resize",
                PanelHandle::Left,
                Edge::Left(left),
            ));

        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenRepository, _window, cx| this.choose_folder(cx)))
            .on_action(
                cx.listener(|this, _: &CloseRepository, _window, cx| this.close_repository(cx)),
            )
            .when(self.can_refresh(), |root| {
                root.on_action(cx.listener(|this, _: &Refresh, _window, cx| {
                    this.refresh_now(RefreshReason::Manual, cx)
                }))
            })
            .bg(theme::background())
            .text_color(theme::text())
            .text_size(px(13.))
            .child(tab_bar::tab_bar(
                self.tab_title.clone(),
                self.repository.is_some(),
                cx.listener(|_, _, window, cx| {
                    window.dispatch_action(Box::new(OpenRepository), cx)
                }),
                cx.listener(|_, _, window, cx| {
                    window.dispatch_action(Box::new(CloseRepository), cx)
                }),
            ))
            .child(toolbar::toolbar(
                if self.repository.is_some() {
                    self.tab_title.clone()
                } else {
                    SharedString::new_static(NO_REPOSITORY)
                },
                self.branch.clone(),
                self.can_refresh().then(|| {
                    cx.listener(|_, _, window, cx| window.dispatch_action(Box::new(Refresh), cx))
                }),
            ))
            .child(main_row)
            .child(status_bar::status_bar(
                self.repository_label.clone(),
                self.branch.clone(),
                self.status.clone(),
                self.note()
                    .filter(|note| !matches!(note, Note::Incomplete))
                    .map(Note::shared),
                self.note()
                    .filter(|note| matches!(note, Note::Incomplete))
                    .map(|_| {
                        status_bar::incomplete_note(
                            messages::HISTORY_INCOMPLETE,
                            cx.listener(|this, _, _window, cx| this.show_error_page(cx)),
                        )
                    }),
            ))
    }
}

/// How the main window is opened: titled with the product name, in the native title bar.
pub fn main_window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(PRODUCT_NAME.into()),
            ..Default::default()
        }),
        // The default panels and the centre's minimum width (960 px) fit with room to spare.
        window_min_size: Some(size(px(1000.), px(600.))),
        ..Default::default()
    }
}

/// Opens the main window showing `start`.
///
/// GPUI opens a window in a foreground task of its own: the window exists, and has drawn once,
/// when the returned task has run. Dropping the task before then cancels the open. The task fails
/// only when the platform cannot make a window or the application is quitting.
pub fn open_main_window(start: StartState, cx: &mut App) -> Task<Result<WindowHandle<MainView>>> {
    cx.open_window(main_window_options(cx), |_window, cx| {
        cx.new(|cx| MainView::new(start, cx))
    })
}

/// Runs `opened` with the main window when its open has finished: call it from the build closure
/// given to `App::open_window`, as its last step.
///
/// The open runs in a foreground task of its own, inside one update that is the outermost one, so
/// an effect deferred here runs when that update ends: after the window has drawn once and been
/// stored, in the same turn of the main thread's queue, before any task the open started. Awaiting
/// the open's task instead would run `opened` one turn later, as a separate entry in that queue,
/// where a frame can come first (GPUI rules S9). Effects queued after this one in the same update
/// (the window's appearance callback, effects of the first draw) run after `opened`.
pub(crate) fn when_opened(
    window: &Window,
    cx: &mut App,
    opened: impl FnOnce(WindowHandle<MainView>, &mut App) + 'static,
) {
    let handle = window
        .window_handle()
        .downcast::<MainView>()
        .expect("the main window's root view is a MainView");
    cx.defer(move |cx| opened(handle, cx));
}

/// Runs `callback` once, when the platform has drawn and presented the next frame of `window`.
///
/// Call it after the window has opened: the draw inside the open has no `present()`. It makes
/// the window draw once more, so the next frame renders the view and `render` can ask GPUI to run
/// the callback at the end of that frame. GPUI's frame callback draws and presents inside one
/// update, and effects deferred during it run when that update ends, after `present()` returned
/// (on macOS: the Metal command buffer is committed, the frame is not yet on the glass).
pub fn on_first_frame_presented(
    window: WindowHandle<MainView>,
    cx: &mut App,
    callback: impl FnOnce(&mut App) + 'static,
) {
    window
        .update(cx, |view, _window, cx| {
            view.on_frame.push(Box::new(callback));
            // The open has already drawn once, without presenting. Without this, the
            // platform's next frame would only present that old draw, and `render` would run in a
            // later frame (about 40 ms later on the maintainer's Mac). With it, the first presented
            // frame is the one that runs the callback.
            cx.notify();
        })
        .expect("the window is open");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_folder_on_the_command_line_starts_at_the_welcome_screen() {
        assert_eq!(StartState::from_command_line(None), StartState::Welcome);
    }

    #[test]
    fn a_relative_folder_is_made_absolute_against_the_current_directory() {
        let StartState::Repository(path) =
            StartState::from_command_line(Some(PathBuf::from("some").join("folder")))
        else {
            panic!("expected a repository");
        };
        assert!(path.is_absolute(), "{path:?}");
        assert!(path.ends_with(Path::new("some").join("folder")));
        assert!(path.starts_with(std::env::current_dir().unwrap()));
    }

    #[test]
    fn a_dot_becomes_a_folder_that_has_a_name() {
        let StartState::Repository(path) = StartState::from_command_line(Some(".".into())) else {
            panic!("expected a repository");
        };
        assert!(path.is_absolute());
        assert!(path.file_name().is_some(), "{path:?}");
    }

    #[test]
    fn an_absolute_folder_is_kept_as_it_is() {
        let absolute = std::env::current_dir().unwrap().join("repo");
        assert_eq!(
            StartState::from_command_line(Some(absolute.clone())),
            StartState::Repository(absolute)
        );
    }
}
