//! Scenario `search`: how long the commit search takes over the whole loaded history, in the real
//! window. Recorded, never gated.
//!
//! After the repository is loaded and its rows are presented (the same gateway as the gates), each
//! query is set on the graph view as the search box does (`GraphView::set_search_query`) and the
//! clock runs until the search has caught up with every loaded row (`search_caught_up`): the
//! frames of the window drive the search, one slice each, so the time includes the frames. The
//! scan is of the whole history in both queries: one word that matches many rows, and one that
//! matches nothing. The query is then cleared. One discarded repetition, then the timed ones;
//! the times are polled every millisecond, so each is the end of the work plus up to a
//! millisecond (and the frame that ran the last slice).
//!
//! Fields, for each query: the text, a list of the times in milliseconds, the match count (the
//! count of the whole history), the heap the search held and the slices it ran (one a frame). The queries are single-line and short
//! on purpose: a query the box would change makes the window redraw for ever.

use super::repo::{fail, finish_ok, gateway, open_graph, poll_until, ready_report};
use super::{EXIT_NO_FRAME, Exit, RepoUse, Run, ScenarioDef, deadline};
use crate::MainView;
use gpui::{App, WindowHandle};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const DEF: ScenarioDef = ScenarioDef {
    name: "search",
    takes_seconds: false,
    repo: RepoUse::Required,
    run: run_search,
};

/// One query of the run and the names of its fields in the result.
#[derive(Debug, Clone, Copy)]
pub(super) struct Query {
    pub(super) text: &'static str,
    pub(super) query_key: &'static str,
    pub(super) ms_key: &'static str,
    pub(super) matches_key: &'static str,
    pub(super) heap_key: &'static str,
    /// The slices the search ran for the query (the frames it took): the time is mostly these
    /// times the frame interval.
    pub(super) slices_key: &'static str,
}

/// What a run does: the queries, the timed repetitions of each and the discarded ones before.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    pub(super) queries: &'static [Query],
    pub(super) reps: usize,
    pub(super) warmups: usize,
}

/// A word the generated history has in about 28 in 100 first lines and author names: the matches
/// are many. The count is stable (the dataset's seed is fixed) and is checked loosely by the
/// analysis.
pub(super) const COMMON: Query = Query {
    text: "the",
    query_key: "search_common_query",
    ms_key: "search_common_ms",
    matches_key: "search_common_matches",
    heap_key: "search_common_heap_bytes",
    slices_key: "search_common_slices",
};

/// Text no generated commit has, and not a hash prefix (it is not hexadecimal): no match, the
/// whole history is scanned.
pub(super) const NOTHING: Query = Query {
    text: "zzqx",
    query_key: "search_none_query",
    ms_key: "search_none_ms",
    matches_key: "search_none_matches",
    heap_key: "search_none_heap_bytes",
    slices_key: "search_none_slices",
};

pub(super) const QUERIES: [Query; 2] = [COMMON, NOTHING];

const REAL: Plan = Plan {
    queries: &QUERIES,
    reps: 5,
    warmups: 1,
};

/// How long the whole run may take once the load is ready. Under the 60 s the script's killer
/// allows on top of the nominal time.
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(90);

/// The pause after a query is cleared, so that the next one starts from a quiet window.
const REST: Duration = Duration::from_millis(50);

fn run_search(run: Run, window: WindowHandle<MainView>, cx: &mut App) {
    search_with(run, window, cx, super::real_exit(), &REAL);
}

pub(super) fn search_with(
    run: Run,
    window: WindowHandle<MainView>,
    cx: &mut App,
    exit: Exit,
    plan: &'static Plan,
) {
    let done_exit = exit.clone();
    gateway(run, window, cx, exit, move |ready, cx| {
        let graph = match open_graph(&ready.run, ready.window, cx) {
            Ok(graph) => graph,
            Err(failure) => return fail(&ready.run, &done_exit, failure),
        };
        let done = Rc::new(Cell::new(false));
        deadline(
            &ready.run,
            SEARCH_TIMEOUT,
            done.clone(),
            "timeout",
            format!(
                "the search did not finish within {} s of the load",
                SEARCH_TIMEOUT.as_secs()
            ),
            EXIT_NO_FRAME,
            done_exit.clone(),
            cx,
        );
        cx.spawn(async move |cx| {
            let mut times: Vec<Vec<f64>> = vec![Vec::new(); plan.queries.len()];
            let mut matches = vec![0u64; plan.queries.len()];
            let mut heap = vec![0u64; plan.queries.len()];
            let mut slices = vec![0u64; plan.queries.len()];
            for rep in 0..plan.warmups + plan.reps {
                for (i, query) in plan.queries.iter().enumerate() {
                    let started = Instant::now();
                    let before = cx.update(|app| {
                        graph.update(app, |graph, cx| {
                            let before = graph.search_advances();
                            graph.set_search_query(query.text, cx);
                            before
                        })
                    });
                    let caught_up = |app: &mut App| {
                        let graph = graph.read(app);
                        graph.search_active() && graph.search_caught_up()
                    };
                    let Some(ms) = poll_until(cx, started, &done, caught_up).await else {
                        return;
                    };
                    let (count, bytes, ran) = cx.update(|app| {
                        graph.update(app, |graph, cx| {
                            let figures = (
                                u64::from(graph.search_match_count()),
                                graph.search_heap_bytes() as u64,
                                u64::from(graph.search_advances().saturating_sub(before)),
                            );
                            graph.clear_search(cx);
                            figures
                        })
                    });
                    if rep >= plan.warmups {
                        times[i].push(ms);
                    }
                    matches[i] = count;
                    heap[i] = bytes;
                    slices[i] = ran;
                    cx.background_executor().timer(REST).await;
                }
            }
            done.set(true);
            let rows = cx.update(|app| graph.read(app).row_count());
            let mut report = ready_report(&ready)
                .with("search_reps", plan.reps as u64)
                .with("search_warmups", plan.warmups as u64)
                .with("search_rows", u64::from(rows));
            for (i, query) in plan.queries.iter().enumerate() {
                report = report
                    .with(query.query_key, query.text)
                    .with(query.ms_key, std::mem::take(&mut times[i]))
                    .with(query.matches_key, matches[i])
                    .with(query.heap_key, heap[i])
                    .with(query.slices_key, slices[i]);
            }
            cx.update(|app| finish_ok(&ready, report, &done_exit, app));
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{EXIT_NO_FRAME, Run};
    use crate::visual::RunDrawn as _;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// The test history is "Commit number 0" to "Commit number 1999" by one author: `number 1`
    /// matches 1, 10 to 19, 100 to 199 and 1000 to 1999.
    const TEST_QUERIES: [Query; 2] = [
        Query {
            text: "number 1",
            query_key: "search_common_query",
            ms_key: "search_common_ms",
            matches_key: "search_common_matches",
            heap_key: "search_common_heap_bytes",
            slices_key: "search_common_slices",
        },
        Query {
            text: "zzqx",
            query_key: "search_none_query",
            ms_key: "search_none_ms",
            matches_key: "search_none_matches",
            heap_key: "search_none_heap_bytes",
            slices_key: "search_none_slices",
        },
    ];
    const TEST_PLAN: Plan = Plan {
        queries: &TEST_QUERIES,
        reps: 2,
        warmups: 1,
    };

    fn run_on(out: &Path) -> Run {
        Run {
            scenario: "search",
            t0: Instant::now(),
            out: out.to_owned(),
            seconds: None,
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
        for _ in 0..4000 {
            cx.advance_clock(Duration::from_millis(2));
            cx.run_drawn();
            // The end of a run quits the application, and its window with it.
            if done() {
                break;
            }
            VisualTestContext::from_window(window.into(), cx).update(|window, app| {
                window.draw(app);
            });
        }
        cx.run_drawn();
    }

    fn list(json: &str, key: &str) -> Vec<f64> {
        field(json, key)
            .trim_matches(|c| c == '[' || c == ']')
            .split(", ")
            .map(|n| n.parse().unwrap())
            .collect()
    }

    #[gpui::test]
    fn each_query_is_timed_to_the_search_having_caught_up_over_every_row(cx: &mut TestAppContext) {
        let out = temp_path("search-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
        let main = window.root(cx).unwrap();
        cx.update(|cx| search_with(run_on(&out), window, cx, exits.exit(), &TEST_PLAN));
        run_frames(cx, window, || out.exists());
        let json = read(&out);
        assert!(exits.codes().is_empty(), "{:?}", exits.codes());
        assert_eq!(field(&json, "scenario"), "\"search\"");
        assert_eq!(field(&json, "status"), "\"ok\"");
        assert_eq!(field(&json, "commits"), "2000");
        assert_eq!(field(&json, "search_rows"), "2000");
        assert_eq!(field(&json, "search_reps"), "2");
        assert_eq!(field(&json, "search_warmups"), "1");
        assert_eq!(field(&json, "search_common_query"), "\"number 1\"");
        assert_eq!(field(&json, "search_none_query"), "\"zzqx\"");
        // The count is the one of the whole history: the search had looked at every row.
        assert_eq!(field(&json, "search_common_matches"), "1111");
        assert_eq!(field(&json, "search_none_matches"), "0");
        // The slices the search ran, each one a frame: what the time is made of.
        for key in ["search_common_slices", "search_none_slices"] {
            assert!(field(&json, key).parse::<u64>().unwrap() >= 1, "{key}");
        }
        for key in ["search_common_ms", "search_none_ms"] {
            let times = list(&json, key);
            assert_eq!(times.len(), 2, "{key}: only the timed repetitions");
            assert!(times.iter().all(|t| *t >= 0.0), "{key}: {times:?}");
        }
        assert!(
            field(&json, "search_common_heap_bytes")
                .parse::<u64>()
                .unwrap()
                > 0
        );
        // The window is left as it was found: no query.
        let graph = main.read_with(cx, |main, _| main.graph()).unwrap();
        assert!(!graph.read_with(cx, |graph, _| graph.search_active()));
    }

    #[gpui::test]
    fn a_search_that_never_catches_up_ends_the_run_with_a_timeout(cx: &mut TestAppContext) {
        let out = temp_path("search-timeout");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
        // A slice that looks at no row: the search never catches up.
        let graph = window
            .update(cx, |main, _, _| main.graph().unwrap())
            .unwrap();
        graph.update(cx, |graph, _| graph.set_search_slice_rows(Some(0)));
        cx.update(|cx| search_with(run_on(&out), window, cx, exits.exit(), &TEST_PLAN));
        cx.run_drawn();
        cx.advance_clock(SEARCH_TIMEOUT + Duration::from_secs(1));
        cx.run_drawn();
        let json = read(&out);
        assert_eq!(field(&json, "status"), "\"timeout\"");
        assert_eq!(exits.codes(), vec![EXIT_NO_FRAME]);
    }

    #[test]
    fn the_real_queries_are_single_line_and_short_enough_for_the_box() {
        // A query the box would change makes the window redraw for ever (search_box.rs).
        for query in QUERIES {
            assert!(!query.text.is_empty());
            assert!(!query.text.contains(['\n', '\r']), "{}", query.text);
            assert!(query.text.chars().count() <= 256, "{}", query.text);
            assert_eq!(query.text, query.text.trim());
        }
        assert_eq!(
            QUERIES.len(),
            2,
            "one common word, one that matches nothing"
        );
    }
}
