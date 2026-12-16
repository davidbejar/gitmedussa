//! Scenario `hide-solo`: how long hiding, soloing and showing branches takes in the real window, and
//! the memory while branches are hidden. Recorded, never gated.
//!
//! After the repository is loaded and its first rows are presented (the same gateway as the gates):
//!
//! 1. **The branch.** The local branches that are not checked out are taken in name order and each is
//!    hidden and shown again in one go (no frame in between); the branch whose hide removes the most
//!    rows is the one the run measures (the first in name order when several remove as many). It is
//!    the choice that makes a hide change the most rows. A history in which no hide removes a row
//!    (every branch is reached by `HEAD`, a tag or a stash) ends the run with `nothing-to-hide`.
//! 2. **The steps.** One discarded repetition and then the timed ones, each: hide the branch, show
//!    all, solo the branch, show all (`GraphView::hide`, `show_all`, `solo`, the calls the left panel
//!    and the menu make). Each step is two times: from just before the call to the end of the call
//!    (`*_call_ms`), and to the end of the next frame that was presented with the new rows
//!    (`*_ms`, the hook `on_first_rows_presented`, which runs after `present()`, armed in the same
//!    update as the call so no frame with the old rows can satisfy it). Every step rests a moment
//!    after its frame, so the next starts from a quiet window.
//! 3. **The memory.** The branch is soloed once more and the window is idle for `--seconds`. The script
//!    reads the memory from outside at a fixed time inside that stretch, as for the idle gate. The
//!    result says how many rows were shown and how many branches were hidden.
//! 4. Every branch is shown again before the result is written: `commits` is the whole history.

use super::repo::{fail, finish_ok, gateway, open_graph, poll_until, ready_report, Failure};
use super::{deadline, Exit, RepoUse, Run, ScenarioDef, EXIT_LOAD_FAILED, EXIT_NO_FRAME};
use crate::{GraphView, MainView};
use gitmedussa_core::{GitRef, RefKind};
use gpui::{App, AsyncApp, Context, Entity, WindowHandle};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "hide-solo",
    takes_seconds: true,
    repo: RepoUse::Required,
    run: run_hide_solo,
};

/// What a run repeats: the timed repetitions, the discarded ones before, and the rest after each step.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    pub(super) reps: usize,
    pub(super) warmups: usize,
    pub(super) rest: Duration,
}

const REAL: Plan = Plan {
    reps: 5,
    warmups: 1,
    rest: Duration::from_millis(50),
};

/// How long the work before the idle stretch (the choice of the branch and the steps) may take once the
/// load is ready. The script's killer ends a launch 60 s after its nominal time (the idle seconds plus 40).
pub const HIDE_TIMEOUT: Duration = Duration::from_secs(90);

/// The candidates are tried in bursts, so that the window draws and the deadline's timer runs
/// between them.
const BURST: usize = 25;

/// No local branch (other than the checked-out one) has a commit that only it reaches.
const NOTHING_TO_HIDE: Failure = Failure {
    status: "nothing-to-hide",
    error: "no local branch has commits that only it reaches, so hiding one removes no row",
    code: EXIT_LOAD_FAILED,
};

/// A step did not do what it is for: a hide that left every row shown, a show all that left rows
/// hidden, or a call that refused.
const STEP_WRONG: Failure = Failure {
    status: "hide-failed",
    error: "a hide, solo or show all did not change the rows shown as it should",
    code: EXIT_LOAD_FAILED,
};

fn run_hide_solo(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    hide_solo_with(run, window, cx, super::real_exit(), &REAL);
}

/// One step as measured.
struct Step {
    /// Whether the call changed the hidden set.
    changed: bool,
    /// From just before the call to the end of the call, milliseconds.
    call_ms: f64,
    /// From just before the call to the end of the next frame presented with the new rows.
    frame_ms: f64,
    /// The rows shown after the call.
    rows: u32,
}

/// Makes the call `op` on the graph, and waits for the frame that shows its result. `None` when the
/// run's deadline ended the run first.
async fn step(
    cx: &mut AsyncApp,
    graph: &Entity<GraphView>,
    done: &Cell<bool>,
    op: impl FnOnce(&mut GraphView, &mut Context<GraphView>) -> bool,
) -> Option<Step> {
    let shown: Rc<Cell<Option<Instant>>> = Rc::default();
    let cell = shown.clone();
    let (started, call_ms, changed, rows) = cx.update(|app| {
        graph.update(app, |graph, cx| {
            let started = Instant::now();
            let changed = op(graph, cx);
            let call_ms = started.elapsed().as_secs_f64() * 1000.0;
            // Armed after the call, in the same update: the frame that runs it has the new rows.
            graph.on_first_rows_presented(cx, move |_| cell.set(Some(Instant::now())));
            (started, call_ms, changed, graph.row_count())
        })
    });
    poll_until(cx, started, done, |_| shown.get().is_some()).await?;
    let frame_ms = shown
        .get()?
        .saturating_duration_since(started)
        .as_secs_f64()
        * 1000.0;
    Some(Step {
        changed,
        call_ms,
        frame_ms,
        rows,
    })
}

/// The times of the timed repetitions of the four steps.
#[derive(Default)]
struct Times {
    hide: (Vec<f64>, Vec<f64>),
    solo: (Vec<f64>, Vec<f64>),
    show_after_hide: (Vec<f64>, Vec<f64>),
    show_after_solo: (Vec<f64>, Vec<f64>),
}

fn keep(into: &mut (Vec<f64>, Vec<f64>), step: &Step) {
    into.0.push(step.frame_ms);
    into.1.push(step.call_ms);
}

pub(super) fn hide_solo_with(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
    plan: &'static Plan,
) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let seconds = ready
            .run
            .seconds
            .expect("the hide-solo scenario takes --seconds");
        let graph = match open_graph(&ready.run, ready.window, cx) {
            Ok(graph) => graph,
            Err(failure) => return fail(&ready.run, &done_exit, failure),
        };
        let done = Rc::new(Cell::new(false));
        deadline(
            &ready.run,
            HIDE_TIMEOUT,
            done.clone(),
            "timeout",
            format!(
                "the hide, solo and show all steps did not finish within {} s of the load",
                HIDE_TIMEOUT.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        cx.spawn(async move |cx| {
            let total = cx.update(|app| graph.read(app).row_count());
            // 1. The branch.
            let mut candidates: Vec<GitRef> = cx.update(|app| {
                graph
                    .read(app)
                    .refs()
                    .iter()
                    .filter(|r| r.kind == RefKind::LocalBranch && !r.is_checked_out)
                    .cloned()
                    .collect()
            });
            candidates.sort_by(|a, b| a.name.cmp(&b.name));
            let mut best: Option<(u32, usize)> = None;
            for (i, branch) in candidates.iter().enumerate() {
                let removed = cx.update(|app| {
                    graph.update(app, |graph, cx| {
                        graph.hide(branch, cx);
                        let after = graph.row_count();
                        graph.unhide(branch, cx);
                        total.saturating_sub(after)
                    })
                });
                if removed > best.map_or(0, |(most, _)| most) {
                    best = Some((removed, i));
                }
                if i % BURST == BURST - 1 {
                    cx.background_executor()
                        .timer(Duration::from_millis(1))
                        .await;
                    if done.get() {
                        return;
                    }
                }
            }
            let Some((removed, at)) = best else {
                done.set(true);
                return fail(&ready.run, &done_exit, NOTHING_TO_HIDE);
            };
            let branch = candidates[at].clone();
            let quiet = cx.update(|app| {
                graph.read(app).hidden_count() == 0 && graph.read(app).row_count() == total
            });
            if !quiet {
                done.set(true);
                return fail(&ready.run, &done_exit, STEP_WRONG);
            }

            // 2. The steps.
            let mut times = Times::default();
            let (mut after_hide, mut after_solo) = (0, 0);
            for rep in 0..plan.warmups + plan.reps {
                let timed = rep >= plan.warmups;
                let Some(hide) = step(cx, &graph, &done, |g, cx| g.hide(&branch, cx)).await else {
                    return;
                };
                cx.background_executor().timer(plan.rest).await;
                let Some(show_a) = step(cx, &graph, &done, |g, cx| g.show_all(cx)).await else {
                    return;
                };
                cx.background_executor().timer(plan.rest).await;
                let Some(solo) = step(cx, &graph, &done, |g, cx| g.solo(&branch, cx)).await else {
                    return;
                };
                cx.background_executor().timer(plan.rest).await;
                let Some(show_b) = step(cx, &graph, &done, |g, cx| g.show_all(cx)).await else {
                    return;
                };
                cx.background_executor().timer(plan.rest).await;
                let right = hide.changed
                    && hide.rows < total
                    && show_a.changed
                    && show_a.rows == total
                    && solo.changed
                    && show_b.changed
                    && show_b.rows == total;
                if !right {
                    done.set(true);
                    return fail(&ready.run, &done_exit, STEP_WRONG);
                }
                (after_hide, after_solo) = (hide.rows, solo.rows);
                if timed {
                    keep(&mut times.hide, &hide);
                    keep(&mut times.show_after_hide, &show_a);
                    keep(&mut times.solo, &solo);
                    keep(&mut times.show_after_solo, &show_b);
                }
            }

            // 3. Idle, with the branch soloed.
            let Some(_) = step(cx, &graph, &done, |g, cx| g.solo(&branch, cx)).await else {
                return;
            };
            let (idle_rows, idle_hidden) = cx.update(|app| {
                let graph = graph.read(app);
                (graph.row_count(), graph.hidden_count())
            });
            let idle_started = Instant::now();
            // The deadline is for the work before the idle stretch: a stretch longer than it is the
            // script's to cut short (its killer), not the deadline's.
            done.set(true);
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;

            // 4. Every branch shown again: `commits` is the whole history.
            let shown = cx.update(|app| {
                graph.update(app, |graph, cx| {
                    graph.show_all(cx);
                    graph.row_count()
                })
            });
            if shown != total {
                return fail(&ready.run, &done_exit, STEP_WRONG);
            }
            let report = ready_report(&ready)
                .with("idle_seconds", seconds)
                .with("hide_branch", branch.name.clone())
                .with("hide_candidates", candidates.len() as u64)
                .with("hide_branch_rows_removed", u64::from(removed))
                .with("hide_reps", plan.reps as u64)
                .with("hide_warmups", plan.warmups as u64)
                .with("hide_rows_total", u64::from(total))
                .with("hide_rows_after_hide", u64::from(after_hide))
                .with("hide_rows_after_solo", u64::from(after_solo))
                .with("hide_ms", times.hide.0)
                .with("hide_call_ms", times.hide.1)
                .with("solo_ms", times.solo.0)
                .with("solo_call_ms", times.solo.1)
                .with("show_all_after_hide_ms", times.show_after_hide.0)
                .with("show_all_after_hide_call_ms", times.show_after_hide.1)
                .with("show_all_after_solo_ms", times.show_after_solo.0)
                .with("show_all_after_solo_call_ms", times.show_after_solo.1)
                .with("hide_idle_rows_shown", u64::from(idle_rows))
                .with("hide_idle_hidden_branches", idle_hidden as u64)
                .with(
                    "hide_idle_started_ms",
                    idle_started
                        .saturating_duration_since(ready.run.t0)
                        .as_secs_f64()
                        * 1000.0,
                );
            cx.update(|app| finish_ok(&ready, report, &done_exit, app));
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{Run, EXIT_LOAD_FAILED};
    use gitmedussa_core::{
        CommitBatch, CommitBatchBuilder, CommitView, GitRef, LoadEvent, ObjectId, RefKind,
    };
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};
    use std::path::Path;
    use std::time::{Duration, Instant};

    const TEST_PLAN: Plan = Plan {
        reps: 2,
        warmups: 1,
        rest: Duration::from_millis(2),
    };

    /// A load of the commits `(id number, parent id numbers)`, newest first, and the branches
    /// `(name, tip id number, checked out)`.
    fn load_of(
        commits: &[(u32, &[u32])],
        branches: &[(&str, u32, bool)],
    ) -> Vec<LoadEvent<CommitBatch>> {
        let mut events = load_events(0, 0, 1, 0, false);
        let mut builder = CommitBatchBuilder::new();
        for (position, (id, parents)) in commits.iter().enumerate() {
            let parents: Vec<ObjectId> = parents.iter().map(|p| oid(*p)).collect();
            builder.push(CommitView {
                id: oid(*id),
                parents: &parents,
                author_name: "Ada Lovelace",
                author_email: "someone@example.org",
                author_time: 1_700_000_000 - position as i64 * 3600,
                author_utc_offset_minutes: 60,
                subject: &format!("Commit number {id}"),
            });
        }
        events.push(LoadEvent::Commits(builder.take_batch()));
        events.push(LoadEvent::RefsKnown(
            branches
                .iter()
                .map(|(name, tip, checked_out)| GitRef {
                    kind: RefKind::LocalBranch,
                    name: (*name).to_string(),
                    target: oid(*tip),
                    is_checked_out: *checked_out,
                })
                .collect(),
        ));
        events.push(LoadEvent::Finished {
            total: commits.len() as u32,
            stashes_unresolved: false,
        });
        events
    }

    /// 26 commits. `main` (checked out) is the chain 20 to 39. `topic-a` has four commits of its own
    /// (0 to 3) on top of 22, `topic-b` two (10, 11). With `tie`, `aaa` has four of its own as well
    /// (50 to 53), as many as `topic-a`.
    fn forked(tie: bool) -> Vec<LoadEvent<CommitBatch>> {
        let mut commits: Vec<(u32, Vec<u32>)> =
            vec![(0, vec![1]), (1, vec![2]), (2, vec![3]), (3, vec![22])];
        let mut branches = vec![("topic-a", 0, false), ("topic-b", 10, false)];
        if tie {
            commits.extend([
                (50, vec![51]),
                (51, vec![52]),
                (52, vec![53]),
                (53, vec![22]),
            ]);
            branches.push(("aaa", 50, false));
        }
        commits.extend([(10, vec![11]), (11, vec![22])]);
        commits.extend((20..39).map(|n| (n, vec![n + 1])));
        commits.push((39, vec![]));
        branches.push(("main", 20, true));
        let borrowed: Vec<(u32, &[u32])> =
            commits.iter().map(|(n, p)| (*n, p.as_slice())).collect();
        load_of(&borrowed, &branches)
    }

    fn run_on(out: &Path) -> Run {
        Run {
            scenario: "hide-solo",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: Some(1),
            launch_epoch_ms: Some(1),
            repo: Some(fake_repo()),
            dataset: Some("synthetic-100k".to_owned()),
            tabs: Vec::new(),
            file: None,
        }
    }

    fn read(out: &Path) -> String {
        let json = std::fs::read_to_string(out).expect("the result file is written");
        std::fs::remove_file(out).unwrap();
        json
    }

    /// Lets time pass and the window draw, as the platform does, until `done`.
    fn run_frames(
        cx: &mut TestAppContext,
        window: WindowHandle<crate::MainView>,
        mut done: impl FnMut() -> bool,
    ) {
        for _ in 0..6000 {
            cx.executor().advance_clock(Duration::from_millis(2));
            cx.run_until_parked();
            VisualTestContext::from_window(window.into(), cx).update(|window, app| {
                let needed = window.draw(app);
                needed.clear(app);
            });
            if done() {
                break;
            }
        }
        cx.run_until_parked();
    }

    fn list(json: &str, key: &str) -> Vec<f64> {
        field(json, key)
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|n| n.parse().unwrap())
            .collect()
    }

    fn number(json: &str, key: &str) -> u64 {
        field(json, key).parse().unwrap()
    }

    fn run_to_result(
        cx: &mut TestAppContext,
        events: Vec<LoadEvent<CommitBatch>>,
        name: &str,
    ) -> (String, Exits, WindowHandle<crate::MainView>) {
        let out = temp_path(name);
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, events);
        cx.update(|cx| hide_solo_with(run_on(&out), window, cx, exits.exit(), &TEST_PLAN));
        run_frames(cx, window, || out.exists());
        (read(&out), exits, window)
    }

    #[gpui::test]
    fn the_branch_whose_hide_removes_the_most_rows_is_hidden_soloed_and_shown_again_and_timed(
        cx: &mut TestAppContext,
    ) {
        let (json, exits, window) = run_to_result(cx, forked(false), "hide-ok");
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        assert_eq!(field(&json, "scenario"), "\"hide-solo\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "dataset"), "\"synthetic-100k\"");
        // `commits` is the whole history: the run ends with nothing hidden.
        assert_eq!(number(&json, "commits"), 26);
        // The branch: the local branch (not the checked-out one) with the most rows of its own.
        assert_eq!(field(&json, "hide_branch"), "\"topic-a\"");
        assert_eq!(number(&json, "hide_candidates"), 2);
        assert_eq!(number(&json, "hide_branch_rows_removed"), 4);
        // The rows shown: all, after the hide, after the solo.
        assert_eq!(number(&json, "hide_rows_total"), 26);
        assert_eq!(number(&json, "hide_rows_after_hide"), 22);
        assert_eq!(number(&json, "hide_rows_after_solo"), 24);
        assert_eq!(number(&json, "hide_reps"), 2);
        assert_eq!(number(&json, "hide_warmups"), 1);
        // One time of each step per timed repetition, from the call to the frame, and the call itself.
        for key in ["hide", "solo", "show_all_after_hide", "show_all_after_solo"] {
            let to_frame = list(&json, &format!("{key}_ms"));
            let call = list(&json, &format!("{key}_call_ms"));
            assert_eq!(to_frame.len(), 2, "{key}");
            assert_eq!(call.len(), 2, "{key}");
            for (frame, call) in to_frame.iter().zip(&call) {
                assert!(*call >= 0.0 && frame >= call, "{key}: {frame} {call}");
            }
        }
        // The idle stretch: soloed, nothing happening, started after the steps.
        assert_eq!(number(&json, "hide_idle_rows_shown"), 24);
        assert!(number(&json, "hide_idle_hidden_branches") >= 1);
        assert!(field(&json, "hide_idle_started_ms").parse::<f64>().unwrap() > 0.0);
        assert_eq!(field(&json, "idle_seconds"), "1");
        // The window is left with every branch shown.
        let graph = window
            .update(cx, |main, _, _| main.graph().unwrap())
            .unwrap();
        assert_eq!(graph.read_with(cx, |g, _| g.hidden_count()), 0);
        assert_eq!(graph.read_with(cx, |g, _| g.row_count()), 26);
    }

    #[gpui::test]
    fn the_deadline_covers_the_steps_not_the_idle_stretch(cx: &mut TestAppContext) {
        // An idle stretch longer than the deadline must not end the run: the steps were done in time.
        let out = temp_path("hide-long-idle");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, forked(false));
        let mut run = run_on(&out);
        run.seconds = Some(HIDE_TIMEOUT.as_secs() + 60);
        cx.update(|cx| hide_solo_with(run, window, cx, exits.exit(), &TEST_PLAN));
        // Long enough for the steps to be over and the idle stretch to have begun.
        let mut frames = 0;
        run_frames(cx, window, || {
            frames += 1;
            frames >= 300 || out.exists()
        });
        assert!(!out.exists());
        cx.executor()
            .advance_clock(HIDE_TIMEOUT + Duration::from_secs(1));
        cx.run_until_parked();
        assert!(!out.exists(), "the deadline ended the idle stretch");
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        cx.executor().advance_clock(Duration::from_secs(60));
        run_frames(cx, window, || out.exists());
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
    }

    #[gpui::test]
    fn steps_that_never_finish_end_the_run_with_a_timeout(cx: &mut TestAppContext) {
        // Every commit is reached by `topic` alone (the checked-out `main` points at a commit that is
        // not loaded), so the hide leaves no row, no frame has rows, and the step waits for ever.
        let out = temp_path("hide-timeout");
        let exits = Exits::default();
        let commits: Vec<(u32, &[u32])> = vec![(0, &[1]), (1, &[2]), (2, &[])];
        let events = load_of(&commits, &[("main", 99, true), ("topic", 0, false)]);
        let (window, _tx) = open_repo_window(cx, events);
        cx.update(|cx| hide_solo_with(run_on(&out), window, cx, exits.exit(), &TEST_PLAN));
        run_frames(cx, window, || out.exists());
        assert!(!out.exists());
        cx.executor()
            .advance_clock(HIDE_TIMEOUT + Duration::from_secs(1));
        cx.run_until_parked();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert!(field(&json, "error").contains("90 s"), "{json}");
        assert_eq!(exits.codes(), vec![crate::bench::EXIT_NO_FRAME]);
    }

    #[gpui::test]
    fn two_branches_that_remove_as_many_rows_are_told_apart_by_name_order(cx: &mut TestAppContext) {
        let (json, _, _) = run_to_result(cx, forked(true), "hide-tie");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "hide_branch"), "\"aaa\"");
        assert_eq!(number(&json, "hide_candidates"), 3);
        assert_eq!(number(&json, "hide_branch_rows_removed"), 4);
    }

    #[gpui::test]
    fn a_history_where_no_hide_removes_a_row_ends_the_run_with_a_failure_and_no_figures(
        cx: &mut TestAppContext,
    ) {
        // `side` is reached by `main`: hiding it changes no row; `main` is checked out.
        let commits: Vec<(u32, &[u32])> = vec![(0, &[1]), (1, &[2]), (2, &[])];
        let events = load_of(&commits, &[("main", 0, true), ("side", 1, false)]);
        let (json, exits, _) = run_to_result(cx, events, "hide-none");
        assert_eq!(field(&json, "status"), "\"nothing-to-hide\"");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
        assert!(!json.contains("hide_branch"), "{json}");
    }

    #[gpui::test]
    fn a_history_with_no_other_branch_ends_the_run_with_the_same_failure(cx: &mut TestAppContext) {
        let commits: Vec<(u32, &[u32])> = vec![(0, &[1]), (1, &[])];
        let events = load_of(&commits, &[("main", 0, true)]);
        let (json, exits, _) = run_to_result(cx, events, "hide-alone");
        assert_eq!(field(&json, "status"), "\"nothing-to-hide\"");
        assert_eq!(exits.codes(), vec![EXIT_LOAD_FAILED]);
    }
}
