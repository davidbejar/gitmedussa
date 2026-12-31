//! Scenario `ahead-behind`: the time the product takes to have the ahead and behind counts of the
//! local branches that track a remote, after a repository is opened. Recorded, never gated.
//!
//! The product opens the repository as for a folder on the command line; the left panel starts its
//! ahead and behind step after it has been drawn with the refs. The moment the panel has the result
//! (or has failed) is taken by observing the panel, so it is the arrival itself and not the later
//! moment the scenario looks. The result is written once that moment and the end of the load are
//! both in. Figures: `ahead_behind_ms` (from the first statement of `main`),
//! `ahead_behind_since_launch_ms`, `tracking_elapsed_ms` (the step's own time, Git's work),
//! `tracked_branches` (the local branches that have an upstream: zero means there is nothing to
//! time on this data set) and `tracking_mode` (`all`, or `checked-out-only` when the batches passed
//! the 3 s safety net and the step fell back). The counts arrive batch by batch; the arrival
//! recorded is the step's last result, with every count in, the first after the open.

use super::repo::{fail, finish_ok, gateway, ready_report, Failure, Ready};
use super::{deadline, epoch_ms_now, Exit, RepoUse, Run, ScenarioDef};
use super::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
use crate::{MainView, PanelView, TrackingOutcome};
use gitmedussa_core::panel::TrackingMode;
use gpui::{App, Entity, Subscription, WindowHandle};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

pub const DEF: ScenarioDef = ScenarioDef {
    name: "ahead-behind",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_ahead,
};

/// How long the counts may take once the repository is loaded and its rows are presented.
pub const COUNTS_TIMEOUT: Duration = Duration::from_secs(30);

const WINDOW_GONE: Failure = Failure {
    status: "repository-not-open",
    error: "the window does not show the repository of the run",
    code: EXIT_LOAD_FAILED,
};
const STEP_FAILED: Failure = Failure {
    status: "tracking-failed",
    error: "the ahead and behind step failed",
    code: EXIT_LOAD_FAILED,
};

fn run_ahead(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    ahead(run, window, cx, super::real_exit());
}

/// What the panel had when its step ended.
struct Arrival {
    since_main_ms: f64,
    since_launch_ms: Option<f64>,
    outcome: TrackingOutcome,
    step_ms: f64,
    tracked: u64,
    mode: &'static str,
}

#[derive(Default)]
struct State {
    arrival: Option<Arrival>,
    ready: Option<Ready>,
}

pub(crate) fn ahead(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let Some(panel) = window.read(cx).ok().and_then(|main| main.left_panel()) else {
        return fail(&run, &exit, WINDOW_GONE);
    };
    let state = Rc::new(RefCell::new(State::default()));
    let done = Rc::new(Cell::new(false));
    let subscription: Rc<RefCell<Option<Subscription>>> = Rc::default();
    let check = {
        let (state, done, held) = (state.clone(), done.clone(), subscription.clone());
        let (run, exit) = (run.clone(), exit.clone());
        Rc::new(move |panel: &Entity<PanelView>, cx: &mut App| {
            if state.borrow().arrival.is_some() {
                return;
            }
            // The moment of the figures is the start of this callback, before anything else.
            let since_main = run.t0.elapsed();
            let now_epoch_ms = epoch_ms_now();
            let (outcome, tracked, step, mode) = {
                let panel = panel.read(cx);
                let tracking = panel.tracking();
                (
                    panel.tracking_outcome(),
                    tracking.len() as u64,
                    tracking.elapsed(),
                    match tracking.mode() {
                        TrackingMode::All => "all",
                        TrackingMode::CheckedOutOnly => "checked-out-only",
                    },
                )
            };
            if outcome == TrackingOutcome::Waiting {
                return;
            }
            state.borrow_mut().arrival = Some(Arrival {
                since_main_ms: since_main.as_secs_f64() * 1000.0,
                since_launch_ms: run.launch_epoch_ms.map(|l| now_epoch_ms - l as f64),
                outcome,
                step_ms: step.as_secs_f64() * 1000.0,
                tracked,
                mode,
            });
            held.borrow_mut().take();
            let (state, done, exit) = (state.clone(), done.clone(), exit.clone());
            // Not inside the panel's own update.
            cx.defer(move |cx| try_finish(&state, &done, &exit, cx));
        })
    };
    let again = check.clone();
    *subscription.borrow_mut() = Some(cx.observe(&panel, move |panel, cx| again(&panel, cx)));
    check(&panel, cx);
    let (done_exit, ready_state) = (exit.clone(), state.clone());
    gateway(run, window, cx, exit, move |ready, cx| {
        deadline(
            &ready.run,
            COUNTS_TIMEOUT,
            done.clone(),
            "timeout",
            format!(
                "the ahead and behind counts did not arrive within {} s of the load",
                COUNTS_TIMEOUT.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        ready_state.borrow_mut().ready = Some(ready);
        try_finish(&ready_state, &done, &done_exit, cx);
    });
}

/// Writes the result once the counts have arrived and the load is ready, whichever came last.
fn try_finish(state: &Rc<RefCell<State>>, done: &Rc<Cell<bool>>, exit: &Exit, cx: &mut App) {
    let (ready, arrival) = {
        let mut state = state.borrow_mut();
        if state.arrival.is_none() || state.ready.is_none() || done.get() {
            return;
        }
        (state.ready.take(), state.arrival.take())
    };
    let (Some(ready), Some(arrival)) = (ready, arrival) else {
        return;
    };
    done.set(true);
    if arrival.outcome == TrackingOutcome::Failed {
        return fail(&ready.run, exit, STEP_FAILED);
    }
    let report = ready_report(&ready)
        .with("ahead_behind_ms", arrival.since_main_ms)
        .with("ahead_behind_since_launch_ms", arrival.since_launch_ms)
        .with("tracking_elapsed_ms", arrival.step_ms)
        .with("tracked_branches", arrival.tracked)
        .with("tracking_mode", arrival.mode);
    finish_ok(&ready, report, exit, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use crate::visual::RunDrawn as _;
    use crate::{PanelBackend, TrackingSink};
    use gitmedussa_core::panel::{Tracking, TrackingPolicy};
    use gitmedussa_core::Error;
    use gpui::{TestAppContext, WindowHandle};
    use std::any::Any;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn run_on(folder: &Path, out: &Path) -> Run {
        Run {
            scenario: "ahead-behind",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
            launch_epoch_ms: Some(1),
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: Vec::new(),
            file: None,
        }
    }

    fn read(out: &Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    /// Runs the scenario on a real repository until its result is written.
    fn on_real(name: &str, tracking: bool, cx: &mut TestAppContext) -> (String, Vec<i32>) {
        let folder = real_repo(name, tracking);
        let out = temp_path(name);
        let exits = Exits::default();
        let window = open_real_window(&folder, cx);
        cx.update(|cx| ahead(run_on(&folder, &out), window, cx, exits.exit()));
        pump_until(cx, Duration::from_secs(60), "the result", || out.exists());
        let _ = std::fs::remove_dir_all(&folder);
        (read(&out), exits.codes())
    }

    #[gpui::test]
    fn a_repository_with_a_tracking_branch_gets_its_counts_timed(cx: &mut TestAppContext) {
        let (json, exits) = on_real("ahead-tracking", true, cx);
        assert!(exits.is_empty(), "{exits:?}");
        assert_eq!(field(&json, "scenario"), "\"ahead-behind\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "3");
        assert_eq!(field(&json, "tracked_branches"), "1");
        assert_eq!(field(&json, "tracking_mode"), "\"all\"");
        let since_main = field(&json, "ahead_behind_ms").parse::<f64>().unwrap();
        let since_launch = field(&json, "ahead_behind_since_launch_ms")
            .parse::<f64>()
            .unwrap();
        let step = field(&json, "tracking_elapsed_ms").parse::<f64>().unwrap();
        assert!(since_main > 0.0 && since_launch > 0.0 && step > 0.0);
        assert!(
            since_main >= step,
            "the counts cannot come before their own step: {since_main} {step}"
        );
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
    }

    #[gpui::test]
    fn a_repository_without_an_upstream_says_so_with_no_tracked_branch(cx: &mut TestAppContext) {
        let (json, exits) = on_real("ahead-plain", false, cx);
        assert!(exits.is_empty(), "{exits:?}");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "tracked_branches"), "0");
    }

    /// Answers the step at once with `answer`.
    struct Answering(fn() -> gitmedussa_core::Result<Tracking>);

    impl PanelBackend for Answering {
        fn open(&self, _folder: &Path) -> Option<Vec<String>> {
            Some(vec!["origin".to_string()])
        }

        fn start_tracking(
            &self,
            _: &Path,
            _: Option<String>,
            _: TrackingPolicy,
            sink: TrackingSink,
        ) -> Option<Box<dyn Any>> {
            sink((self.0)());
            Some(Box::new(()))
        }
    }

    fn injected(
        backend: Option<Arc<dyn PanelBackend>>,
        name: &str,
        cx: &mut TestAppContext,
    ) -> (WindowHandle<MainView>, PathBuf, Exits, Tx) {
        let out = temp_path(name);
        let exits = Exits::default();
        // The panel's stand-in is in place before the load's events are heard.
        let (window, tx) = open_repo_window(cx, Vec::new());
        if let Some(backend) = backend {
            window
                .update(cx, |main, _, cx| main.set_panel_backend(backend, cx))
                .unwrap();
        }
        send_all(&tx, whole_load(300));
        cx.update(|cx| ahead(run_on(&fake_repo(), &out), window, cx, exits.exit()));
        (window, out, exits, tx)
    }

    /// Lets the window draw a few times: the panel's work waits for a drawn frame.
    fn draw_until(
        cx: &mut TestAppContext,
        window: WindowHandle<MainView>,
        mut done: impl FnMut() -> bool,
    ) {
        for _ in 0..50 {
            cx.run_drawn();
            // The end of a run quits the application, and its window with it.
            if done() {
                break;
            }
            window.update(cx, |_, window, _| window.refresh()).unwrap();
        }
        cx.run_drawn();
    }

    #[gpui::test]
    fn a_step_with_no_upstream_branch_is_a_result_with_zero_tracked(cx: &mut TestAppContext) {
        let backend = Arc::new(Answering(|| Ok(Tracking::empty())));
        let (window, out, exits, _tx) = injected(Some(backend), "ahead-empty", cx);
        draw_until(cx, window, || out.exists());
        let json = read(&out);
        assert!(exits.codes().is_empty());
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "tracked_branches"), "0");
        assert_eq!(field(&json, "tracking_mode"), "\"checked-out-only\"");
    }

    #[gpui::test]
    fn a_step_that_failed_ends_the_run_with_a_fixed_message(cx: &mut TestAppContext) {
        let backend = Arc::new(Answering(|| {
            Err(Error::GitIo {
                command: "git for-each-ref".to_string(),
                detail: "fatal: cannot open /home/tester/secret/.git".to_string(),
            })
        }));
        let (window, out, exits, _tx) = injected(Some(backend), "ahead-failed", cx);
        draw_until(cx, window, || out.exists());
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"tracking-failed\"");
        assert_eq!(field(&json, "commits"), "null");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(
            !json.contains("tester") && !json.contains("secret"),
            "{json}"
        );
    }

    #[gpui::test]
    fn a_step_that_never_comes_times_out(cx: &mut TestAppContext) {
        // The default panel backend cannot open the made-up folder, so no step ever starts.
        let (window, out, exits, _tx) = injected(None, "ahead-timeout", cx);
        draw_until(cx, window, || false);
        cx.advance_clock(Duration::from_millis(29_000));
        cx.run_drawn();
        assert!(
            !out.exists() && exits.codes().is_empty(),
            "not before the time is up"
        );
        cx.advance_clock(Duration::from_millis(2_000));
        cx.run_drawn();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }
}
