//! Scenario `first-rows-restored`: the first rows when the window starts from a saved session of
//! several tabs. Recorded, never gated.
//!
//! The session is made in memory from the arguments: `--repo` is the first and active tab, each
//! `--tab` another tab after it. The product's bench runs open no settings store and read or write
//! no file, so nothing of the person's own settings is involved (`BenchArgs::start_state` returns
//! [`restored_state`]). Only the active tab loads at start (the decided behaviour), so the figure is
//! the gate's own, `first_rows_since_launch_ms`, taken by the same gateway as `first-rows`, with the
//! restore work and the tab strip of several tabs inside it. The result also says how many tabs were
//! open (`tabs_open`) and how many had started when the rows were shown (`tabs_started`, 1).

use super::repo::{finish_ok, gateway, ready_report};
use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::{MainView, Remembered, StartState};
use gitmedussa_core::settings::{lexical_id, Settings, TabSet};
use gpui::{App, WindowHandle};
use std::path::{Path, PathBuf};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "first-rows-restored",
    takes_seconds: false,
    repo: RepoUse::Tabs,
    run: run_restored,
};

/// The saved session a restored run starts from: `first` (made absolute) is tab 0 and the active
/// tab, `others` follow in order. Built in memory; no settings file is read.
pub fn restored_state(first: &Path, others: &[PathBuf]) -> StartState {
    let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let paths: Vec<PathBuf> = std::iter::once(first)
        .chain(others.iter().map(PathBuf::as_path))
        .map(absolute)
        .collect();
    let mut settings = Settings::new();
    settings.tabs = TabSet::from_parts(paths, Some(0), Vec::new(), lexical_id);
    StartState::Restored(Box::new(Remembered::new(&settings, None)))
}

#[cfg(test)]
fn restored_start(run: &Run) -> StartState {
    restored_state(run.repo.as_deref().expect("a repository"), &run.tabs)
}

fn run_restored(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    first_rows_restored(run, window, cx, super::real_exit());
}

pub(crate) fn first_rows_restored(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let (open, started) = ready
            .window
            .read(cx)
            .map(|main| {
                let tabs = main.tabs();
                (
                    tabs.len() as u64,
                    tabs.iter().filter(|tab| tab.started).count() as u64,
                )
            })
            .unwrap_or((0, 0));
        let report = ready_report(&ready)
            .with("tabs_open", open)
            .with("tabs_started", started);
        finish_ok(&ready, report, &done_exit, cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::Run;
    use crate::{open_main_window_with_options, Session};
    use gpui::TestAppContext;
    use gpui::TestBackgroundExecutorExt as _;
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
            file: None,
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
                Some(Session::start(
                    &first,
                    gitmedussa_core::LoadOptions::default(),
                )),
                crate::real_loader(),
                |_, _| {},
                |_, _| {},
                cx,
            )
        });
        window
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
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
        assert!(
            field(&json, "first_rows_since_launch_ms")
                .parse::<f64>()
                .unwrap()
                >= 0.0
        );
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
        for folder in folders {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
