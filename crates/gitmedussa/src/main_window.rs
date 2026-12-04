//! The main window.

use crate::theme;
use gitmedussa_core::{Error, PRODUCT_NAME};
use gpui::{
    div, px, size, AnyView, App, AppContext, Bounds, Context, EventEmitter, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Styled, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions,
};
use std::path::{Path, PathBuf};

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

/// The window's root view.
pub struct MainView {
    /// Armed by [`on_first_frame_presented`]; each runs once, at the end of the next frame.
    on_frame: Vec<FrameCallback>,
}

impl EventEmitter<OpenRequested> for MainView {}

impl MainView {
    /// The folder of the open repository, if any.
    pub fn repository_path(&self) -> Option<&Path> {
        None
    }

    /// The title of the tab: the folder name, or "Welcome" with no repository.
    pub fn tab_title(&self) -> &str {
        ""
    }

    /// The text of the status bar about the commits.
    pub fn status_text(&self) -> &str {
        ""
    }

    /// The error shown instead of the centre content, if any.
    pub fn error(&self) -> Option<&Error> {
        None
    }

    /// How many commits the status bar says are loaded.
    pub fn commits_loaded(&self) -> usize {
        0
    }

    /// Whether the load is finished.
    pub fn load_finished(&self) -> bool {
        false
    }

    /// Whether the commit-graph hint is shown.
    pub fn commit_graph_hint_visible(&self) -> bool {
        false
    }

    /// The width of the left panel.
    pub fn left_panel_width(&self) -> Pixels {
        px(0.)
    }

    /// The width of the right panel.
    pub fn right_panel_width(&self) -> Pixels {
        px(0.)
    }

    /// Opens `path` as if the user had chosen it: switches to the repository frame in the
    /// loading state and emits [`OpenRequested`].
    pub fn open_repository(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let _ = (path, cx);
    }

    /// Removes the error, so the centre content shows again.
    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Shows `error` in place of the centre content.
    pub fn show_error(&mut self, error: Error, cx: &mut Context<Self>) {
        let _ = (error, cx);
    }

    /// Sets the number of commits the status bar says are loaded.
    pub fn set_commits_loaded(&mut self, count: usize, cx: &mut Context<Self>) {
        let _ = (count, cx);
    }

    /// Sets whether the load is finished.
    pub fn set_load_finished(&mut self, finished: bool, cx: &mut Context<Self>) {
        let _ = (finished, cx);
    }

    /// Shows or hides the commit-graph hint.
    pub fn set_commit_graph_hint_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        let _ = (visible, cx);
    }

    /// Goes back to the welcome screen.
    pub fn show_welcome(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Puts `view` in the centre slot.
    pub fn set_centre(&mut self, view: impl Into<AnyView>, cx: &mut Context<Self>) {
        let _ = (view.into(), cx);
    }

    /// Empties the centre slot.
    pub fn clear_centre(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Whether a view is in the centre slot.
    pub fn has_centre(&self) -> bool {
        false
    }
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for callback in self.on_frame.drain(..) {
            cx.defer(callback);
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::background())
            .text_color(theme::text())
            .text_size(px(32.))
            .child(
                div()
                    .debug_selector(|| "product-name".into())
                    .child(PRODUCT_NAME),
            )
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
        ..Default::default()
    }
}

/// Opens the main window showing `start`.
pub fn open_main_window(start: StartState, cx: &mut App) -> WindowHandle<MainView> {
    let _ = start;
    cx.open_window(main_window_options(cx), |_window, cx| {
        cx.new(|_| MainView {
            on_frame: Vec::new(),
        })
    })
    .expect("the main window can be opened")
}

/// Runs `callback` once, when the platform has drawn and presented the next frame of `window`.
///
/// Call it after `open_window` returned: the draw inside `open_window` has no `present()`. It makes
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
            // `open_window` has already drawn once, without presenting. Without this, the platform's
            // next frame would only present that old draw, and `render` would run in a later frame
            // (about 40 ms later on the maintainer's Mac). With it, the first presented frame is
            // the one that runs the callback.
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
