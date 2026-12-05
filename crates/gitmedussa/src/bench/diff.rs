//! Scenario `diff`: what the diff feature costs. Recorded beside the gates, never gated.
//!
//! STUB: the tests come first.

use super::{RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "diff",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_diff,
};

fn run_diff(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App) {}

pub(crate) const FIXTURE_TYPICAL: &str = "";
pub(crate) const FIXTURE_NEAR_LIMIT: &str = "";
pub(crate) const FIXTURE_FORCED: &str = "";

#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub reps: usize,
    pub warmups: usize,
    pub cycles: usize,
    pub settle: std::time::Duration,
}

impl Plan {
    pub fn official() -> Plan {
        Plan { reps: 0, warmups: 0, cycles: 0, settle: std::time::Duration::ZERO }
    }
    pub fn test() -> Plan {
        Plan::official()
    }
}

pub(crate) fn diff(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App, _exit: super::Exit, _plan: Plan) {}

/// The footprint in bytes in the text `footprint` prints.
pub(crate) fn parse_footprint(_text: &str) -> Option<u64> {
    None
}

/// How many processes named `git` have `pid` as their parent, in the output of
/// `ps -A -o ppid=,comm=`.
pub(crate) fn count_git_children(_ps: &str, _pid: u32) -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::{field, temp_path, Exits};
    use crate::bench::{EXIT_LOAD_FAILED, Run};
    use crate::{open_main_window_with_options, real_loader, Session, StartState};
    use gitmedussa_testrepo::{DiffFixtures, Options};
    use gpui::TestAppContext;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    #[test]
    fn the_footprint_is_the_number_before_the_unit_of_the_footprint_line() {
        let text = "gitmedussa [4242]: 64-bit    Footprint: 123456789 B (16384 bytes per page)\n\n  Dirty  Clean\n";
        assert_eq!(parse_footprint(text), Some(123_456_789));
        assert_eq!(parse_footprint("Footprint: 7 B\n"), Some(7));
        assert_eq!(parse_footprint("nothing here"), None);
        assert_eq!(parse_footprint("Footprint: lots B"), None);
        assert_eq!(parse_footprint(""), None);
    }

    #[test]
    fn only_the_processes_named_git_that_are_children_of_the_pid_are_counted() {
        let ps = "\
  1 /sbin/launchd
 77 /usr/bin/git
 77 /Library/Developer/CommandLineTools/usr/bin/git
 77 /Applications/gitmedussa
 77 /usr/bin/gitk
 78 /usr/bin/git
770 /usr/bin/git
 77 git
";
        assert_eq!(count_git_children(ps, 77), 3);
        assert_eq!(count_git_children(ps, 78), 1);
        assert_eq!(count_git_children(ps, 5), 0);
        assert_eq!(count_git_children("", 77), 0);
        assert_eq!(count_git_children("garbage\n\n 77\n", 77), 0);
    }

    #[test]
    fn the_fixture_paths_are_the_generators() {
        assert_eq!(super::FIXTURE_TYPICAL, gitmedussa_testrepo::FIXTURE_TYPICAL);
        assert_eq!(
            super::FIXTURE_NEAR_LIMIT,
            gitmedussa_testrepo::FIXTURE_NEAR_LIMIT
        );
        assert_eq!(super::FIXTURE_FORCED, gitmedussa_testrepo::FIXTURE_FORCED);
    }

    #[test]
    fn the_official_plan_repeats_enough_to_give_a_median_and_a_growth() {
        let plan = Plan::official();
        assert!(plan.reps >= 5 && plan.cycles >= 5 && plan.warmups >= 1);
        assert!(plan.settle >= Duration::from_secs(2));
    }

    // ---- the scenario, on a real repository, with the product's window and worker -------------

    fn git(folder: &std::path::Path, args: &[&str]) {
        assert!(std::process::Command::new("git")
            .args(args)
            .current_dir(folder)
            .status()
            .expect("git runs")
            .success());
    }

    /// A small repository; with `fixtures`, the diff fixtures of the generator on top. The
    /// forced file is just over the product's limit of 20,000 lines on both sides together.
    fn repository(name: &str, fixtures: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-bench-diff-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        gitmedussa_testrepo::generate(
            &dir,
            &Options {
                diff_fixtures: fixtures.then_some(DiffFixtures {
                    typical_lines: 150,
                    near_limit_lines_per_side: 6_000,
                    forced_lines_per_side: 11_000,
                }),
                ..Options::small(40)
            },
        )
        .unwrap();
        git(&dir, &["status", "--porcelain"]);
        dir
    }

    fn run_on(folder: &std::path::Path, out: &std::path::Path) -> Run {
        Run {
            scenario: "diff",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
            launch_epoch_ms: None,
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k-diff".to_owned()),
        }
    }

    /// Runs the scenario until it has written its result or ended the process.
    fn drive(folder: &std::path::Path, name: &str, cx: &mut TestAppContext) -> (String, Vec<i32>) {
        cx.update(|cx| {
            crate::bind_graph_keys(cx);
            crate::bind_diff_keys(cx);
        });
        cx.executor().allow_parking();
        let out = temp_path(name);
        let exits = Exits::default();
        let window = cx.update(|cx| {
            open_main_window_with_options(
                StartState::Repository(folder.to_owned()),
                Some(Session::start(folder, gitmedussa_core::LoadOptions::default())),
                real_loader(),
                |_, _| {},
                cx,
            )
        });
        let run = run_on(folder, &out);
        let exit = exits.exit();
        cx.update(|cx| diff(run, window, cx, exit, Plan::test()));
        let started = Instant::now();
        while !out.exists() {
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(2));
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "the scenario did not finish"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        cx.run_until_parked();
        let json = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        (json, exits.codes())
    }

    fn numbers(json: &str, key: &str) -> Vec<f64> {
        let raw = field(json, key);
        let inner = raw.trim_start_matches('[').trim_end_matches(']');
        if inner.is_empty() {
            return vec![];
        }
        inner
            .split(", ")
            .map(|n| n.parse().unwrap_or(f64::NAN))
            .collect()
    }

    #[gpui::test]
    fn a_run_on_the_fixtures_times_the_list_every_file_and_the_memory_cycles(
        cx: &mut TestAppContext,
    ) {
        let folder = repository("ok", true);
        let (json, exits) = drive(&folder, "diff-ok", cx);
        let _ = std::fs::remove_dir_all(&folder);
        let plan = Plan::test();
        assert!(exits.is_empty(), "{exits:?}");
        assert_eq!(field(&json, "scenario"), "\"diff\"");
        assert_eq!(field(&json, "status"), "\"ok\"", "{json}");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k-diff\"");
        assert_eq!(field(&json, "diff_reps"), plan.reps.to_string());
        assert_eq!(field(&json, "diff_cycles"), plan.cycles.to_string());
        assert_eq!(field(&json, "fixture_files"), "3");
        for key in [
            "list_ms",
            "counts_ms",
            "plain_list_ms",
            "plain_counts_ms",
            "typical_first_lines_ms",
            "near_limit_first_lines_ms",
            "forced_toolarge_ms",
            "forced_first_lines_ms",
        ] {
            let xs = numbers(&json, key);
            assert_eq!(xs.len(), plan.reps, "{key} in {json}");
            assert!(xs.iter().all(|x| x.is_finite() && *x > 0.0), "{key}: {xs:?}");
        }
        // The list is there before its line counts are.
        for (list, counts) in numbers(&json, "list_ms")
            .iter()
            .zip(numbers(&json, "counts_ms"))
        {
            assert!(counts >= *list, "{counts} {list}");
        }
        // The layouts that were painted.
        for key in ["typical_rows", "near_limit_rows", "forced_rows"] {
            assert!(field(&json, key).parse::<u64>().unwrap() > 0, "{key}");
        }
        assert!(
            field(&json, "forced_rows").parse::<u64>().unwrap()
                > field(&json, "typical_rows").parse::<u64>().unwrap()
        );
        // Memory and processes: one reading before, one per cycle open and closed.
        for key in [
            "footprint_open_bytes",
            "footprint_closed_bytes",
            "rss_open_bytes",
            "rss_closed_bytes",
            "git_open",
            "git_closed",
        ] {
            let raw = field(&json, key);
            assert_eq!(
                raw.matches(',').count() + 1,
                plan.cycles,
                "{key} has one entry per cycle: {raw}"
            );
        }
        if cfg!(unix) {
            assert_ne!(field(&json, "rss_before_bytes"), "null");
            assert_ne!(field(&json, "git_before"), "null");
            assert!(!field(&json, "git_open").contains("null"));
        }
        assert!(
            !json.contains("gitmedussa-bench-diff"),
            "no folder in a result: {json}"
        );
        assert_eq!(field(&json, "commits"), "42");
    }

    #[gpui::test]
    fn a_repository_without_the_fixtures_is_a_failed_run_that_says_so(cx: &mut TestAppContext) {
        let folder = repository("none", false);
        let (json, exits) = drive(&folder, "diff-none", cx);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(field(&json, "status"), "\"no-fixtures\"", "{json}");
        assert_eq!(exits, vec![EXIT_LOAD_FAILED]);
        assert!(field(&json, "error").contains("fixtures"));
    }
}
