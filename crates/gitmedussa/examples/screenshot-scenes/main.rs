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
//! Not covered by a test (program entry, window size and placement: the standing exception of
//! 2026-12-04). The commands are, in `tests/screenshot_scenes.rs`.

mod scenes;

use futures::channel::mpsc;
use futures::StreamExt;
use gitmedussa::{
    bind_diff_keys, bind_file_view_keys, bind_filter_keys, bind_graph_keys, bind_history_keys,
    bind_main_keys, install_app_menus, open_main_window_with_options, real_loader, real_watch,
    MainView, Remembered, Session, StartState,
};
use gitmedussa_core::settings::SettingsStore;
use gitmedussa_core::LoadOptions;
use gpui::{point, px, size, App, Bounds, QuitMode, WindowBounds, WindowHandle};
use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let mut folder: Option<PathBuf> = None;
    let mut window_size: Option<(f32, f32)> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--size" {
            let value = args.next().unwrap_or_default();
            let parsed = value
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)));
            match parsed {
                Some(pair) => window_size = Some(pair),
                None => {
                    eprintln!("screenshot-scenes: --size needs WIDTHxHEIGHT, for example 1440x900");
                    return ExitCode::from(2);
                }
            }
        } else if folder.is_none() && !arg.starts_with("--") {
            folder = Some(PathBuf::from(arg));
        } else {
            eprintln!("screenshot-scenes: unknown argument `{arg}`");
            return ExitCode::from(2);
        }
    }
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
            let open = open_main_window_with_options(
                start,
                first_load,
                real_loader(),
                move |options, cx| {
                    if let Some((width, height)) = window_size {
                        let wanted = size(px(width), px(height));
                        let centred = Bounds::centered(None, wanted, cx);
                        // Whole points, so that no fractional position changes the layout.
                        let origin = point(
                            px(f32::from(centred.origin.x).round()),
                            px(f32::from(centred.origin.y).round()),
                        );
                        options.window_bounds =
                            Some(WindowBounds::Windowed(Bounds::new(origin, wanted)));
                        options.is_resizable = false;
                    }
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
            if line.trim().is_empty() {
                continue;
            }
            let command = match scenes::parse(&line) {
                Ok(command) => command,
                Err(error) => {
                    println!("ERR {error}");
                    continue;
                }
            };
            if command == scenes::Command::Quit {
                println!("OK bye");
                cx.update(|cx| cx.quit());
                return;
            }
            let reply = cx.update(|cx| scenes::apply(&command, window, cx));
            match reply {
                Ok(text) => println!("OK {text}"),
                Err(text) => println!("ERR {text}"),
            }
        }
    })
    .detach();
}
