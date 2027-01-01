//! Scenario `idle-tabs`: the memory of a window with three repositories open as tabs. Recorded,
//! never gated.
//!
//! The window starts on the first repository like `idle` (the gateway). Then each folder given
//! with `--tab` is opened as the user would open it (`MainView::open_repository`: a new tab, shown,
//! loading) and the run waits until that repository is loaded; when all are, the first tab is shown
//! again, so the first repository is the active one and the others are loaded in the background
//! (refresh paused, the decided behaviour). Then it is idle for `--seconds`, and the script reads
//! the memory from outside at a fixed time, as for the idle gate. The result is the one of
//! `idle` on the first repository, with `tabs_open`, `tabs_started` and `tabs_loaded_ms` (from the
//! first open to the last load) added. The other repositories are throwaway copies the script
//! makes: they must be different folders, or the "already open" rule would make no tab.

use super::repo::{
    Failure, LoadState, fail, finish_ok, gateway, load_state, poll_until, ready_report,
};
use super::{EXIT_LOAD_FAILED, EXIT_NO_FRAME, Exit, RepoUse, Run, ScenarioDef, deadline};
use crate::MainView;
use gpui::{App, AsyncApp, WindowHandle};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "idle-tabs",
    takes_seconds: true,
    repo: RepoUse::Tabs,
    run: run_idle_tabs,
};

/// How long opening and loading all the other tabs may take.
pub const TABS_TIMEOUT: Duration = Duration::from_secs(60);

const TAB_NOT_OPENED: Failure = Failure {
    status: "tab-not-opened",
    error: "a folder given as a tab did not become a new tab",
    code: EXIT_LOAD_FAILED,
};

fn run_idle_tabs(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    idle_tabs(run, window, cx, super::real_exit());
}

/// Opens `path` as a tab and waits until it is loaded. A folder that did not become a new tab, or
/// a load that failed, is a failure.
pub(super) async fn open_tab(
    cx: &mut AsyncApp,
    window: WindowHandle<MainView>,
    path: PathBuf,
    stop: &Cell<bool>,
) -> Result<bool, Failure> {
    let path = std::path::absolute(&path).unwrap_or(path);
    let before = cx.update(|app| window.read(app).map(|main| main.tabs().len()));
    let Ok(before) = before else {
        return Err(super::repo::NOT_OPEN);
    };
    let opened = path.clone();
    let _ = cx.update(|app| window.update(app, |main, _, cx| main.open_repository(opened, cx)));
    let after = cx.update(|app| window.read(app).map(|main| main.tabs().len()));
    if after.ok() != Some(before + 1) {
        return Err(TAB_NOT_OPENED);
    }
    let failure: Cell<Option<Failure>> = Cell::new(None);
    let loaded = poll_until(cx, Instant::now(), stop, |app| {
        let Ok(main) = window.read(app) else {
            failure.set(Some(super::repo::NOT_OPEN));
            return true;
        };
        if main.repository_path() != Some(path.as_path()) {
            return false;
        }
        let Some(graph) = main.graph() else {
            return false;
        };
        match load_state(graph.read(app)) {
            LoadState::Loading => false,
            LoadState::Finished(_) => true,
            LoadState::Failed(f) => {
                failure.set(Some(f));
                true
            }
        }
    })
    .await;
    match failure.take() {
        Some(f) => Err(f),
        None => Ok(loaded.is_some()),
    }
}

pub(crate) fn idle_tabs(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let seconds = ready
            .run
            .seconds
            .expect("the idle-tabs scenario takes --seconds");
        let done = Rc::new(Cell::new(false));
        deadline(
            &ready.run,
            TABS_TIMEOUT,
            done.clone(),
            "timeout",
            format!(
                "the other tabs were not open and loaded within {} s",
                TABS_TIMEOUT.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        cx.spawn(async move |cx| {
            let started = Instant::now();
            for path in ready.run.tabs.clone() {
                match open_tab(cx, ready.window, path, &done).await {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(failure) => {
                        done.set(true);
                        cx.update(|_| fail(&ready.run, &done_exit, failure));
                        return;
                    }
                }
            }
            let loaded_ms = started.elapsed().as_secs_f64() * 1000.0;
            done.set(true);
            // The first repository is the one shown again; the others stay loaded behind it.
            let _ = cx.update(|app| {
                ready
                    .window
                    .update(app, |main, window, cx| main.select_tab_at(0, window, cx))
            });
            let (open, started_tabs) = cx
                .update(|app| {
                    ready.window.read(app).map(|main| {
                        let tabs = main.tabs();
                        (
                            tabs.len() as u64,
                            tabs.iter().filter(|tab| tab.started).count() as u64,
                        )
                    })
                })
                .unwrap_or((0, 0));
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;
            let report = ready_report(&ready)
                .with("idle_seconds", seconds)
                .with("tabs_open", open)
                .with("tabs_started", started_tabs)
                .with("tabs_loaded_ms", loaded_ms);
            cx.update(|app| finish_ok(&ready, report, &done_exit, app));
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, Run};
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
            file: None,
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
        let main = window.root(cx).unwrap();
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
        let tabs = main.read_with(cx, |main, _| main.tabs());
        assert_eq!(tabs.len(), 3);
        assert!(tabs[0].active, "the first repository is shown again");
        assert!(!json.contains("gitmedussa-bench-real"), "no folder: {json}");
        for folder in [a, b, c] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    #[gpui::test]
    fn a_folder_that_is_already_open_does_not_make_a_tab_and_ends_the_run(cx: &mut TestAppContext) {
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
