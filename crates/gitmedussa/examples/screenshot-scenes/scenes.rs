//! The commands the screenshot example understands, and what each one does to the real window.
//!
//! This file is shared: the example (`main.rs` beside it) runs it in a real window, and
//! `tests/screenshot_scenes.rs` runs the same code on GPUI's test platform against a real
//! repository, so each command is checked without a screen. Everything here goes through the
//! application's public API, as a person's click or key would: no `src/` item was made public
//! for it. Nothing here is part of the released application.
//!
//! A command is one line: a word and its arguments, separated by spaces. The example reads one
//! command per line from its standard input and answers with one line, `OK ...` or `ERR ...`.
//!
//! | Command | What it does |
//! | --- | --- |
//! | `row N` | selects the commit at row N (0 is the newest row) as a click would |
//! | `commit HEX` | selects the commit with that full id |
//! | `wip` | selects the "Uncommitted changes" row |
//! | `file N` | clicks file N of the selected commit's changed-file list: its diff opens |
//! | `close-diff` | closes the diff |
//! | `search TEXT` / `search-clear` | sets or clears the commit search |
//! | `search-step [N]` | steps N times (1 if omitted) to the next match of the search, as the Enter key or the stepper does: with nothing selected the first step makes the first match current |
//! | `left on\|off`, `right on\|off` | shows or collapses the side panels |
//! | `tab N`, `open PATH` | shows tab N (from 0), or opens a folder as a tab |
//! | `scroll PIXELS`, `scroll-row N` | scrolls the graph by pixels, or puts row N at the top |
//! | `history START-HEX PATH [file] [blame]` | opens the file history of PATH from that commit |
//! | `close-history` | closes the file history |
//! | `finder`, `commands`, `about`, `escape` | opens the finder, the command palette or the About card, or presses Escape |
//! | `key KEYSTROKE` | presses a key combination, for example `cmd-p` or `down` |
//! | `type TEXT` | types text into whatever has the keyboard focus |
//! | `mouse down\|up\|move X Y [right] [held]` | sends a pointer event at window point (X, Y); `held` on a move says the left button is down (a drag) |
//! | `layout` | prints the window size, the scale and the panel widths |
//! | `measure` | prints where the repository's folder name starts in the status bar |
//! | `state` | prints what is loaded and shown: `diff`, `files` (-1 until the list arrives), `menu`, `finder`, `finder_repos` (rows of the finder's repositories group, which show folder paths), `about`, `blame` (off, waiting, running, done) |

use gitmedussa::{About, Files, MainView, OpenFinder, OpenFinderCommands, ViewKind};
use gitmedussa_core::ObjectId;
use gpui::AppContext as _;
use gpui::{
    point, px, App, Hsla, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, TextRun, WindowHandle,
};

/// One parsed command.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Row(u32),
    Commit(String),
    Wip,
    File(usize),
    CloseDiff,
    Search(String),
    SearchClear,
    SearchStep(u32),
    Left(bool),
    Right(bool),
    Tab(usize),
    Open(String),
    Scroll(f32),
    ScrollRow(u32),
    History {
        start: String,
        path: String,
        file_side: bool,
        blame: bool,
    },
    CloseHistory,
    Finder,
    Commands,
    About,
    Escape,
    Key(String),
    Type(String),
    Mouse {
        kind: PointerKind,
        x: f32,
        y: f32,
        right: bool,
        held: bool,
    },
    Layout,
    Measure,
    State,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Up,
    Move,
}

/// What the command line of the example says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Args {
    /// The repository folder, if one was given.
    pub folder: Option<std::path::PathBuf>,
    /// The window size in points, if `--size WIDTHxHEIGHT` was given.
    pub size: Option<(f32, f32)>,
}

/// Reads the arguments after the program name. The error is the sentence the example prints.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--size" {
            let value = args.next().unwrap_or_default();
            let parsed = value
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
                .filter(|(w, h)| *w > 0.0 && *h > 0.0);
            out.size = Some(parsed.ok_or("--size needs WIDTHxHEIGHT, for example 1440x900")?);
        } else if out.folder.is_none() && !arg.starts_with("--") {
            out.folder = Some(std::path::PathBuf::from(arg));
        } else {
            return Err(format!("unknown argument `{arg}`"));
        }
    }
    Ok(out)
}

/// What a line of standard input asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// An empty line: ignored.
    Blank,
    /// `quit`: answer `OK bye` and end.
    Quit,
    /// A line that is not a command: answer `ERR` and this sentence.
    Bad(String),
    /// A command to run on the window.
    Run(Command),
}

/// Sorts one line of standard input.
pub fn classify(line: &str) -> Line {
    if line.trim().is_empty() {
        return Line::Blank;
    }
    match parse(line) {
        Ok(Command::Quit) => Line::Quit,
        Ok(command) => Line::Run(command),
        Err(error) => Line::Bad(error),
    }
}

/// Reads one line. The error is the sentence the example prints after `ERR`.
pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (word, rest) = match line.split_once(' ') {
        Some((word, rest)) => (word, rest),
        None => (line, ""),
    };
    let number = |text: &str| -> Result<u32, String> {
        text.trim()
            .parse::<u32>()
            .map_err(|_| format!("`{text}` is not a whole number"))
    };
    let flag = |text: &str| -> Result<bool, String> {
        match text.trim() {
            "on" => Ok(true),
            "off" => Ok(false),
            other => Err(format!("`{other}`: say on or off")),
        }
    };
    Ok(match word {
        "row" => Command::Row(number(rest)?),
        "commit" if !rest.trim().is_empty() => Command::Commit(rest.trim().to_string()),
        "wip" => Command::Wip,
        "file" => Command::File(number(rest)? as usize),
        "close-diff" => Command::CloseDiff,
        "search" if !rest.is_empty() => Command::Search(rest.to_string()),
        "search-clear" => Command::SearchClear,
        "search-step" => match rest.trim() {
            "" => Command::SearchStep(1),
            count => match count.parse::<u32>() {
                Ok(n) if n >= 1 => Command::SearchStep(n),
                _ => {
                    return Err(format!(
                        "search-step needs a count of 1 or more, not `{count}`"
                    ))
                }
            },
        },
        "left" => Command::Left(flag(rest)?),
        "right" => Command::Right(flag(rest)?),
        "tab" => Command::Tab(number(rest)? as usize),
        "open" if !rest.is_empty() => Command::Open(rest.to_string()),
        "scroll" => Command::Scroll(
            rest.trim()
                .parse::<f32>()
                .map_err(|_| format!("`{rest}` is not a number"))?,
        ),
        "scroll-row" => Command::ScrollRow(number(rest)?),
        "history" => {
            let mut parts = rest.split_whitespace();
            let start = parts.next().ok_or("history needs a commit id")?.to_string();
            let path = parts.next().ok_or("history needs a path")?.to_string();
            let mut file_side = false;
            let mut blame = false;
            for option in parts {
                match option {
                    "file" => file_side = true,
                    "blame" => {
                        file_side = true;
                        blame = true;
                    }
                    "diff" => {}
                    other => return Err(format!("unknown history option `{other}`")),
                }
            }
            Command::History {
                start,
                path,
                file_side,
                blame,
            }
        }
        "close-history" => Command::CloseHistory,
        "finder" => Command::Finder,
        "commands" => Command::Commands,
        "about" => Command::About,
        "escape" => Command::Escape,
        "key" if !rest.is_empty() => Command::Key(rest.trim().to_string()),
        "type" if !rest.is_empty() => Command::Type(rest.to_string()),
        "mouse" => {
            let mut parts = rest.split_whitespace();
            let kind = match parts.next() {
                Some("down") => PointerKind::Down,
                Some("up") => PointerKind::Up,
                Some("move") => PointerKind::Move,
                _ => return Err("mouse needs down, up or move".to_string()),
            };
            let mut coordinate = |name: &str| -> Result<f32, String> {
                parts
                    .next()
                    .ok_or_else(|| format!("mouse needs {name}"))?
                    .parse::<f32>()
                    .map_err(|_| format!("{name} is not a number"))
            };
            let x = coordinate("X")?;
            let y = coordinate("Y")?;
            let (mut right, mut held) = (false, false);
            for flag in parts {
                match flag {
                    "right" => right = true,
                    "held" => held = true,
                    other => return Err(format!("unknown mouse option `{other}`")),
                }
            }
            Command::Mouse {
                kind,
                x,
                y,
                right,
                held,
            }
        }
        "layout" => Command::Layout,
        "measure" => Command::Measure,
        "state" => Command::State,
        "quit" => Command::Quit,
        other => return Err(format!("unknown command `{other}`")),
    })
}

/// Runs `f` with the window but without leasing the main view, so that an action or an event can
/// reach the view's own handlers (`WindowHandle::update` would hold the view and the handler's
/// update of it would panic).
fn with_window<R>(
    window: WindowHandle<MainView>,
    cx: &mut App,
    f: impl FnOnce(&mut gpui::Window, &mut App) -> R,
) -> Result<R, String> {
    cx.update_window(window.into(), |_, window, cx| f(window, cx))
        .map_err(|_| "the window is closed".to_string())
}

/// Runs one command in the window. `Ok` is the text after `OK`, `Err` the text after `ERR`.
/// `Quit` is handled by the caller (it ends the process); here it only says so.
pub fn apply(
    command: &Command,
    window: WindowHandle<MainView>,
    cx: &mut App,
) -> Result<String, String> {
    let gone = |_| "the window is closed".to_string();
    match command {
        Command::Row(row) => {
            let row = *row;
            window
                .update(cx, |main, window, cx| {
                    let graph = main.graph().ok_or("no repository is shown")?;
                    if row >= graph.read(cx).row_count() {
                        return Err(format!("row {row} is not loaded"));
                    }
                    graph.update(cx, |graph, cx| graph.select_commit_row(row, window, cx));
                    Ok(format!("row {row}"))
                })
                .map_err(gone)?
        }
        Command::Commit(hex) => {
            let id = ObjectId::from_hex(hex).map_err(|_| format!("`{hex}` is not a commit id"))?;
            window
                .update(cx, |main, window, cx| {
                    let graph = main.graph().ok_or("no repository is shown")?;
                    let found =
                        graph.update(cx, |graph, cx| graph.select_commit_id(&id, window, cx));
                    if found {
                        Ok("selected".to_string())
                    } else {
                        Err("that commit is not among the loaded rows".to_string())
                    }
                })
                .map_err(gone)?
        }
        Command::Wip => window
            .update(cx, |main, window, cx| {
                let graph = main.graph().ok_or("no repository is shown")?;
                if graph.update(cx, |graph, cx| graph.select_wip(window, cx)) {
                    Ok("wip row".to_string())
                } else {
                    Err("there is no uncommitted-changes row".to_string())
                }
            })
            .map_err(gone)?,
        Command::File(index) => {
            let index = *index;
            window
                .update(cx, |main, _, cx| {
                    let details = main.details().ok_or("no details panel")?;
                    let listed = details.read(cx).shown().map_or(0, |shown| match &shown.files {
                        Files::Listed { listing, .. } => listing.files().len(),
                        _ => 0,
                    });
                    if index >= listed {
                        return Err(format!(
                            "the changed-file list has {listed} files (not arrived, or no file {index})"
                        ));
                    }
                    details.update(cx, |details, cx| details.select_file_at(index, cx));
                    Ok(format!("file {index}"))
                })
                .map_err(gone)?
        }
        Command::CloseDiff => window
            .update(cx, |main, window, cx| {
                main.clear_diff(window, cx);
                Ok("diff closed".to_string())
            })
            .map_err(gone)?,
        Command::Search(text) => {
            let text = text.clone();
            window
                .update(cx, |main, _, cx| {
                    let input = main.search_input();
                    input.update(cx, |input, cx| input.set_text(&text, cx));
                    let graph = main.graph().ok_or("no repository is shown")?;
                    graph.update(cx, |graph, cx| graph.set_search_query(&text, cx));
                    Ok(format!("search `{text}`"))
                })
                .map_err(gone)?
        }
        Command::SearchStep(times) => {
            let times = *times;
            window
                .update(cx, |main, _, cx| {
                    let graph = main.graph().ok_or("no repository is shown")?;
                    let mut last = None;
                    for _ in 0..times {
                        last = graph.update(cx, |graph, cx| graph.step_search(false, cx));
                        if last.is_none() {
                            return Err("no match to step to".to_string());
                        }
                    }
                    Ok(format!("search step: row {}", last.unwrap_or(0)))
                })
                .map_err(gone)?
        }
        Command::SearchClear => window
            .update(cx, |main, _, cx| {
                main.search_input()
                    .update(cx, |input, cx| input.set_text("", cx));
                if let Some(graph) = main.graph() {
                    graph.update(cx, |graph, cx| graph.set_search_query("", cx));
                }
                Ok("search cleared".to_string())
            })
            .map_err(gone)?,
        Command::Left(open) => {
            let open = *open;
            window
                .update(cx, |main, _, cx| {
                    main.set_left_panel_open(open, cx);
                    Ok(format!("left panel open={open}"))
                })
                .map_err(gone)?
        }
        Command::Right(open) => {
            let open = *open;
            window
                .update(cx, |main, _, cx| {
                    main.set_right_panel_open(open, cx);
                    Ok(format!("right panel open={open}"))
                })
                .map_err(gone)?
        }
        Command::Tab(index) => {
            let index = *index;
            window
                .update(cx, |main, window, cx| {
                    if main.select_tab_at(index, window, cx) {
                        Ok(format!("tab {index}"))
                    } else {
                        Err(format!("there is no tab {index}"))
                    }
                })
                .map_err(gone)?
        }
        Command::Open(path) => {
            let path = std::path::PathBuf::from(path);
            window
                .update(cx, |main, _, cx| {
                    main.open_repository(path, cx);
                    Ok("opened as a tab".to_string())
                })
                .map_err(gone)?
        }
        Command::Scroll(pixels) => {
            let pixels = *pixels;
            window
                .update(cx, |main, _, cx| {
                    let graph = main.graph().ok_or("no repository is shown")?;
                    graph.update(cx, |graph, cx| graph.scroll_by(pixels, cx));
                    Ok(format!("scrolled by {pixels}"))
                })
                .map_err(gone)?
        }
        Command::ScrollRow(row) => {
            let row = *row;
            window
                .update(cx, |main, _, cx| {
                    let graph = main.graph().ok_or("no repository is shown")?;
                    graph.update(cx, |graph, cx| graph.scroll_to_row(row, cx));
                    Ok(format!("row {row} at the top"))
                })
                .map_err(gone)?
        }
        Command::History {
            start,
            path,
            file_side,
            blame,
        } => {
            let start =
                ObjectId::from_hex(start).map_err(|_| format!("`{start}` is not a commit id"))?;
            let (path, file_side, blame) = (path.clone(), *file_side, *blame);
            window
                .update(cx, |main, window, cx| {
                    let opened = if blame {
                        main.open_file_blame(path.as_bytes(), start, window, cx)
                    } else {
                        let kind = if file_side {
                            ViewKind::File
                        } else {
                            ViewKind::Diff
                        };
                        main.open_file_history(path.as_bytes(), start, kind, window, cx)
                    };
                    if opened {
                        Ok(format!("history of {path}"))
                    } else {
                        Err("the history did not open".to_string())
                    }
                })
                .map_err(gone)?
        }
        Command::CloseHistory => window
            .update(cx, |main, window, cx| {
                main.close_file_history(window, cx);
                Ok("history closed".to_string())
            })
            .map_err(gone)?,
        Command::Finder => with_window(window, cx, |window, cx| {
            window.dispatch_action(Box::new(OpenFinder), cx);
            "finder".to_string()
        }),
        Command::Commands => with_window(window, cx, |window, cx| {
            window.dispatch_action(Box::new(OpenFinderCommands), cx);
            "command palette".to_string()
        }),
        Command::About => with_window(window, cx, |window, cx| {
            window.dispatch_action(Box::new(About), cx);
            "about".to_string()
        }),
        Command::Escape => keystroke(window, cx, "escape"),
        Command::Key(keys) => keystroke(window, cx, keys),
        Command::Type(text) => {
            let text = text.clone();
            with_window(window, cx, |window, cx| {
                for letter in text.chars() {
                    let typed = letter.to_string();
                    let key = if letter == ' ' {
                        "space".to_string()
                    } else {
                        typed.clone()
                    };
                    window.dispatch_keystroke(
                        Keystroke {
                            modifiers: Modifiers::default(),
                            key,
                            key_char: Some(typed),
                        },
                        cx,
                    );
                }
                format!("typed {} characters", text.chars().count())
            })
        }
        Command::Mouse {
            kind,
            x,
            y,
            right,
            held,
        } => {
            let (kind, position) = (*kind, point(px(*x), px(*y)));
            let button = if *right {
                MouseButton::Right
            } else {
                MouseButton::Left
            };
            let modifiers = Modifiers::default();
            let event = match kind {
                PointerKind::Down => PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }),
                PointerKind::Up => PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                }),
                PointerKind::Move => PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: held.then_some(MouseButton::Left),
                    modifiers,
                }),
            };
            with_window(window, cx, |window, cx| {
                window.dispatch_event(event, cx);
                format!("pointer at {x} {y}")
            })
        }
        Command::Layout => window
            .update(cx, |main, window, cx| {
                let size = window.viewport_size();
                Ok(format!(
                    "window={}x{} scale={} left={} right={} rows={}",
                    f32::from(size.width),
                    f32::from(size.height),
                    window.scale_factor(),
                    f32::from(main.left_panel_width(cx)),
                    f32::from(main.right_panel_width(cx)),
                    main.graph().map_or(0, |g| g.read(cx).row_count()),
                ))
            })
            .map_err(gone)?,
        Command::Measure => window
            .update(cx, |main, window, _| {
                let label = main.repository_label().to_string();
                let split = label
                    .rfind(['/', '\\'])
                    .map(|at| at + 1)
                    .ok_or("the status bar shows no folder path")?;
                let style = window.text_style();
                let run = TextRun {
                    len: label.len(),
                    font: style.font(),
                    color: Hsla::default(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let layout =
                    window
                        .text_system()
                        .layout_line(label.clone(), px(11.5), &[run], None);
                // The status text starts 12 points from the left edge of the window.
                Ok(format!(
                    "status_prefix_end={} status_text_end={} folder={}",
                    12.0 + f32::from(layout.x_for_index(split)),
                    12.0 + f32::from(layout.width),
                    &label[split..],
                ))
            })
            .map_err(gone)?,
        Command::State => window
            .update(cx, |main, _, cx| {
                let files = main
                    .details()
                    .and_then(|details| {
                        details.read(cx).shown().map(|shown| match &shown.files {
                            Files::Listed { listing, .. } => listing.files().len() as i64,
                            _ => -1,
                        })
                    })
                    .unwrap_or(-1);
                // The rows of the finder's REPOSITORIES group show the path of an open tab or a
                // recent repository: the picture tooling saves a finder picture only when this is 0.
                let finder_repos: usize = main
                    .finder_view()
                    .map(|view| {
                        view.read(cx)
                            .group_counts()
                            .iter()
                            .filter(|(title, _)| title == "REPOSITORIES")
                            .map(|(_, total)| *total)
                            .sum()
                    })
                    .unwrap_or(0);
                let blame = main
                    .history_file_view()
                    .map_or("none".to_string(), |view| format!("{:?}", view.read(cx).blame_status()));
                Ok(format!(
                    "loaded={} commits={} diff={} history={} details={} files={} menu={} finder={} finder_repos={} about={} blame={} left_open={} tabs={}",
                    main.load_finished(),
                    main.commits_loaded(),
                    main.has_diff(),
                    main.has_history(),
                    main.details().is_some(),
                    files,
                    main.file_menu().is_some(),
                    main.finder_view().is_some(),
                    finder_repos,
                    main.about_card().is_some(),
                    blame.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("none"),
                    main.left_panel_open(cx),
                    main.tabs().len(),
                ))
            })
            .map_err(gone)?,
        Command::Quit => Ok("bye".to_string()),
    }
}

fn keystroke(window: WindowHandle<MainView>, cx: &mut App, keys: &str) -> Result<String, String> {
    let parsed = Keystroke::parse_with_os(keys, cx.platform_info().os)
        .map_err(|_| format!("`{keys}` is not a keystroke"))?;
    with_window(window, cx, |window, cx| {
        window.dispatch_keystroke(parsed, cx);
        format!("pressed {keys}")
    })
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn a_line_becomes_a_command() {
        assert_eq!(parse("row 12\n"), Ok(Command::Row(12)));
        assert_eq!(parse("left off"), Ok(Command::Left(false)));
        assert_eq!(parse("search-step"), Ok(Command::SearchStep(1)));
        assert_eq!(parse("search-step 2"), Ok(Command::SearchStep(2)));
        assert!(parse("search-step 0").is_err());
        assert_eq!(
            parse("search wind gust"),
            Ok(Command::Search("wind gust".to_string()))
        );
        assert_eq!(
            parse("mouse down 10.5 20 right"),
            Ok(Command::Mouse {
                kind: PointerKind::Down,
                x: 10.5,
                y: 20.0,
                right: true,
                held: false
            })
        );
        assert_eq!(
            parse("mouse move 1 2 held"),
            Ok(Command::Mouse {
                kind: PointerKind::Move,
                x: 1.0,
                y: 2.0,
                right: false,
                held: true
            })
        );
        assert_eq!(
            parse("history abc firmware/src/sampling.c blame"),
            Ok(Command::History {
                start: "abc".into(),
                path: "firmware/src/sampling.c".into(),
                file_side: true,
                blame: true
            })
        );
    }

    #[test]
    fn the_arguments_are_a_size_and_a_folder() {
        let args = |list: &[&str]| parse_args(list.iter().map(|s| s.to_string()));
        assert_eq!(args(&[]), Ok(Args::default()));
        assert_eq!(
            args(&["--size", "1440x900", "/some/folder"]),
            Ok(Args {
                folder: Some("/some/folder".into()),
                size: Some((1440.0, 900.0))
            })
        );
        assert!(args(&["--size"]).is_err());
        assert!(args(&["--size", "wide"]).is_err());
        assert!(args(&["--size", "0x900"]).is_err());
        assert!(args(&["--frobnicate"]).is_err());
        assert!(args(&["one", "two"]).is_err());
    }

    #[test]
    fn a_line_of_input_is_blank_quit_bad_or_a_command() {
        assert_eq!(classify("  \n"), Line::Blank);
        assert_eq!(classify("quit"), Line::Quit);
        assert_eq!(classify("wip"), Line::Run(Command::Wip));
        assert!(matches!(classify("row x"), Line::Bad(_)));
    }

    #[test]
    fn a_bad_line_is_an_error_not_a_panic() {
        assert!(parse("row x").is_err());
        assert!(parse("nonsense").is_err());
        assert!(parse("left maybe").is_err());
        assert!(parse("mouse sideways 1 2").is_err());
        assert!(parse("history").is_err());
    }
}
