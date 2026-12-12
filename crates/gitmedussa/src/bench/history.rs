//! Scenario `history`: the file history screen and the blame, timed. Recorded, never gated.
//! (Stub: the run is written test-first, see the commits that follow.)

use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};
use std::time::Duration;

pub const DEF: ScenarioDef = ScenarioDef {
    name: "history",
    takes_seconds: true,
    repo: RepoUse::File,
    run: run_history,
};

/// How long the two phases (the list, then the text and the blame) may take. Under the 60 s the
/// script's killer allows on top of the nominal time.
#[allow(dead_code)] // Red: the run reads it in the next commit.
pub const HISTORY_TIMEOUT: Duration = Duration::from_secs(60);

fn run_history(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    history_with(run, window, cx, super::real_exit());
}

pub(super) fn history_with(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App, _exit: Exit) {
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{Run, EXIT_LOAD_FAILED, EXIT_NO_FRAME};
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
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(2));
            VisualTestContext::from_window(window.into(), cx).update(|window, app| {
                let needed = window.draw(app);
                needed.clear(app);
            });
            assert!(started.elapsed() < limit, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
        cx.run_until_parked();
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
        // No folder of the machine in the result.
        assert!(!json.contains("gitmedussa-bench-history"), "{json}");
        // The window is left as the memory figure wants it: the history open, on the File side,
        // the blame on and complete.
        let (history, file_view) = window
            .update(cx, |main, _, _| {
                (
                    main.history_view().unwrap(),
                    main.history_file_view().unwrap(),
                )
            })
            .unwrap();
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
    fn a_window_that_draws_nothing_ends_the_run_with_a_timeout(cx: &mut TestAppContext) {
        let folder = long_file_repo("timeout");
        let out = temp_path("history-timeout");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        cx.update(|cx| history_with(run_on(&folder, FILE, &out), window, cx, exits.exit()));
        // Frames until the screen is open (the load and the first rows come first), then none:
        // the points of the screen, told after a presented frame, never come.
        run_frames(cx, window, Duration::from_secs(60), "the screen", |cx| {
            cx.update(|app| window.read(app).is_ok_and(|main| main.has_history()))
        });
        cx.executor()
            .advance_clock(HISTORY_TIMEOUT + Duration::from_secs(1));
        cx.run_until_parked();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
        let _ = std::fs::remove_dir_all(folder);
    }
}
