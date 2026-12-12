//! Scenario `idle`: open the window, then draw nothing for a number of seconds.

use super::{when_first_frame_presented, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};
use std::time::Duration;

pub const DEF: ScenarioDef = ScenarioDef {
    name: "idle",
    takes_seconds: true,
    repo: RepoUse::Optional,
    run,
};

/// The idle time starts when the first frame has been presented; with a repository, when the
/// repository's rows have been presented and its load has finished.
fn run(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    if run.repo.is_some() {
        return super::repo::idle(run, window, cx, super::real_exit());
    }
    when_first_frame_presented(run, window, cx, |run, first_frame, cx| {
        let run = run.clone();
        let seconds = run.seconds.expect("the idle scenario takes --seconds");
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;
            let report = run
                .report("ok", Some(&first_frame))
                .with("idle_seconds", seconds);
            cx.update(|cx| run.finish(&report, cx));
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::{field, open_now, temp_path};
    use crate::{open_main_window, StartState};
    use gpui::TestAppContext;
    use std::time::{Duration, Instant};

    #[gpui::test]
    fn idle_writes_its_result_only_after_the_idle_time(cx: &mut TestAppContext) {
        let out = temp_path("idle");
        let run = Run {
            scenario: "idle",
            t0: Instant::now(),
            out: out.clone(),
            seconds: Some(30),
            launch_epoch_ms: None,
            repo: None,
            dataset: None,
            tabs: Vec::new(),
            file: None,
        };
        let window = open_now(cx, |cx| open_main_window(StartState::Welcome, cx));
        cx.update(|cx| (DEF.run)(run, window, cx));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(29_999));
        cx.run_until_parked();
        assert!(!out.exists(), "still idle");
        cx.executor().advance_clock(Duration::from_millis(2));
        cx.run_until_parked();
        let json = std::fs::read_to_string(&out).expect("the result file is written");
        std::fs::remove_file(&out).unwrap();
        assert_eq!(field(&json, "scenario"), "\"idle\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "idle_seconds"), "30");
        assert!(field(&json, "first_frame_ms").parse::<f64>().unwrap() >= 0.0);
    }
}
