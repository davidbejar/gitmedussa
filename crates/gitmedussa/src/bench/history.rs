//! Scenario `history`: the file history screen and the blame, timed, and the memory with the
//! screen open. Recorded, never gated.
//!
//! After the repository is loaded and its first rows are presented (the same gateway as the
//! gates), the run does three things in the real window, with the real `git`:
//!
//! 1. It opens the file history of the file given with `--file`, at the commit `HEAD` names,
//!    on the Diff side, as the History button does (`MainView::open_file_history`). Times: from
//!    that request to the first entry of the list shown, and to the end of the list shown.
//! 2. Then it asks for the File side with the blame on and both switches off, to reach the state
//!    the menu's "File blame" ends in (`FileView::set_blame`, `HistoryView::set_view_kind`). The
//!    menu opens straight on the File side; this scenario opens on Diff, waits for the whole
//!    list, then switches, so the blame runs alone. Times: from that
//!    request to the text of the file shown, to the first blame result shown and to the blame
//!    complete and shown. The first blame result includes the product's own settle time of a
//!    selection (`SELECTION_SETTLE`, 200 ms), which the result names.
//! 3. Then it is idle for `--seconds`, with the History open, the File side shown and the blame
//!    complete. The script reads the memory from outside at a fixed time, as for the idle gate.
//! 4. Last, after the idle stretch (so that the memory sample and the moments above are what they were),
//!    it asks the graph once for the lane colours of every distinct blamed commit
//!    (`GraphView::lane_colours_of`, the call behind the File view's `LaneLookup`) and times the call.
//!
//! The clock is `std::time::Instant`, the one the first-rows figure uses (`Run::t0`), and a point is
//! "shown" in the same sense: the screens tell their timing points from a deferred effect of the
//! frame that drew them, which runs after `present()` returned (GPUI rules A6). The moments are
//! stored by two sinks that exist only in this scenario: with no scenario nothing is armed and the
//! screens read no clock. Each launch gives one figure of each time; the launches are repeated by
//! the script.

use super::repo::{Failure, fail, finish_ok, gateway, poll_until, ready_report};
use super::{EXIT_LOAD_FAILED, EXIT_NO_FRAME, Exit, RepoUse, Run, ScenarioDef, deadline};
use crate::MainView;
use crate::history::file_view::points::{FilePoint, FileSink};
use crate::history::file_view::view::{BlameStatus, SELECTION_SETTLE, Shown};
use crate::history::model::Status;
use crate::history::{HistoryPoint, PointSink, ViewKind};
use gpui::{App, WindowHandle};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "history",
    takes_seconds: true,
    repo: RepoUse::File,
    run: run_history,
};

/// How long the two phases (the list, then the text and the blame) may take, together. The script's
/// killer ends a launch 60 s after its nominal time (the idle seconds plus 20), so the load, these 60 s and
/// the idle time fit.
pub const HISTORY_TIMEOUT: Duration = Duration::from_secs(60);

/// The file history did not open, or its list has no entry or did not end well.
const HISTORY_NOT_SHOWN: Failure = Failure {
    status: "history-not-shown",
    error: "the file history did not open, or it has no entries, or its list failed",
    code: EXIT_LOAD_FAILED,
};

/// The File side showed a notice or failed instead of the text and the whole blame.
const FILE_NOT_SHOWN: Failure = Failure {
    status: "file-view-failed",
    error: "the File side did not show the text of the file and its blame",
    code: EXIT_LOAD_FAILED,
};

/// The moments the screens told, each once.
#[derive(Default)]
struct Moments {
    first_entry: Cell<Option<Instant>>,
    list_complete: Cell<Option<Instant>>,
    text: Cell<Option<Instant>>,
    first_blame: Cell<Option<Instant>>,
    blame_complete: Cell<Option<Instant>>,
}

fn keep(cell: &Cell<Option<Instant>>, at: Instant) {
    if cell.get().is_none() {
        cell.set(Some(at));
    }
}

impl Moments {
    fn history_sink(self: &Rc<Self>) -> PointSink {
        let moments = Rc::clone(self);
        Rc::new(move |point, at| match point {
            HistoryPoint::Opened => {}
            HistoryPoint::FirstEntryShown => keep(&moments.first_entry, at),
            HistoryPoint::ListComplete => keep(&moments.list_complete, at),
        })
    }

    fn file_sink(self: &Rc<Self>) -> FileSink {
        let moments = Rc::clone(self);
        Rc::new(move |point, at| match point {
            FilePoint::TextShown => keep(&moments.text, at),
            FilePoint::FirstBlameShown => keep(&moments.first_blame, at),
            FilePoint::BlameComplete => keep(&moments.blame_complete, at),
        })
    }
}

fn run_history(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    history_with(run, window, cx, super::real_exit());
}

/// Milliseconds from `from` to `to`; zero when the moment is missing (the run checks first).
fn between(from: Instant, to: Option<Instant>) -> f64 {
    to.map_or(0.0, |to| {
        to.saturating_duration_since(from).as_secs_f64() * 1000.0
    })
}

/// What one full lane-colour lookup cost.
struct LaneLookup {
    /// The call, in milliseconds.
    ms: f64,
    /// The distinct commits the blame names, which the lookup was asked about.
    commits: u64,
    /// How many of them the graph has a lane for.
    found: u64,
    /// The rows of the graph the lookup walked.
    rows: u64,
}

/// The lookup the File view makes when the graph changes: the lane colour of every distinct blamed
/// commit at once (`GraphView::lane_colours_of`, the call behind `LaneLookup`), timed once, after the
/// blame is complete. Not the per-frame cost: the view asks only when blame results arrive or the
/// graph's rows change. `None` when the window has no graph or no blame to ask about.
fn lane_lookup_once(window: WindowHandle<MainView>, cx: &mut App) -> Option<LaneLookup> {
    let (graph, view) = {
        let main = window.read(cx).ok()?;
        (main.graph()?, main.history_file_view()?)
    };
    let ids: gitmedussa_core::IdSet = {
        let model = view.read(cx).gutter()?;
        (0..model.commit_count() as u32)
            .filter_map(|i| model.commit(i).map(|commit| commit.id))
            .collect()
    };
    let started = Instant::now();
    let found = graph.update(cx, |graph, _| graph.lane_colours_of(&ids));
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    Some(LaneLookup {
        ms,
        commits: ids.len() as u64,
        found: found.len() as u64,
        rows: u64::from(graph.read(cx).row_count()),
    })
}

pub(super) fn history_with(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let seconds = ready
            .run
            .seconds
            .expect("the history scenario takes --seconds");
        let file = ready
            .run
            .file
            .clone()
            .expect("the history scenario takes --file");
        let done = Rc::new(Cell::new(false));
        deadline(
            &ready.run,
            HISTORY_TIMEOUT,
            done.clone(),
            "timeout",
            format!(
                "the list, the text and the blame were not all shown within {} s of the load",
                HISTORY_TIMEOUT.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        let moments = Rc::new(Moments::default());
        cx.spawn(async move |cx| {
            // Phase 1: the list. The sinks are armed before the screen is made, which reads its
            // sink once; the clock starts at the request.
            let opened = cx.update(|app| {
                window
                    .update(app, |main, window, cx| {
                        main.set_history_points(Some(moments.history_sink()));
                        main.set_file_view_points(Some(moments.file_sink()));
                        let id = main.active_page()?;
                        let start = main.head_of_page(id, cx)?;
                        let asked = Instant::now();
                        main.open_file_history(file.as_bytes(), start, ViewKind::Diff, window, cx)
                            .then_some(asked)
                    })
                    .ok()
                    .flatten()
            });
            let Some(asked_list) = opened else {
                done.set(true);
                fail(&ready.run, &done_exit, HISTORY_NOT_SHOWN);
                return;
            };
            let list_over = poll_until(cx, asked_list, &done, |_| {
                moments.list_complete.get().is_some()
            })
            .await;
            if list_over.is_none() {
                return;
            }
            let entries = cx.update(|app| {
                let history = window.read(app).ok().and_then(|main| main.history_view())?;
                let model = history.read(app).model();
                (matches!(model.status(), Status::Complete)
                    && model.row_count() > 0
                    && moments.first_entry.get().is_some())
                .then(|| model.row_count() as u64)
            });
            let Some(entries) = entries else {
                done.set(true);
                fail(&ready.run, &done_exit, HISTORY_NOT_SHOWN);
                return;
            };

            // Phase 2: the File side with the blame on, both switches off.
            let asked_file = cx.update(|app| {
                window
                    .update(app, |main, _, cx| {
                        let history = main.history_view()?;
                        let file_view = main.history_file_view()?;
                        let asked = Instant::now();
                        file_view.update(cx, |view, cx| view.set_blame(true, cx));
                        history.update(cx, |history, cx| history.set_view_kind(ViewKind::File, cx));
                        Some(asked)
                    })
                    .ok()
                    .flatten()
            });
            let Some(asked_file) = asked_file else {
                done.set(true);
                fail(&ready.run, &done_exit, FILE_NOT_SHOWN);
                return;
            };
            let file_failed = Cell::new(false);
            let shown = poll_until(cx, asked_file, &done, |app| {
                if moments.blame_complete.get().is_some() {
                    return true;
                }
                let Some(view) = window
                    .read(app)
                    .ok()
                    .and_then(|main| main.history_file_view())
                else {
                    file_failed.set(true);
                    return true;
                };
                let view = view.read(app);
                if matches!(view.shown(), Shown::Notice(_))
                    || matches!(
                        view.blame_status(),
                        BlameStatus::Failed(_) | BlameStatus::Stopped
                    )
                {
                    file_failed.set(true);
                    return true;
                }
                false
            })
            .await;
            if shown.is_none() {
                return;
            }
            done.set(true);
            let figures = cx.update(|app| {
                let view = window
                    .read(app)
                    .ok()
                    .and_then(|main| main.history_file_view())?;
                let view = view.read(app);
                let Shown::Text { lines } = view.shown() else {
                    return None;
                };
                let blamed = view.gutter().map_or(0, |gutter| gutter.attributed_lines());
                Some((lines, blamed))
            });
            let (Some((lines, blamed)), false) = (figures, file_failed.get()) else {
                fail(&ready.run, &done_exit, FILE_NOT_SHOWN);
                return;
            };

            // Phase 3: idle, with everything shown.
            let idle_started = Instant::now();
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;
            // After the idle stretch, so that the memory sample and the five moments are what they
            // were: one full lane-colour lookup of the blamed commits.
            let lane = cx.update(|app| lane_lookup_once(window, app));
            let mut report = ready_report(&ready)
                .with("idle_seconds", seconds)
                .with("history_file", file)
                .with(
                    "history_first_entry_ms",
                    between(asked_list, moments.first_entry.get()),
                )
                .with(
                    "history_list_complete_ms",
                    between(asked_list, moments.list_complete.get()),
                )
                .with("history_entries", entries)
                .with("history_text_ms", between(asked_file, moments.text.get()))
                .with(
                    "history_first_blame_ms",
                    between(asked_file, moments.first_blame.get()),
                )
                .with(
                    "history_blame_complete_ms",
                    between(asked_file, moments.blame_complete.get()),
                )
                .with("history_file_lines", u64::from(lines))
                .with("history_blamed_lines", u64::from(blamed))
                .with(
                    "history_blame_settle_ms",
                    SELECTION_SETTLE.as_millis() as u64,
                )
                .with(
                    "history_idle_started_ms",
                    between(ready.run.t0, Some(idle_started)),
                );
            if let Some(lane) = lane {
                report = report
                    .with("history_lane_lookup_ms", lane.ms)
                    .with("history_lane_lookup_commits", lane.commits)
                    .with("history_lane_lookup_found", lane.found)
                    .with("history_lane_lookup_rows", lane.rows);
            }
            cx.update(|app| finish_ok(&ready, report, &done_exit, app));
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME, Run};
    use crate::visual::RunDrawn as _;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// The path the file has at the end, and before its move.
    const FILE: &str = "src/graph/layout.rs";
    const OLD_FILE: &str = "src/core/graph_layout.rs";
    const LINES: usize = 40;
    /// Commits that change the file: its creation, four edits, the move, two more edits.
    const COMMITS: u64 = 8;

    /// A real repository with one file of `LINES` lines that eight commits change, moved once, and
    /// a commit of another file on top.
    fn long_file_repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-bench-history-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/core")).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let body = |revision: usize| -> String {
            (0..LINES)
                .map(|n| {
                    format!(
                        "line {n} of the file, revision {}\n",
                        if n % 5 == revision % 5 { revision } else { 0 }
                    )
                })
                .collect()
        };
        std::fs::write(dir.join(OLD_FILE), body(0)).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "create the file"]);
        for revision in 1..=4 {
            std::fs::write(dir.join(OLD_FILE), body(revision)).unwrap();
            git(&dir, &["commit", "-q", "-am", &format!("edit {revision}")]);
        }
        std::fs::create_dir_all(dir.join("src/graph")).unwrap();
        git(&dir, &["mv", OLD_FILE, FILE]);
        git(&dir, &["commit", "-q", "-m", "move the file"]);
        for revision in 5..=6 {
            std::fs::write(dir.join(FILE), body(revision)).unwrap();
            git(&dir, &["commit", "-q", "-am", &format!("edit {revision}")]);
        }
        std::fs::write(dir.join("other.txt"), "other").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "another file"]);
        dir
    }

    fn run_on(folder: &Path, file: &str, out: &Path) -> Run {
        Run {
            scenario: "history",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: Some(1),
            launch_epoch_ms: Some(1),
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: Vec::new(),
            file: Some(file.to_owned()),
        }
    }

    fn read(out: &Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    /// Lets time pass, the threads work and the window draw, as the platform does, until `done`.
    fn run_frames(
        cx: &mut TestAppContext,
        window: WindowHandle<crate::MainView>,
        limit: Duration,
        what: &str,
        mut done: impl FnMut(&mut TestAppContext) -> bool,
    ) {
        let started = Instant::now();
        while !done(cx) {
            cx.run_drawn();
            cx.advance_clock(Duration::from_millis(2));
            // The end of a run quits the application, and its window with it.
            if done(cx) {
                break;
            }
            VisualTestContext::from_window(window.into(), cx).update(|window, app| {
                window.draw(app);
            });
            assert!(started.elapsed() < limit, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
        cx.run_drawn();
    }

    fn ms(json: &str, key: &str) -> f64 {
        field(json, key).parse().unwrap()
    }

    #[gpui::test]
    fn the_list_the_text_and_the_blame_are_timed_and_the_window_is_left_showing_them(
        cx: &mut TestAppContext,
    ) {
        let folder = long_file_repo("ok");
        let out = temp_path("history-ok");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        let main = window.root(cx).unwrap();
        cx.update(|cx| history_with(run_on(&folder, FILE, &out), window, cx, exits.exit()));
        run_frames(cx, window, Duration::from_secs(60), "the result", |_| {
            out.exists()
        });
        let json = read(&out);
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        assert_eq!(field(&json, "scenario"), "\"history\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "history_file"), format!("\"{FILE}\""));
        // The list: every commit that changed the file, the move included.
        assert_eq!(field(&json, "history_entries"), COMMITS.to_string());
        // The text and the blame: every line of the file.
        assert_eq!(field(&json, "history_file_lines"), LINES.to_string());
        assert_eq!(field(&json, "history_blamed_lines"), LINES.to_string());
        // The five times are from their request: the list from the open, the others from the
        // request of the File side with the blame on.
        let first_entry = ms(&json, "history_first_entry_ms");
        let list = ms(&json, "history_list_complete_ms");
        let text = ms(&json, "history_text_ms");
        let first_blame = ms(&json, "history_first_blame_ms");
        let blame = ms(&json, "history_blame_complete_ms");
        assert!(
            0.0 < first_entry && first_entry <= list,
            "{first_entry} {list}"
        );
        assert!(0.0 < text && text <= first_blame, "{text} {first_blame}");
        assert!(first_blame <= blame, "{first_blame} {blame}");
        // The blame starts only after the settle time of a selection (the product's, not the
        // benchmark's), and the result says so.
        assert_eq!(field(&json, "history_blame_settle_ms"), "200");
        // The idle stretch starts after the last of them, and is the one asked for.
        assert!(ms(&json, "history_idle_started_ms") > 0.0);
        assert_eq!(field(&json, "idle_seconds"), "1");
        // One full lane-colour lookup of the blamed commits, after the blame is complete: the
        // distinct commits asked about, how many the graph has a lane for (every commit of this
        // history is on a branch), and the time of the call.
        let asked: u64 = field(&json, "history_lane_lookup_commits").parse().unwrap();
        assert!((1..=COMMITS).contains(&asked), "{asked}");
        assert_eq!(field(&json, "history_lane_lookup_found"), asked.to_string());
        assert_eq!(field(&json, "history_lane_lookup_rows"), "9");
        assert!(ms(&json, "history_lane_lookup_ms") >= 0.0);
        // No folder of the machine in the result.
        assert!(!json.contains("gitmedussa-bench-history"), "{json}");
        // The window is left as the memory figure wants it: the history open, on the File side,
        // the blame on and complete.
        let (history, file_view) = main.read_with(cx, |main, _| {
            (
                main.history_view().unwrap(),
                main.history_file_view().unwrap(),
            )
        });
        assert_eq!(
            history.read_with(cx, |h, _| h.view_kind()),
            crate::history::ViewKind::File
        );
        assert!(file_view.read_with(cx, |v, _| v.blame_on() && !v.moved() && !v.copied()));
        assert_eq!(
            file_view.read_with(cx, |v, _| v.blame_status()),
            crate::history::file_view::view::BlameStatus::Done
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[gpui::test]
    fn a_file_with_no_history_ends_the_run_with_a_failure_and_no_figures(cx: &mut TestAppContext) {
        let folder = long_file_repo("none");
        let out = temp_path("history-none");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        cx.update(|cx| {
            history_with(
                run_on(&folder, "src/no/such/file.rs", &out),
                window,
                cx,
                exits.exit(),
            )
        });
        run_frames(cx, window, Duration::from_secs(60), "the result", |_| {
            out.exists()
        });
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"history-not-shown\"");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(!json.contains("gitmedussa-bench-history"), "{json}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[gpui::test]
    fn a_file_that_is_gone_at_head_ends_the_run_with_a_failure_at_the_file_side(
        cx: &mut TestAppContext,
    ) {
        let folder = long_file_repo("gone");
        git(&folder, &["rm", "-q", FILE]);
        git(&folder, &["commit", "-q", "-m", "remove the file"]);
        let out = temp_path("history-gone");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        cx.update(|cx| history_with(run_on(&folder, FILE, &out), window, cx, exits.exit()));
        run_frames(cx, window, Duration::from_secs(60), "the result", |_| {
            out.exists()
        });
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"file-view-failed\"");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A source that never answers: the list never ends.
    struct Silent;

    impl crate::history::HistorySource for Silent {
        fn start_log(&mut self, _: gitmedussa_core::FileLogRequest, _: crate::history::Sender) {}
        fn start_later(
            &mut self,
            _: gitmedussa_core::LaterCommitsRequest,
            _: crate::history::Sender,
        ) {
        }
        fn start_sides(&mut self, _: crate::history::SidesJob, _: crate::history::Sender) {}
        fn stop(&mut self) {}
    }

    #[gpui::test]
    fn a_list_that_never_ends_ends_the_run_with_a_timeout(cx: &mut TestAppContext) {
        let folder = long_file_repo("timeout");
        let out = temp_path("history-timeout");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        window
            .update(cx, |main, _, _| {
                main.set_history_source(std::rc::Rc::new(|_| Box::new(Silent)))
            })
            .unwrap();
        cx.update(|cx| history_with(run_on(&folder, FILE, &out), window, cx, exits.exit()));
        // Until the screen is open (the load and the first rows come first); then the time passes.
        run_frames(cx, window, Duration::from_secs(60), "the screen", |cx| {
            cx.update(|app| window.read(app).is_ok_and(|main| main.has_history()))
        });
        cx.advance_clock(HISTORY_TIMEOUT + Duration::from_secs(1));
        cx.run_drawn();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert!(field(&json, "error").contains("60 s"), "{json}");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
        let _ = std::fs::remove_dir_all(folder);
    }
}
