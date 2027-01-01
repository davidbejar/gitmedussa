//! Scenario `startup`: time from the first statement of `main` to the first presented frame.

use super::{RepoUse, Run, ScenarioDef, when_first_frame_presented};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "startup",
    takes_seconds: false,
    repo: RepoUse::Never,
    run,
};

fn run(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    when_first_frame_presented(run, window, cx, |run, first_frame, cx| {
        run.finish(&run.report("ok", Some(&first_frame)), cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::{field, open_now, temp_path};
    use crate::visual::RunDrawn as _;
    use crate::{StartState, open_main_window};
    use gpui::TestAppContext;
    use std::time::Instant;

    #[gpui::test]
    fn startup_writes_its_result_when_the_first_frame_is_presented(cx: &mut TestAppContext) {
        let out = temp_path("startup");
        let launch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
            - 5;
        let run = Run {
            scenario: "startup",
            t0: Instant::now(),
            out: out.clone(),
            seconds: None,
            launch_epoch_ms: Some(launch),
            repo: None,
            dataset: None,
            tabs: Vec::new(),
            file: None,
        };
        let window = open_now(cx, |cx| open_main_window(StartState::Welcome, cx));
        cx.update(|cx| (DEF.run)(run, window, cx));
        cx.run_drawn();
        let json = std::fs::read_to_string(&out).expect("the result file is written");
        std::fs::remove_file(&out).unwrap();
        assert_eq!(field(&json, "scenario"), "\"startup\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert!(field(&json, "first_frame_ms").parse::<f64>().unwrap() >= 0.0);
        assert!(field(&json, "since_launch_ms").parse::<f64>().unwrap() >= 5.0);
    }
}
