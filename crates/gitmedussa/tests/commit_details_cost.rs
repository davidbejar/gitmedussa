//! Measurements for the commit details (not assertions about speed): what one selection costs the
//! UI thread, how long until the details are complete, and what memory does after browsing. Run on
//! purpose, in release mode, on the synthetic 100,000-commit repository:
//!
//! `cargo test --release -p gitmedussa --test commit_details_cost -- --ignored --nocapture`
//!
//! `GITMEDUSSA_BENCH_REPO=<folder>` reuses a repository made by `gitmedussa-testrepo`; without
//! it one is generated in the temporary folder (a few minutes).

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    open_main_window_with_options, real_loader, Counts, Files, GraphView, LoadStatus, MainView,
    Part, Session, StartState,
};
use gitmedussa_core::{changed_files_from_output, FileListing, LoadOptions};
use gpui::TestAppContext;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn rss_mib() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.0)
        / 1024.0
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p) as usize]
}

fn report(what: &str, mut samples: Vec<f64>) {
    samples.sort_by(f64::total_cmp);
    eprintln!(
        "{what}: n={} median={:.3} ms p95={:.3} ms max={:.3} ms",
        samples.len(),
        percentile(&samples, 0.5),
        percentile(&samples, 0.95),
        samples.last().unwrap()
    );
}

fn repository() -> PathBuf {
    if let Some(folder) = std::env::var_os("GITMEDUSSA_BENCH_REPO") {
        return folder.into();
    }
    let dir = std::env::temp_dir().join(format!("gitmedussa-cost-{}", std::process::id()));
    let started = Instant::now();
    gitmedussa_testrepo::generate(&dir, &gitmedussa_testrepo::Options::default())
        .expect("the repository is generated");
    eprintln!(
        "generated the repository in {:.0} s",
        started.elapsed().as_secs_f64()
    );
    dir
}

#[test]
#[ignore = "a measurement, run on purpose"]
fn tree_index_of_twenty_thousand_files() {
    let mut raw = Vec::new();
    for i in 0..20_000 {
        raw.extend(
            format!(
                ":100644 100644 {} {} M\0dir{:03}/sub{}/file{i:05}.rs\0",
                "1".repeat(40),
                "2".repeat(40),
                i / 100,
                i % 7
            )
            .into_bytes(),
        );
    }
    let mut samples = Vec::new();
    for _ in 0..20 {
        let files = changed_files_from_output(&raw, None).unwrap();
        let t = Instant::now();
        let listing = FileListing::new(files);
        samples.push(ms(t.elapsed()));
        assert!(listing.tree().len() > 20_000);
    }
    report("FileListing::new (tree index) for 20,000 files", samples);
}

#[gpui::test]
#[ignore = "a measurement, run on purpose"]
fn selecting_commits_of_the_large_repository(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.executor().allow_parking();
    let folder = repository();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Repository(folder.clone()),
            Some(Session::start(&folder, LoadOptions::default())),
            real_loader(),
            |_, _| {},
            |_, _| {},
            cx,
        )
    });
    let main = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let graph = main.read_with(cx, |m: &MainView, _| m.graph().unwrap());
    let panel = main.read_with(cx, |m: &MainView, _| m.details().unwrap());
    let started = Instant::now();
    loop {
        cx.run_until_parked();
        let done = graph.read_with(cx, |g: &GraphView, _| {
            matches!(g.load_status(), LoadStatus::Finished { .. })
        });
        if done {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(300),
            "the load does not finish"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let rows = graph.read_with(cx, |g, _| g.row_count());
    eprintln!(
        "loaded {rows} commits in {:.1} s; rss {:.0} MiB",
        started.elapsed().as_secs_f64(),
        rss_mib()
    );
    let rss_before = rss_mib();

    let complete = |cx: &mut VisualTestContext| {
        panel.read_with(cx, |p, _| {
            p.shown().is_some_and(|s| {
                matches!(s.commit, Part::Ready(_) | Part::Failed(_))
                    && matches!(
                        s.files,
                        Files::Listed {
                            counts: Counts::Known | Counts::Unavailable,
                            ..
                        } | Files::Failed(_)
                    )
            })
        })
    };
    let (mut cost, mut until_complete, mut frame) = (Vec::new(), Vec::new(), Vec::new());
    let mut row = 17u32;
    for _ in 0..600 {
        row = (row + 997 + row % 31) % rows;
        let t = Instant::now();
        cx.update(|window, app| {
            graph.update(app, |g, cx| g.select_commit_row(row, window, cx));
        });
        cost.push(ms(t.elapsed()));
        let t_frame = Instant::now();
        cx.run_until_parked();
        frame.push(ms(t_frame.elapsed()));
        while !complete(cx) {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_micros(500));
            assert!(
                t.elapsed() < Duration::from_secs(30),
                "details of row {row} never arrived"
            );
        }
        until_complete.push(ms(t.elapsed()));
    }
    report("selection, UI-thread cost (summary, request, show)", cost);
    report("selection, first frame after it (test platform)", frame);
    report(
        "selection to complete details (message, files, counts)",
        until_complete,
    );
    eprintln!(
        "rss after 600 selections: {:.0} MiB (before {:.0} MiB)",
        rss_mib(),
        rss_before
    );

    // Holding a key: 50 selections one after the other with no pause.
    let t = Instant::now();
    for k in 0..50u32 {
        let target = 5_000 + k;
        cx.update(|window, app| {
            graph.update(app, |g, cx| g.select_commit_row(target, window, cx));
        });
    }
    eprintln!(
        "50 selections in a row: {:.2} ms in total on the UI thread",
        ms(t.elapsed())
    );
    let t = Instant::now();
    while !complete(cx) {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_micros(500));
    }
    eprintln!(
        "the last one complete {:.1} ms after the burst",
        ms(t.elapsed())
    );

    // A worst case for the parent scan: the first commit's parents are far or absent.
    let mut worst = Vec::new();
    for r in [0u32, 1, 2, 3, 99_990, rows - 1] {
        let t = Instant::now();
        graph.update(cx, |g, _| {
            g.commit_summary(r);
        });
        worst.push(ms(t.elapsed()));
    }
    eprintln!("commit_summary at rows 0,1,2,3,99990,last (ms): {worst:?}");
    main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    eprintln!("rss after closing the repository: {:.0} MiB", rss_mib());
}

/// The worst case of finding the parents of a selected commit: the parent is not loaded, so the
/// scan goes through every row below.
#[gpui::test]
#[ignore = "a measurement, run on purpose"]
fn the_parent_scan_when_the_parent_is_not_loaded(cx: &mut TestAppContext) {
    use gitmedussa::GraphView;
    cx.update(gitmedussa::bind_graph_keys);
    let table: Vec<Vec<u32>> = (0..100_000u32)
        .map(|k| match k {
            0 => vec![500_000],
            k if k + 1 < 100_000 => vec![k + 1],
            _ => vec![],
        })
        .collect();
    let slices: Vec<&[u32]> = table.iter().map(Vec::as_slice).collect();
    let (tx, session) = Session::injected();
    for event in common::history_from(&slices, true) {
        tx.unbounded_send(event).unwrap();
    }
    let window = common::open_now(cx, |cx| {
        gitmedussa::open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("big")),
            Some(session),
            std::rc::Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let main = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m: &MainView, _| m.graph().unwrap());
    let mut samples = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let summary = graph
            .update(cx, |g: &mut GraphView, _| g.commit_summary(0))
            .unwrap();
        samples.push(ms(t.elapsed()));
        assert!(summary.has_unresolved_parent());
    }
    report(
        "commit_summary of a commit whose parent is absent from 100,000 rows",
        samples,
    );
    // The same, as the load goes on: a later look only scans the new rows.
    let mut summary = graph.update(cx, |g, _| g.commit_summary(0)).unwrap();
    let t = Instant::now();
    graph.update(cx, |g, _| g.resolve_parents(&mut summary));
    eprintln!(
        "resolve_parents again, nothing new: {:.4} ms",
        ms(t.elapsed())
    );
}
