//! Scenario `hide-solo`: how long hiding, soloing and showing branches takes in the real window, and
//! the memory while branches are hidden. Recorded, never gated.
//!
//! (Stub: the scenario is in the table and ends the run at once with the common fields only.)

use super::repo::{finish_ok, gateway, ready_report};
use super::{Exit, RepoUse, Run, ScenarioDef};
use crate::MainView;
use gpui::{App, WindowHandle};
use std::time::Duration;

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

/// How long the work before the idle stretch may take once the load is ready.
pub const HIDE_TIMEOUT: Duration = Duration::from_secs(90);

fn run_hide_solo(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    hide_solo_with(run, window, cx, super::real_exit(), &REAL);
}

pub(super) fn hide_solo_with(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
    _plan: &'static Plan,
) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let report = ready_report(&ready);
        finish_ok(&ready, report, &done_exit, cx);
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
