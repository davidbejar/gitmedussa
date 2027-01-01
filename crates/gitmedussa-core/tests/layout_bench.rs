//! The lane layout's benchmark on synthetic 100,000-commit histories. Ignored by default; run it
//! in release mode on a quiet machine (no other build running):
//!
//! ```sh
//! cargo test -p gitmedussa-core --release --test layout_bench -- --ignored --nocapture
//! ```
//!
//! It prints push time, window fill time (jumps and sequential scrolling) for several checkpoint
//! intervals, memory, and the graph width against a naive layout and against the number of lines
//! open (the narrowest any layout without folding can be). It asserts nothing about time.
mod common;

use std::time::{Duration, Instant};

use common::{Commit, Rng, generate, max_and_mean, naive_widths, open_lines, oracle, push_all};
use common::{Shape, widths};
use gitmedussa_core::{EdgeKind, GraphLayout, LaneLayout, RowWindow, check_layout};

const RUNS: usize = 7;
const WINDOW: u32 = 60;

fn best<T>(runs: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut out = None;
    for _ in 0..runs {
        let start = Instant::now();
        let value = f();
        best = best.min(start.elapsed());
        out = Some(value);
    }
    (best, out.unwrap())
}

fn layout_of(history: &[Commit], interval: u32) -> LaneLayout {
    let mut layout = LaneLayout::new().with_checkpoint_interval(interval);
    push_all(&mut layout, history);
    layout
}

/// Mean and worst time of one 60-row window fill at random positions (each a jump), and the mean
/// of sequential scrolling one row at a time and one page at a time.
fn fill_times(layout: &mut LaneLayout) -> (f64, f64, f64, f64) {
    let rows = layout.row_count();
    let mut window = RowWindow::new();
    // Warm up: every window once, so the scratch state and the window have their full size.
    let mut start = 0;
    while start < rows {
        layout.fill_window(start..start + WINDOW, &mut window);
        start += WINDOW;
    }
    let mut rng = Rng::new(42);
    let jumps = 3000;
    let mut total = Duration::ZERO;
    let mut worst = Duration::ZERO;
    for _ in 0..jumps {
        let at = rng.below((rows - WINDOW) as usize) as u32;
        let t = Instant::now();
        layout.fill_window(at..at + WINDOW, &mut window);
        let d = t.elapsed();
        total += d;
        worst = worst.max(d);
    }
    let jump_mean = total.as_secs_f64() * 1e6 / jumps as f64;
    let steps = 3000;
    let from = rows / 3;
    let t = Instant::now();
    for k in 0..steps {
        layout.fill_window(from + k..from + k + WINDOW, &mut window);
    }
    let row_scroll = t.elapsed().as_secs_f64() * 1e6 / steps as f64;
    let t = Instant::now();
    for k in 0..steps.min((rows - from) / WINDOW - 1) {
        let s = from + k * WINDOW;
        layout.fill_window(s..s + WINDOW, &mut window);
    }
    let page_scroll =
        t.elapsed().as_secs_f64() * 1e6 / steps.min((rows - from) / WINDOW - 1) as f64;
    (
        jump_mean,
        worst.as_secs_f64() * 1e6,
        row_scroll,
        page_scroll,
    )
}

/// Mean number of lines an elbow crosses (pass-through lines strictly between its two lanes), and
/// the share of edges that are pass-through lines changing lane.
fn elbow_stats(layout: &mut LaneLayout) -> (f64, f64) {
    let mut window = RowWindow::new();
    let (mut elbows, mut crossed, mut edges, mut moved) = (0u64, 0u64, 0u64, 0u64);
    let mut start = 0;
    let mut through = Vec::new();
    while start < layout.row_count() {
        layout.fill_window(start..start + 4096, &mut window);
        for row in window.iter() {
            through.clear();
            through.extend(
                row.edges
                    .iter()
                    .filter(|e| e.kind == EdgeKind::Through)
                    .map(|e| e.from_lane),
            );
            for e in row.edges {
                edges += 1;
                if e.kind == EdgeKind::Through {
                    moved += u64::from(!e.is_straight());
                } else if !e.is_straight() {
                    elbows += 1;
                    let (lo, hi) = (e.from_lane.min(e.to_lane), e.from_lane.max(e.to_lane));
                    crossed += through.iter().filter(|&&l| l > lo && l < hi).count() as u64;
                }
            }
        }
        start += 4096;
    }
    (
        crossed as f64 / elbows.max(1) as f64,
        moved as f64 / edges.max(1) as f64,
    )
}

fn report(name: &str, history: &[Commit]) {
    let merges = history.iter().filter(|(_, p)| p.len() >= 2).count();
    let octopus = history.iter().filter(|(_, p)| p.len() >= 3).count();
    let roots = history.iter().filter(|(_, p)| p.is_empty()).count();
    println!(
        "\n== {name}: {} commits, {merges} merges ({octopus} octopus), {roots} roots",
        history.len()
    );

    let (push, mut layout) = best(RUNS, || layout_of(history, 256));
    println!(
        "push_commit, whole history: {:.2} ms best of {RUNS} ({:.0} ns per commit)",
        push.as_secs_f64() * 1e3,
        push.as_secs_f64() * 1e9 / history.len() as f64
    );

    check_layout(&mut layout).expect("the rows keep the contract");
    let mut all = RowWindow::new();
    layout.fill_window(0..layout.row_count(), &mut all);
    oracle(&all, history).expect("every line reaches its parent");
    drop(all);
    println!("check_layout and the oracle: pass");

    println!(
        "interval | jump mean / worst (us) | scroll by row / page (us) | checkpoints KB | persistent KB | heap KB"
    );
    for interval in [64, 128, 256, 512, 1024] {
        let mut layout = layout_of(history, interval);
        let (jump, worst, row, page) = fill_times(&mut layout);
        let m = layout.memory();
        println!(
            "{interval:>8} | {jump:>8.1} / {worst:>7.1} | {row:>8.2} / {page:>7.1} | {:>14.0} | {:>13.0} | {:>7.0}",
            m.checkpoints as f64 / 1024.0,
            m.persistent as f64 / 1024.0,
            (m.persistent + m.working) as f64 / 1024.0,
        );
    }
    let m = layout.memory();
    println!(
        "encoded rows: {:.0} KB ({:.2} bytes per row); working state {:.0} KB",
        m.encoded_rows as f64 / 1024.0,
        m.encoded_rows as f64 / history.len() as f64,
        m.working as f64 / 1024.0
    );

    let ours = widths(&mut layout);
    let naive = naive_widths(history);
    let open = open_lines(history);
    let (om, oa) = max_and_mean(&ours);
    let (nm, na) = max_and_mean(&naive);
    let (lm, la) = max_and_mean(&open);
    let mut sorted = ours.clone();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    let excess: Vec<u32> = ours
        .iter()
        .zip(&open)
        .map(|(o, l)| o.saturating_sub(*l))
        .collect();
    let (xm, xa) = max_and_mean(&excess);
    println!("width in lanes, max / mean (median):");
    println!("  this layout   {om:>6} / {oa:>8.1} ({median})");
    println!("  naive         {nm:>6} / {na:>8.1}   (never reuses a lane, never compacts)");
    println!("  open lines    {lm:>6} / {la:>8.1}   (lower bound without folding)");
    println!("  above the lower bound: max {xm}, mean {xa:.2} lanes");
    let ragged = ours
        .iter()
        .zip(&open)
        .filter(|(o, l)| f64::from(**o) > f64::from(**l) * 1.25 + 2.0)
        .count();
    println!(
        "  rows more than 25% (plus 2 lanes) wider than the bound: {ragged} ({:.2}%)",
        ragged as f64 * 100.0 / ours.len() as f64
    );
    if std::env::var_os("LAYOUT_BENCH_PROFILE").is_some() {
        for chunk in (0..ours.len()).step_by(ours.len() / 40) {
            println!(
                "    row {chunk:>6}: width {:>4}, open {:>4}",
                ours[chunk], open[chunk]
            );
        }
    }
    assert_eq!(om, layout.max_width());
    let (crossed, moved) = elbow_stats(&mut layout);
    println!("elbows cross {crossed:.2} lines on average; {moved:.4} of edges shift lane");
}

#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn benchmark() {
    for (name, shape) in [
        ("steady, about 400 live branches", Shape::large()),
        (
            "ramp, from 1 live branch at the oldest to 400 at the newest",
            Shape {
                ramp: true,
                ..Shape::large()
            },
        ),
    ] {
        let history = generate(2026, shape);
        report(name, &history);
    }
}

/// What placing the uncommitted row costs with `HEAD` at the very bottom: the bound of the widest
/// row above it (a lookup), and the lane of `HEAD`'s node (a one-row window fill).
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn uncommitted_row_placement() {
    for (name, shape) in [
        ("steady", Shape::large()),
        (
            "ramp",
            Shape {
                ramp: true,
                ..Shape::large()
            },
        ),
    ] {
        let history = generate(2026, shape);
        let mut layout = layout_of(&history, 256);
        let last = layout.row_count() - 1;
        let mut probe = |row: u32| {
            best(RUNS, || {
                let mut sum = 0;
                for _ in 0..100 {
                    sum += layout.max_width_through(std::hint::black_box(row));
                }
                sum / 100
            })
        };
        let (bound, width) = probe(last);
        // The worst case for the replay: the row just before a checkpoint.
        let (worst, _) = probe(last - last % 256 - 1);
        let mut window = RowWindow::new();
        let (fill, _) = best(RUNS, || {
            layout.fill_window(last..last + 1, &mut window);
            window.max_width()
        });
        println!(
            "{name}: max_width_through({last}) = {width} lanes, {:?} per call; \
             the worst row (255 rows replayed) {:?}; one-row fill at the bottom {fill:?}; widest row \
             of the whole history {}",
            bound / 100,
            worst / 100,
            layout.max_width()
        );
    }
}
