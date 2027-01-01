//! The documentation's picture rig: the real gitMedussa window, driven by lines on standard input.
//!
//! This is a developer tool, not part of the released application: it is an `examples/` program,
//! so `cargo build --release` of the application never builds it and no installer contains it. It
//! is the application's own library (`gitmedussa`) with the same window, the same loader, the same
//! workers and the same watcher as `main.rs`, started the way `gitmedussa::run` starts them, plus
//! a reader of commands (see `scenes.rs`) that does what a person would do with the mouse and the
//! keyboard: select a commit, open a diff, type into the finder. It sends events inside the
//! process only. It does not move the real pointer and needs no system permission.
//!
//!     GITMEDUSSA_SETTINGS_DIR=<empty or prepared folder> \
//!       screenshot-scenes [--size WIDTHxHEIGHT] [<repository folder>]
//!
//! `GITMEDUSSA_SETTINGS_DIR` is required: the program refuses to start without it, so it can never
//! read or write the settings of the person who runs it. Output on standard output, one line each:
//! `READY` when the window shows a loaded repository (or the welcome screen), then `OK ...` or
//! `ERR ...` for every command. Standard input closing ends the program.
//!
//! Under the standing exception of 2026-12-04 (code the test platform cannot observe), and only
//! this: `main` (the program entry, the settings guard, the window size and placement, the choice
//! of the start state), the standard-input reader thread, and `drive` (the wait for the first load
//! and the loop that prints `READY` and the answers). Everything with logic is in `scenes.rs` and
//! tested in `tests/screenshot_scenes.rs`: the argument parser (`parse_args`), what the window of
//! `--size` asks for (`ask_size`), the sorting of a line (`classify`) and every command (`parse`,
//! `apply`). Of the window, `main` keeps the centring of that size on the display and the call
//! that makes room for the system's frame (`gitmedussa::make_room`).

mod scenes;

use futures::StreamExt;
use futures::channel::mpsc;
use gitmedussa::{
    MainView, Remembered, Session, StartState, bind_diff_keys, bind_file_view_keys,
    bind_filter_keys, bind_graph_keys, bind_history_keys, bind_main_keys, install_app_menus,
    make_room, open_main_window_with_options, real_loader, real_watch,
};
use gitmedussa_core::LoadOptions;
use gitmedussa_core::settings::SettingsStore;
use gpui::{App, Bounds, QuitMode, WindowHandle, px, size};
use std::io::BufRead;
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let scenes::Args {
        folder,
        size: window_size,
    } = match scenes::parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("screenshot-scenes: {error}");
            return ExitCode::from(2);
        }
    };
    let isolated = std::env::var_os(gitmedussa_core::settings::OVERRIDE_VAR)
        .is_some_and(|value| !value.is_empty());
    if !isolated {
        eprintln!(
            "screenshot-scenes: set {} to a folder of its own first (it keeps this program away \
             from your real settings)",
            gitmedussa_core::settings::OVERRIDE_VAR
        );
        return ExitCode::from(2);
    }

    let store = SettingsStore::open_default();
    let given = folder.map(|path| std::path::absolute(&path).unwrap_or(path));
    let start = StartState::Restored(Box::new(Remembered::new(
        store.settings(),
        given.as_deref(),
    )));
    let first_load = start.first_path().map(|path| {
        let mut session = Session::start(path, LoadOptions::default());
        session.watch_with(real_watch());
        session
    });

    // Commands arrive from a thread of their own: reading standard input blocks.
    let (sender, receiver) = mpsc::unbounded::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if sender.unbounded_send(line).is_err() {
                break;
            }
        }
        let _ = sender.unbounded_send("quit".to_string());
    });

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
            // The window is opened as the application opens it: room for the system's frame is
            // made before it exists, so its content has the size asked for from the first draw.
            let open = open_main_window_with_options(
                start,
                first_load,
                real_loader(),
                move |options, cx| {
                    if let Some((width, height)) = window_size {
                        let wanted = size(px(width), px(height));
                        scenes::ask_size(options, Bounds::centered(None, wanted, cx));
                    }
                    make_room(options);
                },
                move |window, cx| {
                    let _ = window.update(cx, |main, window, cx| {
                        main.attach_settings(store, window, cx)
                    });
                    cx.activate(true);
                    drive(window, receiver, cx);
                },
                cx,
            );
            cx.spawn(async move |_| {
                open.await.expect("the main window can be opened");
            })
            .detach();
        });
    ExitCode::SUCCESS
}

/// Prints `READY` when the window is loaded, then answers each command.
fn drive(
    window: WindowHandle<MainView>,
    mut commands: mpsc::UnboundedReceiver<String>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        loop {
            let loaded = cx.update(|cx| {
                window
                    .update(cx, |main, _, _| {
                        main.repository_path().is_none()
                            || (main.load_finished() && main.commits_loaded() > 0)
                    })
                    .unwrap_or(true)
            });
            if loaded {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        }
        // One more moment for the first frames of the rows and the work tree check.
        cx.background_executor()
            .timer(Duration::from_millis(600))
            .await;
        println!("READY");
        while let Some(line) = commands.next().await {
            let command = match scenes::classify(&line) {
                scenes::Line::Blank => continue,
                scenes::Line::Bad(error) => {
                    println!("ERR {error}");
                    continue;
                }
                scenes::Line::Quit => {
                    println!("OK bye");
                    cx.update(|cx| cx.quit());
                    return;
                }
                scenes::Line::Run(command) => command,
            };
            let reply = scenes::apply_paced(&command, window, cx).await;
            match reply {
                Ok(text) => println!("OK {text}"),
                Err(text) => println!("ERR {text}"),
            }
        }
    })
    .detach();
}
