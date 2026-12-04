//! The gitMedussa application: window setup and views. The binary in `main.rs` only calls [`run`].

mod bench;
mod cli;
mod graph;
mod main_window;
mod shell;
mod theme;

use cli::Command;
use gpui::{App, QuitMode};
use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Instant;

pub use graph::{LoadStatus, Session};
pub use main_window::{
    main_window_options, on_first_frame_presented, open_main_window, MainView, OpenRequested,
    StartState,
};

/// Runs the application for the command line `args` (without the program name) and returns the
/// process exit code. `t0` is taken by `main` as its first statement: the bench modes time from it.
///
/// - No arguments: opens the window at the welcome screen and runs until its last window is closed.
/// - One folder: the same, but the very first frame is already the repository frame (tab named
///   after the folder, empty centre, status "loading"). The folder is made absolute first
///   ([`StartState::from_command_line`]) and handed to [`launch`] before GPUI starts.
/// - `--version`: prints the version and returns, without a window.
/// - `--bench ...`: the same window, measured; see [`cli`] and [`bench`]. The process ends when
///   the scenario is done.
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
        Ok(Command::Run { path }) => launch(StartState::from_command_line(path), None, t0),
        Ok(Command::Bench(args)) => launch(StartState::Welcome, Some(args), t0),
        Err(error) => {
            eprintln!("gitmedussa: {error}\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn launch(start: StartState, bench: Option<cli::BenchArgs>, t0: Instant) {
    // ---- SEAM FOR THE COMMIT LOADER (package 6) --------------------------------------------
    // `start` is known here, before `application().run(..)` and before any window exists. When it
    // is `StartState::Repository(path)`, start the loader here on its own `std::thread` and move
    // the receiving end of its channel into the `run` closure below (GPUI rules S7 and S8): the
    // first frame cannot wait for a task, so what the window constructor takes from the channel
    // without blocking is already in the first draw. Do not route the path through a view event.
    // ------------------------------------------------------------------------------------------
    // GPUI's default keeps a macOS application alive with no windows. The first window is the whole
    // application for now, so closing it quits on both systems.
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let window = open_main_window(start, cx);
            // SEAM FOR THE COMMIT LOADER (package 6), part two: a folder the user picks later
            // arrives as `OpenRequested` on the view (`cx.subscribe(&view, ..)`, keep the
            // subscription or `.detach()` it). Start the loader for that path the same way, and
            // report back through `MainView::set_commits_loaded`, `set_load_finished`,
            // `show_error` and `set_commit_graph_hint_visible`.
            if std::env::var_os("GITMEDUSSA_DEBUG").is_some() {
                on_first_frame_presented(window, cx, |_| {
                    eprintln!("gitmedussa: first frame presented")
                });
            }
            if let Some(args) = bench {
                bench::start(args, t0, window, cx);
            }
            cx.activate(true);
        });
}
