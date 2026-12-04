//! The scenarios that run on a repository: `first-rows` and `scroll`, and `idle` when it is given
//! `--repo`. Their names are the ones the analysis reads for the gates (`tools/bench/analyze.py`).
//!
//! PLACEHOLDERS in this commit: the functions do nothing yet.

use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

/// First rows of the repository drawn, warm start. Result field `first_rows_since_launch_ms`: the
/// launcher's clock to the first frame that shows commit rows, which is not the empty "loading"
/// frame that `since_launch_ms` measures.
pub const FIRST_ROWS: ScenarioDef = ScenarioDef {
    name: "first-rows",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_first_rows,
};

/// The automated scroll over the repository for `--seconds` seconds (300 for the gate). Result
/// field `frame_ms`: the interval of every frame.
pub const SCROLL: ScenarioDef = ScenarioDef {
    name: "scroll",
    takes_seconds: true,
    repo: RepoUse::Required,
    run: run_scroll,
};

fn run_first_rows(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    first_rows(run, window, cx, super::real_exit());
}

fn run_scroll(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    scroll(run, window, cx, super::real_exit());
}

pub fn first_rows(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App, _exit: Exit) {}

pub fn scroll(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App, _exit: Exit) {}

/// `idle` on a repository.
pub fn idle(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App, _exit: Exit) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use crate::{open_main_window_with_loader, Session, StartState};
    use gitmedussa_core::{Error, LoadEvent};
    use gpui::TestAppContext;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const DATASET: &str = "synthetic-100k";

    fn repo_run(scenario: &'static str, seconds: Option<u64>, out: &std::path::Path) -> Run {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        Run {
            scenario,
            t0: Instant::now(),
            out: out.to_owned(),
            seconds,
            launch_epoch_ms: Some(now - 5),
            repo: Some(fake_repo()),
            dataset: Some(DATASET.to_owned()),
        }
    }

    fn read(out: &std::path::Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    fn advance(cx: &mut TestAppContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    // ---- first-rows ------------------------------------------------------------------------

    #[gpui::test]
    fn first_rows_writes_the_figures_of_a_finished_load(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let json = read(&out);
        assert!(exits.codes().is_empty());
        assert_eq!(field(&json, "scenario"), "\"first-rows\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "2000");
        assert!(field(&json, "first_frame_ms").parse::<f64>().unwrap() >= 0.0);
        assert!(
            field(&json, "first_rows_since_launch_ms")
                .parse::<f64>()
                .unwrap()
                >= 5.0
        );
        let rows_ms = field(&json, "first_rows_ms").parse::<f64>().unwrap();
        let loaded_ms = field(&json, "load_finished_ms").parse::<f64>().unwrap();
        assert!(rows_ms >= 0.0 && loaded_ms >= 0.0);
        assert!(field(&json, "window_width").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "window_height").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "scale_factor").parse::<f64>().unwrap() > 0.0);
        assert!(matches!(
            field(&json, "window_active").as_str(),
            "true" | "false"
        ));
        assert!(
            !json.contains("lumen-notes"),
            "no folder in a result: {json}"
        );
    }

    #[gpui::test]
    fn first_rows_waits_for_the_load_to_finish(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-wait");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert!(
            !out.exists(),
            "the rows are drawn, the load is not finished"
        );
        send_all(&tx, load_events(100, 500, 100, 500, true));
        cx.run_until_parked();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "commits"), "500");
        let rows_ms = field(&json, "first_rows_ms").parse::<f64>().unwrap();
        let loaded_ms = field(&json, "load_finished_ms").parse::<f64>().unwrap();
        assert!(loaded_ms >= rows_ms, "{loaded_ms} {rows_ms}");
    }

    fn assert_failed(json: &str, status: &str) {
        assert_eq!(field(json, "status"), format!("\"{status}\""), "{json}");
        assert_eq!(field(json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(
            field(json, "commits"),
            "null",
            "a failed run counts nothing"
        );
        assert!(!json.contains("first_rows_since_launch_ms\": 1"), "{json}");
    }

    #[gpui::test]
    fn a_failed_load_ends_the_run_with_a_failure_that_does_not_name_the_folder(
        cx: &mut TestAppContext,
    ) {
        let out = temp_path("first-rows-failed");
        let exits = Exits::default();
        let mut events = load_events(0, 100, 100, 500, false);
        events.push(LoadEvent::Failed(Error::GitIo {
            command: "git log".to_string(),
            detail: "fatal: cannot open /home/tester/secret-repo/.git".to_string(),
        }));
        let (window, _tx) = open_repo_window(cx, events);
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let json = read(&out);
        assert_failed(&json, "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(
            !json.contains("tester") && !json.contains("secret"),
            "{json}"
        );
        assert!(!json.contains("lumen"), "{json}");
    }

    #[gpui::test]
    fn a_loader_that_ends_without_finishing_is_a_failed_load(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-dropped");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert!(!out.exists());
        drop(tx);
        cx.run_until_parked();
        assert_failed(&read(&out), "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_load_that_finds_no_commits_is_not_a_result(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-empty");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, load_events(0, 0, 1, 0, true));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_load_that_never_finishes_times_out_with_the_frame_exit_code(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-timeout");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 40_000);
        assert!(exits.codes().is_empty() && !out.exists(), "not yet");
        advance(cx, 10_000);
        assert_failed(&read(&out), "timeout");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }

    #[gpui::test]
    fn a_window_that_shows_the_welcome_screen_is_never_a_repository_result(
        cx: &mut TestAppContext,
    ) {
        let out = temp_path("first-rows-welcome");
        let exits = Exits::default();
        cx.update(crate::bind_graph_keys);
        let window = cx.update(|cx| {
            open_main_window_with_loader(
                StartState::Welcome,
                None,
                Rc::new(|_| Session::injected().1),
                cx,
            )
        });
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "repository-not-open");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_window_that_shows_another_folder_is_never_the_result_of_this_run(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-other");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(100));
        let run = Run {
            repo: Some(PathBuf::from("projects").join("another")),
            ..repo_run("first-rows", None, &out)
        };
        cx.update(|cx| first_rows(run, window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "repository-not-open");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    // ---- idle on a repository ----------------------------------------------------------------

    #[gpui::test]
    fn idle_on_a_repository_starts_counting_when_the_load_has_finished(cx: &mut TestAppContext) {
        let out = temp_path("idle-repo");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 20, 20, 50, false));
        cx.update(|cx| idle(repo_run("idle", Some(30), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 31_000);
        assert!(
            !out.exists(),
            "the load is not finished: the idle time has not begun"
        );
        send_all(&tx, load_events(20, 50, 30, 50, true));
        cx.run_until_parked();
        advance(cx, 29_900);
        assert!(!out.exists(), "still idle");
        advance(cx, 200);
        let json = read(&out);
        assert_eq!(field(&json, "scenario"), "\"idle\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "idle_seconds"), "30");
        assert_eq!(field(&json, "commits"), "50");
        assert!(field(&json, "window_width").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "scale_factor").parse::<f64>().unwrap() > 0.0);
        assert!(exits.codes().is_empty());
    }

    // ---- scroll ----------------------------------------------------------------------------

    /// Delivers `count` frames, `ms` apart, and returns the highest scroll position seen.
    fn frames(
        cx: &mut TestAppContext,
        window: WindowHandle<MainView>,
        count: usize,
        ms: u64,
    ) -> f32 {
        let graph = window
            .update(cx, |main, _, _| main.graph().unwrap())
            .unwrap();
        let mut highest = 0.0f32;
        for _ in 0..count {
            cx.executor().advance_clock(Duration::from_millis(ms));
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap();
            cx.run_until_parked();
            highest = highest.max(graph.read_with(cx, |graph, _| graph.scroll_top()));
        }
        highest
    }

    #[gpui::test]
    fn scroll_drives_the_list_frame_by_frame_and_writes_every_interval(cx: &mut TestAppContext) {
        let out = temp_path("scroll-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(5_000));
        cx.update(|cx| scroll(repo_run("scroll", Some(3), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 300, 8);
        assert!(!out.exists(), "2.4 s of 3 s");
        let highest = highest.max(frames(cx, window, 100, 8));
        let json = read(&out);
        assert!(highest > 100.0, "the list moved: {highest}");
        assert_eq!(field(&json, "scenario"), "\"scroll\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "5000");
        assert_eq!(field(&json, "scroll_seconds"), "3");
        assert_eq!(field(&json, "frames_dropped"), "0");
        assert!(
            field(&json, "first_rows_since_launch_ms")
                .parse::<f64>()
                .unwrap()
                >= 5.0
        );
        let list = field(&json, "frame_ms");
        let ms: Vec<f64> = list
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|v| v.parse().unwrap())
            .collect();
        assert!((370..=380).contains(&ms.len()), "{} frames", ms.len());
        assert!(ms.iter().all(|v| (7.9..8.1).contains(v)), "{ms:?}");
        assert!(exits.codes().is_empty());
    }

    #[gpui::test]
    fn scroll_makes_its_jumps_across_the_history(cx: &mut TestAppContext) {
        let out = temp_path("scroll-jumps");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(5_000));
        cx.update(|cx| scroll(repo_run("scroll", Some(30), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 960, 33);
        assert!(
            highest > 20_000.0,
            "a jump to the middle of 5,000 rows: {highest}"
        );
        assert_eq!(field(&read(&out), "status"), "\"ok\"");
    }

    #[gpui::test]
    fn scroll_gives_up_when_no_frame_comes(cx: &mut TestAppContext) {
        let out = temp_path("scroll-hidden");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(500));
        cx.update(|cx| scroll(repo_run("scroll", Some(10), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 39_000);
        assert!(
            exits.codes().is_empty() && !out.exists(),
            "not before the grace is over"
        );
        advance(cx, 2_000);
        assert_failed(&read(&out), "timeout");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }

    #[gpui::test]
    fn scroll_does_not_start_before_the_load_has_finished(cx: &mut TestAppContext) {
        let out = temp_path("scroll-wait");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| scroll(repo_run("scroll", Some(2), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 400, 8);
        assert_eq!(highest, 0.0, "nothing scrolls while the load runs");
        send_all(&tx, load_events(100, 500, 100, 500, true));
        cx.run_until_parked();
        let highest = frames(cx, window, 300, 8);
        assert!(highest > 0.0);
        assert_eq!(field(&read(&out), "commits"), "500");
    }
}
