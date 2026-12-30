//! Bench modes: the product measures itself when started with `--bench <scenario>`.
//!
//! Each scenario is one module with one [`ScenarioDef`] in [`SCENARIOS`]. A later iteration adds a
//! scenario (open the 100,000-commit repository, scroll for five minutes) by adding a module and
//! one line to that table. The command-line parser and the dispatch both read the table.

mod ahead;
mod change;
mod diff;
mod frames;
mod hide_solo;
mod history;
mod idle;
mod pattern;
mod repo;
mod report;
mod restored;
mod search;
mod startup;
mod tabs;

use crate::cli::BenchArgs;
use crate::{on_first_frame_presented, MainView};
use gitmedussa_core::VERSION;
use gpui::{point, px, size, App, Bounds, WindowBounds, WindowHandle, WindowOptions};
use report::Report;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub use restored::restored_state;

/// The result file layout version. Raised when a field changes meaning, never reused.
pub const SCHEMA_VERSION: u64 = 1;

/// How long the first frame may take before the run is given up (GPUI draws nothing while the
/// window is not visible, for example behind a locked screen).
pub const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(30);

/// Exit code when no frame was presented in time.
pub const EXIT_NO_FRAME: i32 = 3;
/// Exit code when the result file could not be written.
pub const EXIT_CANNOT_WRITE: i32 = 4;

/// The size, in logical points, a bench run pins its window to: the product's default, so figures
/// of the memory gate are comparable from run to run.
pub const PINNED_WINDOW: (f32, f32) = (1280., 800.);

/// Changes the window options of a bench run: the window is exactly [`PINNED_WINDOW`], at a whole
/// point position and not resizable, and an inactive window is not capped at about 30 frames per
/// second (GPUI rules A9). Normal runs never call it.
pub fn pin_window(options: &mut WindowOptions, cx: &App) {
    let (width, height) = PINNED_WINDOW;
    let pinned = size(px(width), px(height));
    // Centred, but on whole points, so that no fractional position changes how the window is laid
    // out.
    let centred = Bounds::centered(None, pinned, cx);
    let origin = point(
        px(f32::from(centred.origin.x).round()),
        px(f32::from(centred.origin.y).round()),
    );
    options.window_bounds = Some(WindowBounds::Windowed(Bounds::new(origin, pinned)));
    options.is_resizable = false;
    options.inactive_frame_interval = None;
}

/// Exit code when the repository of a run could not be loaded, or the window did not show it.
pub const EXIT_LOAD_FAILED: i32 = 6;

/// How a scenario ends the process when it gives up. The product exits for real; a test records
/// the code.
pub type Exit = Rc<dyn Fn(i32)>;

/// The exit of the product: ends the process with the code.
pub fn real_exit() -> Exit {
    Rc::new(|code| std::process::exit(code))
}

/// Whether a bench run on a repository (`--repo`) can be done: the repository scenarios open the
/// repository like a folder on the command line, and a run whose load fails or whose window does
/// not show it ends with a non-ok status (`repo.rs`). Kept as a switch: with it false the
/// command-line parser refuses a repository run again.
pub const REPO_SCENARIOS_READY: bool = true;

/// Whether a scenario takes a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoUse {
    /// `--repo` is an error: the scenario measures the welcome window.
    Never,
    /// `--repo` may be given; without it the scenario measures the welcome window.
    Optional,
    /// `--repo` and `--dataset` are required.
    Required,
    /// Like `Required`, and `--tab <folder>` is required too, once for each other repository
    /// the scenario opens as a tab.
    Tabs,
    /// Like `Required`, and `--file <path>` is required too: the file of the repository the
    /// scenario opens the history of, as a path from the top of the work tree.
    File,
}

/// One bench scenario.
#[derive(Debug)]
pub struct ScenarioDef {
    /// The name given to `--bench`, and written to the result as `scenario`.
    pub name: &'static str,
    /// Whether the scenario takes `--seconds`. If it does, the option is required; if it does
    /// not, the option is an error.
    pub takes_seconds: bool,
    /// Whether the scenario takes `--repo <folder> --dataset <name>`.
    pub repo: RepoUse,
    /// Starts the scenario once the main window is open.
    pub run: fn(Run, WindowHandle<MainView>, &mut App),
}

/// Every scenario the binary knows.
pub const SCENARIOS: &[ScenarioDef] = &[
    startup::DEF,
    idle::DEF,
    repo::FIRST_ROWS,
    repo::SCROLL,
    diff::DEF,
    ahead::DEF,
    change::DEF,
    search::DEF,
    tabs::DEF,
    restored::DEF,
    history::DEF,
    hide_solo::DEF,
];

/// What one bench launch was asked to do, and when the process started.
#[derive(Debug, Clone)]
pub struct Run {
    /// The name of the scenario, written to the result.
    pub scenario: &'static str,
    /// The first statement of `main`.
    pub t0: Instant,
    pub out: PathBuf,
    pub seconds: Option<u64>,
    pub launch_epoch_ms: Option<u64>,
    /// The repository folder. Never written to a result: a result names the dataset instead.
    pub repo: Option<PathBuf>,
    /// The name of the dataset the scenario runs on, written to every result of the run.
    pub dataset: Option<String>,
    /// The other repositories of a tabs scenario, opened as tabs after the first, in order.
    pub tabs: Vec<PathBuf>,
    /// The file a history scenario opens the history of, from the top of the work tree, with `/`
    /// between folders. Only the history scenario writes it (as `history_file`): it is a path inside
    /// the repository, never a folder of the machine.
    pub file: Option<String>,
}

/// Starts the scenario the command line asked for, once the main window is open.
pub fn start(args: BenchArgs, t0: Instant, window: WindowHandle<MainView>, cx: &mut App) {
    let run = Run {
        scenario: args.scenario.name,
        t0,
        out: args.out,
        seconds: args.seconds,
        launch_epoch_ms: args.launch_epoch_ms,
        repo: args.repo,
        dataset: args.dataset,
        tabs: args.tabs,
        file: args.file,
    };
    (args.scenario.run)(run, window, cx);
}

/// The figures taken when the first frame has been presented.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstFrame {
    /// Milliseconds from the first statement of `main` to the end of the first presented frame.
    pub first_frame_ms: f64,
    /// Milliseconds from the launcher's epoch to the same moment, with the launcher's clock.
    pub since_launch_ms: Option<f64>,
    /// Milliseconds from the launcher's epoch to the first statement of `main` (process start-up).
    pub main_start_after_launch_ms: Option<f64>,
    /// The refresh rate of the display the window is on, if GPUI knows it.
    pub refresh_hz: Option<f64>,
}

/// Works out the [`FirstFrame`] figures from three readings taken at one moment: the time since
/// `main` started, the wall clock in milliseconds since the Unix epoch, and the display's refresh
/// interval.
pub fn first_frame_figures(
    since_main: Duration,
    now_epoch_ms: f64,
    launch_epoch_ms: Option<u64>,
    refresh_interval: Option<Duration>,
) -> FirstFrame {
    let first_frame_ms = since_main.as_secs_f64() * 1000.0;
    let main_epoch_ms = now_epoch_ms - first_frame_ms;
    FirstFrame {
        first_frame_ms,
        since_launch_ms: launch_epoch_ms.map(|launch| now_epoch_ms - launch as f64),
        main_start_after_launch_ms: launch_epoch_ms.map(|launch| main_epoch_ms - launch as f64),
        refresh_hz: refresh_interval
            .filter(|interval| !interval.is_zero())
            .map(|interval| 1.0 / interval.as_secs_f64()),
    }
}

impl Run {
    /// The fields every result has. `dataset` is the name given with `--dataset`, `null` when the
    /// run used none; `commits` is `null` until the scenario sets it (`Report::set`) once the load
    /// has counted them. The first-frame fields are `null` when `first_frame` is `None`.
    pub fn report(&self, status: &str, first_frame: Option<&FirstFrame>) -> Report {
        Report::new()
            .with("schema_version", SCHEMA_VERSION)
            .with("scenario", self.scenario)
            .with("product_version", VERSION)
            .with("status", status)
            .with("dataset", self.dataset.as_deref())
            .with("commits", None::<u64>)
            .with("first_frame_ms", first_frame.map(|f| f.first_frame_ms))
            .with(
                "since_launch_ms",
                first_frame.and_then(|f| f.since_launch_ms),
            )
            .with(
                "main_start_after_launch_ms",
                first_frame.and_then(|f| f.main_start_after_launch_ms),
            )
            .with("refresh_hz", first_frame.and_then(|f| f.refresh_hz))
    }

    /// Writes the result file.
    pub fn write(&self, report: &Report) -> std::io::Result<()> {
        std::fs::write(&self.out, report.to_json())
    }

    /// Writes the result and ends the process: exit code 0 through GPUI's quit, or
    /// [`EXIT_CANNOT_WRITE`] when the file cannot be written.
    pub fn finish(&self, report: &Report, cx: &mut App) {
        match self.write(report) {
            Ok(()) => cx.quit(),
            Err(error) => {
                eprintln!("gitmedussa: cannot write {}: {error}", self.out.display());
                std::process::exit(EXIT_CANNOT_WRITE);
            }
        }
    }
}

/// Milliseconds since the Unix epoch on the wall clock.
pub(crate) fn epoch_ms_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}

/// Starts the wall-clock watchdog for the first frame. After `timeout`, unless `seen` has been set,
/// it writes a result with status `timeout` and calls `exit(`[`EXIT_NO_FRAME`]`)`.
pub fn watchdog(
    run: &Run,
    timeout: Duration,
    seen: Rc<Cell<bool>>,
    exit: impl Fn(i32) + 'static,
    cx: &mut App,
) {
    let run = run.clone();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(timeout).await;
        if seen.get() {
            return;
        }
        let error = format!(
            "no frame was presented within {} s (is the screen locked, or the window not visible?)",
            timeout.as_secs()
        );
        let report = run.report("timeout", None).with("error", error);
        if let Err(error) = run.write(&report) {
            eprintln!("gitmedussa: cannot write {}: {error}", run.out.display());
        }
        exit(EXIT_NO_FRAME);
    })
    .detach();
}

/// Starts a wall-clock deadline. After `timeout`, unless `done` has been set, it writes a result
/// with `status` and `error`, and calls `exit(code)`. [`watchdog`] is the first-frame case of it.
#[allow(clippy::too_many_arguments)]
pub fn deadline(
    run: &Run,
    timeout: Duration,
    done: Rc<Cell<bool>>,
    status: &'static str,
    error: String,
    code: i32,
    exit: Exit,
    cx: &mut App,
) {
    let run = run.clone();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(timeout).await;
        if done.get() {
            return;
        }
        done.set(true);
        let report = run.report(status, None).with("error", error);
        if let Err(error) = run.write(&report) {
            eprintln!("gitmedussa: cannot write {}: {error}", run.out.display());
        }
        exit(code);
    })
    .detach();
}

/// Arms the first-frame seam and the watchdog, and calls `then` with the figures when the first
/// frame has been presented. Every scenario starts here.
pub fn when_first_frame_presented(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    then: impl FnOnce(&Run, FirstFrame, &mut App) + 'static,
) {
    let seen = Rc::new(Cell::new(false));
    watchdog(
        &run,
        FIRST_FRAME_TIMEOUT,
        seen.clone(),
        |code| std::process::exit(code),
        cx,
    );
    on_first_frame_presented(window, cx, move |cx| {
        // The moment of the figures is the start of this callback: GPUI runs it after the frame
        // was drawn and `present()` returned. The clocks are read before anything else.
        let since_main = run.t0.elapsed();
        let now_epoch_ms = epoch_ms_now();
        seen.set(true);
        let refresh_interval = window
            .update(cx, |_, window, cx| window.refresh_interval(cx))
            .ok()
            .flatten();
        let first_frame = first_frame_figures(
            since_main,
            now_epoch_ms,
            run.launch_epoch_ms,
            refresh_interval,
        );
        then(&run, first_frame, cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visual::RunDrawn as _;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn figures_without_a_launch_epoch_have_only_the_main_clock() {
        let ff = first_frame_figures(ms(250), 1_000_250.0, None, None);
        assert_eq!(
            ff,
            FirstFrame {
                first_frame_ms: 250.0,
                since_launch_ms: None,
                main_start_after_launch_ms: None,
                refresh_hz: None,
            }
        );
    }

    #[test]
    fn figures_with_a_launch_epoch_split_launch_overhead_from_main() {
        // The launcher read its clock at 999 980; `main` started 20 ms later, at 1 000 000; the
        // frame was presented 250 ms after that.
        let ff = first_frame_figures(ms(250), 1_000_250.0, Some(999_980), None);
        assert_eq!(ff.first_frame_ms, 250.0);
        assert_eq!(ff.since_launch_ms, Some(270.0));
        assert_eq!(ff.main_start_after_launch_ms, Some(20.0));
    }

    #[test]
    fn the_refresh_rate_is_the_inverse_of_the_interval() {
        let hz = |d| first_frame_figures(ms(1), 10.0, None, d).refresh_hz;
        let hz120 = hz(Some(Duration::from_secs_f64(1.0 / 120.0))).unwrap();
        assert!((hz120 - 120.0).abs() < 1e-3);
        assert_eq!(hz(None), None);
        assert_eq!(hz(Some(Duration::ZERO)), None);
    }

    fn run() -> Run {
        Run {
            scenario: "startup",
            t0: Instant::now(),
            out: PathBuf::from("unused.json"),
            seconds: None,
            launch_epoch_ms: None,
            repo: None,
            dataset: None,
            tabs: Vec::new(),
            file: None,
        }
    }

    #[test]
    fn a_report_starts_with_the_fields_every_result_has() {
        let ff = FirstFrame {
            first_frame_ms: 250.0,
            since_launch_ms: Some(270.0),
            main_start_after_launch_ms: Some(20.0),
            refresh_hz: Some(120.0),
        };
        let json = run().report("ok", Some(&ff)).to_json();
        assert_eq!(
            json,
            format!(
                "{{\n  \"schema_version\": 1,\n  \"scenario\": \"startup\",\n  \"product_version\": \"{VERSION}\",\n  \"status\": \"ok\",\n  \"dataset\": null,\n  \"commits\": null,\n  \"first_frame_ms\": 250.000,\n  \"since_launch_ms\": 270.000,\n  \"main_start_after_launch_ms\": 20.000,\n  \"refresh_hz\": 120.000\n}}\n"
            )
        );
    }

    #[test]
    fn a_report_without_a_frame_has_null_figures_and_names_the_dataset_of_the_run() {
        let run = Run {
            repo: Some(PathBuf::from("some/folder")),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: Vec::new(),
            file: None,
            ..run()
        };
        let json = run.report("timeout", None).to_json();
        assert!(json.contains("\"dataset\": \"synthetic-100k\""));
        assert!(json.contains("\"status\": \"timeout\""));
        assert!(json.contains("\"first_frame_ms\": null"));
        assert!(json.contains("\"refresh_hz\": null"));
    }

    #[test]
    fn a_report_never_holds_the_repository_folder() {
        let run = Run {
            repo: Some(PathBuf::from("/home/tester/stash/synthetic-100k")),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: Vec::new(),
            file: None,
            ..run()
        };
        let json = run.report("ok", None).to_json();
        assert!(
            !json.contains("tester") && !json.contains("stash"),
            "{json}"
        );
    }

    #[test]
    fn the_table_holds_the_welcome_scenarios_and_the_repository_scenarios() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "startup",
                "idle",
                "first-rows",
                "scroll",
                "diff",
                "ahead-behind",
                "change-to-view",
                "search",
                "idle-tabs",
                "first-rows-restored",
                "history",
                "hide-solo"
            ]
        );
        let uses: Vec<RepoUse> = SCENARIOS.iter().map(|s| s.repo).collect();
        assert_eq!(
            uses,
            [
                RepoUse::Never,
                RepoUse::Optional,
                RepoUse::Required,
                RepoUse::Required,
                RepoUse::Required,
                RepoUse::Required,
                RepoUse::Required,
                RepoUse::Required,
                RepoUse::Tabs,
                RepoUse::Tabs,
                RepoUse::File,
                RepoUse::Required
            ]
        );
    }

    #[gpui::test]
    fn pinning_makes_the_window_exact_and_uncapped_and_leaves_the_normal_options_alone(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::WindowBounds;
        cx.update(|cx| {
            let normal = crate::main_window_options(cx);
            assert!(
                normal.inactive_frame_interval.is_some(),
                "the application keeps its cap"
            );
            assert!(normal.is_resizable);
            let mut pinned = crate::main_window_options(cx);
            pin_window(&mut pinned, cx);
            assert_eq!(pinned.inactive_frame_interval, None);
            assert!(!pinned.is_resizable);
            let Some(WindowBounds::Windowed(bounds)) = pinned.window_bounds else {
                panic!("a windowed pin");
            };
            assert_eq!(
                (f32::from(bounds.size.width), f32::from(bounds.size.height)),
                PINNED_WINDOW
            );
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            assert!(
                x == x.round() && y == y.round(),
                "a whole point position: {x} {y}"
            );
            // Nothing else changed.
            assert_eq!(
                pinned.titlebar.and_then(|t| t.title),
                normal.titlebar.and_then(|t| t.title)
            );
            assert_eq!(pinned.window_min_size, normal.window_min_size);
        });
    }

    #[test]
    fn write_creates_the_result_file_and_reports_a_bad_path() {
        let out = test_support::temp_path("write");
        let run = Run {
            out: out.clone(),
            ..run()
        };
        run.write(&Report::new().with("a", 1u64)).unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "{\n  \"a\": 1\n}\n");
        std::fs::remove_file(&out).unwrap();
        let bad = Run {
            out: out.parent().unwrap().join("no-such-folder").join("r.json"),
            ..run
        };
        assert!(bad.write(&Report::new()).is_err());
    }

    fn watched(
        out: &std::path::Path,
        seen: bool,
        cx: &mut gpui::TestAppContext,
    ) -> Rc<std::cell::RefCell<Vec<i32>>> {
        let exits = Rc::new(std::cell::RefCell::new(Vec::new()));
        let run = Run {
            out: out.to_owned(),
            ..run()
        };
        let recorded = exits.clone();
        cx.update(|cx| {
            watchdog(
                &run,
                Duration::from_secs(30),
                Rc::new(Cell::new(seen)),
                move |code| recorded.borrow_mut().push(code),
                cx,
            )
        });
        exits
    }

    #[gpui::test]
    fn the_watchdog_writes_a_timeout_result_and_exits_when_no_frame_came(
        cx: &mut gpui::TestAppContext,
    ) {
        let out = test_support::temp_path("watchdog");
        let exits = watched(&out, false, cx);
        cx.advance_clock(Duration::from_millis(29_999));
        cx.run_drawn();
        assert!(
            exits.borrow().is_empty() && !out.exists(),
            "not before the time is up"
        );
        cx.advance_clock(Duration::from_millis(2));
        cx.run_drawn();
        assert_eq!(*exits.borrow(), vec![EXIT_NO_FRAME]);
        let json = std::fs::read_to_string(&out).unwrap();
        assert_eq!(test_support::field(&json, "status"), "\"timeout\"");
        assert!(test_support::field(&json, "error").contains("30 s"));
        std::fs::remove_file(&out).unwrap();
    }

    #[gpui::test]
    fn the_watchdog_does_nothing_when_the_frame_came(cx: &mut gpui::TestAppContext) {
        let out = test_support::temp_path("watchdog-quiet");
        let exits = watched(&out, true, cx);
        cx.advance_clock(Duration::from_secs(60));
        cx.run_drawn();
        assert!(exits.borrow().is_empty() && !out.exists());
    }
}

/// Helpers for the tests of the scenarios.
#[cfg(test)]
pub(crate) mod test_support {
    use crate::visual::RunDrawn as _;
    use crate::{open_main_window_with_loader, MainView, Session, StartState};
    use futures::channel::mpsc::UnboundedSender;
    use gitmedussa_core::{
        CommitBatch, CommitBatchBuilder, CommitGraph, CommitView, GitRef, LoadEvent, ObjectId,
        RefKind, RepositoryInfo,
    };
    use gpui::{TestAppContext, TestBackgroundExecutorExt as _, WindowHandle};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    pub type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

    /// Opens a window with `open`, runs that open and nothing else (one scheduler tick), and
    /// returns the window. The same helper as `open_now` in `tests/common`, which says what it
    /// guarantees; it panics if the open was not the next task to run.
    pub fn open_now<V: 'static>(
        cx: &mut TestAppContext,
        open: impl FnOnce(&mut gpui::App) -> gpui::Task<gpui::Result<WindowHandle<V>>>,
    ) -> WindowHandle<V> {
        use futures::FutureExt as _;
        let task = cx.update(open);
        assert!(cx.tick(), "the open is queued as a task");
        task.now_or_never()
            .expect("the open was the next task to run")
            .expect("the window can be opened")
    }

    /// The folder every test window is "opened" on: nothing is read from it.
    pub fn fake_repo() -> PathBuf {
        PathBuf::from("projects").join("lumen-notes")
    }

    pub fn oid(n: u32) -> ObjectId {
        let mut bytes = [0u8; 20];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        bytes[19] = 1;
        ObjectId::from_bytes(bytes)
    }

    /// The events of a straight history of `total` commits, from commit `from` up to `upto`, in
    /// batches of at most `per_batch`: `Opened` first when `from` is zero, and the refs and
    /// `Finished` last when `finish`. A load sent in several parts uses the same `per_batch` and
    /// ends each part where the next begins: the batches before `from` are made again (one
    /// builder serves one load) and not returned.
    pub fn load_events(
        from: u32,
        upto: u32,
        per_batch: u32,
        total: u32,
        finish: bool,
    ) -> Vec<LoadEvent<CommitBatch>> {
        let mut builder = CommitBatchBuilder::new();
        let mut events = Vec::new();
        if from == 0 {
            events.push(LoadEvent::Opened(RepositoryInfo {
                work_tree: Some(PathBuf::from("/work/repo")),
                git_dir: PathBuf::from("/work/repo/.git"),
                common_dir: PathBuf::from("/work/repo/.git"),
                is_bare: false,
                commit_graph: CommitGraph::Single,
                opened_inside_work_tree: true,
            }));
        }
        let mut first = 0;
        while first < upto {
            let limit = if first < from { from } else { upto };
            let count = per_batch.min(limit - first);
            for k in first..first + count {
                let parents = if k + 1 < total {
                    vec![oid(k + 1)]
                } else {
                    vec![]
                };
                let subject = format!("Commit number {k}");
                builder.push(CommitView {
                    id: oid(k),
                    parents: &parents,
                    author_name: "Ada Lovelace",
                    author_email: "someone@example.org",
                    author_time: 1_700_000_000 - i64::from(k) * 3600,
                    author_utc_offset_minutes: 60,
                    subject: &subject,
                });
            }
            let batch = builder.take_batch();
            if first >= from {
                events.push(LoadEvent::Commits(batch));
            }
            first += count;
        }
        if finish {
            events.push(LoadEvent::RefsKnown(vec![GitRef {
                kind: RefKind::LocalBranch,
                name: "main".to_string(),
                target: oid(0),
                is_checked_out: true,
            }]));
            events.push(LoadEvent::Finished {
                total,
                stashes_unresolved: false,
            });
        }
        events
    }

    /// A whole load of `total` commits.
    pub fn whole_load(total: u32) -> Vec<LoadEvent<CommitBatch>> {
        load_events(0, total, 1000, total, true)
    }

    pub fn send_all(tx: &Tx, events: Vec<LoadEvent<CommitBatch>>) {
        for event in events {
            tx.unbounded_send(event).unwrap();
        }
    }

    /// Opens the main window on [`fake_repo`] as the product does for a folder on the command
    /// line: with a load that was started before the window. `first` is sent before it opens.
    pub fn open_repo_window(
        cx: &mut TestAppContext,
        first: Vec<LoadEvent<CommitBatch>>,
    ) -> (WindowHandle<MainView>, Tx) {
        cx.update(crate::bind_graph_keys);
        let (tx, session) = Session::injected();
        send_all(&tx, first);
        let window = open_now(cx, |cx| {
            open_main_window_with_loader(
                StartState::from_command_line(Some(fake_repo())),
                Some(session),
                Rc::new(|_, _| Session::injected().1),
                cx,
            )
        });
        (window, tx)
    }

    /// What a test exit recorded.
    #[derive(Clone, Default)]
    pub struct Exits(pub Rc<RefCell<Vec<i32>>>);

    impl Exits {
        pub fn exit(&self) -> super::Exit {
            let codes = self.0.clone();
            Rc::new(move |code| codes.borrow_mut().push(code))
        }
        pub fn codes(&self) -> Vec<i32> {
            self.0.borrow().clone()
        }
    }

    /// Runs `git` in `folder` the way the tests make their repositories: no hooks, no signing.
    pub fn git(folder: &std::path::Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=Ada Lovelace",
                "-c",
                "user.email=ada@example.org",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=",
                "-c",
                "maintenance.auto=false",
                "-c",
                "gc.auto=0",
            ])
            .args(args)
            .current_dir(folder)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?}");
    }

    /// A small real repository of three commits on `main`, in a folder of its own. With `tracking`,
    /// `main` has an upstream, `origin/main`, one commit behind it.
    pub fn real_repo(name: &str, tracking: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-bench-real-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        for file in ["one", "two", "three"] {
            std::fs::write(dir.join(file), file).unwrap();
            git(&dir, &["add", "."]);
            git(&dir, &["commit", "-q", "-m", file]);
        }
        if tracking {
            git(
                &dir,
                &["remote", "add", "origin", "https://example.invalid/r.git"],
            );
            git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
            git(&dir, &["config", "branch.main.remote", "origin"]);
            git(&dir, &["config", "branch.main.merge", "refs/heads/main"]);
        }
        dir
    }

    /// The window the application opens for `folder`: the real loader, details worker, work tree
    /// reads and watcher, and an active window.
    pub fn open_real_window(
        folder: &std::path::Path,
        cx: &mut TestAppContext,
    ) -> WindowHandle<MainView> {
        cx.update(crate::bind_graph_keys);
        cx.executor().allow_parking();
        let window = open_now(cx, |cx| {
            crate::open_main_window_with_options(
                StartState::Repository(folder.to_owned()),
                Some(Session::start(
                    folder,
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
            .expect("the window is open");
        window
    }

    /// Lets the window and its threads run until `done` says so, or panics after `limit`.
    pub fn pump_until(
        cx: &mut TestAppContext,
        limit: std::time::Duration,
        what: &str,
        mut done: impl FnMut() -> bool,
    ) {
        let started = std::time::Instant::now();
        while !done() {
            cx.run_drawn();
            cx.advance_clock(std::time::Duration::from_millis(2));
            assert!(started.elapsed() < limit, "timed out waiting for {what}");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        cx.run_drawn();
    }

    /// A result path no other test uses.
    pub fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "gitmedussa-bench-{}-{name}.json",
            std::process::id()
        ))
    }

    /// The raw JSON text of one top-level field of a result written by `Report`.
    pub fn field(json: &str, key: &str) -> String {
        let prefix = format!("  \"{key}\": ");
        json.lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("no field {key} in {json}"))
            .trim_end_matches(',')
            .to_owned()
    }
}
