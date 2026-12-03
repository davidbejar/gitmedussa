//! The gitMedussa application: window setup and views. The binary in `main.rs` only calls [`run`].

mod bench;
mod cli;
mod main_window;
mod theme;

use gpui::QuitMode;

pub use main_window::{main_window_options, on_first_frame_presented, open_main_window, MainView};

/// Runs the application until its last window is closed.
///
/// With `GITMEDUSSA_DEBUG` set, a line is printed to stderr when the first frame is drawn.
///
/// Not covered by a test: GPUI's test platform has no real event loop, its `quit` does nothing,
/// and the quit mode cannot be read back.
pub fn run() {
    // GPUI's default keeps a macOS application alive with no windows. The first window is the whole
    // application for now, so closing it quits on both systems.
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            let window = open_main_window(cx);
            if std::env::var_os("GITMEDUSSA_DEBUG").is_some() {
                on_first_frame_presented(window, cx, |_| {
                    eprintln!("gitmedussa: first frame presented")
                });
            }
            cx.activate(true);
        });
}
