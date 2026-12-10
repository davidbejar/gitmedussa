//! Scenario `idle-tabs`: the memory of a window with three repositories open as tabs. Recorded,
//! never gated.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{Run, EXIT_LOAD_FAILED};
    use gpui::TestAppContext;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn run_on(folder: &Path, tabs: &[&Path], out: &Path) -> Run {
        Run {
            scenario: "idle-tabs",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: Some(1),
            launch_epoch_ms: Some(1),
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: tabs.iter().map(|p| p.to_path_buf()).collect(),
        }
    }

    fn read(out: &Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    fn folders(name: &str) -> [PathBuf; 3] {
        ["a", "b", "c"].map(|n| real_repo(&format!("{name}-{n}"), false))
    }

    #[gpui::test]
    fn the_other_repositories_are_opened_as_tabs_and_loaded_and_the_first_is_shown_again(
        cx: &mut TestAppContext,
    ) {
        let [a, b, c] = folders("tabs-ok");
        let out = temp_path("tabs-ok");
        let exits = Exits::default();
        let window = open_real_window(&a, cx);
        cx.update(|cx| idle_tabs(run_on(&a, &[&b, &c], &out), window, cx, exits.exit()));
        pump_until(cx, Duration::from_secs(60), "the result", || out.exists());
        let json = read(&out);
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        assert_eq!(field(&json, "scenario"), "\"idle-tabs\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "idle_seconds"), "1");
        assert_eq!(field(&json, "tabs_open"), "3");
        assert_eq!(field(&json, "tabs_started"), "3");
        // The commits are those of the first repository, the one shown at the end.
        assert_eq!(field(&json, "commits"), "3");
        assert!(field(&json, "tabs_loaded_ms").parse::<f64>().unwrap() > 0.0);
        let tabs = window.read(cx).unwrap().tabs();
        assert_eq!(tabs.len(), 3);
        assert!(tabs[0].active, "the first repository is shown again");
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
        for folder in [a, b, c] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    #[gpui::test]
    fn a_folder_that_is_already_open_does_not_make_a_tab_and_ends_the_run(
        cx: &mut TestAppContext,
    ) {
        let [a, ..] = folders("tabs-dup");
        let out = temp_path("tabs-dup");
        let exits = Exits::default();
        let window = open_real_window(&a, cx);
        cx.update(|cx| idle_tabs(run_on(&a, &[&a], &out), window, cx, exits.exit()));
        pump_until(cx, Duration::from_secs(60), "the result", || out.exists());
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"tab-not-opened\"");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
        let _ = std::fs::remove_dir_all(a);
    }
}
