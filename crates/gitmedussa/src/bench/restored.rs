//! Scenario `first-rows-restored`: the first rows when the window starts from a saved session of
//! several tabs. Recorded, never gated.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::Run;
    use crate::{open_main_window_with_options, Session};
    use gpui::TestAppContext;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn run_on(folder: &Path, tabs: &[&Path], out: &Path) -> Run {
        Run {
            scenario: "first-rows-restored",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
            launch_epoch_ms: Some(1),
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: tabs.iter().map(|p| p.to_path_buf()).collect(),
        }
    }

    #[gpui::test]
    fn only_the_active_tab_loads_and_the_result_counts_the_tabs(cx: &mut TestAppContext) {
        let folders: Vec<PathBuf> = ["a", "b", "c"]
            .iter()
            .map(|n| real_repo(&format!("restored-{n}"), false))
            .collect();
        let out = temp_path("restored");
        let exits = Exits::default();
        let run = run_on(&folders[0], &[&folders[1], &folders[2]], &out);
        let start = restored_start(&run);
        cx.update(crate::bind_graph_keys);
        cx.executor().allow_parking();
        let first = start.first_path().map(|p| p.to_owned()).unwrap();
        let window = open_now(cx, |cx| {
            open_main_window_with_options(
                start,
                Some(Session::start(&first, gitmedussa_core::LoadOptions::default())),
                crate::real_loader(),
                |_, _| {},
                |_, _| {},
                cx,
            )
        });
        window.update(cx, |_, window, _| window.activate_window()).unwrap();
        cx.update(|cx| first_rows_restored(run, window, cx, exits.exit()));
        pump_until(cx, Duration::from_secs(60), "the result", || out.exists());
        let json = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        assert_eq!(field(&json, "scenario"), "\"first-rows-restored\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "commits"), "3");
        assert_eq!(field(&json, "tabs_open"), "3");
        assert_eq!(field(&json, "tabs_started"), "1");
        assert!(field(&json, "first_rows_since_launch_ms").parse::<f64>().unwrap() >= 0.0);
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
        for folder in folders {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
