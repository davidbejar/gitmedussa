//! The gitMedussa application: window setup and views. The binary in `main.rs` only calls [`run`].

mod about;
mod bench;
mod cli;
mod diff;
mod finder;
mod graph;
pub mod history;
mod logo;
mod main_window;
mod overlay;
mod page;
mod refresh;
mod session;
mod shell;
mod theme;
pub mod title_bar;
pub mod version;

/// The window context of the interface tests, shared with `tests/`.
#[cfg(test)]
#[path = "../tests/common/visual.rs"]
mod visual;

use cli::Command;
use gitmedussa_core::settings::SettingsStore;
use gitmedussa_core::LoadOptions;
use gpui::{px, App, AppContext as _, Pixels, QuitMode, Size, WindowBounds, WindowOptions};
use std::cell::Cell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

pub use about::{AboutCard, REPOSITORY_URL};
pub use diff::{
    bind_diff_keys, BinaryDiff, BinarySide, ChangeStatus, DiffBody, DiffChoices, DiffDocument,
    DiffEvent, DiffHeader, DiffMode, DiffSource, DiffView, Layout, MarkKind, Md5State, PaintedBody,
    PaintedKind, PaintedMark, PaintedRow, PaintedSticky, SharedChoices, Side, SubmoduleDiff,
    TextDiff, TooLargeDiff, UnchangedReason, BOTTOM_PAD, CACHES, CACHE_SLACK,
    FOREGROUND_BUILD_HUNKS, FOREGROUND_BUILD_LINES, HEADER_H, HUNK_GAP, LINE_H, MAX_LINE_BYTES,
    NO_NEWLINE_MARKER, TAB_WIDTH,
};
pub use finder::{
    bind_finder_keys, platform_keys, Entry, EntryIcon, EntryId, FinderEvent, FinderMode,
    FinderSource, FinderView, Group, OpenFinder, OpenFinderCommands, RealSource,
};
pub use graph::{
    bind_keys as bind_graph_keys, open_main_window_with_loader, open_main_window_with_options,
    open_main_window_with_peek, open_main_window_with_refresh, open_main_window_with_work_tree,
    open_main_window_with_worker, real_loader, real_peek, real_worker, Checked, CommitSummary,
    Comparison, DetailsPort, GraphEvent, GraphView, HeadPos, LoadStatus, OpenedHook, PaintedRows,
    ParentLink, PeekPort, PeekStart, PeekWanted, RefreshEvent, RowMark, Selection,
    SelectionChanged, Session, StartLoad, StartPeek, StartWorker, UncommittedPlace,
    UncommittedSummary, VisibilityChanged, STOPPED_RETRY_AFTER, UNWATCHED_CATCH_UP_QUIET,
};
pub use history::chunk::{Chunk as HistoryChunk, NewRow as HistoryRow};
pub use history::file_view::controls::BlameControls;
pub use history::file_view::index::Indexed as FileIndexed;
pub use history::file_view::points::{FilePoint, FileSink};
pub use history::file_view::source::{
    file_source_with_git, real_file_source, BlameJob, FileContent, FileMessage, FileSender,
    FileSource, Loaded as FileLoaded, StartFileView, TextJob, Wanted as FileWanted,
};
pub use history::file_view::view::{
    bind_file_view_keys, real_clock, BlameStatus, Clock as FileClock, FileView, FileViewEnv,
    PaintedGutter, PaintedLine, PaintedPin, Shown as FileShown, REFRESH_SETTLE, SELECTION_SETTLE,
};
pub use history::model::{Item as HistoryItem, Model as HistoryModel, Status as HistoryStatus};
pub use history::sides::{Side as HistorySide, Sides as HistorySides};
#[doc(hidden)]
pub use history::source_with_git_and_stall;
pub use history::{
    bind_history_keys, real_source, source_with_git, DiffWorker, HistoryEnv, HistoryEvent,
    HistoryPoint, HistorySelection, HistorySource, HistoryView, Message as HistoryMessage,
    PointSink, Sender as HistorySender, SidesJob, StartHistory, Stop as HistoryStop, ViewKind,
};
pub use main_window::{
    bind_main_keys, install_app_menus, main_window_options, on_first_frame_presented,
    open_main_window, refresh_keys, toggle_details_context, About, CloseTab, ClosedTab,
    FocusSearch, MainView, NextTab, OpenRepository, OpenRequested, PreviousTab, Quit, Refresh,
    SaveWriter, SelectTab, StartState, TabEvent, TabInfo, ToggleBranchesPanel, ToggleDetailsPanel,
    AUTOMATIC_REFRESH_OFF_NOTE, FOCUS_SEARCH_KEY, REFRESHING_NOTE, SAVE_PAUSE, STASH_UNPLACED_NOTE,
    TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY,
};
pub use overlay::menu::{MenuItem, MenuState};
pub use overlay::menu_view::{bind_menu_keys, ContextMenu, MenuEvent};
pub use overlay::{bind_overlay_keys, keep_focus, Dismiss, Layer, Restore};
pub use page::{PageId, PanelChoices};
pub use refresh::{real_watch, RefreshReason, StartWatch, WatchPort, WatchSink};
pub use session::Remembered;
pub use shell::branch_visibility::{BranchCommand, BranchMenuRequested, RowMenuRequested};
pub use shell::commit_details::{
    format as details_format,
    model::{Counts, Files, Part, Shown},
    text::{counts_text, files_heading, CountsText, HeaderText},
    CommitDetailsPanel, DetailsChoices, FileHistoryRequested, FileLayout, FileSelected,
    PanelPressed, ParentSelected,
};
pub use shell::divider;
pub use shell::git_prompt::{
    GitSilence, KEEP_WAITING, NOT_ANSWERING, REFRESH_STOPPED_NOTE, STOP as STOP_WAITING,
};
pub use shell::left_panel::icons::Icon;
pub use shell::left_panel::{
    bind_filter_keys, FilterInput, PanelBackend, PanelEvent, PanelView, RealBackend,
    TrackingOutcome, TrackingSink,
};
pub use shell::left_panel::{HIDE_BRANCHES, SHOW_BRANCHES, STRIP_LABEL as BRANCHES_STRIP_LABEL};
pub use shell::messages::COMMIT_GRAPH_HINT_MIN_COMMITS;
pub use shell::panels::tooltip_with_key;
pub use shell::panels::STRIP_W as RIGHT_STRIP_W;
pub use shell::right_panel::{HEADER_END, HIDE_DETAILS, SHOW_DETAILS, STRIP_LABEL};
pub use shell::stash_details::{
    model::{Entry as StashEntry, Listing as StashListing, Part as StashPart},
    StashFileChosen, StashPanel, StashPressed,
};
pub use shell::tab_bar::{TAB_MAX_W, TAB_MIN_W};
pub use shell::text_input::{
    bind_text_input_keys, StepperLook, TextInput, TextInputEvent, STEPPER_W,
};
pub use shell::uncommitted::{
    build_rows as build_uncommitted_rows, real_work_tree, FileChosen, FileFound, FolderState,
    List as UncommittedList, Mark as UncommittedMark, RealWorkTree, Row as UncommittedRow,
    Snapshot as UncommittedSnapshot, StartWorkTree, StatusApplied, StatusFailed, UncommittedPanel,
    UncommittedPressed, WorkFileHistoryRequested, WorkTreePort, LIST_LIMIT,
};

/// Runs the application for the command line `args` (without the program name) and returns the
/// process exit code. `t0` is taken by `main` as its first statement: the bench modes time from it.
///
/// - No arguments: opens the window at the welcome screen and runs until its last window is closed.
/// - One folder: the same, but the very first frame is already the repository frame (tab named
///   after the folder, the graph view in the centre, status "loading"). The folder is made
///   absolute first ([`StartState::from_command_line`]) and handed to [`launch`], which starts
///   the commit loader before GPUI starts; the first frame shows the rows that have arrived by
///   then.
/// - `--version`: prints the version and returns, without a window.
/// - `--bench ...`: the same window, measured; see [`cli`] and [`bench`]. The process ends when
///   the scenario is done. With `--repo <folder>` the window opens that folder exactly like a
///   folder on the command line (the load starts before GPUI does).
/// - Anything else: an error on stderr and exit code 2, without a window.
///
/// With `GITMEDUSSA_DEBUG` set, a line is printed to stderr when the first frame is presented.
///
/// Not covered by a test: GPUI's test platform has no real event loop, its `quit` does nothing,
/// and the quit mode cannot be read back. The branches are exercised by running the binary.
pub fn run(t0: Instant, args: impl IntoIterator<Item = OsString>) -> ExitCode {
    match cli::parse(args) {
        Ok(Command::Version) => {
            println!("{}", cli::version_line());
        }
        Ok(Command::Run { path }) => launch(path, None, t0),
        Ok(Command::Bench(args)) => launch(None, Some(args), t0),
        Err(error) => {
            eprintln!("gitmedussa: {error}\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn launch(command_line: Option<PathBuf>, bench: Option<cli::BenchArgs>, t0: Instant) {
    // The settings file is read once, here, before GPUI starts: one small file. A bench run reads
    // and writes none.
    let store = store_for_run(bench.is_some(), SettingsStore::open_default);
    let start = match (&bench, &store) {
        (Some(args), _) => args.start_state(),
        // The saved tabs, and the folder given on the command line (shown in addition).
        (None, Some(store)) => {
            let given = command_line.map(|path| std::path::absolute(&path).unwrap_or(path));
            StartState::Restored(Box::new(Remembered::new(
                store.settings(),
                given.as_deref(),
            )))
        }
        (None, None) => StartState::from_command_line(command_line),
    };
    // A folder given on the command line is loaded before GPUI starts, so that Git runs while the
    // window opens; the receiving end moves into the `run` closure, and the window's first frame
    // already shows what has arrived (GPUI rules S7 and S8).
    let first_load = start.first_path().map(|path| {
        let mut session = Session::start(path, LoadOptions::default());
        // The watcher starts when the load has opened the repository, before the history.
        session.watch_with(real_watch());
        session
    });
    let is_bench = bench.is_some();
    // GPUI's default keeps a macOS application alive with no windows. The first window is the whole
    // application for now, so closing it quits on both systems.
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            bind_graph_keys(cx);
            bind_diff_keys(cx);
            bind_history_keys(cx);
            bind_file_view_keys(cx);
            bind_filter_keys(cx);
            bind_main_keys(cx);
            install_app_menus(cx);
            // A bench run pins the window and lifts the frame-rate cap of an inactive one; a normal
            // run opens the window exactly as before. GPUI opens it in a task of its own, on the
            // next turn of the main thread's queue; the wiring runs inside that open, right after
            // the window's first draw (GPUI rules S9).
            let content = Rc::new(Cell::new(None));
            let wanted = Rc::clone(&content);
            let open = open_main_window_with_options(
                start,
                first_load,
                real_loader(),
                |options, cx| {
                    if is_bench {
                        bench::pin_window(options, cx);
                    }
                    content.set(add_title_bar(options));
                },
                move |window, cx| {
                    if let Some(size) = wanted.get() {
                        keep_content_size(window, size, cx);
                    }
                    wire(window, bench, t0, store, cx)
                },
                cx,
            );
            // Holding the task keeps the open from being cancelled. A window that cannot be opened
            // ends the process, as it always did: there is nothing to show.
            cx.spawn(async move |_| {
                open.await.expect("the main window can be opened");
            })
            .detach();
        });
}

/// The height of the native title bar on macOS 26 and later, in points. Where the real one differs
/// (an older macOS, Windows), [`keep_content_size`] corrects the window after it has opened.
const TITLE_BAR_HEIGHT: f32 = 32.;

/// Makes the window higher by the title bar, and gives the size its content is to have. GPUI takes
/// the size in the options as the one of the window's frame; the application's sizes are those of
/// the content. The top left corner stays where it is. `None` when the options name no size.
fn add_title_bar(options: &mut WindowOptions) -> Option<Size<Pixels>> {
    let Some(WindowBounds::Windowed(bounds)) = &mut options.window_bounds else {
        return None;
    };
    let content = bounds.size;
    bounds.size.height += px(TITLE_BAR_HEIGHT);
    Some(content)
}

/// Resizes the window when its content did not come out at `content`: the system's title bar or
/// borders are not those [`add_title_bar`] made room for. Not covered by a test (window size): the
/// test platform's windows have no frame.
fn keep_content_size(window: gpui::WindowHandle<MainView>, content: Size<Pixels>, cx: &mut App) {
    let _ = window.update(cx, |_, window, _| {
        if window.viewport_size() != content {
            window.resize(content);
        }
    });
}

/// The settings store of this run: none in a bench mode (nothing is read and nothing is ever
/// written there, whatever `GITMEDUSSA_SETTINGS_DIR` says), else what `open` makes.
fn store_for_run(bench: bool, open: impl FnOnce() -> SettingsStore) -> Option<SettingsStore> {
    (!bench).then(open)
}

/// What the application connects to its window, in this order, once the window has drawn its
/// first frame: inside the open's own task, before any task the open started has run.
fn wire(
    window: gpui::WindowHandle<MainView>,
    bench: Option<cli::BenchArgs>,
    t0: Instant,
    store: Option<SettingsStore>,
    cx: &mut App,
) {
    if std::env::var_os("GITMEDUSSA_DEBUG").is_some() {
        on_first_frame_presented(window, cx, |_| {
            eprintln!("gitmedussa: first frame presented")
        });
    }
    watch_git_silence(window, cx);
    if let Some(store) = store {
        let _ = window.update(cx, |main, window, cx| {
            main.attach_settings(store, window, cx)
        });
    }
    if let Some(args) = bench {
        bench::start(args, t0, window, cx);
    }
    if let Some(value) = std::env::var_os(diff::DEMO_VARIABLE) {
        show_diff_demo(window, &value.to_string_lossy(), cx);
    }
    cx.activate(true);
}

/// Sends what the Git watchdog says (a silent run, a stopped refresh) to the window. The
/// watchdog speaks from its own thread, so the events cross a channel and are applied on the
/// foreground. Not covered by a test (program entry); the window's side is, in
/// `tests/git_silence_prompt.rs`, and the watchdog's in the core.
fn watch_git_silence(window: gpui::WindowHandle<MainView>, cx: &mut App) {
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    gitmedussa_core::set_silence_listener(move |event| {
        let _ = sender.unbounded_send(event);
    });
    let _ = window.update(cx, |main, _, cx| main.watch_git_silence(receiver, cx));
}

/// The developer's entry to the diff view (see [`diff::DEMO_VARIABLE`] and the docs of
/// `diff::DiffView`): puts a synthetic document in the centre of the window. It needs a
/// repository folder on the command line, because the welcome screen is drawn over a diff. Not
/// covered by a test (program entry); the documents it uses are, in `diff::demo`.
fn show_diff_demo(window: gpui::WindowHandle<MainView>, value: &str, cx: &mut App) {
    let name = diff::demo_name(value);
    let Some(document) = diff::demo_document(name) else {
        eprintln!(
            "gitmedussa: {}: no demo called `{name}` (one of: {})",
            diff::DEMO_VARIABLE,
            diff::DEMOS.join(", ")
        );
        return;
    };
    window
        .update(cx, |main, window, cx| {
            let choices = main.diff_choices();
            let view = cx.new(|cx| DiffView::new(choices, cx));
            view.update(cx, |view, cx| view.set_document(document, cx));
            main.set_diff(view, window, cx);
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bench_run_never_opens_the_settings() {
        let store = store_for_run(true, || panic!("a bench run must not read the settings"));
        assert!(store.is_none());
    }

    #[test]
    fn the_window_is_made_higher_by_the_title_bar_and_the_content_keeps_its_size() {
        use gpui::{point, size, Bounds};
        let (origin, asked) = (point(px(10.), px(20.)), size(px(1280.), px(800.)));
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, asked))),
            ..Default::default()
        };
        assert_eq!(add_title_bar(&mut options), Some(asked));
        let Some(WindowBounds::Windowed(frame)) = options.window_bounds else {
            panic!("still a windowed window");
        };
        assert_eq!(frame.origin, origin);
        assert_eq!(frame.size, size(px(1280.), px(800. + TITLE_BAR_HEIGHT)));
    }

    #[test]
    fn options_without_a_size_are_left_alone() {
        let mut options = WindowOptions::default();
        assert_eq!(add_title_bar(&mut options), None);
        assert!(options.window_bounds.is_none());
    }

    #[test]
    fn a_normal_run_opens_them() {
        let store = store_for_run(false, || SettingsStore::open(None));
        assert!(store.is_some());
    }
}
