//! A measurement of what one scrolled frame of the graph costs the UI thread (not an assertion
//! about speed): the element tree, layout, prepaint and paint of the whole window on GPUI's test
//! platform, which presents nothing and shapes no text. It is the CPU side of the benchmark's
//! `scroll` scenario. Run on purpose, in release mode, on the synthetic 100,000-commit repository:
//!
//! `GITMEDUSSA_BENCH_REPO=<folder> cargo test --release -p gitmedussa --test graph_scroll_cost -- --ignored --nocapture`
//!
//! `GITMEDUSSA_SCROLL_WIDTH` and `GITMEDUSSA_SCROLL_HEIGHT` set the window (default 1280 x 800,
//! the benchmark's), `GITMEDUSSA_SCROLL_FRAMES` the frames measured (default 3000);
//! `GITMEDUSSA_SCROLL_LEFT_CLOSED` (any value) collapses the left panel to its strip;
//! `GITMEDUSSA_SCROLL_RIGHT_OPEN` (any value) selects a commit and opens the right panel on it.

mod common;

use gitmedussa::{
    open_main_window_with_options, real_loader, GraphView, LoadStatus, MainView, Session,
    StartState,
};
use gitmedussa_core::LoadOptions;
use gpui::{px, size, TestAppContext, VisualTestContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is passed straight to the system allocator; only a counter is touched.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn env_or(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p) as usize]
}

fn report(what: &str, mut samples: Vec<f64>) {
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    eprintln!(
        "{what}: n={} mean={:.4} median={:.4} p95={:.4} p99={:.4} max={:.4}",
        samples.len(),
        mean,
        percentile(&samples, 0.5),
        percentile(&samples, 0.95),
        percentile(&samples, 0.99),
        samples.last().unwrap()
    );
}

#[gpui::test]
#[ignore = "a measurement, run on purpose"]
fn scrolled_frames_of_the_large_repository(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let folder: PathBuf = std::env::var_os("GITMEDUSSA_BENCH_REPO")
        .expect("GITMEDUSSA_BENCH_REPO names the synthetic repository")
        .into();
    let (width, height) = (
        env_or("GITMEDUSSA_SCROLL_WIDTH", 1280.) as f32,
        env_or("GITMEDUSSA_SCROLL_HEIGHT", 800.) as f32,
    );
    let frames = env_or("GITMEDUSSA_SCROLL_FRAMES", 3000.) as usize;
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
    cx.simulate_resize(size(px(width), px(height)));
    let graph = main.read_with(cx, |m: &MainView, _| m.graph().unwrap());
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
    if std::env::var_os("GITMEDUSSA_SCROLL_LEFT_CLOSED").is_some() {
        main.update(cx, |m, cx| m.set_left_panel_open(false, cx));
        cx.run_until_parked();
    }
    let rows = graph.read_with(cx, |g, _| g.row_count());
    eprintln!("window {width} x {height}, {rows} rows");

    // The benchmark's steady scroll: 2,400 points a second at 120 Hz is 20 points a frame. Start
    // in the middle of the history (the jumps land there too), where the topics are open.
    let start = rows / 2;
    graph.update(cx, |g, cx| g.scroll_to_row(start, cx));
    cx.run_until_parked();
    if std::env::var_os("GITMEDUSSA_SCROLL_RIGHT_OPEN").is_some() {
        // The details of the first commit in view, in the open right panel, while the graph
        // scrolls on under them.
        graph.update(cx, |g, cx| g.select_commit_row_keeping_focus(start, cx));
        main.update(cx, |m, cx| m.set_right_panel_open(true, cx));
        for _ in 0..100 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "right panel open: {}",
            main.read_with(cx, |m, _| m.right_panel_open())
        );
    }
    let one = |cx: &mut VisualTestContext, pixels: f32| {
        graph.update(cx, |g, cx| g.scroll_by(pixels, cx));
        cx.run_until_parked();
    };
    for _ in 0..200 {
        one(cx, 20.);
    }
    let budget = graph.read_with(cx, |g, _| format!("{:?}", g.column_budget()));
    eprintln!("columns: {budget}");
    let (mut ms, mut allocs, mut quads) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..frames {
        // Down and up again in turns of 1,000 frames, so the rows stay in the middle.
        let pixels = if (i / 1000) % 2 == 0 { 20. } else { -20. };
        let before = COUNT.with(Cell::get);
        let t = Instant::now();
        one(cx, pixels);
        ms.push(t.elapsed().as_secs_f64() * 1000.);
        allocs.push((COUNT.with(Cell::get) - before) as f64);
        if i % 10 == 0 {
            let n = cx.update(|window, _| window.painted_quads().len());
            quads.push(n as f64);
        }
    }
    report("FRAME ms (test platform, release)", ms);
    report("FRAME allocations", allocs);
    report("FRAME quads painted", quads);
}
