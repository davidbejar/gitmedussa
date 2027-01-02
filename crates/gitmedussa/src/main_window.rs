//! The main window.

mod about_slot;
pub(crate) mod file_list_keys;
mod file_menu_slot;
mod finder_slot;
mod hidden_dialog_slot;
mod history_entry;
mod history_file_view;
mod history_search;
mod history_slot;
mod history_uncommitted;
mod session;

use crate::diff::{DiffEvent, DiffView, SharedChoices};
use crate::finder::{FinderMode, OpenFinder, OpenFinderCommands, bind_finder_keys};
use crate::graph::{GraphView, RepositoryScope, SharedColumns, Starters, is_wide};
use crate::overlay::bind_overlay_keys;
use crate::overlay::menu_view::bind_menu_keys;
use crate::page::{NO_BRANCH, PageId, PagePanels, PanelChoices, RepositoryPage};
use crate::refresh::RefreshReason;
use crate::session::{Recents, Remembered};
use crate::shell::collapse::Collapse;
use crate::shell::commit_details::CommitDetailsPanel;
use crate::shell::divider::{self, Divider, Settled, Side, Sizes};
use crate::shell::git_prompt::GitSilence;
use crate::shell::left_panel::{PanelBackend, PanelView, SharedFolds};
use crate::shell::search_box::SearchBox;
use crate::shell::stash_details::StashPanel;
use crate::shell::status_note::NoteKind;
use crate::shell::text_input::{StepperLook, TextInput};
use crate::shell::uncommitted::UncommittedPanel;
use crate::shell::{
    git_prompt, left_panel, messages, notices, panels, right_panel, status_bar, status_note,
    tab_bar, toolbar, welcome,
};
use crate::theme;
use futures::StreamExt as _;
use gitmedussa_core::settings::LayoutSettings;
use gitmedussa_core::{Error, PRODUCT_NAME, SilenceAnswer, SilenceEvent};
use gpui::PathPromptOptions;
use gpui::{
    AnyView, App, Bounds, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable,
    KeyBinding, Menu, MenuItem, Pixels, Result, ScrollHandle, SharedString, Size, Task,
    TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions, actions, div, point,
    prelude::*, px, size,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

mod tabs;
use crate::shell::file_list::HandOver;
pub(crate) use file_menu_slot::connect_file_menus;
pub use session::{SAVE_PAUSE, SaveWriter};
pub use tabs::{ClosedTab, TabEvent, TabInfo};

actions!(
    main_window,
    [
        /// File > Open Repository: choose a folder with the system picker and open it in a new
        /// tab of this window (or switch to the tab that has it).
        OpenRepository,
        /// File > Close Tab: close the tab shown; with no tab left, the welcome screen shows.
        CloseTab,
        /// Show the tab after the one shown (the first after the last).
        NextTab,
        /// Show the tab before the one shown (the last before the first).
        PreviousTab,
        /// View > Refresh: read the open repository again now. Without a repository nothing
        /// handles it, so the menu item is disabled.
        Refresh,
        /// Show or hide the left panel (branches, remotes, stashes, tags): Cmd+B on macOS, Ctrl+B
        /// elsewhere.
        ToggleBranchesPanel,
        /// Show or hide the right panel (commit details): Cmd+Alt+B on macOS, Ctrl+Alt+B
        /// elsewhere.
        ToggleDetailsPanel,
        /// Edit > Search Commits: put the caret in the toolbar's "Search commits" box. Without a
        /// repository shown nothing handles it, so the menu item is disabled.
        FocusSearch,
        /// gitMedussa > About gitMedussa: show the About dialog.
        About,
        /// Quit the application.
        Quit
    ]
);

/// Show tab number `n` of the window, counted from 0: Cmd+1 to Cmd+9 on macOS, Ctrl+1 to Ctrl+9
/// elsewhere select tabs 1 to 9. A data action, so it has no JSON form.
#[derive(Clone, Debug, PartialEq, Eq, gpui::Action)]
#[action(namespace = main_window, no_json)]
pub struct SelectTab(pub usize);

/// The keys of the manual Refresh: Cmd+R on macOS; Ctrl+R and F5 elsewhere (decided 2026-12-06).
pub fn refresh_keys(macos: bool) -> &'static [&'static str] {
    if macos { &["cmd-r"] } else { &["ctrl-r", "f5"] }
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
pub(crate) const OPEN_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-o"
} else {
    "ctrl-o"
};

/// The keys that select tab 1 to 9, as KeyBinding::new wants them: literals.
const SELECT_TAB_KEYS: [&str; 9] = if cfg!(target_os = "macos") {
    [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
    ]
} else {
    [
        "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9",
    ]
};

/// The key that closes the tab shown: Cmd+W on macOS, Ctrl+W elsewhere. Nothing else is bound
/// to it (GPUI binds no key to closing the window).
pub(crate) const CLOSE_TAB_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-w"
} else {
    "ctrl-w"
};

/// The key that shows the tab after the one shown.
pub(crate) const NEXT_TAB_KEY: &str = "ctrl-tab";

/// The key that shows the tab before the one shown.
pub(crate) const PREVIOUS_TAB_KEY: &str = "ctrl-shift-tab";

/// The key that quits, bound on macOS only (Windows has no key for it).
pub(crate) const QUIT_KEY: &str = "cmd-q";

/// The key that puts the caret in "Search commits": Cmd+F on macOS, Ctrl+F elsewhere.
pub const FOCUS_SEARCH_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};

/// The key that shows or hides the left panel: Cmd+B on macOS, Ctrl+B elsewhere.
pub const TOGGLE_BRANCHES_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-b"
} else {
    "ctrl-b"
};

/// The key that shows or hides the right panel: Cmd+Alt+B on macOS, Ctrl+Alt+B elsewhere.
pub const TOGGLE_DETAILS_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-alt-b"
} else {
    "ctrl-alt-b"
};

/// The key context the right panel's key is bound in. On Windows Ctrl+Alt is also how AltGr
/// arrives, and on some keyboards (Czech, Slovak) AltGr+B types a character: a text box keeps the
/// key there. On macOS Cmd+Alt+B types nothing, so it works everywhere.
///
/// The predicate is true only when a context is on the stack that has no `TextInput` in it: with
/// nothing focused (an empty stack) it is false, as GPUI evaluates it.
pub const fn toggle_details_context(mac: bool) -> Option<&'static str> {
    if mac { None } else { Some("!TextInput") }
}

/// Binds the keys of the main window. Call once at start-up (and in tests), before
/// [`install_app_menus`], which shows the keys next to the menu items.
pub fn bind_main_keys(cx: &mut App) {
    bind_overlay_keys(cx);
    bind_menu_keys(cx);
    bind_finder_keys(cx);
    cx.bind_keys([
        KeyBinding::new(OPEN_KEY, OpenRepository, None),
        KeyBinding::new(CLOSE_TAB_KEY, CloseTab, None),
        KeyBinding::new(NEXT_TAB_KEY, NextTab, None),
        KeyBinding::new(PREVIOUS_TAB_KEY, PreviousTab, None),
    ]);
    cx.bind_keys(
        SELECT_TAB_KEYS
            .iter()
            .enumerate()
            .map(|(n, key)| KeyBinding::new(key, SelectTab(n), None)),
    );
    cx.bind_keys([
        KeyBinding::new(TOGGLE_BRANCHES_KEY, ToggleBranchesPanel, None),
        KeyBinding::new(
            TOGGLE_DETAILS_KEY,
            ToggleDetailsPanel,
            toggle_details_context(cfg!(target_os = "macos")),
        ),
    ]);
    cx.bind_keys([KeyBinding::new(FOCUS_SEARCH_KEY, FocusSearch, None)]);
    cx.bind_keys(
        refresh_keys(cfg!(target_os = "macos"))
            .iter()
            .map(|key| KeyBinding::new(key, Refresh, None)),
    );
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new(QUIT_KEY, Quit, None)]);
    }
}

/// Sets the application menu bar: the application menu (About, Quit), File (Open Repository,
/// Close Tab) and View (Refresh, Next Tab, Previous Tab), and handles Quit. On macOS this is the
/// native menu bar.
/// On Windows GPUI keeps the menus but draws no native menu bar, so there the shortcuts, the "+"
/// button on the tab and the Refresh button of the toolbar do the work of the menu items.
pub fn install_app_menus(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus([
        Menu::new(PRODUCT_NAME).items([
            MenuItem::action(format!("About {PRODUCT_NAME}"), About),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {PRODUCT_NAME}"), Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("Open Repository\u{2026}", OpenRepository),
            MenuItem::action("Close Tab", CloseTab),
        ]),
        Menu::new("View").items([
            MenuItem::action("Refresh", Refresh),
            MenuItem::action("Search Commits", FocusSearch),
            MenuItem::separator(),
            MenuItem::action("Toggle Branches Panel", ToggleBranchesPanel),
            MenuItem::action("Toggle Details Panel", ToggleDetailsPanel),
            MenuItem::separator(),
            MenuItem::action("Next Tab", NextTab),
            MenuItem::action("Previous Tab", PreviousTab),
        ]),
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
#[derive(Clone, Debug, PartialEq)]
pub enum StartState {
    /// No repository: the welcome screen.
    Welcome,
    /// A repository folder, given on the command line: the first frame is already the repository
    /// frame, in the loading state.
    Repository(PathBuf),
    /// What the last run left (and the folder given on the command line, if any): the saved
    /// tabs, of which only the active one is started, the view choices and the folds. The
    /// application starts with this; with no saved tab it is the welcome screen.
    Restored(Box<Remembered>),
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

    /// The folder of the tab that is shown first: the one whose history is loaded before the
    /// window opens.
    pub fn first_path(&self) -> Option<&Path> {
        match self {
            StartState::Welcome => None,
            StartState::Repository(path) => Some(path),
            StartState::Restored(restore) => restore.first_path(),
        }
    }
}

/// Emitted by [`MainView`] when the user chose a folder to open (with the folder picker): the
/// folder, and the page made for it, which whoever starts the load starts (and no other page).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRequested(pub PathBuf, pub PageId);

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
    /// The open repositories, one page each, in tab order (see [`RepositoryPage`]); empty shows
    /// the welcome screen. Closing a tab drops its page.
    pages: Vec<RepositoryPage>,
    /// The page shown: one of `pages`, or `None` when there are none.
    active: Option<PageId>,
    /// Where the tab bar is scrolled (a bar with more tabs than fit scrolls sideways); selecting
    /// a tab scrolls it into view.
    tab_scroll: ScrollHandle,
    /// The page shown takes the keys at the next frame: its diff or its graph, else the root.
    refocus_page: bool,
    /// Whether the search box had the keyboard in the last frame (see `history_search`).
    search_focused: bool,
    /// A page that became the one shown without a window at hand and was never started: the
    /// next frame starts it (a closed tab's neighbour that was only restored).
    pending_start: Option<PageId>,
    /// The status bar text about the commits on the welcome screen.
    welcome_status: SharedString,
    /// The diff view choices of the window (layout, word diff, ignore whitespace, whole file):
    /// owned here, not by the repository, so they outlive every diff view and every repository.
    /// They are saved in the settings file (see `session`).
    diff_choices: SharedChoices,
    /// The number of the next page made.
    next_page: u64,
    /// How the pages' loads are started; `None` until the loader is wired in.
    starters: Option<Rc<Starters>>,
    /// The column widths the user chose in the graph: one choice for the window, shared by the
    /// graph views of its pages.
    columns: SharedColumns,
    /// The wanted sizes of the dividers and the collapsed flags, one set for all tabs; the two
    /// panels' edges use them. Saved when it says so (see `session`).
    sizes: Entity<Sizes>,
    /// Whether the right panel is open or collapsed to the strip; its wanted width is kept in
    /// `sizes` while it is collapsed.
    collapse: Collapse,
    /// A folder picker is open: another click does not open a second one.
    picker_open: bool,
    /// Keeps the window's actions (open, close) reachable when nothing inside has the focus, as on
    /// the welcome screen: the root element tracks it.
    focus: FocusHandle,
    /// The root takes the focus at the next frame (at start on the welcome screen, and after a
    /// repository goes away with the view that had it).
    refocus: bool,
    /// What the user chose in the panels (Path or Tree) that outlives a repository: each page's
    /// panels start with it, and it is read back from a page that goes away. The panels
    /// themselves are the page's (see [`PagePanels`]).
    choices: PanelChoices,
    /// What the user folded in the left panel, per repository folder: shared by the left panels
    /// of all pages, so it outlives each of them.
    folds: SharedFolds,
    /// The left panel's Git work, when the window was given a stand-in (tests): every page's
    /// left panel gets it.
    panel_backend: Option<Arc<dyn PanelBackend>>,
    /// What the watchdog said about Git not answering: the question and the status bar note.
    silence: GitSilence,
    /// How an answer to the question reaches the watchdog.
    answer: SilenceAnswerFn,
    /// The finder: its source, and the finder itself while it is open.
    finder: finder_slot::FinderSlot,
    /// The right-click menu on a file row, while one is open.
    file_menu: file_menu_slot::FileMenuSlot,
    /// How the file history screen's runs are made, and the benchmark's sink for its points.
    history: history_slot::HistorySlot,
    /// The About dialog, while it is open.
    about: about_slot::AboutSlot,
    hidden_dialog: hidden_dialog_slot::HiddenDialogSlot,
    /// The toolbar's "Search commits" box; the search itself is the page's graph view's.
    search: SearchBox,
    /// The recent repositories (see [`MainView::recent_repositories`]); kept with or without a
    /// settings store.
    recents: Recents,
    /// The settings store and what writes it, once [`MainView::attach_settings`] gave one.
    link: Option<session::Link>,
    /// The sentence of the settings notice (a settings file that could not be read), while it is
    /// shown. It belongs to the window, not to a page, so the welcome screen shows it too.
    settings_notice: Option<SharedString>,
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
        let refocus = match &start {
            StartState::Welcome => true,
            StartState::Repository(_) => false,
            StartState::Restored(restored) => restored.tabs.tabs().is_empty(),
        };
        let recents = match &start {
            StartState::Restored(restored) => Recents::from_saved(&restored.tabs),
            _ => Recents::default(),
        };
        let sizes = cx.new(|_| Sizes::new(LayoutSettings::default()));
        let mut view = MainView {
            on_frame: Vec::new(),
            pages: Vec::new(),
            active: None,
            tab_scroll: ScrollHandle::new(),
            refocus_page: false,
            search_focused: false,
            pending_start: None,
            welcome_status: status_bar::status_text(false, 0, false).into(),
            diff_choices: SharedChoices::new(),
            next_page: 0,
            starters: None,
            columns: SharedColumns::default(),
            sizes: sizes.clone(),
            collapse: Collapse::default(),
            picker_open: false,
            focus: cx.focus_handle(),
            refocus,
            choices: PanelChoices::default(),
            folds: SharedFolds::default(),
            panel_backend: None,
            silence: GitSilence::default(),
            answer: Rc::new(gitmedussa_core::answer_silence),
            finder: finder_slot::FinderSlot::new(),
            file_menu: file_menu_slot::FileMenuSlot::new(),
            history: history_slot::HistorySlot::new(),
            about: about_slot::AboutSlot::default(),
            hidden_dialog: hidden_dialog_slot::HiddenDialogSlot::default(),
            search: SearchBox::new(cx),
            recents,
            link: None,
            settings_notice: None,
        };
        match start {
            StartState::Welcome => {}
            StartState::Repository(path) => {
                view.add_page(path, cx);
            }
            StartState::Restored(restored) => view.restore(&restored, cx),
        }
        view.seed_recents();
        // The recents follow the tab events of the window itself; the tabs made above were
        // seeded, so nobody needs to have heard them.
        cx.subscribe(&cx.entity(), |this, _, event: &TabEvent, cx| {
            this.tab_event(event, cx)
        })
        .detach();
        // A size that is final (a drag ended, a reset) is saved; one that changes redraws.
        cx.subscribe(&sizes, |this, _, _: &Settled, cx| this.request_save(cx))
            .detach();
        cx.observe(&sizes, |_, _, cx| cx.notify()).detach();
        view
    }

    /// A page for `path`, in the loading state, with panels made from the window's choices. It
    /// is not in the list, and nothing runs for it.
    fn make_page(&mut self, path: PathBuf, cx: &mut Context<Self>) -> RepositoryPage {
        let id = PageId(self.next_page);
        self.next_page += 1;
        let panels = PagePanels::new(
            &path,
            self.choices,
            &self.folds,
            self.panel_backend.clone(),
            cx,
        );
        RepositoryPage::new(id, path, panels)
    }

    /// Draws the graph of page `id` as the one-column graph while a diff is shown beside it, and
    /// as the full graph otherwise. Call after every change of the page's diff.
    fn sync_narrow(&self, id: PageId, cx: &mut Context<Self>) {
        let Some(page) = self.page(id) else {
            return;
        };
        let narrow = page.diff.is_some();
        if let Some(graph) = &page.graph {
            graph.update(cx, |graph, cx| graph.set_narrow(narrow, cx));
        }
    }

    /// The page shown, if a repository is open.
    pub fn active_page(&self) -> Option<PageId> {
        self.active
    }

    /// The page shown.
    fn shown(&self) -> Option<&RepositoryPage> {
        self.page(self.active?)
    }

    /// The page shown, to change it.
    fn shown_mut(&mut self) -> Option<&mut RepositoryPage> {
        let id = self.active?;
        self.page_mut(id)
    }

    /// Whether page `id` is the one shown.
    pub(crate) fn is_active(&self, id: PageId) -> bool {
        self.active_page() == Some(id)
    }

    /// Page `id`, if the window still has it.
    pub(crate) fn page(&self, id: PageId) -> Option<&RepositoryPage> {
        self.pages.iter().find(|page| page.id() == id)
    }

    /// Page `id`, to change it, if the window still has it.
    pub(crate) fn page_mut(&mut self, id: PageId) -> Option<&mut RepositoryPage> {
        self.pages.iter_mut().find(|page| page.id() == id)
    }

    /// What runs for page `id`'s repository, once its load was started.
    pub(crate) fn scope(&self, id: PageId) -> Option<&RepositoryScope> {
        self.page(id)?.scope.as_ref()
    }

    /// What runs for page `id`'s repository, to change it.
    pub(crate) fn scope_mut(&mut self, id: PageId) -> Option<&mut RepositoryScope> {
        self.page_mut(id)?.scope.as_mut()
    }

    /// What runs for the repository shown.
    fn active_scope(&self) -> Option<&RepositoryScope> {
        self.shown()?.scope.as_ref()
    }

    /// How the pages' loads, workers and watchers are started, once the loader is wired in.
    pub(crate) fn starters(&self) -> Option<Rc<Starters>> {
        self.starters.clone()
    }

    pub(crate) fn set_starters(&mut self, starters: Starters) {
        self.starters = Some(Rc::new(starters));
    }

    /// The column widths of the window, shared by the graph views of its pages.
    pub(crate) fn columns(&self) -> SharedColumns {
        self.columns.clone()
    }

    /// The folder of the open repository, if any.
    pub fn repository_path(&self) -> Option<&Path> {
        self.shown().map(RepositoryPage::path)
    }

    /// The title of the tab: the folder name, or "Welcome" with no repository.
    pub fn tab_title(&self) -> &str {
        self.shown().map_or(WELCOME_TITLE, |page| page.tab_title())
    }

    /// The repository folder as the status bar shows it, or "No repository".
    pub fn repository_label(&self) -> &str {
        self.shown().map_or(NO_REPOSITORY, |page| page.label())
    }

    /// The text the status bar shows about the commits: "Loading commits…", "N commits loaded…"
    /// while loading, "N commits loaded" when the load is finished or stopped by an error, and
    /// "No repository open" on the welcome screen.
    pub fn status_text(&self) -> &str {
        self.shown()
            .map_or(&self.welcome_status, |page| page.status())
    }

    /// What the toolbar and the status bar say the repository is on: a branch name, "HEAD
    /// detached at" and a short id, or "No branch" while that is not known.
    pub fn branch_text(&self) -> &str {
        self.shown().map_or(NO_BRANCH, |page| &page.branch)
    }

    /// Sets the branch text (`None` for "No branch"). Cheap to call after every drain: it redraws
    /// only when the text changes. Opening another repository forgets it.
    pub fn set_branch(&mut self, branch: Option<&str>, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.set_branch(branch, cx);
        }
    }

    /// The error shown in place of the centre content, if any.
    pub fn error(&self) -> Option<&Error> {
        self.shown().and_then(|page| page.error.as_ref())
    }

    /// How many commits the status bar says are loaded.
    pub fn commits_loaded(&self) -> usize {
        self.shown().map_or(0, |page| page.commits_loaded)
    }

    /// Whether the load is finished.
    pub fn load_finished(&self) -> bool {
        self.shown().is_some_and(|page| page.load_finished)
    }

    /// The sentence of the settings notice while it is shown, `None` when there is none or it was
    /// dismissed. It is shown above the centre, with or without a repository.
    pub fn settings_notice(&self) -> Option<&str> {
        self.settings_notice.as_deref()
    }

    /// Closes the settings notice. It does not come back in this run.
    pub fn dismiss_settings_notice(&mut self, cx: &mut Context<Self>) {
        if self.settings_notice.take().is_some() {
            cx.notify();
        }
    }

    /// Whether the commit-graph hint is shown.
    pub fn commit_graph_hint_visible(&self) -> bool {
        self.shown().is_some_and(|page| page.hint_visible)
    }

    /// The width of the left panel as the user set it (the default until a drag). It is drawn
    /// narrower when the window is too small for it and the centre's minimum.
    pub fn left_panel_width(&self, cx: &App) -> Pixels {
        px(self.sizes.read(cx).wanted(&panels::LEFT_PANEL))
    }

    /// The width of the right panel as the user set it; see [`MainView::left_panel_width`].
    pub fn right_panel_width(&self, cx: &App) -> Pixels {
        px(self.sizes.read(cx).wanted(&panels::RIGHT_PANEL))
    }

    /// Whether the left panel is open; collapsed, only the strip at the left edge is drawn. One
    /// state for all tabs, saved in the settings file.
    pub fn left_panel_open(&self, cx: &App) -> bool {
        !self.sizes.read(cx).collapsed(Side::Left)
    }

    /// Opens (`true`) or collapses the left panel, as a click on the strip or on the control in
    /// the panel's header does. The panel's content is not drawn while it is collapsed, and what
    /// it holds (the filter text, the scroll position, the folds) is kept.
    pub fn set_left_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if open && !self.left_panel_open(cx) {
            // Refs that came while the panel was away are read now, not after its first frame.
            if let Some(page) = self.shown() {
                page.panels
                    .left
                    .update(cx, |panel, cx| panel.read_refs_now(cx));
            }
        }
        // The change is saved (one write after the pause) and redraws the window.
        self.sizes
            .update(cx, |sizes, cx| sizes.set_collapsed(Side::Left, !open, cx));
    }

    /// With the left panel collapsed, the keyboard is not left on the filter box that is no
    /// longer drawn: it goes to the graph (or the diff, or the history), as after a click on the
    /// right panel's strip. Anything else that had it keeps it.
    fn leave_the_collapsed_left_panel(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown() else {
            return;
        };
        let filter = page.panels.left.read(cx).input().focus_handle(cx);
        if filter.is_focused(window) {
            let focus = self.page_focus(cx);
            window.focus(&focus, cx);
        }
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
        let focus = self.page_focus(cx);
        window.focus(&focus, cx);
    }

    /// Where the keys belong with the page shown: its diff when one is drawn, else its graph,
    /// else (an error page, a page not started, the welcome screen) the window.
    fn page_focus(&self, cx: &App) -> FocusHandle {
        let drawn = self
            .shown()
            .is_some_and(|page| page.error_page().is_none() && page.centre.is_some());
        let diff = self.shown().and_then(|page| page.diff.as_ref());
        let graph = self.shown().and_then(|page| page.graph.as_ref());
        if let Some((history, _)) = self.shown().and_then(|page| page.history.as_ref())
            && drawn
        {
            return history.focus_handle(cx);
        }
        match (diff, graph) {
            (Some((diff, _)), _) if drawn => diff.focus_handle(cx),
            (None, Some(graph)) if drawn => graph.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }

    /// Redraws the window for a change of page `id`, if `id` is the page shown: a page in the
    /// background shows nothing, so what it changes costs no frame.
    pub(crate) fn notify_page(&self, id: PageId, cx: &mut Context<Self>) {
        if self.is_active(id) {
            cx.notify();
        }
    }

    /// The graph view of the open repository, once its load was started by the loader that is
    /// wired in (see [`open_main_window_with_loader`](crate::open_main_window_with_loader)). Each
    /// repository the window opens has a graph view of its own; the column widths are the
    /// window's.
    pub fn graph(&self) -> Option<Entity<GraphView>> {
        self.shown()?.graph.clone()
    }

    /// The toolbar's "Search commits" box. It shows the query of the page shown; to set the query
    /// from code use [`GraphView::set_search_query`] on [`MainView::graph`].
    pub fn search_input(&self) -> Entity<TextInput> {
        self.search.input()
    }

    /// How the two arrows in the search box looked in the last frame; `None` when the box showed
    /// none (no match to step to).
    pub fn search_steppers_look(&self, cx: &App) -> Option<StepperLook> {
        self.search.input().read(cx).steppers_look()
    }

    /// The count the toolbar showed beside the search box in the last frame, as written (the
    /// short form in a narrow window); `None` when it showed none.
    pub fn search_count_shown(&self) -> Option<SharedString> {
        self.search.count_shown()
    }

    /// The panels of page `id`, if the window still has it.
    pub(crate) fn panels(&self, id: PageId) -> Option<PagePanels> {
        Some(self.page(id)?.panels.clone())
    }

    /// The commit details panel of the open repository.
    pub fn details(&self) -> Option<Entity<CommitDetailsPanel>> {
        Some(self.shown()?.panels.details.clone())
    }

    /// The uncommitted-changes panel of the open repository.
    pub fn uncommitted(&self) -> Option<Entity<UncommittedPanel>> {
        Some(self.shown()?.panels.uncommitted.clone())
    }

    /// The stash details panel of the open repository.
    pub fn stash_panel(&self) -> Option<Entity<StashPanel>> {
        Some(self.shown()?.panels.stash.clone())
    }

    /// Whether the right panel shows the stash details panel.
    pub fn stash_shown(&self) -> bool {
        self.shown().is_some_and(|page| page.show_stash)
    }

    /// Whether the right panel shows the uncommitted-changes panel.
    pub fn uncommitted_shown(&self) -> bool {
        self.shown().is_some_and(|page| page.show_uncommitted)
    }

    /// The left panel of the open repository.
    pub fn left_panel(&self) -> Option<Entity<PanelView>> {
        Some(self.shown()?.panels.left.clone())
    }

    /// Replaces the Git work of the left panel, for the repository open and every repository
    /// opened after (tests put a stand-in here).
    pub fn set_panel_backend(&mut self, backend: Arc<dyn PanelBackend>, cx: &mut Context<Self>) {
        if let Some(page) = &self.shown() {
            let backend = Arc::clone(&backend);
            page.panels
                .left
                .update(cx, |panel, _| panel.set_backend(backend));
        }
        self.panel_backend = Some(backend);
    }

    /// Whether a view is in the centre slot.
    pub fn has_centre(&self) -> bool {
        self.shown().is_some_and(|page| page.centre.is_some())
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
        if let Some(id) = self.active_page() {
            crate::graph::refresh_now(self, id, reason, cx);
        }
    }

    /// True when the open repository is not watched (its watcher could not start, or was lost
    /// and could not start again): changes on disk show only after a manual refresh or when the
    /// window comes back.
    pub fn automatic_refresh_off(&self) -> bool {
        self.active_scope()
            .is_some_and(|scope| scope.automatic_refresh_off())
    }

    /// Takes the status bar note away. The refresh calls it when it starts again.
    pub fn clear_status_note(&mut self, cx: &mut Context<Self>) {
        match self.active_page() {
            Some(id) => self.clear_page_status_note(id, cx),
            None if self.silence.clear_note() => cx.notify(),
            None => {}
        }
    }

    /// Takes the status bar notes of page `id` away, and Git's silence note with them: the
    /// refresh of the page calls it when it starts again.
    pub(crate) fn clear_page_status_note(&mut self, id: PageId, cx: &mut Context<Self>) {
        let refresh = self
            .page_mut(id)
            .is_some_and(|page| page.refresh_note.take().is_some());
        // Git's silence note is the window's, and the page shown is the one it concerns.
        let silence = self.is_active(id) && self.silence.clear_note();
        if silence || (refresh && self.is_active(id)) {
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
            NoteKind::RefreshStopped => self
                .shown()
                .and_then(|page| page.refresh_note.as_ref())
                .map(Note::Kept),
            NoteKind::WatchOff => Some(Note::WatchOff),
            NoteKind::StashUnplaced => Some(Note::StashUnplaced),
            NoteKind::Refreshing => Some(Note::Refreshing),
        }
    }

    /// The notes that apply now. A new note adds its line here and its variant to [`NoteKind`].
    fn applying_notes(&self) -> impl Iterator<Item = NoteKind> + '_ {
        let page = self.shown();
        [
            self.partial_graph_shown()
                .then_some(NoteKind::HistoryIncomplete),
            self.silence.note().map(|_| NoteKind::GitSilent),
            page.and_then(|page| page.refresh_note.as_ref())
                .map(|_| NoteKind::RefreshStopped),
            (self.watch_is_missing() && !self.catching_up_after_lost_watch())
                .then_some(NoteKind::WatchOff),
            self.catching_up_after_lost_watch()
                .then_some(NoteKind::Refreshing),
            self.unplaced_stash().map(|_| NoteKind::StashUnplaced),
        ]
        .into_iter()
        .flatten()
    }

    /// True when the open repository's first load has ended and no watcher runs: the note that
    /// automatic refresh is off is due. Before the first load has ended no watcher has been
    /// tried yet. Not while the error page shows: the page is the whole message then.
    fn watch_is_missing(&self) -> bool {
        self.shown().is_some_and(|page| page.error_page().is_none())
            && self
                .active_scope()
                .is_some_and(|scope| scope.watch_is_missing())
    }

    /// True when the catch-up refresh after a lost watch runs. Not while the error page shows:
    /// the page is the whole message then. The note stays until that refresh ends, also when
    /// the watch is back before (the end of the refresh redraws the window).
    fn catching_up_after_lost_watch(&self) -> bool {
        self.shown().is_some_and(|page| page.error_page().is_none())
            && self
                .active_scope()
                .is_some_and(|scope| scope.catching_up_after_lost_watch())
    }

    /// True when a Refresh can run: a repository is open and its refresh is wired. Without one
    /// the Refresh action has no handler, which greys the menu item.
    fn can_refresh(&self) -> bool {
        self.active_scope().is_some_and(|scope| scope.can_refresh())
    }

    /// The stash the unplaced note of the page shown is about, if the note applies.
    fn unplaced_stash(&self) -> Option<gitmedussa_core::ObjectId> {
        self.shown().and_then(|page| page.unplaced_stash)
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
        if let Some(id) = self.active_page() {
            self.show_page_error(id, error, cx);
        }
    }

    /// [`MainView::show_error`] for page `id`.
    pub(crate) fn show_page_error(&mut self, id: PageId, error: Error, cx: &mut Context<Self>) {
        let active = self.is_active(id);
        let Some(page) = self.page_mut(id) else {
            return;
        };
        page.error = Some(error);
        // The graph view, which may have held the focus, is not drawn while the page shows.
        let refocus = active && !page.partial_shown;
        page.rebuild_status();
        self.refocus |= refocus;
        self.notify_page(id, cx);
    }

    /// Whether the partial graph is shown in place of the error page ("Show the rows loaded").
    pub fn partial_graph_shown(&self) -> bool {
        self.shown().is_some_and(|page| page.partial_shown)
    }

    /// The note the partial graph carries while it is shown.
    pub fn incomplete_note(&self) -> Option<&'static str> {
        self.shown().and_then(RepositoryPage::incomplete_note)
    }

    /// Whether the error page offers "Show the rows loaded" (see
    /// [`RepositoryPage::can_show_rows`]).
    fn can_show_rows(&self) -> bool {
        self.shown().is_some_and(RepositoryPage::can_show_rows)
    }

    /// Shows the rows that arrived before the error, with the incomplete note, and gives the
    /// graph the keyboard. Does nothing unless the page offers the button.
    fn show_rows_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown_mut().filter(|page| page.can_show_rows()) else {
            return;
        };
        page.partial_shown = true;
        if let Some(graph) = &page.graph {
            window.focus(&graph.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Goes back from the partial graph to the error page. The rows are not dropped. The click
    /// that asked for it has put the keys on the window already.
    fn show_error_page(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut().filter(|page| page.partial_shown) {
            page.partial_shown = false;
            cx.notify();
        }
    }

    /// Loads the repository of the tab shown again, in the same tab.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active {
            self.reload_page(id, cx);
        }
    }

    /// Removes the error: the centre content shows again.
    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.clear_error(cx);
        }
    }

    /// Sets the number of commits the status bar says are loaded. Cheap to call for every batch:
    /// it redraws only when the number changes.
    pub fn set_commits_loaded(&mut self, count: usize, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.set_commits_loaded(count, cx);
        }
    }

    /// Sets whether the load is finished (the status bar then drops its "loading" wording).
    pub fn set_load_finished(&mut self, finished: bool, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.set_load_finished(finished, cx);
        }
    }

    /// Shows or hides the commit-graph hint (the caller decides: no commit-graph file and a large
    /// history). The user can close it too; after that it stays hidden
    /// (a later `true` does nothing) until another repository is opened.
    pub fn set_commit_graph_hint_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.set_commit_graph_hint_visible(visible, cx);
        }
    }

    /// Puts page `id` in the background, as its tab is when another tab is selected: its
    /// watcher goes on, and the refreshes it would start are held (a refresh already running
    /// ends). Only the refresh schedule changes: selecting a tab ([`MainView::select_page`])
    /// does the rest.
    pub fn deactivate_page(&mut self, id: PageId, cx: &mut Context<Self>) {
        // A tooltip of the graph does not wait there until the tab is shown again.
        if let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) {
            graph.update(cx, |graph, cx| graph.hide_tooltip(cx));
        }
        crate::graph::page_shown(self, id, false, cx);
    }

    /// Brings page `id` back from the background: it refreshes once if its watcher heard
    /// something meanwhile (or a refresh fell due), and else not at all.
    pub fn activate_page(&mut self, id: PageId, cx: &mut Context<Self>) {
        crate::graph::page_shown(self, id, true, cx);
    }

    /// Starts page `id`: its graph view is made and its history load, details worker, work
    /// tree's port and watcher start (the watcher once the load has opened the repository). Does
    /// nothing for a page started already or gone, or in a window without a loader.
    pub fn start_page(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
        crate::graph::start_page(self, id, None, window, cx);
    }

    /// The repository of the page shown: the top of its work tree once the load has found it,
    /// else the folder that was opened. What "the same repository" means when a folder is opened
    /// again (see [`MainView::page_for_folder`]).
    pub fn repository_identity(&self) -> Option<&Path> {
        self.shown().map(RepositoryPage::identity)
    }

    /// The page whose repository holds `folder`: the folder is its identity (see
    /// [`MainView::repository_identity`]) or the folder that was opened, or inside one of them,
    /// compared by path components, with no Git run and nothing read from the disk. Opening such
    /// a folder switches to that page.
    pub fn page_for_folder(&self, folder: &Path) -> Option<PageId> {
        self.pages
            .iter()
            .find(|page| page.holds(folder))
            .map(RepositoryPage::id)
    }

    /// Closes the tab shown (see [`MainView::close_tab`]): the next tab is shown, or the welcome
    /// screen when there is none. Does nothing on the welcome screen.
    pub fn close_repository(&mut self, cx: &mut Context<Self>) {
        self.close_active_tab(cx);
    }

    /// Goes back to the welcome screen: every tab is closed and everything that ran for them
    /// stops.
    pub fn show_welcome(&mut self, cx: &mut Context<Self>) {
        self.close_all_tabs(cx);
    }

    /// Puts `view` in the centre slot (the graph view). It is drawn at the size of the slot, and
    /// hidden while the error page is shown and on the welcome screen (it shows once there is a
    /// repository and no error). [`MainView::open_repository`] empties the slot: set the
    /// view of the new load again after it.
    pub fn set_centre(&mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) {
        if let Some(page) = self.shown_mut() {
            page.centre = Some(view.into());
            cx.notify();
        }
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
        if let Some(id) = self.active_page() {
            self.show_page_diff(id, view, window, cx);
        }
    }

    /// [`MainView::set_diff`] for page `id`. The view takes the keyboard only when the page is
    /// the one shown.
    pub(crate) fn show_page_diff(
        &mut self,
        id: PageId,
        view: Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A diff that is asked for takes the centre from the history.
        self.close_page_history(id, window, cx);
        let subscription = cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &DiffEvent, window, cx| {
                match event {
                    DiffEvent::CloseRequested => this.clear_page_diff(id, window, cx),
                    DiffEvent::HistoryRequested => this.open_history_from_diff(id, window, cx),
                    // A choice of the diff view: the settings file keeps it.
                    DiffEvent::ModeChanged(_)
                    | DiffEvent::WordDiffChanged(_)
                    | DiffEvent::IgnoreWhitespaceChanged(_)
                    | DiffEvent::WholeFileChanged(_) => this.request_save(cx),
                    _ => {}
                }
            },
        );
        let active = self.is_active(id);
        let Some(page) = self.page_mut(id) else {
            return;
        };
        if active {
            window.focus(&view.focus_handle(cx), cx);
        }
        page.diff = Some((view, subscription));
        self.sync_narrow(id, cx);
        self.notify_page(id, cx);
    }

    /// Hides the diff and gives the keyboard back to the graph (or to the window).
    pub fn clear_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active_page() {
            self.clear_page_diff(id, window, cx);
        }
    }

    /// [`MainView::clear_diff`] for page `id`. The keyboard moves only when the page is the one
    /// shown and the diff had the keyboard.
    pub(crate) fn clear_page_diff(
        &mut self,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.is_active(id);
        let Some(page) = self.page_mut(id) else {
            return;
        };
        let Some((view, _subscription)) = page.diff.take() else {
            return;
        };
        // The keyboard goes back to the graph only when the diff had it: a step through the
        // search matches closes the diff from the search box, which keeps the keyboard.
        let had_keyboard = view.focus_handle(cx).contains_focused(window, cx);
        let panels = page.panels.clone();
        if let Some(scope) = page.scope.as_mut() {
            scope.diff_closed(cx, &panels.uncommitted);
        }
        let graph = page.graph.clone();
        panels
            .stash
            .update(cx, |panel, cx| panel.clear_selection(cx));
        self.sync_narrow(id, cx);
        if active && had_keyboard {
            match &graph {
                Some(graph) => window.focus(&graph.focus_handle(cx), cx),
                None => window.focus(&self.focus, cx),
            }
        }
        self.notify_page(id, cx);
    }

    /// The diff view shown in the centre, if any.
    pub fn diff_view(&self) -> Option<Entity<DiffView>> {
        self.shown()?.diff_view()
    }

    /// Takes one file reply of the details worker, as the window's reply task does: a reply to
    /// the request of the file shown becomes its document, anything else is dropped. Public so
    /// that a measurement can time exactly the UI thread's part of a reply.
    pub fn take_file_event(&mut self, event: gitmedussa_core::FileEvent, cx: &mut Context<Self>) {
        if let Some(id) = self.active_page() {
            crate::graph::file_diff::apply_file_event(self, id, event, cx);
        }
    }

    /// Whether a diff is shown in the centre.
    pub fn has_diff(&self) -> bool {
        self.shown().is_some_and(|page| page.diff.is_some())
    }

    /// Empties the centre slot.
    pub fn clear_centre(&mut self, cx: &mut Context<Self>) {
        if self
            .shown_mut()
            .and_then(|page| page.centre.take())
            .is_some()
        {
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
            starting_directory: None,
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
}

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
        let left_open = self.left_panel_open(cx);
        let total = f32::from(window.viewport_size().width);
        let left_wanted = self.sizes.read(cx).wanted(&panels::LEFT_PANEL);
        let right_wanted = self.sizes.read(cx).wanted(&panels::RIGHT_PANEL);
        let (left, right) = panels::drawn_widths(left_wanted, right_wanted, left_open, open, total);
        // The centre the open panel leaves: the graph chooses its layout from it, and so does the
        // toolbar's count (the short form wherever the graph is in its compact layout).
        let layout = panels::open_centre(left_wanted, right_wanted, total);
        if let Some(graph) = self.shown().and_then(|page| page.graph.as_ref()) {
            // The graph shares out the centre at the width it gets in this frame, not the one it
            // measured in the last: opening or closing the panel draws one frame, not two. Its
            // layout follows the centre the open panel leaves, so collapsing switches no layout.
            graph.read(cx).expect_width(total - left - right, layout);
        }
        // The file history takes the whole centre: it shares its row out at the width it gets in
        // this frame (package 5 of fix round 0.5.1; the same hand-over as the graph's).
        if let Some((history, _)) = self.shown().and_then(|page| page.history.as_ref()) {
            history.read(cx).expect_width(total - left - right);
        }
        // What the left panel's divider needs: how wide the panel is drawn, and what it may take.
        let left_shown = left;
        // The room is what the right side takes as the user set it, not as a short row shows it,
        // as it always was: a drag of the left panel never squeezes the right one.
        let left_room = divider::model::room(
            total,
            panels::CENTRE_MIN,
            panels::right_edge(open, right_wanted),
        );
        // The right panel's divider: how wide the panel is drawn, and what it may take (the left
        // panel as the user set it, as the left panel's room reads the right one).
        let (right_shown, right_room) = (
            right,
            divider::model::room(
                total,
                panels::CENTRE_MIN,
                panels::left_edge(left_open, left_wanted),
            ),
        );
        let (left, right) = (px(left), px(right));
        if !left_open {
            self.leave_the_collapsed_left_panel(window, cx);
        }
        if std::mem::take(&mut self.refocus) {
            window.focus(&self.focus, cx);
        }
        if std::mem::take(&mut self.refocus_page) {
            let focus = self.page_focus(cx);
            window.focus(&focus, cx);
        }
        self.close_history_when_search_gets_focus(window, cx);
        if let Some(id) = self.pending_start.take() {
            // A tab that became the one shown without a window at hand loads now.
            cx.defer_in(window, move |this, window, cx| {
                this.start_page(id, window, cx)
            });
        }
        for callback in self.on_frame.drain(..) {
            cx.defer(callback);
        }

        let show_rows = self.can_show_rows().then(|| {
            Box::new(cx.listener(|this, _, window, cx| this.show_rows_loaded(window, cx)))
                as Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>
        });
        // The graph the search box works on: the page's, while its graph is what is shown.
        let searched = self
            .shown()
            .filter(|page| page.error_page().is_none())
            .and_then(|page| page.graph.clone());
        let search = self
            .search
            .frame(searched.as_ref(), !is_wide(layout), window, cx);
        let current = self.shown();
        let page = current.and_then(RepositoryPage::error_page);
        let content = if let Some(error) = page {
            notices::error_view(
                error,
                cx.listener(|this, _, _window, cx| this.retry(cx)),
                show_rows,
                cx.listener(|this, _, _window, cx| this.choose_folder(cx)),
            )
            .into_any_element()
        } else if current.is_none() {
            welcome::welcome(cx.listener(|this, _, _window, cx| this.choose_folder(cx)))
                .into_any_element()
        } else if let Some((history, _)) = current.and_then(|page| page.history.as_ref()) {
            // The file history takes the whole centre, over the graph and over a diff that is open.
            history.clone().into_any_element()
        } else if let Some((diff, _)) = current.and_then(|page| page.diff.as_ref()) {
            match current.and_then(|page| page.centre.as_ref()) {
                // The one-column graph beside the diff: a fixed strip, the diff takes the rest.
                // The graph has the width the user dragged its edge to (see `graph::view::narrow`).
                Some(graph) => div()
                    .flex()
                    .size_full()
                    .child(graph.clone())
                    .child(div().flex_1().min_w_0().h_full().child(diff.clone()))
                    .into_any_element(),
                None => diff.clone().into_any_element(),
            }
        } else if let Some(view) = current.and_then(|page| page.centre.as_ref()) {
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
            .children(self.settings_notice.clone().map(|text| {
                notices::settings_notice(
                    text,
                    cx.listener(|this, _, _window, cx| this.dismiss_settings_notice(cx)),
                )
            }))
            .when(current.is_some_and(|page| page.hint_visible), |column| {
                column.child(notices::commit_graph_hint(cx.listener(
                    |this, _, _window, cx| {
                        if let Some(page) = this.shown_mut() {
                            page.hint_dismissed = true;
                            page.hint_visible = false;
                            cx.notify();
                        }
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

        let main_row = div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .map(|row| {
                if !left_open {
                    // Collapsed, none of the panel's content is built or laid out.
                    return row.child(left_panel::strip(
                        cx.listener(|this, _, _window, cx| this.set_left_panel_open(true, cx)),
                    ));
                }
                // The live panel with a repository open; without one, and when it failed to
                // load, the empty panel as before.
                let left_body = match current {
                    Some(current) if page.is_none() => {
                        current.panels.left.clone().into_any_element()
                    }
                    _ => left_panel::placeholder().into_any_element(),
                };
                row.child(left_panel::left_panel(
                    left,
                    left_body,
                    cx.listener(|this, _, _window, cx| this.set_left_panel_open(false, cx)),
                ))
            })
            .child(centre)
            .map(|row| {
                if !open {
                    // Collapsed, none of the panel's content is built or laid out.
                    return row.child(right_panel::strip(
                        cx.listener(|this, _, window, cx| this.toggle_by_hand(true, window, cx)),
                    ));
                }
                // With no repository, what the details panel shows with nothing selected.
                row.child(right_panel::right_panel(
                    right,
                    match current {
                        Some(page) if page.show_uncommitted => {
                            page.panels.uncommitted.clone().into_any_element()
                        }
                        Some(page) if page.show_stash => {
                            page.panels.stash.clone().into_any_element()
                        }
                        Some(page) => page.panels.details.clone().into_any_element(),
                        None => right_panel::idle_content().into_any_element(),
                    },
                    cx.listener(|this, _, window, cx| this.toggle_by_hand(false, window, cx)),
                ))
                .child(
                    Divider::new(
                        "right-panel-resize",
                        &self.sizes,
                        panels::RIGHT_PANEL,
                        Side::Right,
                        right_shown,
                    )
                    .room(right_room),
                )
            })
            .when(left_open, |row| {
                row.child(
                    Divider::new(
                        "left-panel-resize",
                        &self.sizes,
                        panels::LEFT_PANEL,
                        Side::Left,
                        left_shown,
                    )
                    .room(left_room),
                )
            });

        // The tab bar reads the pages' own texts only: no entity of a page in the background is
        // read, so a change of its graph or its panels never redraws the window.
        let mut tabs = Vec::with_capacity(self.pages.len().max(1));
        for (index, page) in self.pages.iter().enumerate() {
            let id = page.id();
            tabs.push(tab_bar::tab(
                index,
                tab_bar::TabView {
                    title: page.tab_title().clone(),
                    path: page.label().clone(),
                    active: self.active == Some(id),
                },
                true,
                cx.listener(move |this, _, window, cx| {
                    this.select_page(id, window, cx);
                }),
                cx.listener(move |this, _, _window, cx| {
                    this.close_tab(id, cx);
                }),
            ));
        }
        if tabs.is_empty() {
            tabs.push(tab_bar::tab(
                0,
                tab_bar::TabView {
                    title: SharedString::new_static(WELCOME_TITLE),
                    path: SharedString::new_static(NO_REPOSITORY),
                    active: true,
                },
                false,
                |_, _, _| {},
                |_, _, _| {},
            ));
        }
        let branch = current.map_or(SharedString::new_static(NO_BRANCH), |page| {
            page.branch.clone()
        });
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            // A context of its own, so that a binding written "not in a text box" has a stack to
            // be false on: with nothing inside focused, the stack is this one and no other.
            .key_context("MainWindow")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenRepository, _window, cx| this.choose_folder(cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _window, cx| {
                this.close_active_tab(cx);
            }))
            .on_action(
                cx.listener(|this, _: &NextTab, window, cx| this.select_next_tab(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| {
                    this.select_previous_tab(window, cx)
                }),
            )
            .on_action(cx.listener(|this, tab: &SelectTab, window, cx| {
                this.select_tab_at(tab.0, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleBranchesPanel, _window, cx| {
                let open = this.left_panel_open(cx);
                this.set_left_panel_open(!open, cx);
            }))
            .on_action(
                cx.listener(|this, hand: &HandOver, window, cx| this.hand_over(hand.0, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleDetailsPanel, _window, cx| {
                let open = this.right_panel_open();
                this.set_right_panel_open(!open, cx);
            }))
            .when(searched.is_some(), |root| {
                root.on_action(
                    cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)),
                )
            })
            .when(self.can_refresh(), |root| {
                root.on_action(cx.listener(|this, _: &Refresh, _window, cx| {
                    this.refresh_now(RefreshReason::Manual, cx)
                }))
            })
            .bg(theme::background())
            .text_color(theme::text())
            .text_size(px(13.))
            .child(tab_bar::tab_bar(
                tabs,
                &self.tab_scroll,
                cx.listener(|_, _, window, cx| {
                    window.dispatch_action(Box::new(OpenRepository), cx)
                }),
            ))
            .child(toolbar::toolbar(
                current.map_or(SharedString::new_static(NO_REPOSITORY), |page| {
                    page.tab_title().clone()
                }),
                branch.clone(),
                self.can_refresh().then(|| {
                    cx.listener(|_, _, window, cx| window.dispatch_action(Box::new(Refresh), cx))
                }),
                search,
            ))
            .child(main_row)
            .child(status_bar::status_bar(
                current.map_or(SharedString::new_static(NO_REPOSITORY), |page| {
                    page.label().clone()
                }),
                branch,
                current.map_or(self.welcome_status.clone(), |page| page.status().clone()),
                self.note()
                    .filter(|note| !matches!(note, Note::Incomplete))
                    .map(Note::shared),
                current
                    .and_then(|page| page.graph.as_ref())
                    .and_then(|graph| {
                        crate::shell::branch_visibility::hidden_text(graph.read(cx).hidden_count())
                    })
                    .map(SharedString::from),
                self.note()
                    .filter(|note| matches!(note, Note::Incomplete))
                    .map(|_| {
                        status_bar::incomplete_note(
                            messages::HISTORY_INCOMPLETE,
                            cx.listener(|this, _, _window, cx| this.show_error_page(cx)),
                        )
                    }),
            ));
        // The finder is a sibling of the shell, not a child: an action is looked up from the
        // focused element upward, and the shell's own handlers (open, close, refresh) must not
        // be above the finder's query box.
        let finder = self.finder_layer(window, cx);
        let about = self.about_layer(window, cx);
        let hidden_dialog = self.hidden_dialog_layer(window, cx);
        let file_menu = self.file_menu_layer(window, cx);
        // A file list that is not drawn (the right panel is collapsed) cannot keep the keyboard:
        // the keys would be looked up at the root, where no key of the window works.
        self.leave_hidden_file_list(window, cx);
        // Nothing has the keyboard (what had it was dropped, a page closed): with no focused
        // element a key is looked up at the root of the tree only, where no handler of the window
        // is. The window takes the keyboard itself, so Cmd/Ctrl+P, O, R and F keep working.
        if finder.is_none()
            && about.is_none()
            && hidden_dialog.is_none()
            && file_menu.is_none()
            && window.focused(cx).is_none()
        {
            window.focus(&self.focus, cx);
        }
        div()
            .size_full()
            .relative()
            .on_action(cx.listener(|this, _: &OpenFinder, window, cx| {
                this.toggle_finder(FinderMode::Everything, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenFinderCommands, window, cx| {
                this.toggle_finder(FinderMode::Commands, window, cx)
            }))
            .on_action(cx.listener(|this, _: &About, window, cx| this.open_about(window, cx)))
            .child(shell)
            .children(finder)
            .children(about)
            .children(hidden_dialog)
            .children(file_menu)
    }
}

/// The size of the window's content when none is saved.
const DEFAULT_WIDTH: Pixels = px(1280.);
const DEFAULT_HEIGHT: Pixels = px(800.);

/// Opens `options` at the saved size of the content instead, centred; GPUI cuts it to the usable
/// area of the screen. Nothing changes without a saved size. `launch` makes room for the frame
/// and then fits the two with [`fit_to_screen`].
pub(crate) fn restore_window_size(
    options: &mut WindowOptions,
    saved: Option<(f32, f32)>,
    cx: &App,
) {
    let Some((width, height)) = saved else {
        return;
    };
    let content = size(px(width), px(height));
    options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(None, content, cx)));
}

/// Cuts the window of `options`, whose content is `content`, to the usable area of the primary
/// display (never below the minimum content), and moves it inside that area where it would reach
/// out. The bounds may be a frame around the content (see `window_frame::make_room`): what they
/// have over the content stays. Gives the content's size as it is now.
pub(crate) fn fit_to_screen(
    options: &mut WindowOptions,
    content: Size<Pixels>,
    cx: &App,
) -> Size<Pixels> {
    let (Some(WindowBounds::Windowed(bounds)), Some(display)) =
        (&mut options.window_bounds, cx.primary_display())
    else {
        return content;
    };
    let area = display.visible_bounds();
    let extra_width = bounds.size.width - content.width;
    let extra_height = bounds.size.height - content.height;
    let (width, height) = LayoutSettings::fit_window(
        (f32::from(content.width), f32::from(content.height)),
        (
            f32::from(area.size.width - extra_width),
            f32::from(area.size.height - extra_height),
        ),
    );
    let fitted = size(px(width), px(height));
    let frame = size(fitted.width + extra_width, fitted.height + extra_height);
    // The middle stays where it was, unless the window would then leave the usable area.
    let place = |start: Pixels, length: Pixels, area_start: Pixels, area_length: Pixels| {
        px(LayoutSettings::place_window(
            f32::from(start),
            f32::from(length),
            f32::from(area_start),
            f32::from(area_length),
        ))
    };
    *bounds = Bounds::new(
        point(
            place(
                bounds.origin.x + (bounds.size.width - frame.width) * 0.5,
                frame.width,
                area.origin.x,
                area.size.width,
            ),
            place(
                bounds.origin.y + (bounds.size.height - frame.height) * 0.5,
                frame.height,
                area.origin.y,
                area.size.height,
            ),
        ),
        frame,
    );
    fitted
}

/// How the main window is opened: titled with the product name, in the native title bar. The size
/// is the one of the content; `launch` makes room for the frame.
pub fn main_window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(DEFAULT_WIDTH, DEFAULT_HEIGHT), cx);
    let (min_width, min_height) = LayoutSettings::MIN_WINDOW;
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(PRODUCT_NAME.into()),
            ..Default::default()
        }),
        window_min_size: Some(size(px(min_width), px(min_height))),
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
/// (on macOS: the Metal command buffer is committed, the frame is not yet on the glass; when no
/// drawable is ready, after a wait of at most 2 ms and only when the window was idle, GPUI presents
/// that frame at a later tick of the display, and the callback has run before it).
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
