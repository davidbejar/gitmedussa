//! Scenario `ahead-behind`: the time the product takes to have the ahead and behind counts of the
//! local branches that track a remote, after a repository is opened. Recorded, never gated.

use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "ahead-behind",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_ahead,
};

fn run_ahead(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    ahead(run, window, cx, super::real_exit());
}

pub(crate) fn ahead(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let _ = (run, window, cx, exit);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use crate::{PanelBackend, TrackingSink};
    use gitmedussa_core::panel::{Tracking, TrackingPolicy};
    use gitmedussa_core::Error;
    use gpui::TestAppContext;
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
    ) -> (PathBuf, Exits) {
        let out = temp_path(name);
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(300));
        if let Some(backend) = backend {
            window
                .update(cx, |main, _, cx| main.set_panel_backend(backend, cx))
                .unwrap();
        }
        cx.update(|cx| ahead(run_on(&fake_repo(), &out), window, cx, exits.exit()));
        (out, exits)
    }

    #[gpui::test]
    fn a_step_with_no_upstream_branch_is_a_result_with_zero_tracked(cx: &mut TestAppContext) {
        let backend = Arc::new(Answering(|| Ok(Tracking::empty())));
        let (out, exits) = injected(Some(backend), "ahead-empty", cx);
        cx.run_until_parked();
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
        let (out, exits) = injected(Some(backend), "ahead-failed", cx);
        cx.run_until_parked();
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
        let (out, exits) = injected(None, "ahead-timeout", cx);
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(29_000));
        cx.run_until_parked();
        assert!(
            !out.exists() && exits.codes().is_empty(),
            "not before the time is up"
        );
        cx.executor().advance_clock(Duration::from_millis(2_000));
        cx.run_until_parked();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }
}
