//! Scenario `change-to-view`: the time from a file change in the work tree of an open repository to
//! the view showing it. Recorded, never gated.

use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEF: ScenarioDef = ScenarioDef {
    name: "change-to-view",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_change,
};

/// How much is repeated and how long it waits.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub reps: usize,
    pub warmups: usize,
    pub settle: Duration,
    pub step_limit: Duration,
    pub stamp_wait: Duration,
    pub total_limit: Duration,
}

impl Plan {
    pub fn official() -> Plan {
        Plan {
            reps: 5,
            warmups: 1,
            settle: Duration::from_secs(2),
            step_limit: Duration::from_secs(20),
            stamp_wait: Duration::from_secs(5),
            total_limit: Duration::from_secs(120),
        }
    }

    #[cfg(test)]
    pub fn test() -> Plan {
        Plan {
            reps: 2,
            warmups: 1,
            settle: Duration::from_millis(20),
            step_limit: Duration::from_secs(60),
            stamp_wait: Duration::from_secs(5),
            total_limit: Duration::from_secs(600),
        }
    }
}

/// The folder of the run's marks, next to its result file.
pub(crate) fn sync_dir(out: &Path) -> PathBuf {
    out.to_owned()
}

fn run_change(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    change(run, window, cx, super::real_exit(), Plan::official());
}

pub(crate) fn change(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
    plan: Plan,
) {
    let _ = (run, window, cx, exit, plan);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use gpui::{TestAppContext, WindowHandle};
    use std::time::Instant;

    #[test]
    fn the_marks_folder_is_the_result_file_with_a_sync_extension() {
        assert_eq!(
            sync_dir(Path::new("runs/change-to-view-01.json")),
            PathBuf::from("runs/change-to-view-01.sync")
        );
        assert_eq!(
            sync_dir(Path::new("/tmp/r.json")),
            PathBuf::from("/tmp/r.sync")
        );
    }

    #[test]
    fn the_official_plan_repeats_enough_for_a_median_and_a_worst() {
        let plan = Plan::official();
        assert_eq!((plan.reps, plan.warmups), (5, 1));
        assert!(plan.settle >= Duration::from_secs(2));
    }

    fn run_on(folder: &Path, out: &Path) -> Run {
        Run {
            scenario: "change-to-view",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
            launch_epoch_ms: None,
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k".to_owned()),
        }
    }

    /// What the script's helper does (`tools/bench/bench_helpers.py drive`): for each mark
    /// `ready-<i>`, make a new file in the work tree, then publish the clock reading taken just
    /// before as `t-<i>`. With `publish` false the readings are never published.
    fn driver(sync: PathBuf, repo: PathBuf, publish: bool) -> std::thread::JoinHandle<usize> {
        std::thread::spawn(move || {
            let started = Instant::now();
            let mut answered = 0;
            while started.elapsed() < Duration::from_secs(120) {
                if sync.join("done").exists() {
                    break;
                }
                if sync.join(format!("ready-{answered}")).exists() {
                    let stamp = super::super::epoch_ms_now();
                    std::fs::write(
                        repo.join(format!("gitmedussa-bench-change-{answered}.txt")),
                        "x",
                    )
                    .unwrap();
                    if publish {
                        let tmp = sync.join(format!("t-{answered}.tmp"));
                        std::fs::write(&tmp, format!("{stamp:.3}")).unwrap();
                        std::fs::rename(tmp, sync.join(format!("t-{answered}"))).unwrap();
                    }
                    answered += 1;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            answered
        })
    }

    /// Runs the scenario on a real repository, with the product's real watcher and reads, and the
    /// stand-in for the script's helper, until its result is written.
    fn on_real(
        name: &str,
        plan: Plan,
        publish: bool,
        cx: &mut TestAppContext,
    ) -> (String, Vec<i32>, PathBuf) {
        let folder = real_repo(name, false);
        let out = temp_path(name);
        let sync = sync_dir(&out);
        let _ = std::fs::remove_dir_all(&sync);
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        let helper = driver(sync.clone(), folder.clone(), publish);
        cx.update(|cx| change(run_on(&folder, &out), window, cx, exits.exit(), plan));
        pump(cx, window, &out);
        cx.run_until_parked();
        assert!(out.exists(), "the scenario did not finish");
        // Let the stand-in stop, then read what it did.
        std::fs::write(sync.join("done"), "").ok();
        let made = helper.join().unwrap();
        let json = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        let files = std::fs::read_dir(&folder)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("gitmedussa-bench-change-")
            })
            .count();
        assert_eq!(files, made, "one new file for each mark answered");
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&sync);
        (json, exits.codes(), folder)
    }

    /// Lets the window draw and its threads work until the result is written (or about 20 s).
    fn pump(cx: &mut TestAppContext, window: WindowHandle<MainView>, out: &Path) {
        for _ in 0..10_000 {
            cx.run_until_parked();
            window.update(cx, |_, window, _| window.refresh()).unwrap();
            cx.executor().advance_clock(Duration::from_millis(1));
            if out.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn numbers(json: &str, key: &str) -> Vec<f64> {
        let raw = field(json, key);
        let inner = raw.trim_start_matches('[').trim_end_matches(']');
        if inner.is_empty() {
            return vec![];
        }
        inner.split(", ").map(|n| n.parse().unwrap()).collect()
    }

    #[gpui::test]
    fn a_new_file_in_the_work_tree_is_timed_to_the_view_showing_it(cx: &mut TestAppContext) {
        let plan = Plan::test();
        let (json, exits, folder) = on_real("change-ok", plan.clone(), true, cx);
        assert!(exits.is_empty(), "{exits:?}");
        assert_eq!(field(&json, "scenario"), "\"change-to-view\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "3");
        assert_eq!(field(&json, "automatic_refresh_off"), "false");
        assert_eq!(field(&json, "change_reps"), plan.reps.to_string());
        assert_eq!(field(&json, "change_warmups"), plan.warmups.to_string());
        assert_eq!(
            field(&json, "change_settle_ms"),
            plan.settle.as_millis().to_string()
        );
        let state = numbers(&json, "change_to_state_ms");
        let view = numbers(&json, "change_to_view_ms");
        assert_eq!((state.len(), view.len()), (plan.reps, plan.reps), "{json}");
        for (state, view) in state.iter().zip(&view) {
            assert!(*state > 0.0, "the change takes time: {state}");
            assert!(
                view >= state,
                "the view cannot show it before the state: {view} {state}"
            );
            assert!(*view < 30_000.0, "{view}");
        }
        assert!(
            !json.contains(&*folder.to_string_lossy()),
            "no folder: {json}"
        );
    }

    #[gpui::test]
    fn a_change_that_never_reaches_the_view_times_out_with_a_fixed_message(
        cx: &mut TestAppContext,
    ) {
        let plan = Plan {
            step_limit: Duration::from_millis(400),
            ..Plan::test()
        };
        // Nobody makes the change: the mark is there and nothing happens.
        let folder = real_repo("change-timeout", false);
        let out = temp_path("change-timeout");
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        cx.update(|cx| change(run_on(&folder, &out), window, cx, exits.exit(), plan));
        pump(cx, window, &out);
        let json = std::fs::read_to_string(&out).expect("a result");
        let _ = std::fs::remove_file(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert_eq!(field(&json, "commits"), "null");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
        assert!(sync_dir(&out).join("ready-0").exists(), "the mark was made");
        let _ = std::fs::remove_dir_all(sync_dir(&out));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[gpui::test]
    fn a_clock_reading_that_never_comes_is_a_sync_failure(cx: &mut TestAppContext) {
        let plan = Plan {
            stamp_wait: Duration::from_millis(300),
            ..Plan::test()
        };
        let (json, exits, _) = on_real("change-nostamp", plan, false, cx);
        assert_eq!(field(&json, "status"), "\"sync-failed\"");
        assert_eq!(exits.len(), 1);
        assert_eq!(exits[0], EXIT_LOAD_FAILED);
    }
}
