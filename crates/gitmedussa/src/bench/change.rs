//! Scenario `change-to-view`: the time from a file change in the work tree of an open repository to
//! the view showing it. Recorded, never gated.
//!
//! The product never writes to the repository. The change is made by the benchmark script's helper
//! (`tools/bench/bench_helpers.py drive`), in a throwaway copy of the data set, and the two meet
//! through a few small files in a folder next to the result file ([`sync_dir`]):
//!
//! 1. The product waits until the repository is loaded and its rows are presented, then rests
//!    ([`Plan::settle`]) so that the first reads and the watcher's start have ended.
//! 2. It notes how many changed files the view knows of, and makes the mark `ready-<i>`.
//! 3. The helper sees the mark, reads the clock, makes the new file `gitmedussa-bench-change-<i>.txt`
//!    in the work tree, and publishes the clock reading as `t-<i>` (milliseconds since the Unix epoch).
//! 4. The product, which has the watcher on and refreshes by itself, polls the view's state every
//!    millisecond until it knows of one more changed file, takes the wall clock (`change_to_state_ms`
//!    is that moment minus the helper's reading), then waits for the next presented frame with rows
//!    and takes the clock again (`change_to_view_ms`). A new file is a new state every time, so no
//!    repetition can be mistaken for the last one.
//! 5. After the last repetition it makes the mark `done`, and writes the result.
//!
//! Both sides use the wall clock of the same machine. The first repetition is dropped. A change that
//! does not show within [`Plan::step_limit`], or a reading that does not come, ends the run with a
//! failure that holds fixed text only. The result says whether the automatic refresh was off
//! (`automatic_refresh_off`): then no change would be heard and the run means nothing.

use super::repo::{fail, finish_ok, gateway, ready_report, Failure, Ready};
use super::report::Report;
use super::{deadline, epoch_ms_now, Exit, RepoUse, Run, ScenarioDef};
use super::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
use crate::{GraphView, MainView};
use gpui::{App, AsyncApp, Entity, WindowHandle};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "change-to-view",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_change,
};

/// How much is repeated and how long it waits.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    /// Timed repetitions.
    pub reps: usize,
    /// Repetitions before them whose figures are dropped.
    pub warmups: usize,
    /// How long the process rests before each change.
    pub settle: Duration,
    /// How long one change may take to reach the view.
    pub step_limit: Duration,
    /// How long the helper's clock reading may take to show once the change is seen.
    pub stamp_wait: Duration,
    /// How long the whole run may take (the script's killer allows 60 s on top of its nominal time).
    pub total_limit: Duration,
}

impl Plan {
    /// The plan of the official run: about 20 s in all on the maintainer's Mac.
    pub fn official() -> Plan {
        Plan {
            reps: 5,
            warmups: 1,
            settle: Duration::from_secs(2),
            step_limit: Duration::from_secs(20),
            stamp_wait: Duration::from_secs(5),
            total_limit: Duration::from_secs(100),
        }
    }

    /// The plan of a test: the same steps, quickly.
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

const STEP_TIMEOUT: Failure = Failure {
    status: "timeout",
    error: "a change on disk did not reach the view in time (is the window visible, and the helper running?)",
    code: EXIT_NO_FRAME,
};
const SYNC_FAILED: Failure = Failure {
    status: "sync-failed",
    error: "the marks of the run could not be written, or the helper's clock reading did not come",
    code: EXIT_LOAD_FAILED,
};
const WINDOW_GONE: Failure = Failure {
    status: "repository-not-open",
    error: "the window does not show the repository of the run",
    code: EXIT_LOAD_FAILED,
};

/// How often the view is looked at while a change is waited for.
const POLL: Duration = Duration::from_millis(1);

/// The folder of the run's marks, next to its result file: the result file with the extension
/// `sync`.
pub(crate) fn sync_dir(out: &Path) -> PathBuf {
    out.with_extension("sync")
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
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        start(ready, done_exit, plan, cx)
    });
}

/// How many changed files the view knows of: the three lists of the uncommitted row together.
fn changed(graph: &Entity<GraphView>, cx: &App) -> usize {
    graph.read(cx).uncommitted().map_or(0, |summary| {
        summary.counts.staged + summary.counts.unstaged + summary.counts.untracked
    })
}

struct Measured {
    state_ms: Vec<f64>,
    view_ms: Vec<f64>,
}

/// The wall-clock reading the helper published for repetition `rep`, if it has.
fn stamp(sync: &Path, rep: usize) -> Result<Option<f64>, Failure> {
    match std::fs::read_to_string(sync.join(format!("t-{rep}"))) {
        Ok(text) => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|t| t.is_finite())
            .map(Some)
            .ok_or(SYNC_FAILED),
        Err(_) => Ok(None),
    }
}

async fn measure(
    graph: &Entity<GraphView>,
    sync: &Path,
    plan: &Plan,
    cx: &mut AsyncApp,
) -> Result<Measured, Failure> {
    std::fs::create_dir_all(sync).map_err(|_| SYNC_FAILED)?;
    let mut measured = Measured {
        state_ms: Vec::new(),
        view_ms: Vec::new(),
    };
    for rep in 0..plan.warmups + plan.reps {
        cx.background_executor().timer(plan.settle).await;
        let before = cx.update(|app| changed(graph, app));
        std::fs::write(sync.join(format!("ready-{rep}")), b"").map_err(|_| SYNC_FAILED)?;
        let begun = Instant::now();
        // The view knows of the new file.
        let state_at = loop {
            if cx.update(|app| changed(graph, app)) > before {
                break epoch_ms_now();
            }
            if begun.elapsed() > plan.step_limit {
                return Err(STEP_TIMEOUT);
            }
            cx.background_executor().timer(POLL).await;
        };
        // And a frame that drew it has been presented.
        let shown = Rc::new(Cell::new(None));
        let cell = shown.clone();
        cx.update(|app| {
            graph.update(app, |graph, cx| {
                graph.on_first_rows_presented(cx, move |_| cell.set(Some(epoch_ms_now())))
            })
        });
        let view_at = loop {
            if let Some(at) = shown.get() {
                break at;
            }
            if begun.elapsed() > plan.step_limit {
                return Err(STEP_TIMEOUT);
            }
            cx.background_executor().timer(POLL).await;
        };
        // The helper publishes its reading after it made the file, so it may be a moment behind.
        let waited = Instant::now();
        let changed_at = loop {
            if let Some(at) = stamp(sync, rep)? {
                break at;
            }
            if waited.elapsed() > plan.stamp_wait {
                return Err(SYNC_FAILED);
            }
            cx.background_executor().timer(POLL).await;
        };
        if rep >= plan.warmups {
            measured.state_ms.push(state_at - changed_at);
            measured.view_ms.push(view_at - changed_at);
        }
    }
    Ok(measured)
}

fn start(ready: Ready, exit: Exit, plan: Plan, cx: &mut App) {
    let Ok(graph) = super::repo::open_graph(&ready.run, ready.window, cx) else {
        return fail(&ready.run, &exit, WINDOW_GONE);
    };
    let sync = sync_dir(&ready.run.out);
    let finished = Rc::new(Cell::new(false));
    deadline(
        &ready.run,
        plan.total_limit,
        finished.clone(),
        "timeout",
        format!(
            "the change-to-view run did not end within {} s",
            plan.total_limit.as_secs()
        ),
        EXIT_NO_FRAME,
        exit.clone(),
        cx,
    );
    cx.spawn(async move |cx| {
        let result = measure(&graph, &sync, &plan, cx).await;
        // Tell the helper it can stop, whatever happened.
        let _ = std::fs::write(sync.join("done"), b"");
        if finished.replace(true) {
            return;
        }
        cx.update(|cx| match result {
            Ok(measured) => {
                let off = ready
                    .window
                    .read(cx)
                    .is_ok_and(|main| main.automatic_refresh_off());
                let report: Report = ready_report(&ready)
                    .with("automatic_refresh_off", off)
                    .with("change_reps", plan.reps as u64)
                    .with("change_warmups", plan.warmups as u64)
                    .with("change_settle_ms", plan.settle.as_millis() as u64)
                    .with("change_to_state_ms", measured.state_ms)
                    .with("change_to_view_ms", measured.view_ms);
                finish_ok(&ready, report, &exit, cx);
            }
            Err(failure) => fail(&ready.run, &exit, failure),
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use crate::visual::RunDrawn as _;
    use gpui::TestAppContext;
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
            tabs: Vec::new(),
            file: None,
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
        cx.run_drawn();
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
            cx.run_drawn();
            window.update(cx, |_, window, _| window.refresh()).unwrap();
            cx.advance_clock(Duration::from_millis(1));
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
