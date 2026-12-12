//! The scenarios that run on a repository: `first-rows` and `scroll`, and `idle` when it is given
//! `--repo`. Their names are the ones the analysis reads for the gates (`tools/bench/analyze.py`).
//!
//! All three go through one gateway, [`gateway`]. It checks that the window really shows the
//! repository of the run, arms the first-frame hook, the first-rows hook and the load, and calls
//! the scenario only when all three are done. A scenario ends in [`finish_ok`], which checks the
//! window and the load once more before it writes an `ok` result. A result with a dataset name is
//! therefore never `ok` when the window shows the welcome screen, another folder, an error, a load
//! that was not finished or one that failed: those runs end with a non-ok status and a non-zero
//! exit code. Their results hold fixed messages only: the text of a Git error can name the folder.

use super::frames::FrameLog;
use super::pattern::{Move, ScrollPattern};
use super::report::Report;
use super::{
    deadline, epoch_ms_now, when_first_frame_presented, Exit, FirstFrame, RepoUse, Run,
    ScenarioDef, EXIT_LOAD_FAILED, EXIT_NO_FRAME,
};
use crate::{GraphView, LoadStatus, MainView, StartState};
use gpui::{App, AsyncApp, Entity, Subscription, Window, WindowHandle};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long the first commit rows may take to be presented once the first frame is.
pub const FIRST_ROWS_TIMEOUT: Duration = Duration::from_secs(45);
/// How long the load of the repository may take. Both limits are under the 60 s the script's
/// killer allows on top of a launch's nominal time.
pub const LOAD_TIMEOUT: Duration = Duration::from_secs(45);
/// How long the scroll scenario may overrun its `--seconds` before it gives up.
pub const SCROLL_GRACE: Duration = Duration::from_secs(30);

/// First rows of the repository drawn, warm start. Result field `first_rows_since_launch_ms`: the
/// launcher's clock to the first frame that shows commit rows, which is not the empty "loading"
/// frame that `since_launch_ms` measures.
pub const FIRST_ROWS: ScenarioDef = ScenarioDef {
    name: "first-rows",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_first_rows,
};

/// The automated scroll over the repository for `--seconds` seconds (300 for the gate). Result
/// field `frame_ms`: the interval of every frame.
pub const SCROLL: ScenarioDef = ScenarioDef {
    name: "scroll",
    takes_seconds: true,
    repo: RepoUse::Required,
    run: run_scroll,
};

fn run_first_rows(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    first_rows(run, window, cx, super::real_exit());
}

fn run_scroll(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    scroll(run, window, cx, super::real_exit());
}

/// Why a run ends without a figure: the status and message written to the result, and the exit
/// code. The messages are fixed text: never the Git error, which can hold the folder.
#[derive(Debug, Clone, Copy)]
pub(super) struct Failure {
    pub(super) status: &'static str,
    pub(super) error: &'static str,
    pub(super) code: i32,
}

pub(super) const NOT_OPEN: Failure = Failure {
    status: "repository-not-open",
    error: "the window does not show the repository of the run",
    code: EXIT_LOAD_FAILED,
};
pub(super) const LOAD_FAILED: Failure = Failure {
    status: "load-failed",
    error: "the load of the repository failed",
    code: EXIT_LOAD_FAILED,
};
const LOAD_STOPPED: Failure = Failure {
    status: "load-failed",
    error: "the load of the repository was stopped",
    code: EXIT_LOAD_FAILED,
};
const NO_COMMITS: Failure = Failure {
    status: "load-failed",
    error: "the load finished with no commits, or with a count that does not match its rows",
    code: EXIT_LOAD_FAILED,
};

/// Writes the non-ok result and ends the process with the failure's code.
pub(super) fn fail(run: &Run, exit: &Exit, failure: Failure) {
    let report = run
        .report(failure.status, None)
        .with("error", failure.error);
    end_without_figures(run, exit, report, failure.code);
}

fn end_without_figures(run: &Run, exit: &Exit, report: Report, code: i32) {
    if let Err(error) = run.write(&report) {
        eprintln!("gitmedussa: cannot write {}: {error}", run.out.display());
    }
    exit(code);
}

/// The window's own state when a figure is taken.
#[derive(Debug, Clone, Copy)]
struct WindowFigures {
    width: f32,
    height: f32,
    scale_factor: f32,
    active: bool,
}

impl WindowFigures {
    fn of(window: &Window) -> WindowFigures {
        let size = window.viewport_size();
        WindowFigures {
            width: f32::from(size.width),
            height: f32::from(size.height),
            scale_factor: window.scale_factor(),
            active: window.is_window_active(),
        }
    }
}

/// Why the window of a run makes its figures unreliable, or `None`: its size is not the pinned one
/// (so the memory figures are not comparable), or, for `scroll`, it was not the active window at
/// the end (so GPUI may have throttled or hidden it and the frame figures mean nothing). The text
/// holds sizes only, never a folder.
fn window_problem(figures: &WindowFigures, scenario: &str) -> Option<String> {
    let (width, height) = super::PINNED_WINDOW;
    let mut problems = Vec::new();
    if figures.width != width || figures.height != height {
        problems.push(format!(
            "the window is {} by {} points, not the pinned {} by {}",
            figures.width, figures.height, width, height
        ));
    }
    if scenario == "scroll" && !figures.active {
        problems.push("the window was not active at the end of the scroll".to_owned());
    }
    (!problems.is_empty()).then(|| problems.join("; "))
}

/// What the load has done, as far as the run is concerned.
pub(super) enum LoadState {
    Loading,
    Finished(u32),
    Failed(Failure),
}

pub(super) fn load_state(graph: &GraphView) -> LoadState {
    match graph.load_status() {
        LoadStatus::Loading => LoadState::Loading,
        LoadStatus::Finished { total } => {
            if *total == 0 || graph.row_count() != *total {
                LoadState::Failed(NO_COMMITS)
            } else {
                LoadState::Finished(*total)
            }
        }
        LoadStatus::Failed(_) => LoadState::Failed(LOAD_FAILED),
        LoadStatus::Stopped => LoadState::Failed(LOAD_STOPPED),
    }
}

/// The graph view of the window, when the window shows the repository of the run.
pub(super) fn open_graph(
    run: &Run,
    window: WindowHandle<MainView>,
    cx: &App,
) -> Result<Entity<GraphView>, Failure> {
    let StartState::Repository(expected) = StartState::from_command_line(run.repo.clone()) else {
        return Err(NOT_OPEN);
    };
    let main = window.read(cx).map_err(|_| NOT_OPEN)?;
    if main.repository_path() != Some(expected.as_path()) {
        return Err(NOT_OPEN);
    }
    main.graph().ok_or(NOT_OPEN)
}

/// Whether the window shows the graph, with no error in its place.
fn shows_graph(window: WindowHandle<MainView>, cx: &App) -> bool {
    window
        .read(cx)
        .is_ok_and(|main| main.error().is_none() && main.has_centre())
}

/// Everything the scenarios know when the repository is open, its first rows have been presented
/// and its load has finished.
pub(super) struct Ready {
    pub(super) run: Run,
    pub(super) window: WindowHandle<MainView>,
    first_frame: FirstFrame,
    /// Milliseconds from the first statement of `main` to the end of the frame with the first rows.
    first_rows_ms: f64,
    /// The same moment on the launcher's clock, when there is a launcher.
    first_rows_since_launch_ms: Option<f64>,
    /// Milliseconds from the first statement of `main` to the moment the load was seen finished.
    load_finished_ms: f64,
}

type Then = Box<dyn FnOnce(Ready, &mut App)>;

#[derive(Default)]
struct Progress {
    first_frame: Option<FirstFrame>,
    first_rows: Option<(f64, Option<f64>)>,
    load_finished_ms: Option<f64>,
    settled: bool,
    then: Option<Then>,
}

pub(super) fn gateway(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
    then: impl FnOnce(Ready, &mut App) + 'static,
) {
    let graph = match open_graph(&run, window, cx) {
        Ok(graph) => graph,
        Err(failure) => return fail(&run, &exit, failure),
    };
    let progress = Rc::new(RefCell::new(Progress {
        then: Some(Box::new(then)),
        ..Progress::default()
    }));
    let rows_done = Rc::new(Cell::new(false));
    let load_done = Rc::new(Cell::new(false));
    deadline(
        &run,
        FIRST_ROWS_TIMEOUT,
        rows_done.clone(),
        "timeout",
        format!(
            "no frame with commit rows was presented within {} s",
            FIRST_ROWS_TIMEOUT.as_secs()
        ),
        EXIT_NO_FRAME,
        exit.clone(),
        cx,
    );
    deadline(
        &run,
        LOAD_TIMEOUT,
        load_done.clone(),
        "timeout",
        format!(
            "the load did not finish within {} s",
            LOAD_TIMEOUT.as_secs()
        ),
        EXIT_NO_FRAME,
        exit.clone(),
        cx,
    );

    // The first presented frame.
    {
        let progress = progress.clone();
        let (rows_done, load_done) = (rows_done.clone(), load_done.clone());
        when_first_frame_presented(run.clone(), window, cx, move |run, first_frame, cx| {
            progress.borrow_mut().first_frame = Some(first_frame);
            try_ready(run, window, &progress, (&rows_done, &load_done), cx);
        });
    }
    // The first frame with commit rows.
    {
        let (progress, run) = (progress.clone(), run.clone());
        let (rows_done, load_done) = (rows_done.clone(), load_done.clone());
        graph.update(cx, |graph, cx| {
            graph.on_first_rows_presented(cx, move |cx| {
                // The moment of the figures is the start of this callback, as for the first frame.
                let since_main = run.t0.elapsed();
                let now_epoch_ms = epoch_ms_now();
                rows_done.set(true);
                let since_launch = run
                    .launch_epoch_ms
                    .map(|launch| now_epoch_ms - launch as f64);
                progress.borrow_mut().first_rows =
                    Some((since_main.as_secs_f64() * 1000.0, since_launch));
                try_ready(&run, window, &progress, (&rows_done, &load_done), cx);
            });
        });
    }
    // The load: what has already happened, then every change of the view until it has ended.
    let watch = {
        let (progress, exit, run) = (progress.clone(), exit.clone(), run.clone());
        let (rows_done, load_done) = (rows_done.clone(), load_done.clone());
        let subscription: Rc<RefCell<Option<Subscription>>> = Rc::default();
        let held = subscription.clone();
        let check = move |graph: &Entity<GraphView>, cx: &mut App| {
            if load_done.get() {
                return;
            }
            let state = load_state(graph.read(cx));
            let since_main = run.t0.elapsed();
            match state {
                LoadState::Loading => {}
                LoadState::Finished(_) => {
                    load_done.set(true);
                    progress.borrow_mut().load_finished_ms =
                        Some(since_main.as_secs_f64() * 1000.0);
                    held.borrow_mut().take();
                    let (run, progress) = (run.clone(), progress.clone());
                    let (rows_done, load_done) = (rows_done.clone(), load_done.clone());
                    // Not inside the view's own update: the window may be drawing.
                    cx.defer(move |cx| {
                        try_ready(&run, window, &progress, (&rows_done, &load_done), cx)
                    });
                }
                LoadState::Failed(failure) => {
                    settle(&progress, (&rows_done, &load_done));
                    held.borrow_mut().take();
                    fail(&run, &exit, failure);
                }
            }
        };
        (check, subscription)
    };
    let (check, subscription) = watch;
    let check = Rc::new(check);
    check(&graph, cx);
    let again = check.clone();
    *subscription.borrow_mut() = Some(cx.observe(&graph, move |graph, cx| again(&graph, cx)));
}

/// Waits, polling every millisecond on the foreground thread, until `done` says so: the
/// milliseconds since `since` at that moment. `None` when `stop` was set first (the run's deadline
/// ended it). The figure is the end of the work plus up to a millisecond.
pub(super) async fn poll_until(
    cx: &mut AsyncApp,
    since: Instant,
    stop: &Cell<bool>,
    mut done: impl FnMut(&mut App) -> bool,
) -> Option<f64> {
    loop {
        if stop.get() {
            return None;
        }
        if cx.update(|app| done(app)) {
            return Some(since.elapsed().as_secs_f64() * 1000.0);
        }
        cx.background_executor().timer(POLL).await;
    }
}

const POLL: Duration = Duration::from_millis(1);

/// Marks the run as over so that no other callback or timer of it does anything.
fn settle(progress: &Rc<RefCell<Progress>>, flags: (&Rc<Cell<bool>>, &Rc<Cell<bool>>)) {
    progress.borrow_mut().settled = true;
    flags.0.set(true);
    flags.1.set(true);
}

/// Calls the scenario once the first frame, the first rows and the end of the load are all in.
fn try_ready(
    run: &Run,
    window: WindowHandle<MainView>,
    progress: &Rc<RefCell<Progress>>,
    flags: (&Rc<Cell<bool>>, &Rc<Cell<bool>>),
    cx: &mut App,
) {
    let ready = {
        let mut p = progress.borrow_mut();
        let (Some(first_frame), Some((first_rows_ms, since_launch)), Some(loaded)) =
            (&p.first_frame, p.first_rows, p.load_finished_ms)
        else {
            return;
        };
        if p.settled {
            return;
        }
        let ready = Ready {
            run: run.clone(),
            window,
            first_frame: first_frame.clone(),
            first_rows_ms,
            first_rows_since_launch_ms: since_launch,
            load_finished_ms: loaded,
        };
        p.settled = true;
        flags.0.set(true);
        flags.1.set(true);
        let then = p.then.take();
        (ready, then)
    };
    let (ready, then) = ready;
    if let Some(then) = then {
        then(ready, cx);
    }
}

/// The fields every repository result has, before the scenario adds its own.
pub(super) fn ready_report(ready: &Ready) -> Report {
    ready
        .run
        .report("ok", Some(&ready.first_frame))
        .with(
            "first_rows_since_launch_ms",
            ready.first_rows_since_launch_ms,
        )
        .with("first_rows_ms", ready.first_rows_ms)
        .with("load_finished_ms", ready.load_finished_ms)
}

/// Checks the window and the load once more and writes the `ok` result with the commit count and
/// the window's size, scale and activity, then ends the run. A check that fails ends it with a
/// failure instead.
pub(super) fn finish_ok(ready: &Ready, report: Report, exit: &Exit, cx: &mut App) {
    let run = &ready.run;
    let graph = match open_graph(run, ready.window, cx) {
        Ok(graph) => graph,
        Err(failure) => return fail(run, exit, failure),
    };
    let commits = match load_state(graph.read(cx)) {
        LoadState::Finished(total) => total,
        LoadState::Loading => return fail(run, exit, LOAD_FAILED),
        LoadState::Failed(failure) => return fail(run, exit, failure),
    };
    if !shows_graph(ready.window, cx) {
        return fail(run, exit, NOT_OPEN);
    }
    let Ok(figures) = ready
        .window
        .update(cx, |_, window, _| WindowFigures::of(window))
    else {
        return fail(run, exit, NOT_OPEN);
    };
    let report = report
        .set("commits", u64::from(commits))
        .with("window_width", f64::from(figures.width))
        .with("window_height", f64::from(figures.height))
        .with("scale_factor", f64::from(figures.scale_factor))
        .with("window_active", figures.active)
        .with("window_problem", window_problem(&figures, run.scenario));
    run.finish(&report, cx);
}

/// `first-rows`: the result is written when the load has finished and the first rows have been
/// presented. The gate's figure is `first_rows_since_launch_ms`.
pub fn first_rows(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let report = ready_report(&ready);
        finish_ok(&ready, report, &done_exit, cx);
    });
}

/// `idle` on a repository: the idle time counts from the moment the rows are presented and the load
/// has finished, so the memory is the one of an open, loaded repository.
pub fn idle(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let seconds = ready
            .run
            .seconds
            .expect("the idle scenario takes --seconds");
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;
            let report = ready_report(&ready).with("idle_seconds", seconds);
            cx.update(|cx| finish_ok(&ready, report, &done_exit, cx));
        })
        .detach();
    });
}

/// The state of a running scroll.
struct Driver {
    ready: Ready,
    exit: Exit,
    seconds: u64,
    pattern: ScrollPattern,
    log: FrameLog,
    started: Option<Instant>,
    last: Option<Instant>,
    done: Rc<Cell<bool>>,
    graph: Entity<GraphView>,
}

/// `scroll`: after the load, the list is driven for `--seconds` seconds, one step per frame (see
/// [`ScrollPattern`]), and the interval of every frame is recorded. The memory samples of the
/// growth gate are taken from outside by the script, at 15 s and 285 s after launch.
pub fn scroll(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let seconds = ready
            .run
            .seconds
            .expect("the scroll scenario takes --seconds");
        let graph = match open_graph(&ready.run, ready.window, cx) {
            Ok(graph) => graph,
            Err(failure) => return fail(&ready.run, &done_exit, failure),
        };
        let done = Rc::new(Cell::new(false));
        deadline(
            &ready.run,
            Duration::from_secs(seconds) + SCROLL_GRACE,
            done.clone(),
            "timeout",
            format!(
                "the scroll did not end within {} s of its start (is the window visible?)",
                seconds + SCROLL_GRACE.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        let driver = Rc::new(RefCell::new(Driver {
            exit: done_exit,
            seconds,
            pattern: ScrollPattern::new(),
            log: FrameLog::for_seconds(seconds),
            started: None,
            last: None,
            done,
            graph,
            ready,
        }));
        let window = driver.borrow().ready.window;
        let _ = window.update(cx, |_, window, _| next_frame(window, driver));
    });
}

/// Asks for the callback of the next frame. GPUI boxes one closure per request: that is the only
/// allocation of the scroll, and the frame log itself is made before it starts.
fn next_frame(window: &Window, driver: Rc<RefCell<Driver>>) {
    window.on_next_frame(move |window, cx| {
        let now = cx.background_executor().now();
        let mut d = driver.borrow_mut();
        let started = *d.started.get_or_insert(now);
        let dt = d.last.map_or(0.0, |last| (now - last).as_secs_f64());
        if d.last.is_some() {
            d.log.record((dt * 1000.0) as f32);
        }
        d.last = Some(now);
        let elapsed = (now - started).as_secs_f64();
        if elapsed >= d.seconds as f64 {
            d.done.set(true);
            drop(d);
            // Not inside the frame: the window can be read again after it.
            cx.defer(move |cx| end_scroll(&driver, cx));
            return;
        }
        let graph = d.graph.clone();
        let rows = graph.read(cx).row_count();
        let step = d.pattern.step(elapsed, dt, rows);
        drop(d);
        match step {
            Move::By(pixels) if pixels != 0.0 => {
                graph.update(cx, |graph, cx| graph.scroll_by(pixels, cx))
            }
            Move::ToRow(row) => graph.update(cx, |graph, cx| graph.scroll_to_row(row, cx)),
            Move::By(_) | Move::Rest => {}
        }
        next_frame(window, driver.clone());
    });
}

fn end_scroll(driver: &Rc<RefCell<Driver>>, cx: &mut App) {
    let d = driver.borrow();
    let report = ready_report(&d.ready)
        .with("scroll_seconds", d.seconds)
        .with("scroll_frames", d.log.len() as u64)
        .with("frames_dropped", d.log.dropped())
        .with("frame_ms", d.log.to_ms());
    finish_ok(&d.ready, report, &d.exit, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_LOAD_FAILED, EXIT_NO_FRAME};
    use crate::{open_main_window_with_loader, Session, StartState};
    use gitmedussa_core::{Error, LoadEvent};
    use gpui::TestAppContext;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const DATASET: &str = "synthetic-100k";

    fn repo_run(scenario: &'static str, seconds: Option<u64>, out: &std::path::Path) -> Run {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        Run {
            scenario,
            t0: Instant::now(),
            out: out.to_owned(),
            seconds,
            launch_epoch_ms: Some(now - 5),
            repo: Some(fake_repo()),
            dataset: Some(DATASET.to_owned()),
            tabs: Vec::new(),
            file: None,
        }
    }

    fn read(out: &std::path::Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    fn advance(cx: &mut TestAppContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    // ---- first-rows ------------------------------------------------------------------------

    #[gpui::test]
    fn first_rows_writes_the_figures_of_a_finished_load(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let json = read(&out);
        assert!(exits.codes().is_empty());
        assert_eq!(field(&json, "scenario"), "\"first-rows\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "2000");
        assert!(field(&json, "first_frame_ms").parse::<f64>().unwrap() >= 0.0);
        assert!(
            field(&json, "first_rows_since_launch_ms")
                .parse::<f64>()
                .unwrap()
                >= 5.0
        );
        let rows_ms = field(&json, "first_rows_ms").parse::<f64>().unwrap();
        let loaded_ms = field(&json, "load_finished_ms").parse::<f64>().unwrap();
        assert!(rows_ms >= 0.0 && loaded_ms >= 0.0);
        assert!(field(&json, "window_width").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "window_height").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "scale_factor").parse::<f64>().unwrap() > 0.0);
        assert!(matches!(
            field(&json, "window_active").as_str(),
            "true" | "false"
        ));
        assert!(
            !json.contains("lumen-notes"),
            "no folder in a result: {json}"
        );
    }

    #[gpui::test]
    fn first_rows_waits_for_the_load_to_finish(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-wait");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert!(
            !out.exists(),
            "the rows are drawn, the load is not finished"
        );
        send_all(&tx, load_events(100, 500, 100, 500, true));
        cx.run_until_parked();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "commits"), "500");
        let rows_ms = field(&json, "first_rows_ms").parse::<f64>().unwrap();
        let loaded_ms = field(&json, "load_finished_ms").parse::<f64>().unwrap();
        assert!(loaded_ms >= rows_ms, "{loaded_ms} {rows_ms}");
    }

    fn assert_failed(json: &str, status: &str) {
        assert_eq!(field(json, "status"), format!("\"{status}\""), "{json}");
        assert_eq!(field(json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(
            field(json, "commits"),
            "null",
            "a failed run counts nothing"
        );
        assert!(!json.contains("first_rows_since_launch_ms\": 1"), "{json}");
    }

    #[gpui::test]
    fn a_failed_load_ends_the_run_with_a_failure_that_does_not_name_the_folder(
        cx: &mut TestAppContext,
    ) {
        let out = temp_path("first-rows-failed");
        let exits = Exits::default();
        let mut events = load_events(0, 100, 100, 500, false);
        events.push(LoadEvent::Failed(Error::GitIo {
            command: "git log".to_string(),
            detail: "fatal: cannot open /home/tester/secret-repo/.git".to_string(),
        }));
        let (window, _tx) = open_repo_window(cx, events);
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let json = read(&out);
        assert_failed(&json, "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(
            !json.contains("tester") && !json.contains("secret"),
            "{json}"
        );
        assert!(!json.contains("lumen"), "{json}");
    }

    #[gpui::test]
    fn a_loader_that_ends_without_finishing_is_a_failed_load(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-dropped");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert!(!out.exists());
        drop(tx);
        cx.run_until_parked();
        assert_failed(&read(&out), "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_load_that_finds_no_commits_is_not_a_result(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-empty");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, load_events(0, 0, 1, 0, true));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_load_that_never_finishes_times_out_with_the_frame_exit_code(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-timeout");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 40_000);
        assert!(exits.codes().is_empty() && !out.exists(), "not yet");
        advance(cx, 10_000);
        assert_failed(&read(&out), "timeout");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }

    #[gpui::test]
    fn a_window_that_shows_the_welcome_screen_is_never_a_repository_result(
        cx: &mut TestAppContext,
    ) {
        let out = temp_path("first-rows-welcome");
        let exits = Exits::default();
        cx.update(crate::bind_graph_keys);
        let window = open_now(cx, |cx| {
            open_main_window_with_loader(
                StartState::Welcome,
                None,
                Rc::new(|_, _| Session::injected().1),
                cx,
            )
        });
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "repository-not-open");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_window_that_shows_another_folder_is_never_the_result_of_this_run(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-other");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(100));
        let run = Run {
            repo: Some(PathBuf::from("projects").join("another")),
            ..repo_run("first-rows", None, &out)
        };
        cx.update(|cx| first_rows(run, window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "repository-not-open");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn a_total_that_does_not_match_the_rows_is_a_failed_load(cx: &mut TestAppContext) {
        let out = temp_path("first-rows-mismatch");
        let exits = Exits::default();
        let mut events = load_events(0, 500, 100, 500, false);
        events.push(LoadEvent::Finished {
            total: 600,
            stashes_unresolved: false,
        });
        let (window, _tx) = open_repo_window(cx, events);
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_failed(&read(&out), "load-failed");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    #[gpui::test]
    fn an_error_shown_in_the_window_before_the_end_is_not_an_ok_result(cx: &mut TestAppContext) {
        let out = temp_path("idle-error-shown");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(300));
        cx.update(|cx| idle(repo_run("idle", Some(30), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 10_000);
        window
            .update(cx, |main, _, cx| {
                main.show_error(Error::malformed_output("git log", "odd"), cx)
            })
            .unwrap();
        advance(cx, 21_000);
        assert_failed(&read(&out), "repository-not-open");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }

    fn figures(width: f32, height: f32, active: bool) -> WindowFigures {
        WindowFigures {
            width,
            height,
            scale_factor: 2.0,
            active,
        }
    }

    #[test]
    fn a_window_of_the_pinned_size_that_is_active_has_no_problem() {
        for scenario in ["first-rows", "idle", "scroll"] {
            assert_eq!(window_problem(&figures(1280., 800., true), scenario), None);
        }
    }

    #[test]
    fn a_window_of_another_size_is_a_problem_for_every_scenario_and_says_which_size() {
        for scenario in ["first-rows", "idle", "scroll"] {
            let text = window_problem(&figures(1280., 801., true), scenario).expect("a problem");
            assert!(
                text.contains("1280") && text.contains("801") && text.contains("800"),
                "{text}"
            );
        }
    }

    #[test]
    fn an_inactive_window_is_a_problem_for_scroll_only() {
        let text = window_problem(&figures(1280., 800., false), "scroll").expect("a problem");
        assert!(text.contains("not active"), "{text}");
        assert_eq!(
            window_problem(&figures(1280., 800., false), "first-rows"),
            None
        );
        assert_eq!(window_problem(&figures(1280., 800., false), "idle"), None);
    }

    #[test]
    fn both_problems_are_told() {
        let text = window_problem(&figures(1000., 600., false), "scroll").expect("a problem");
        assert!(
            text.contains("1000") && text.contains("not active"),
            "{text}"
        );
    }

    #[gpui::test]
    fn a_repository_result_has_a_window_problem_field_that_is_null_for_a_good_window(
        cx: &mut TestAppContext,
    ) {
        let out = temp_path("first-rows-window");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(100));
        cx.update(|cx| first_rows(repo_run("first-rows", None, &out), window, cx, exits.exit()));
        cx.run_until_parked();
        assert_eq!(field(&read(&out), "window_problem"), "null");
    }

    // ---- idle on a repository ----------------------------------------------------------------

    #[gpui::test]
    fn idle_on_a_repository_starts_counting_when_the_load_has_finished(cx: &mut TestAppContext) {
        let out = temp_path("idle-repo");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 20, 20, 50, false));
        cx.update(|cx| idle(repo_run("idle", Some(30), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 31_000);
        assert!(
            !out.exists(),
            "the load is not finished: the idle time has not begun"
        );
        send_all(&tx, load_events(20, 50, 30, 50, true));
        cx.run_until_parked();
        advance(cx, 29_900);
        assert!(!out.exists(), "still idle");
        advance(cx, 200);
        let json = read(&out);
        assert_eq!(field(&json, "scenario"), "\"idle\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "idle_seconds"), "30");
        assert_eq!(field(&json, "commits"), "50");
        assert!(field(&json, "window_width").parse::<f64>().unwrap() > 0.0);
        assert!(field(&json, "scale_factor").parse::<f64>().unwrap() > 0.0);
        assert!(exits.codes().is_empty());
    }

    // ---- scroll ----------------------------------------------------------------------------

    /// Delivers `count` frames, `ms` apart, and returns the highest scroll position seen.
    fn frames(
        cx: &mut TestAppContext,
        window: WindowHandle<MainView>,
        count: usize,
        ms: u64,
    ) -> f32 {
        let graph = window
            .update(cx, |main, _, _| main.graph().unwrap())
            .unwrap();
        let mut highest = 0.0f32;
        for _ in 0..count {
            cx.executor().advance_clock(Duration::from_millis(ms));
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap();
            cx.run_until_parked();
            highest = highest.max(graph.read_with(cx, |graph, _| graph.scroll_top()));
        }
        highest
    }

    #[gpui::test]
    fn scroll_drives_the_list_frame_by_frame_and_writes_every_interval(cx: &mut TestAppContext) {
        let out = temp_path("scroll-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(5_000));
        cx.update(|cx| scroll(repo_run("scroll", Some(3), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 300, 8);
        assert!(!out.exists(), "2.4 s of 3 s");
        let highest = highest.max(frames(cx, window, 100, 8));
        let json = read(&out);
        assert!(highest > 100.0, "the list moved: {highest}");
        assert_eq!(field(&json, "scenario"), "\"scroll\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        assert_eq!(field(&json, "commits"), "5000");
        assert_eq!(field(&json, "scroll_seconds"), "3");
        assert_eq!(field(&json, "frames_dropped"), "0");
        assert!(
            field(&json, "first_rows_since_launch_ms")
                .parse::<f64>()
                .unwrap()
                >= 5.0
        );
        let list = field(&json, "frame_ms");
        let ms: Vec<f64> = list
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|v| v.parse().unwrap())
            .collect();
        assert!((370..=380).contains(&ms.len()), "{} frames", ms.len());
        assert_eq!(
            field(&json, "scroll_frames"),
            ms.len().to_string(),
            "scroll_frames counts the stored intervals"
        );
        assert!(ms.iter().all(|v| (7.9..8.1).contains(v)), "{ms:?}");
        assert!(exits.codes().is_empty());
    }

    #[gpui::test]
    fn scroll_makes_its_jumps_across_the_history(cx: &mut TestAppContext) {
        let out = temp_path("scroll-jumps");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(5_000));
        cx.update(|cx| scroll(repo_run("scroll", Some(30), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 960, 33);
        assert!(
            highest > 20_000.0,
            "a jump to the middle of 5,000 rows: {highest}"
        );
        assert_eq!(field(&read(&out), "status"), "\"ok\"");
    }

    #[gpui::test]
    fn scroll_gives_up_when_no_frame_comes(cx: &mut TestAppContext) {
        let out = temp_path("scroll-hidden");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(500));
        cx.update(|cx| scroll(repo_run("scroll", Some(10), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        advance(cx, 39_000);
        assert!(
            exits.codes().is_empty() && !out.exists(),
            "not before the grace is over"
        );
        advance(cx, 2_000);
        assert_failed(&read(&out), "timeout");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }

    #[gpui::test]
    fn scroll_does_not_start_before_the_load_has_finished(cx: &mut TestAppContext) {
        let out = temp_path("scroll-wait");
        let exits = Exits::default();
        let (window, tx) = open_repo_window(cx, load_events(0, 100, 100, 500, false));
        cx.update(|cx| scroll(repo_run("scroll", Some(2), &out), window, cx, exits.exit()));
        cx.run_until_parked();
        let highest = frames(cx, window, 400, 8);
        assert_eq!(highest, 0.0, "nothing scrolls while the load runs");
        send_all(&tx, load_events(100, 500, 100, 500, true));
        cx.run_until_parked();
        let highest = frames(cx, window, 300, 8);
        assert!(highest > 0.0);
        assert_eq!(field(&read(&out), "commits"), "500");
    }
}
