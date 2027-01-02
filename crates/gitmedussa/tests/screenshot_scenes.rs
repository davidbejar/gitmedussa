//! The commands of the documentation's picture rig (`examples/screenshot-scenes`), run against a
//! real repository in the window on GPUI's test platform: what each command does to the window,
//! and that a wrong command is an error and not a panic. Also what the window of `--size` asks
//! for (`ask_size`) and that the product's `make_room` takes it. The example's own entry point
//! (the centring of that window on the display, its reader of standard input) is not covered
//! here: it is program entry.
//!
//! Debug builds only. The tests find the drawn rows by `debug_selector`, which GPUI records only
//! when `debug_assertions` is on (gpui-rules X4); in a release build `debug_bounds` is `None`, so
//! `open` waited 20 s for "the rows" and every test that opens the window failed (13 of 17 on
//! 2026-12-21; the four that passed are the parse tests of `scenes.rs`). In a release build the
//! window tests are therefore ignored, with that reason, instead of failing.
#![allow(dead_code)]

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

#[path = "../examples/screenshot-scenes/scenes.rs"]
mod scenes;

use gitmedussa::{
    MainView, Session, StartState, make_room, open_main_window_with_options, real_loader,
};
use gpui::{Bounds, TestAppContext, WindowBounds, WindowHandle, WindowOptions, point, px, size};
use scenes::{apply, parse};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn git(folder: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ])
        .args(args)
        .current_dir(folder)
        .env("GIT_AUTHOR_DATE", "2023-11-14T22:13:20+01:00")
        .env("GIT_COMMITTER_DATE", "2023-11-14T22:13:20+01:00")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// Three commits, the second and third changing `src/lib.rs`, and one uncommitted change.
fn repository(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gitmedussa-scenes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "one\n").unwrap();
    std::fs::write(dir.join("src/lib.rs"), "fn a() {}\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "First commit"]);
    std::fs::write(dir.join("src/lib.rs"), "fn a() {}\nfn b() {}\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Second commit"]);
    std::fs::write(dir.join("src/lib.rs"), "fn a() {}\nfn b() {}\nfn c() {}\n").unwrap();
    std::fs::write(dir.join("README.md"), "one\ntwo\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Third commit"]);
    // The uncommitted change.
    std::fs::write(dir.join("README.md"), "one\ntwo\nthree\n").unwrap();
    dir
}

fn head(folder: &Path) -> String {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(folder)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn poll(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The window on `folder`, loaded and showing its rows, as the example opens it.
fn open(
    cx: &mut TestAppContext,
    folder: &Path,
) -> (
    WindowHandle<MainView>,
    gpui::Entity<MainView>,
    &'static mut VisualTestContext,
) {
    // Exactly the bindings the example makes (main.rs): what the finder and the text boxes need
    // is bound by `bind_main_keys`, as in the application.
    cx.update(|cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
        gitmedussa::bind_history_keys(cx);
        gitmedussa::bind_file_view_keys(cx);
        gitmedussa::bind_filter_keys(cx);
        gitmedussa::bind_main_keys(cx);
        gitmedussa::install_app_menus(cx);
    });
    cx.executor().allow_parking();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Repository(folder.to_path_buf()),
            Some(Session::start(
                folder,
                gitmedussa_core::LoadOptions::default(),
            )),
            real_loader(),
            |_, _| {},
            |_, _| {},
            cx,
        )
    });
    let main = window.root(cx).expect("open");
    let mut app = cx.clone();
    let vcx = VisualTestContext::from_window(window.into(), cx).into_mut();
    APP.with(|slot| *slot.borrow_mut() = Some(app.clone()));
    let _ = &mut app;
    poll(vcx, "the history", |cx| {
        main.read_with(cx, |m, _| m.load_finished())
    });
    poll(vcx, "the rows", |cx| {
        cx.debug_bounds("graph-row-2").is_some()
    });
    (window, main, vcx)
}

thread_local! {
    /// The test's app context, for commands: the window cannot be updated from inside an update of
    /// the visual context, which holds it.
    static APP: std::cell::RefCell<Option<TestAppContext>> = const { std::cell::RefCell::new(None) };
}

fn run(
    cx: &mut VisualTestContext,
    window: WindowHandle<MainView>,
    line: &str,
) -> Result<String, String> {
    let command = parse(line)?;
    let reply = APP.with(|slot| {
        let app = slot.borrow().clone().expect("the window is open");
        app.update(|app| apply(&command, window, app))
    });
    cx.run_until_parked();
    reply
}

/// Runs a command as the example does, through `apply_paced`, and gives the test the clock: each
/// step lets the work run, then moves the test clock on by `step`. `watch` is called after every
/// step with the window; the reply comes when the command has finished.
fn run_paced_with(
    cx: &mut VisualTestContext,
    window: WindowHandle<MainView>,
    line: &str,
    step: Duration,
    mut watch: impl FnMut(&mut VisualTestContext),
) -> Result<String, String> {
    let command = parse(line)?;
    let app = APP.with(|slot| slot.borrow().clone().expect("the window is open"));
    let reply = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = reply.clone();
    app.spawn(move |cx| async move {
        let result = scenes::apply_paced(&command, window, &cx).await;
        *slot.borrow_mut() = Some(result);
    })
    .detach();
    for _ in 0..200 {
        cx.run_until_parked();
        if let Some(result) = reply.borrow_mut().take() {
            return result;
        }
        watch(cx);
        app.advance_clock(step);
    }
    panic!("`{line}` did not finish");
}

fn run_paced(
    cx: &mut VisualTestContext,
    window: WindowHandle<MainView>,
    line: &str,
) -> Result<String, String> {
    run_paced_with(cx, window, line, scenes::EDGE_PAUSE, |_| {})
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn selecting_a_row_shows_the_details_and_a_file_opens_its_diff(cx: &mut TestAppContext) {
    let folder = repository("row");
    let (window, main, cx) = open(cx, &folder);
    assert!(
        run(cx, window, "file 0").is_err(),
        "nothing is selected yet"
    );
    assert!(run(cx, window, "row 0").is_ok());
    poll(cx, "the details", |cx| {
        main.read_with(cx, |m, _| m.details().is_some())
    });
    poll(cx, "the file list", |cx| {
        let panel = main.read_with(cx, |m, _| m.details().unwrap());
        panel.read_with(cx, |p, _| {
            p.shown().is_some_and(|s| {
                matches!(&s.files, gitmedussa::Files::Listed { listing, .. } if !listing.files().is_empty())
            })
        })
    });
    assert!(run(cx, window, "file 0").is_ok());
    assert!(
        run(cx, window, "file 99")
            .unwrap_err()
            .contains("changed-file list")
    );
    poll(cx, "the diff", |cx| main.read_with(cx, |m, _| m.has_diff()));
    assert!(run(cx, window, "close-diff").is_ok());
    assert!(!main.read_with(cx, |m, _| m.has_diff()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn a_commit_by_id_and_the_uncommitted_row_can_be_selected(cx: &mut TestAppContext) {
    let folder = repository("id");
    let (window, main, cx) = open(cx, &folder);
    let id = head(&folder);
    assert!(run(cx, window, &format!("commit {id}")).is_ok());
    let selected = main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).selected_commit_id());
    assert_eq!(selected.map(|id| id.to_string()), Some(id));
    poll(cx, "the uncommitted row", |cx| {
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).has_wip_row())
    });
    assert!(run(cx, window, "wip").is_ok());
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_panels_the_search_and_the_scroll_obey(cx: &mut TestAppContext) {
    let folder = repository("panels");
    let (window, main, cx) = open(cx, &folder);
    assert!(main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(run(cx, window, "left off").is_ok());
    assert!(!main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(run(cx, window, "left on").is_ok());
    assert!(main.read_with(cx, |m, cx| m.left_panel_open(cx)));
    assert!(run(cx, window, "search Second").is_ok());
    let query = main.read_with(cx, |m, cx| {
        m.graph().unwrap().read(cx).search_query().to_string()
    });
    assert_eq!(query, "Second");
    assert_eq!(
        main.read_with(cx, |m, cx| m.search_input().read(cx).text().to_string()),
        "Second"
    );
    assert!(run(cx, window, "search-clear").is_ok());
    assert!(run(cx, window, "scroll 10").is_ok());
    assert!(run(cx, window, "scroll-row 1").is_ok());
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn a_search_step_makes_a_match_current(cx: &mut TestAppContext) {
    let folder = repository("search-step");
    let (window, main, cx) = open(cx, &folder);
    assert!(run(cx, window, "search commit").is_ok());
    // nothing is selected before the step, so the first step makes the first match current
    assert!(main.read_with(cx, |m, cx| {
        m.graph().unwrap().read(cx).selected_commit_id().is_none()
    }));
    let count = |cx: &mut VisualTestContext| {
        main.update(cx, |m, cx| {
            m.graph().unwrap().update(cx, |g, _| g.search_count_text())
        })
        .map(|c| c.to_string())
        .unwrap_or_default()
    };
    assert!(run(cx, window, "search-step").is_ok());
    assert!(
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).selected_commit_id())
            .is_some()
    );
    let one = count(cx);
    assert!(
        one.starts_with("1 of") || one.starts_with("1/"),
        "the count reads {one:?}"
    );
    // a count: two more steps from here make the third match current
    assert!(run(cx, window, "search-step 2").is_ok());
    let three = count(cx);
    assert!(
        three.starts_with("3 of") || three.starts_with("3/"),
        "the count reads {three:?}"
    );
    assert!(run(cx, window, "search-step 0").is_err());
    assert!(run(cx, window, "search-step x").is_err());
    // without a query there is nothing to step to
    assert!(run(cx, window, "search-clear").is_ok());
    assert!(run(cx, window, "search-step").is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_about_card_and_the_finder_open_and_close(cx: &mut TestAppContext) {
    let folder = repository("overlays");
    let (window, main, cx) = open(cx, &folder);
    assert!(run(cx, window, "about").is_ok());
    assert!(main.read_with(cx, |m, _| m.about_card().is_some()));
    assert!(run(cx, window, "escape").is_ok());
    assert!(main.read_with(cx, |m, _| m.about_card().is_none()));
    assert!(run(cx, window, "finder").is_ok());
    assert!(main.read_with(cx, |m, _| m.finder_view().is_some()));
    // Before anything is typed the finder lists the open tab with its path.
    let state = run(cx, window, "state").unwrap();
    let repos = |state: &str| -> usize {
        state
            .split_whitespace()
            .find_map(|part| part.strip_prefix("finder_repos="))
            .expect("state names finder_repos")
            .parse()
            .unwrap()
    };
    assert!(repos(&state) >= 1, "{state}");
    assert!(run(cx, window, "type Second").is_ok());
    let finder = main.read_with(cx, |m, _| m.finder_view().unwrap());
    assert_eq!(finder.read_with(cx, |f, cx| f.query(cx)), "Second");
    assert!(run(cx, window, "escape").is_ok());
    assert!(main.read_with(cx, |m, _| m.finder_view().is_none()));
    assert!(run(cx, window, "commands").is_ok());
    let palette = main.read_with(cx, |m, _| m.finder_view().expect("the palette is open"));
    assert_eq!(
        palette.read_with(cx, |f, _| f.mode()),
        gitmedussa::FinderMode::Commands
    );
    assert!(run(cx, window, "escape").is_ok());
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_file_history_opens_with_blame(cx: &mut TestAppContext) {
    let folder = repository("history");
    let (window, main, cx) = open(cx, &folder);
    let id = head(&folder);
    assert!(run(cx, window, &format!("history {id} src/lib.rs blame")).is_ok());
    poll(cx, "the blame", |cx| {
        let state = run(cx, window, "state").unwrap();
        // The screen waits a settle time on the executor's clock, which a test moves by hand.
        cx.advance_clock(Duration::from_millis(400));
        state.contains("blame=Done")
    });
    assert!(main.read_with(cx, |m, _| m.has_history()));
    assert!(run(cx, window, "close-history").is_ok());
    assert!(!main.read_with(cx, |m, _| m.has_history()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_report_commands_answer_and_pointer_events_are_accepted(cx: &mut TestAppContext) {
    let folder = repository("reports");
    let (window, main, cx) = open(cx, &folder);
    let layout = run(cx, window, "layout").unwrap();
    assert!(
        layout.contains("window=") && layout.contains("left="),
        "{layout}"
    );
    let measured = run(cx, window, "measure").unwrap();
    let name = folder.file_name().unwrap().to_string_lossy().to_string();
    assert!(measured.contains(&format!("folder={name}")), "{measured}");
    let end: f32 = measured
        .split("status_prefix_end=")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|number| number.parse().ok())
        .expect("a number");
    assert!(end > 12.0, "the prefix has a width: {measured}");
    let state = run(cx, window, "state").unwrap();
    for part in [
        "loaded=true",
        "diff=false",
        "menu=false",
        "finder=false",
        "about=false",
        "blame=none",
    ] {
        assert!(state.contains(part), "{state}");
    }
    for line in [
        "mouse move 300 300",
        "mouse down 300 300",
        "mouse up 300 300",
        "mouse down 300 300 right",
        "mouse up 300 300 right",
    ] {
        assert!(run(cx, window, line).is_ok(), "{line}");
    }
    let _ = main;
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn a_command_that_cannot_work_is_an_error_not_a_panic(cx: &mut TestAppContext) {
    let folder = repository("errors");
    let (window, _main, cx) = open(cx, &folder);
    assert!(
        run(cx, window, "row 99999")
            .unwrap_err()
            .contains("not loaded")
    );
    assert!(
        run(
            cx,
            window,
            "commit 0000000000000000000000000000000000000001"
        )
        .is_err()
    );
    assert!(run(cx, window, "commit nothex").is_err());
    assert!(run(cx, window, "tab 7").is_err());
    assert!(run(cx, window, "key not-a-key-at-all-").is_err());
    assert!(run(cx, window, "no-such-command").is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The newest rows picked for a comparison: the first plain, the others Cmd-clicked (Ctrl on
/// Windows) at the point where the real window draws them.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn rows_can_be_picked_for_a_comparison_with_modified_clicks(cx: &mut TestAppContext) {
    let folder = repository("pick");
    let (window, main, cx) = open(cx, &folder);
    poll(cx, "the uncommitted row", |cx| {
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).has_wip_row())
    });
    assert!(run(cx, window, "pick 0").unwrap_err().contains("two"));
    assert!(run(cx, window, "pick 0 99").is_err());
    assert!(
        run(cx, window, "state")
            .unwrap()
            .contains("picked=0 hidden=0 narrow=false")
    );
    assert!(run(cx, window, "pick 0 2").is_ok());
    assert!(run(cx, window, "state").unwrap().contains("picked=2 "));
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let selection = graph.read_with(cx, |g, _| g.selection());
    assert!(
        matches!(
            selection,
            Some(gitmedussa::Selection::Several(gitmedussa::Comparison {
                count: 2,
                ..
            }))
        ),
        "{selection:?}"
    );
    assert!(graph.read_with(cx, |g, _| g.is_row_selected(0) && g.is_row_selected(2)));
    assert!(!graph.read_with(cx, |g, _| g.is_row_selected(1)));
    // After a scroll the rows are where the list now draws them.
    assert!(run(cx, window, "scroll 20").is_ok());
    assert!(run(cx, window, "pick 1 2").is_ok());
    assert!(graph.read_with(cx, |g, _| g.is_row_selected(1) && g.is_row_selected(2)));
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn a_branch_is_hidden_by_name_and_shown_again(cx: &mut TestAppContext) {
    let folder = repository("hide");
    git(&folder, &["branch", "feature/one", "HEAD~1"]);
    git(&folder, &["branch", "feature/two", "HEAD~2"]);
    let (window, main, cx) = open(cx, &folder);
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    poll(cx, "the branches", |cx| {
        graph.read_with(cx, |g, _| g.refs().iter().any(|r| r.name == "feature/two"))
    });
    assert!(run(cx, window, "hide feature/one feature/two").is_ok());
    assert!(run(cx, window, "state").unwrap().contains("hidden=2 "));
    assert_eq!(graph.read_with(cx, |g, _| g.hidden_count()), 2);
    // Hiding what is hidden already, or what is not a branch, is an error.
    assert!(run(cx, window, "hide feature/one").is_err());
    assert!(run(cx, window, "hide nothing-of-the-kind").is_err());
    assert!(run(cx, window, "show-all").is_ok());
    assert_eq!(graph.read_with(cx, |g, _| g.hidden_count()), 0);
    assert!(run(cx, window, "show-all").is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_edge_of_the_one_column_graph_is_dragged_to_a_width(cx: &mut TestAppContext) {
    let folder = repository("edge");
    let (window, main, cx) = open(cx, &folder);
    assert!(
        run_paced(cx, window, "narrow-edge 190").is_err(),
        "no diff is open, so the graph is not the one-column graph"
    );
    assert!(run(cx, window, "row 1").is_ok());
    poll(cx, "the diff", |cx| {
        let _ = run(cx, window, "file 0");
        main.read_with(cx, |m, _| m.has_diff())
    });
    let width = |cx: &mut VisualTestContext| cx.debug_bounds("graph-narrow").unwrap().size.width;
    assert_eq!(f32::from(width(cx)), 44.0);
    let narrow_state = run(cx, window, "state").unwrap();
    assert!(narrow_state.contains("narrow=true"));
    assert!(
        narrow_state.contains("message_x=-1"),
        "the one-column graph has no message column: {narrow_state}"
    );
    assert!(run_paced(cx, window, "narrow-edge 190").is_ok());
    assert_eq!(f32::from(width(cx)), 190.0);
    assert!(run_paced(cx, window, "narrow-edge 120 190").is_ok());
    assert_eq!(f32::from(width(cx)), 120.0);
    assert!(run_paced(cx, window, "narrow-edge x").is_err());
    // With the left panel collapsed to its strip the graph starts at the strip's edge, and the
    // edge is found there.
    assert!(run_paced(cx, window, "narrow-edge 44 120").is_ok());
    assert!(run(cx, window, "left off").is_ok());
    let left = f32::from(cx.debug_bounds("graph-narrow").unwrap().origin.x);
    assert_eq!(left, scenes::STRIP_W);
    assert!(run_paced(cx, window, "narrow-edge 160").is_ok());
    assert_eq!(f32::from(width(cx)), 160.0);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Why the drag is paced, and what the test platform can and cannot say about it. A real window
/// draws a changed layout at its next frame; the test platform draws a changed window at the end
/// of every update, so there every command is followed by a draw and the old failure (the press
/// landing on a row of the old frame) cannot be reproduced across commands. It can be reproduced
/// inside one update: the one-turn drag, run in the same update as `left off`, missed the edge
/// (width 44, not 160; seen on 2026-12-21 before the fix). The drag therefore may not run in one
/// turn: the plain `apply` refuses it, and `apply_paced` is the way in.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_edge_drag_does_not_run_in_one_turn(cx: &mut TestAppContext) {
    let folder = repository("oneturn");
    let (window, main, cx) = open(cx, &folder);
    assert!(run(cx, window, "row 1").is_ok());
    poll(cx, "the diff", |cx| {
        let _ = run(cx, window, "file 0");
        main.read_with(cx, |m, _| m.has_diff())
    });
    assert!(run(cx, window, "narrow-edge 160").is_err());
    let width = cx.debug_bounds("graph-narrow").unwrap().size.width;
    assert_eq!(f32::from(width), 44.0, "nothing was dragged");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The five events of the drag are spread over time: none before the settle pause, then one
/// after each pause, and the command answers only after the last has been followed by a pause.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_edge_drag_sends_one_pointer_event_per_pause(cx: &mut TestAppContext) {
    let folder = repository("paced");
    let (window, main, cx) = open(cx, &folder);
    assert!(run(cx, window, "row 1").is_ok());
    poll(cx, "the diff", |cx| {
        let _ = run(cx, window, "file 0");
        main.read_with(cx, |m, _| m.has_diff())
    });
    assert!(run(cx, window, "left off").is_ok());
    let app = APP.with(|slot| slot.borrow().clone().unwrap());
    let command = parse("narrow-edge 160").unwrap();
    let reply = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = reply.clone();
    app.spawn(move |cx| async move {
        let result = scenes::apply_paced(&command, window, &cx).await;
        *slot.borrow_mut() = Some(result);
    })
    .detach();
    let pointer_x = |cx: &mut VisualTestContext| {
        window
            .update(cx, |_, window, _| f32::from(window.mouse_position().x))
            .unwrap()
    };
    let mut seen = Vec::new();
    let mut waits = Vec::new();
    for pause in [
        Duration::ZERO,
        scenes::EDGE_SETTLE,
        scenes::EDGE_PAUSE,
        scenes::EDGE_PAUSE,
        scenes::EDGE_PAUSE,
        scenes::EDGE_PAUSE,
    ] {
        app.advance_clock(pause);
        cx.run_until_parked();
        seen.push(pointer_x(cx));
        waits.push(reply.borrow().is_some());
    }
    // The edge is at 28 + 44 - 4 = 68; the pointer goes to 68, 68, 128 (the middle), 188, 188.
    assert_eq!(seen, [0.0, 68.0, 68.0, 128.0, 188.0, 188.0]);
    assert_eq!(waits, [false; 6], "it answers only after a last pause");
    app.advance_clock(scenes::EDGE_PAUSE);
    cx.run_until_parked();
    assert!(reply.borrow().as_ref().expect("finished").is_ok());
    let width = cx.debug_bounds("graph-narrow").unwrap().size.width;
    assert_eq!(f32::from(width), 160.0);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Only `narrow-edge` pauses: every other command answers in the same turn, without the clock.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_other_commands_do_not_wait(cx: &mut TestAppContext) {
    let folder = repository("unpaced");
    let (window, _main, cx) = open(cx, &folder);
    let app = APP.with(|slot| slot.borrow().clone().unwrap());
    for line in ["state", "layout", "row 1", "left off", "left on"] {
        let command = parse(line).unwrap();
        let reply = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot = reply.clone();
        app.spawn(move |cx| async move {
            let result = scenes::apply_paced(&command, window, &cx).await;
            *slot.borrow_mut() = Some(result);
        })
        .detach();
        cx.run_until_parked();
        assert!(reply.borrow().is_some(), "`{line}` waited for the clock");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_modifier_flags_of_a_pointer_event_are_accepted(cx: &mut TestAppContext) {
    let folder = repository("modifiers");
    let (window, _main, cx) = open(cx, &folder);
    for line in [
        "mouse down 300 300 secondary",
        "mouse up 300 300 secondary",
        "mouse move 310 300 shift",
    ] {
        assert!(run(cx, window, line).is_ok(), "{line}");
    }
    assert!(run(cx, window, "mouse down 300 300 hyper").is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

/// `state` says which commit row is selected and where the window draws it (the middle of the row,
/// in window points), so that a picture's script can right-click the row without guessing.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_state_says_where_the_selected_row_is_drawn(cx: &mut TestAppContext) {
    let folder = repository("selected-row");
    let (window, main, cx) = open(cx, &folder);
    poll(cx, "the uncommitted row", |cx| {
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).has_wip_row())
    });
    let none = run(cx, window, "state").unwrap();
    assert!(none.contains("selected_row=-1 row_y=-1 row_x=-1"), "{none}");
    assert!(run(cx, window, "row 1").is_ok());
    assert!(run(cx, window, "scroll-row 0").is_ok());
    let state = run(cx, window, "state").unwrap();
    let left = main.read_with(cx, |m, cx| f32::from(m.left_panel_width(cx)));
    let drawn = cx.debug_bounds("graph-row-1").unwrap();
    let want_y = f32::from(drawn.origin.y) + scenes::ROW_H / 2.0;
    let want = format!(
        "selected_row=1 row_y={want_y} row_x={}",
        left + scenes::ROW_CLICK_X
    );
    assert!(state.contains(&want), "{state} does not say {want}");
    assert!(run(cx, window, "wip").is_ok());
    assert!(
        run(cx, window, "state")
            .unwrap()
            .contains("selected_row=-1 row_y=-1 row_x=-1")
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// `state` says what an open menu holds, so that a picture's script can tell the menu of a commit
/// row (a line for each branch) from the menu of a label, and see that a submenu is open.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_state_says_what_the_open_menu_holds(cx: &mut TestAppContext) {
    let folder = repository("menu-state");
    let (window, main, cx) = open(cx, &folder);
    poll(cx, "the uncommitted row", |cx| {
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).has_wip_row())
    });
    let closed = run(cx, window, "state").unwrap();
    assert!(
        closed.contains("menu_items=- menu_submenu=-1 menu_children=-"),
        "{closed}"
    );
    assert!(run(cx, window, "row 1").is_ok());
    assert!(run(cx, window, "scroll-row 0").is_ok());
    let state = run(cx, window, "state").unwrap();
    let value = |state: &str, key: &str| -> String {
        state
            .split(' ')
            .find_map(|part| part.strip_prefix(&format!("{key}=")))
            .unwrap_or_else(|| panic!("{state} has no {key}"))
            .to_string()
    };
    // The point in the message column is off the label chips, so the menu is the row's own.
    let (x, y) = (value(&state, "message_x"), value(&state, "row_y"));
    let message_x: f32 = x.parse().unwrap();
    assert!(
        message_x > value(&state, "row_x").parse::<f32>().unwrap(),
        "{state}"
    );
    for line in [
        format!("mouse move {x} {y}"),
        format!("mouse down {x} {y} right"),
        format!("mouse up {x} {y} right"),
    ] {
        assert!(run(cx, window, &line).is_ok(), "{line}");
    }
    let open = run(cx, window, "state").unwrap();
    assert!(open.contains("menu=true"), "{open}");
    let items = value(&open, "menu_items");
    assert!(items.ends_with("|Show_all"), "{items}");
    assert!(items.split('|').count() >= 2, "{items}");
    assert_eq!(value(&open, "menu_submenu"), "-1", "{open}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The point the rig clicks for a row is on that row as the window draws it (the constants of
/// `scenes.rs` against the drawn rows), with and without the uncommitted row above the commits.
#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "needs GPUI's debug selectors, which only debug builds record (gpui-rules X4): run without --release"
)]
fn the_rig_knows_where_the_rows_are_drawn(cx: &mut TestAppContext) {
    let folder = repository("geometry");
    let (window, main, cx) = open(cx, &folder);
    poll(cx, "the uncommitted row", |cx| {
        main.read_with(cx, |m, cx| m.graph().unwrap().read(cx).has_wip_row())
    });
    let row0 = cx.debug_bounds("graph-row-0").unwrap();
    assert_eq!(f32::from(row0.origin.y), scenes::LIST_TOP + scenes::ROW_H);
    assert_eq!(f32::from(row0.size.height), scenes::ROW_H);
    let left = main.read_with(cx, |m, cx| f32::from(m.left_panel_width(cx)));
    assert_eq!(f32::from(row0.origin.x), left);
    assert!(scenes::ROW_CLICK_X < f32::from(row0.size.width));
    let _ = window;
    let _ = std::fs::remove_dir_all(&folder);
}

/// The window the rig asks for with `--size`: that size, at a whole-point origin, so that no
/// fractional position changes the layout, and not to be resized.
#[test]
fn a_given_size_is_asked_for_at_a_whole_point_origin() {
    let mut options = WindowOptions::default();
    let wanted = size(px(1280.), px(800.));
    scenes::ask_size(
        &mut options,
        Bounds::new(point(px(115.5), px(90.6)), wanted),
    );
    assert_eq!(
        options.window_bounds,
        Some(WindowBounds::Windowed(Bounds::new(
            point(px(116.), px(91.)),
            wanted
        )))
    );
    assert!(!options.is_resizable);
}

/// The rig then makes room for the system's frame as the product does, before the window exists:
/// it is told the content's size and asks for a frame at least that large. How much larger is the
/// system's answer (on macOS none off the main thread, where tests run).
#[test]
fn room_for_the_frame_is_made_around_the_size_asked_for() {
    let mut options = WindowOptions::default();
    let wanted = size(px(640.), px(480.));
    scenes::ask_size(&mut options, Bounds::new(point(px(60.), px(80.)), wanted));
    assert_eq!(make_room(&mut options), Some(wanted));
    let Some(WindowBounds::Windowed(frame)) = options.window_bounds else {
        panic!("still a windowed window");
    };
    assert!(frame.size.width >= wanted.width && frame.size.height >= wanted.height);
    assert_eq!(make_room(&mut WindowOptions::default()), None);
}
