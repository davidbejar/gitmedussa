//! Scenario `idle`: open the window, then draw nothing for a number of seconds.

use super::{Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "idle",
    takes_seconds: true,
    run,
};

fn run(_run: Run, _window: WindowHandle<MainView>, _cx: &mut App) {
    todo!("idle scenario")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::{field, temp_path};
    use crate::open_main_window;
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
        };
        cx.update(|cx| {
            let window = open_main_window(cx);
            (DEF.run)(run, window, cx);
        });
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
