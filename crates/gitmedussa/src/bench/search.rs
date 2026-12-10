//! Scenario `search`: how long the commit search takes over the whole loaded history, in the real
//! window. Recorded, never gated.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::test_support::*;
    use crate::bench::{Run, EXIT_NO_FRAME};
    use gpui::{TestAppContext, WindowHandle};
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
        },
        Query {
            text: "zzqx",
            query_key: "search_none_query",
            ms_key: "search_none_ms",
            matches_key: "search_none_matches",
            heap_key: "search_none_heap_bytes",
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
            cx.executor().advance_clock(Duration::from_millis(2));
            cx.run_until_parked();
            window
                .update(cx, |_, window, app| {
                    let needed = window.draw(app);
                    needed.clear(app);
                })
                .unwrap();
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

    #[gpui::test]
    fn each_query_is_timed_to_the_search_having_caught_up_over_every_row(cx: &mut TestAppContext) {
        let out = temp_path("search-ok");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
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
        for key in ["search_common_ms", "search_none_ms"] {
            let times = list(&json, key);
            assert_eq!(times.len(), 2, "{key}: only the timed repetitions");
            assert!(times.iter().all(|t| *t >= 0.0), "{key}: {times:?}");
        }
        assert!(field(&json, "search_common_heap_bytes").parse::<u64>().unwrap() > 0);
        // The window is left as it was found: no query.
        let graph = window.read(cx).unwrap().graph().unwrap();
        assert!(!graph.read_with(cx, |graph, _| graph.search_active()));
    }

    #[gpui::test]
    fn a_search_that_never_catches_up_ends_the_run_with_a_timeout(cx: &mut TestAppContext) {
        let out = temp_path("search-timeout");
        let exits = Exits::default();
        let (window, _tx) = open_repo_window(cx, whole_load(2_000));
        cx.update(|cx| search_with(run_on(&out), window, cx, exits.exit(), &TEST_PLAN));
        // No frame is drawn, so no slice runs.
        cx.run_until_parked();
        cx.executor()
            .advance_clock(SEARCH_TIMEOUT + Duration::from_secs(1));
        cx.run_until_parked();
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
        assert_eq!(QUERIES.len(), 2, "one common word, one that matches nothing");
    }
}
