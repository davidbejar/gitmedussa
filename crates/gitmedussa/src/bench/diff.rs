//! Scenario `diff`: what the diff feature costs. Recorded beside the gates, never gated.
//!
//! It runs on the diff dataset (`tools/bench/prepare-dataset.sh --diff-fixtures`): the synthetic
//! 100,000-commit history with two commits of large files on top (the generator's fixtures). The
//! window is the product's own, with its real worker: a commit is selected with
//! `GraphView::select_commit_row`, a file with `CommitDetailsPanel::select_file_at` (a release
//! build has no debug selectors, so nothing is clicked), and a diff is closed with
//! `MainView::clear_diff`.
//!
//! What it records, after the repository is loaded and its rows are presented:
//!
//! 1. Memory first: the process is read before any diff, then over several cycles with the large
//!    forced diff open and again after it is closed (`footprint` and `ps`, the tools of the idle
//!    gate; `git` children counted with `ps`).
//! 2. Then, over several repetitions after a discarded one: the time from selecting a commit to its
//!    changed-file list, and to the final line counts (the fixture commit and an ordinary commit of
//!    the history), and from clicking a file to its first painted rows, for a typical file, a file
//!    at the size limit and, forced with "Load anyway", a file far above it.
//!
//! Times are taken by polling the model every millisecond on the foreground thread, so each is
//! the end of the work it names plus at most about a millisecond. The first painted rows are seen
//! after the frame that painted them, never before. Nothing here fails a run on a figure: a result
//! is `ok` when every step was reached.

use super::repo::{fail, finish_ok, gateway, ready_report, Failure, Ready};
use super::report::Report;
use super::{deadline, Exit, RepoUse, Run, ScenarioDef, EXIT_LOAD_FAILED, EXIT_NO_FRAME};
use crate::{
    CommitDetailsPanel, Counts, DiffBody, DiffEvent, DiffView, Files, GraphView, MainView,
};
use gitmedussa_core::ObjectId;
use gpui::{App, AsyncApp, Entity, WindowHandle};
use std::cell::Cell;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "diff",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_diff,
};

/// The fixture files of the generator (`gitmedussa_testrepo::FIXTURE_*`; a test keeps these equal).
pub(crate) const FIXTURE_TYPICAL: &str = "bench-diff/typical.rs";
pub(crate) const FIXTURE_NEAR_LIMIT: &str = "bench-diff/near-limit.rs";
pub(crate) const FIXTURE_FORCED: &str = "bench-diff/forced.rs";

/// How often the model is looked at while a step waits.
const POLL: Duration = Duration::from_millis(1);
/// The first row of the history that is not a fixture commit and may be an ordinary commit.
const FIRST_PLAIN_ROW: u32 = 2;
/// How many rows are tried at most for the ordinary commits with changed files.
const PLAIN_ROWS_TRIED: u32 = 400;
/// How many ordinary commits are cycled through. The details worker keeps the answers of the last
/// `CACHE_MAX_ENTRIES` commits it read, so a commit is read from Git again, not from that cache,
/// when more than that many others were selected since its last time: a ring of more than that
/// (and the fixture commit among them) keeps every selection of the cycle cold.
const COLD_RING: usize = gitmedussa_core::details::CACHE_MAX_ENTRIES + 2;

/// How much is repeated and how long it waits.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    /// Timed repetitions of the list and file measurements.
    pub reps: usize,
    /// Repetitions before them whose figures are dropped.
    pub warmups: usize,
    /// Open and close cycles of the memory measurement.
    pub cycles: usize,
    /// How long the process is left alone before a memory reading.
    pub settle: Duration,
    /// How long after a close before the next step.
    pub gap: Duration,
    /// How long one step may take.
    pub step_limit: Duration,
    /// How long the whole run may take.
    pub total_limit: Duration,
}

impl Plan {
    /// The plan of the official run: about a minute in all on the maintainer's Mac.
    pub fn official() -> Plan {
        Plan {
            reps: 5,
            warmups: 1,
            cycles: 5,
            settle: Duration::from_secs(2),
            gap: Duration::from_millis(100),
            step_limit: Duration::from_secs(90),
            total_limit: Duration::from_secs(240),
        }
    }

    /// The plan of a test: the same steps, quickly.
    #[cfg(test)]
    pub fn test() -> Plan {
        Plan {
            reps: 2,
            warmups: 1,
            cycles: 2,
            settle: Duration::from_millis(20),
            gap: Duration::from_millis(2),
            step_limit: Duration::from_secs(60),
            total_limit: Duration::from_secs(600),
        }
    }
}

fn run_diff(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    let mut plan = Plan::official();
    // SCRATCH (memory investigation, never merged): a longer rest before each memory reading and
    // fewer cycles, so the footprint can be read 20 s and more after a large diff is closed.
    let env = |name: &str| std::env::var(name).ok().and_then(|s| s.parse::<u64>().ok());
    if let Some(seconds) = env("MEMPROBE_DIFF_SETTLE_S") {
        plan.settle = Duration::from_secs(seconds);
        plan.total_limit = Duration::from_secs(1800);
    }
    if let Some(cycles) = env("MEMPROBE_DIFF_CYCLES") {
        plan.cycles = cycles as usize;
    }
    diff(run, window, cx, super::real_exit(), plan);
}

const NO_FIXTURES: Failure = Failure {
    status: "no-fixtures",
    error: "the repository has no diff fixtures (the dataset made with --diff-fixtures has them)",
    code: EXIT_LOAD_FAILED,
};
const STEP_TIMEOUT: Failure = Failure {
    status: "timeout",
    error: "a step of the diff run did not finish in time (is the window visible?)",
    code: EXIT_NO_FRAME,
};
const WINDOW_GONE: Failure = Failure {
    status: "repository-not-open",
    error: "the window does not show the repository of the run",
    code: EXIT_LOAD_FAILED,
};
const TOO_FEW_COMMITS: Failure = Failure {
    status: "diff-failed",
    error: "the history has too few ordinary commits with changed files for the cold list timings",
    code: EXIT_LOAD_FAILED,
};
const LIST_FAILED: Failure = Failure {
    status: "diff-failed",
    error: "the changed-file list or its line counts could not be read",
    code: EXIT_LOAD_FAILED,
};

// ---- Reading the process --------------------------------------------------------------------

/// The footprint in bytes in the text `footprint -f bytes` prints: the number before ` B` after
/// `Footprint: `.
pub(crate) fn parse_footprint(text: &str) -> Option<u64> {
    let (_, after) = text.split_once("Footprint: ")?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || !after[digits.len()..].starts_with(" B") {
        return None;
    }
    digits.parse().ok()
}

/// How many processes named `git` have `pid` as their parent, in the output of
/// `ps -A -o ppid=,comm=`.
pub(crate) fn count_git_children(ps: &str, pid: u32) -> u64 {
    ps.lines()
        .filter(|line| {
            let line = line.trim_start();
            let Some((parent, command)) = line.split_once(char::is_whitespace) else {
                return false;
            };
            parent.parse::<u32>() == Ok(pid) && command.trim().rsplit('/').next() == Some("git")
        })
        .count() as u64
}

/// One reading of the process: what `footprint` and `ps` say, and how many `git` children it has.
/// A figure the machine cannot give (the tools are the Mac's) is `None`.
#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    footprint: Option<u64>,
    rss: Option<u64>,
    git: Option<u64>,
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Reads the process, blocking for the few tenths of a second the tools take.
fn sample() -> Sample {
    let pid = std::process::id();
    let pid_text = pid.to_string();
    Sample {
        footprint: output_of(
            "/usr/bin/footprint",
            &["-f", "bytes", "--noCategories", &pid_text],
        )
        .and_then(|text| parse_footprint(&text)),
        rss: output_of("ps", &["-o", "rss=", "-p", &pid_text])
            .and_then(|text| text.trim().parse::<u64>().ok())
            .map(|kilobytes| kilobytes * 1024),
        git: output_of("ps", &["-A", "-o", "ppid=,comm="])
            .map(|text| count_git_children(&text, pid)),
    }
}

// ---- Driving the window ----------------------------------------------------------------------

struct Rig {
    window: WindowHandle<MainView>,
    graph: Entity<GraphView>,
    details: Entity<CommitDetailsPanel>,
    plan: Plan,
}

/// A commit whose list is measured.
#[derive(Clone, Copy)]
struct Commit {
    row: u32,
    id: ObjectId,
}

/// What the details panel shows of the files of a commit.
enum Listing {
    Pending,
    Failed,
    /// The list is there; its counts are known, still pending or not coming.
    Listed(Counts),
}

fn listing(details: &Entity<CommitDetailsPanel>, app: &App, id: Option<ObjectId>) -> Listing {
    let Some(shown) = details.read(app).shown() else {
        return Listing::Pending;
    };
    if id.is_some_and(|id| id != shown.summary.id) {
        return Listing::Pending;
    }
    match &shown.files {
        Files::Loading => Listing::Pending,
        Files::Failed(_) | Files::Stopped => Listing::Failed,
        Files::Listed { counts, .. } => Listing::Listed(*counts),
    }
}

/// Waits until `done` says so, polling; the milliseconds since `since` at that moment. Gives up
/// after the plan's step limit, by the wall clock.
async fn until(
    cx: &mut AsyncApp,
    since: Instant,
    limit: Duration,
    mut done: impl FnMut(&mut App) -> bool,
) -> Result<f64, Failure> {
    loop {
        if cx.update(|app| done(app)) {
            return Ok(since.elapsed().as_secs_f64() * 1000.0);
        }
        if since.elapsed() > limit {
            return Err(STEP_TIMEOUT);
        }
        cx.background_executor().timer(POLL).await;
    }
}

fn since_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

impl Rig {
    fn select_row(&self, cx: &mut AsyncApp, row: u32) -> Result<(), Failure> {
        cx.update(|app| {
            self.window.update(app, |_, window, cx| {
                self.graph
                    .update(cx, |graph, cx| graph.select_commit_row(row, window, cx))
            })
        })
        .map_err(|_| WINDOW_GONE)
    }

    /// Selects a commit and waits for its list, then for its line counts: the milliseconds to each.
    async fn time_list(&self, cx: &mut AsyncApp, commit: Commit) -> Result<(f64, f64), Failure> {
        let started = Instant::now();
        self.select_row(cx, commit.row)?;
        let limit = self.plan.step_limit;
        let details = self.details.clone();
        let list = until(cx, started, limit, |app| {
            !matches!(listing(&details, app, Some(commit.id)), Listing::Pending)
        })
        .await?;
        let mut counts = list;
        loop {
            match cx.update(|app| listing(&details, app, Some(commit.id))) {
                Listing::Listed(Counts::Known) => break,
                Listing::Listed(Counts::Pending) => {}
                Listing::Listed(Counts::Unavailable) | Listing::Failed => return Err(LIST_FAILED),
                Listing::Pending => return Err(LIST_FAILED),
            }
            if started.elapsed() > limit {
                return Err(STEP_TIMEOUT);
            }
            cx.background_executor().timer(POLL).await;
            counts = since_ms(started);
        }
        // `counts` is the moment the loop saw them known, never before the list.
        Ok((list, counts.max(list)))
    }

    /// Selects a commit and waits for its list (any counts), whichever commit it is: for the
    /// first look at a row. The commit and the number of files.
    async fn first_look(
        &self,
        cx: &mut AsyncApp,
        row: u32,
    ) -> Result<Option<(Commit, usize)>, Failure> {
        let started = Instant::now();
        self.select_row(cx, row)?;
        let details = self.details.clone();
        until(cx, started, self.plan.step_limit, |app| {
            !matches!(listing(&details, app, None), Listing::Pending)
        })
        .await?;
        cx.update(|app| {
            let shown = self.details.read(app).shown()?;
            let Files::Listed { listing, .. } = &shown.files else {
                return None;
            };
            Some((
                Commit {
                    row,
                    id: shown.summary.id,
                },
                listing.files().len(),
            ))
        })
        .map_or(Ok(None), |found| Ok(Some(found)))
    }

    /// The index of a path in the list of the commit shown.
    fn index_of(&self, cx: &mut AsyncApp, path: &str) -> Option<usize> {
        cx.update(|app| {
            let shown = self.details.read(app).shown()?;
            let Files::Listed { listing, .. } = &shown.files else {
                return None;
            };
            listing
                .files()
                .iter()
                .position(|file| file.path() == path.as_bytes())
        })
    }

    fn diff_view(&self, app: &App) -> Option<Entity<DiffView>> {
        self.window.read(app).ok().and_then(|main| main.diff_view())
    }

    /// Clicks file `index` of the list and waits for the first painted rows of its text diff. For
    /// a file over the limit (`forced`), waits for the "too large" body, then asks to load it
    /// anyway and waits for the rows. The figures are from the click, and for a forced file the
    /// rows are also timed from the second click.
    async fn open_file(
        &self,
        cx: &mut AsyncApp,
        index: usize,
        forced: bool,
    ) -> Result<Opened, Failure> {
        let limit = self.plan.step_limit;
        let started = Instant::now();
        cx.update(|app| {
            self.details
                .update(app, |panel, cx| panel.select_file_at(index, cx))
        });
        let armed = Cell::new(false);
        let arm = |app: &mut App| -> Option<Entity<DiffView>> {
            let view = self.diff_view(app)?;
            if !armed.replace(true) {
                view.update(app, |view, _| view.record_painted(true));
            }
            Some(view)
        };
        let mut too_large_ms = None;
        let mut since = started;
        if forced {
            let ms = until(cx, started, limit, |app| {
                arm(app).is_some_and(|view| {
                    matches!(
                        view.read(app).document().map(|d| &d.body),
                        Some(DiffBody::TooLarge(_))
                    )
                })
            })
            .await?;
            too_large_ms = Some(ms);
            since = Instant::now();
            cx.update(|app| {
                if let Some(view) = self.diff_view(app) {
                    view.update(app, |_, cx| cx.emit(DiffEvent::LoadAnyway));
                }
            });
        }
        let rows = Cell::new(0u32);
        let first_lines_ms = until(cx, since, limit, |app| {
            let Some(view) = arm(app) else {
                return false;
            };
            let view = view.read(app);
            let ready = matches!(view.document().map(|d| &d.body), Some(DiffBody::Text(_)))
                && !view.is_building()
                && view.row_count() > 0
                && !view.painted().rows.is_empty();
            if ready {
                rows.set(view.row_count());
            }
            ready
        })
        .await?;
        Ok(Opened {
            too_large_ms,
            first_lines_ms,
            rows: u64::from(rows.get()),
        })
    }

    /// Closes the diff and waits until its view is gone, then the plan's gap.
    async fn close(&self, cx: &mut AsyncApp) -> Result<(), Failure> {
        cx.update(|app| {
            self.window.update(app, |main, window, cx| {
                main.clear_diff(window, cx);
            })
        })
        .map_err(|_| WINDOW_GONE)?;
        until(cx, Instant::now(), self.plan.step_limit, |app| {
            self.diff_view(app).is_none()
        })
        .await?;
        cx.background_executor().timer(self.plan.gap).await;
        Ok(())
    }

    async fn settle(&self, cx: &mut AsyncApp) {
        cx.background_executor().timer(self.plan.settle).await;
    }
}

struct Opened {
    /// For a forced file: from the click to the "too large" body.
    too_large_ms: Option<f64>,
    /// From the click (a forced file: from "Load anyway") to the first painted rows.
    first_lines_ms: f64,
    /// The rows of the layout then.
    rows: u64,
}

// ---- The run ---------------------------------------------------------------------------------

#[derive(Default)]
struct Measured {
    fixture_files: u64,
    plain_files: Option<u64>,
    list_ms: Vec<f64>,
    counts_ms: Vec<f64>,
    cached_list_ms: Vec<f64>,
    cached_counts_ms: Vec<f64>,
    plain_list_ms: Vec<f64>,
    plain_counts_ms: Vec<f64>,
    typical_ms: Vec<f64>,
    near_limit_ms: Vec<f64>,
    forced_toolarge_ms: Vec<f64>,
    forced_ms: Vec<f64>,
    typical_rows: u64,
    near_limit_rows: u64,
    forced_rows: u64,
    before: Sample,
    open: Vec<Sample>,
    closed: Vec<Sample>,
}

async fn measure(rig: &Rig, cx: &mut AsyncApp) -> Result<Measured, Failure> {
    let mut m = Measured::default();
    // The fixture commit is the first row; check it by the files it lists.
    let (fixture, files) = rig.first_look(cx, 0).await?.ok_or(NO_FIXTURES)?;
    let index = |cx: &mut AsyncApp, path| rig.index_of(cx, path).ok_or(NO_FIXTURES);
    let (typical, near_limit, forced) = (
        index(cx, FIXTURE_TYPICAL)?,
        index(cx, FIXTURE_NEAR_LIMIT)?,
        index(cx, FIXTURE_FORCED)?,
    );
    m.fixture_files = files as u64;
    // Ordinary commits of the history: the first rows after the fixtures that have changed files.
    let rows = cx.update(|app| rig.graph.read(app).row_count());
    let mut ring: Vec<Commit> = Vec::new();
    for row in FIRST_PLAIN_ROW..rows.min(FIRST_PLAIN_ROW + PLAIN_ROWS_TRIED) {
        if let Some((commit, files)) = rig.first_look(cx, row).await? {
            if files > 0 {
                m.plain_files.get_or_insert(files as u64);
                ring.push(commit);
            }
        }
        if ring.len() == COLD_RING {
            break;
        }
    }
    if ring.len() < COLD_RING {
        return Err(TOO_FEW_COMMITS);
    }
    rig.time_list(cx, fixture).await?;
    rig.settle(cx).await;

    // Memory: before any diff, then the large forced diff open and closed, over several cycles.
    m.before = sample();
    for _ in 0..rig.plan.cycles {
        rig.open_file(cx, forced, true).await?;
        rig.settle(cx).await;
        m.open.push(sample());
        rig.close(cx).await?;
        rig.settle(cx).await;
        m.closed.push(sample());
    }

    // Times: one discarded repetition, then the timed ones.
    for rep in 0..rig.plan.warmups + rig.plan.reps {
        let kept = rep >= rig.plan.warmups;
        // Ten ordinary commits and the fixture commit, so that each selection reads Git: the
        // fixture commit is cold after the cycle (its answer was evicted from the worker's cache) and
        // is then selected again from the cache.
        let (cold, last) = ring.split_at(COLD_RING - 1);
        for commit in cold {
            let (list, counts) = rig.time_list(cx, *commit).await?;
            if kept {
                m.plain_list_ms.push(list);
                m.plain_counts_ms.push(counts);
            }
        }
        let (list, counts) = rig.time_list(cx, fixture).await?;
        if kept {
            m.list_ms.push(list);
            m.counts_ms.push(counts);
        }
        let (list, counts) = rig.time_list(cx, last[0]).await?;
        if kept {
            m.plain_list_ms.push(list);
            m.plain_counts_ms.push(counts);
        }
        let (list, counts) = rig.time_list(cx, fixture).await?;
        if kept {
            m.cached_list_ms.push(list);
            m.cached_counts_ms.push(counts);
        }
        for (index, forced) in [(typical, false), (near_limit, false), (forced, true)] {
            let opened = rig.open_file(cx, index, forced).await?;
            rig.close(cx).await?;
            if kept {
                match (index, forced) {
                    (_, true) => {
                        m.forced_ms.push(opened.first_lines_ms);
                        m.forced_toolarge_ms.extend(opened.too_large_ms);
                        m.forced_rows = opened.rows;
                    }
                    (i, _) if i == typical => {
                        m.typical_ms.push(opened.first_lines_ms);
                        m.typical_rows = opened.rows;
                    }
                    _ => {
                        m.near_limit_ms.push(opened.first_lines_ms);
                        m.near_limit_rows = opened.rows;
                    }
                }
            }
        }
    }
    Ok(m)
}

fn bytes(samples: &[Sample], pick: impl Fn(&Sample) -> Option<u64>) -> Vec<Option<u64>> {
    samples.iter().map(pick).collect()
}

impl Measured {
    fn into_report(self, base: Report, plan: &Plan) -> Report {
        base.with("diff_reps", plan.reps as u64)
            .with("diff_warmups", plan.warmups as u64)
            .with("diff_cycles", plan.cycles as u64)
            .with("settle_ms", plan.settle.as_millis() as u64)
            .with("fixture_files", self.fixture_files)
            .with("plain_files", self.plain_files)
            .with("list_ms", self.list_ms)
            .with("counts_ms", self.counts_ms)
            .with("cached_list_ms", self.cached_list_ms)
            .with("cached_counts_ms", self.cached_counts_ms)
            .with("plain_list_ms", self.plain_list_ms)
            .with("plain_counts_ms", self.plain_counts_ms)
            .with("typical_first_lines_ms", self.typical_ms)
            .with("near_limit_first_lines_ms", self.near_limit_ms)
            .with("forced_toolarge_ms", self.forced_toolarge_ms)
            .with("forced_first_lines_ms", self.forced_ms)
            .with("typical_rows", self.typical_rows)
            .with("near_limit_rows", self.near_limit_rows)
            .with("forced_rows", self.forced_rows)
            .with("footprint_before_bytes", self.before.footprint)
            .with("footprint_open_bytes", bytes(&self.open, |s| s.footprint))
            .with(
                "footprint_closed_bytes",
                bytes(&self.closed, |s| s.footprint),
            )
            .with("rss_before_bytes", self.before.rss)
            .with("rss_open_bytes", bytes(&self.open, |s| s.rss))
            .with("rss_closed_bytes", bytes(&self.closed, |s| s.rss))
            .with("git_before", self.before.git)
            .with("git_open", bytes(&self.open, |s| s.git))
            .with("git_closed", bytes(&self.closed, |s| s.git))
    }
}

/// `diff`: opens the window on the diff dataset, waits for the load, then measures. Written when
/// every step was reached; a step that cannot be reached ends the run with a failure that holds
/// fixed text only.
pub(crate) fn diff(run: Run, window: WindowHandle<MainView>, cx: &mut App, exit: Exit, plan: Plan) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        start(ready, done_exit, plan, cx)
    });
}

fn start(ready: Ready, exit: Exit, plan: Plan, cx: &mut App) {
    let Ok(graph) = super::repo::open_graph(&ready.run, ready.window, cx) else {
        return fail(&ready.run, &exit, WINDOW_GONE);
    };
    let Ok(main) = ready.window.read(cx) else {
        return fail(&ready.run, &exit, WINDOW_GONE);
    };
    let details = main.details();
    let finished = Rc::new(Cell::new(false));
    deadline(
        &ready.run,
        plan.total_limit,
        finished.clone(),
        "timeout",
        format!(
            "the diff run did not end within {} s",
            plan.total_limit.as_secs()
        ),
        EXIT_NO_FRAME,
        exit.clone(),
        cx,
    );
    let rig = Rig {
        window: ready.window,
        graph,
        details,
        plan: plan.clone(),
    };
    cx.spawn(async move |cx| {
        let result = measure(&rig, cx).await;
        if finished.replace(true) {
            return;
        }
        cx.update(|cx| match result {
            Ok(measured) => {
                let report = measured.into_report(ready_report(&ready), &plan);
                finish_ok(&ready, report, &exit, cx);
            }
            Err(failure) => fail(&ready.run, &exit, failure),
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::{field, temp_path, Exits};
    use crate::bench::{Run, EXIT_LOAD_FAILED};
    use crate::{open_main_window_with_options, real_loader, Session, StartState};
    use gitmedussa_testrepo::{DiffFixtures, Options};
    use gpui::TestAppContext;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    #[test]
    fn the_footprint_is_the_number_before_the_unit_of_the_footprint_line() {
        let text = "gitmedussa [4242]: 64-bit    Footprint: 123456789 B (16384 bytes per page)\n\n  Dirty  Clean\n";
        assert_eq!(parse_footprint(text), Some(123_456_789));
        assert_eq!(parse_footprint("Footprint: 7 B\n"), Some(7));
        assert_eq!(parse_footprint("nothing here"), None);
        assert_eq!(parse_footprint("Footprint: lots B"), None);
        assert_eq!(parse_footprint(""), None);
    }

    #[test]
    fn only_the_processes_named_git_that_are_children_of_the_pid_are_counted() {
        let ps = "\
  1 /sbin/launchd
 77 /usr/bin/git
 77 /Library/Developer/CommandLineTools/usr/bin/git
 77 /Applications/gitmedussa
 77 /usr/bin/gitk
 78 /usr/bin/git
770 /usr/bin/git
 77 git
";
        assert_eq!(count_git_children(ps, 77), 3);
        assert_eq!(count_git_children(ps, 78), 1);
        assert_eq!(count_git_children(ps, 5), 0);
        assert_eq!(count_git_children("", 77), 0);
        assert_eq!(count_git_children("garbage\n\n 77\n", 77), 0);
    }

    #[test]
    fn the_fixture_paths_are_the_generators() {
        assert_eq!(super::FIXTURE_TYPICAL, gitmedussa_testrepo::FIXTURE_TYPICAL);
        assert_eq!(
            super::FIXTURE_NEAR_LIMIT,
            gitmedussa_testrepo::FIXTURE_NEAR_LIMIT
        );
        assert_eq!(super::FIXTURE_FORCED, gitmedussa_testrepo::FIXTURE_FORCED);
    }

    #[test]
    fn the_official_plan_repeats_enough_to_give_a_median_and_a_growth() {
        let plan = Plan::official();
        assert!(plan.reps >= 5 && plan.cycles >= 5 && plan.warmups >= 1);
        assert!(plan.settle >= Duration::from_secs(2));
    }

    // ---- the scenario, on a real repository, with the product's window and worker -------------

    fn git(folder: &std::path::Path, args: &[&str]) {
        assert!(std::process::Command::new("git")
            .args(args)
            .current_dir(folder)
            .status()
            .expect("git runs")
            .success());
    }

    /// A small repository; with `fixtures`, the diff fixtures of the generator on top. The
    /// forced file is just over the product's limit of 20,000 lines on both sides together.
    fn repository(name: &str, fixtures: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-bench-diff-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        gitmedussa_testrepo::generate(
            &dir,
            &Options {
                diff_fixtures: fixtures.then_some(DiffFixtures {
                    typical_lines: 150,
                    near_limit_lines_per_side: 6_000,
                    forced_lines_per_side: 11_000,
                }),
                ..Options::small(40)
            },
        )
        .unwrap();
        git(&dir, &["status", "--porcelain"]);
        dir
    }

    fn run_on(folder: &std::path::Path, out: &std::path::Path) -> Run {
        Run {
            scenario: "diff",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
            launch_epoch_ms: None,
            repo: Some(folder.to_owned()),
            dataset: Some("synthetic-100k-diff".to_owned()),
        }
    }

    /// Runs the scenario until it has written its result or ended the process.
    fn drive(folder: &std::path::Path, name: &str, cx: &mut TestAppContext) -> (String, Vec<i32>) {
        cx.update(|cx| {
            crate::bind_graph_keys(cx);
            crate::bind_diff_keys(cx);
        });
        cx.executor().allow_parking();
        let out = temp_path(name);
        let exits = Exits::default();
        let window = cx.update(|cx| {
            open_main_window_with_options(
                StartState::Repository(folder.to_owned()),
                Some(Session::start(
                    folder,
                    gitmedussa_core::LoadOptions::default(),
                )),
                real_loader(),
                |_, _| {},
                cx,
            )
        });
        let run = run_on(folder, &out);
        let exit = exits.exit();
        cx.update(|cx| diff(run, window, cx, exit, Plan::test()));
        let started = Instant::now();
        while !out.exists() {
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(2));
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "the scenario did not finish"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        cx.run_until_parked();
        let json = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        (json, exits.codes())
    }

    fn numbers(json: &str, key: &str) -> Vec<f64> {
        let raw = field(json, key);
        let inner = raw.trim_start_matches('[').trim_end_matches(']');
        if inner.is_empty() {
            return vec![];
        }
        inner
            .split(", ")
            .map(|n| n.parse().unwrap_or(f64::NAN))
            .collect()
    }

    #[gpui::test]
    fn a_run_on_the_fixtures_times_the_list_every_file_and_the_memory_cycles(
        cx: &mut TestAppContext,
    ) {
        let folder = repository("ok", true);
        let (json, exits) = drive(&folder, "diff-ok", cx);
        let _ = std::fs::remove_dir_all(&folder);
        let plan = Plan::test();
        assert!(exits.is_empty(), "{exits:?}");
        assert_eq!(field(&json, "scenario"), "\"diff\"");
        assert_eq!(field(&json, "status"), "\"ok\"", "{json}");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k-diff\"");
        assert_eq!(field(&json, "diff_reps"), plan.reps.to_string());
        assert_eq!(field(&json, "diff_cycles"), plan.cycles.to_string());
        assert_eq!(field(&json, "fixture_files"), "3");
        for key in [
            "list_ms",
            "counts_ms",
            "cached_list_ms",
            "cached_counts_ms",
            "typical_first_lines_ms",
            "near_limit_first_lines_ms",
            "forced_toolarge_ms",
            "forced_first_lines_ms",
        ] {
            let xs = numbers(&json, key);
            assert_eq!(xs.len(), plan.reps, "{key} in {json}");
            assert!(
                xs.iter().all(|x| x.is_finite() && *x > 0.0),
                "{key}: {xs:?}"
            );
        }
        // Ordinary commits: ten cold ones a repetition, so the worker's cache never holds the one
        // that is about to be selected (it keeps at most `CACHE_MAX_ENTRIES` answers).
        for key in ["plain_list_ms", "plain_counts_ms"] {
            let xs = numbers(&json, key);
            assert_eq!(xs.len(), plan.reps * COLD_RING, "{key} in {json}");
            assert!(
                xs.iter().all(|x| x.is_finite() && *x > 0.0),
                "{key}: {xs:?}"
            );
        }
        const { assert!(COLD_RING > gitmedussa_core::details::CACHE_MAX_ENTRIES) };
        // The list is there before its line counts are.
        for (list, counts) in numbers(&json, "list_ms")
            .iter()
            .zip(numbers(&json, "counts_ms"))
        {
            assert!(counts >= *list, "{counts} {list}");
        }
        // The layouts that were painted.
        for key in ["typical_rows", "near_limit_rows", "forced_rows"] {
            assert!(field(&json, key).parse::<u64>().unwrap() > 0, "{key}");
        }
        assert!(
            field(&json, "forced_rows").parse::<u64>().unwrap()
                > field(&json, "typical_rows").parse::<u64>().unwrap()
        );
        // Memory and processes: one reading before, one per cycle open and closed.
        for key in [
            "footprint_open_bytes",
            "footprint_closed_bytes",
            "rss_open_bytes",
            "rss_closed_bytes",
            "git_open",
            "git_closed",
        ] {
            let raw = field(&json, key);
            assert_eq!(
                raw.matches(',').count() + 1,
                plan.cycles,
                "{key} has one entry per cycle: {raw}"
            );
        }
        if cfg!(unix) {
            assert_ne!(field(&json, "rss_before_bytes"), "null");
            assert_ne!(field(&json, "git_before"), "null");
            assert!(!field(&json, "git_open").contains("null"));
        }
        assert!(
            !json.contains("gitmedussa-bench-diff"),
            "no folder in a result: {json}"
        );
        assert_eq!(field(&json, "commits"), "42");
    }

    #[gpui::test]
    fn a_repository_without_the_fixtures_is_a_failed_run_that_says_so(cx: &mut TestAppContext) {
        let folder = repository("none", false);
        let (json, exits) = drive(&folder, "diff-none", cx);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(field(&json, "status"), "\"no-fixtures\"", "{json}");
        assert_eq!(exits, vec![EXIT_LOAD_FAILED]);
        assert!(field(&json, "error").contains("fixtures"));
    }
}
