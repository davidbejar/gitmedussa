//! Property tests of the lane layout over many seeded random histories: every row joins up,
//! every line reaches its parent in its colour, a window anywhere equals the rows laid out
//! from the start, and rows never change as more commits arrive. Bad input included.
mod common;

use common::{generate, oracle, push_all, spoil, Commit, Rng, Shape};
use gitmedussa_core::{check_layout, Edge, GraphLayout, LaneLayout, RowWindow};

type OwnedRow = (u16, u8, bool, Vec<Edge>);

fn owned(window: &RowWindow) -> Vec<OwnedRow> {
    window
        .iter()
        .map(|r| (r.node_lane, r.node_color, r.is_merge, r.edges.to_vec()))
        .collect()
}

/// A random history for `seed`, spoiled with bad input for odd seeds. Most are small; every
/// tenth is wide (100 to 300 branches), so lanes past 64 and 128 (several words of free bits)
/// are covered too.
fn history(seed: u64) -> Vec<Commit> {
    let mut rng = Rng::new(seed);
    let wide = seed % 10 >= 8;
    let shape = Shape {
        commits: if wide {
            1500 + rng.below(1500)
        } else {
            50 + rng.below(1500)
        },
        branches: if wide {
            100 + rng.below(200)
        } else {
            1 + rng.below(40)
        },
        ramp: rng.chance(300),
        stale_per_mille: rng.below(400),
        octopus_per_mille: rng.below(200),
        root_per_mille: rng.below(50),
    };
    let mut history = generate(seed, shape);
    if seed % 2 == 1 {
        spoil(&mut rng, &mut history);
    }
    history
}

const SEEDS: u64 = 300;

#[test]
fn every_row_joins_up_and_every_line_reaches_its_parent() {
    let mut widest = 0;
    for seed in 0..SEEDS {
        let history = history(seed);
        let interval = 1 + Rng::new(seed).below(300) as u32;
        let mut layout = LaneLayout::new().with_checkpoint_interval(interval);
        push_all(&mut layout, &history);
        check_layout(&mut layout).unwrap_or_else(|v| panic!("seed {seed}: {v}"));
        let mut window = RowWindow::new();
        layout.fill_window(0..layout.row_count(), &mut window);
        oracle(&window, &history).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert_eq!(layout.max_width(), window.max_width(), "seed {seed}");
        widest = widest.max(layout.max_width());
    }
    assert!(widest > 128, "the seeds reach only {widest} lanes");
}

#[test]
fn a_window_anywhere_equals_the_rows_laid_out_from_the_start() {
    for seed in 0..SEEDS {
        let history = history(seed);
        let mut rng = Rng::new(seed ^ 0xabc);
        let interval = 1 + rng.below(200) as u32;
        let mut layout = LaneLayout::new().with_checkpoint_interval(interval);
        push_all(&mut layout, &history);
        let rows = layout.row_count();
        let mut window = RowWindow::new();
        layout.fill_window(0..rows, &mut window);
        let all = owned(&window);
        for _ in 0..40 {
            let start = rng.below(rows as usize + 5) as u32;
            let end = start + rng.below(90) as u32;
            layout.fill_window(start..end, &mut window);
            let (s, e) = ((start.min(rows)) as usize, (end.min(rows)) as usize);
            assert_eq!(
                owned(&window),
                all[s..e.max(s)],
                "seed {seed}, {start}..{end}"
            );
        }
    }
}

#[test]
fn rows_never_change_while_commits_stream_in() {
    for seed in 0..SEEDS / 3 {
        let history = history(seed);
        let mut rng = Rng::new(seed ^ 0x5eed);
        let mut layout = LaneLayout::new().with_checkpoint_interval(1 + rng.below(100) as u32);
        let mut window = RowWindow::new();
        let mut seen: Vec<OwnedRow> = Vec::new();
        let mut pushed = 0;
        while pushed < history.len() {
            let batch = 1 + rng.below(300);
            let end = (pushed + batch).min(history.len());
            push_all(&mut layout, &history[pushed..end]);
            pushed = end;
            // Look at a random part of what is there, as a scrolling view would.
            let from = rng.below(pushed) as u32;
            layout.fill_window(from..pushed as u32, &mut window);
            let now = owned(&window);
            let known = seen.len().saturating_sub(from as usize);
            if from as usize <= seen.len() {
                assert_eq!(now[..known], seen[from as usize..], "seed {seed}");
            }
            layout.fill_window(0..pushed as u32, &mut window);
            seen = owned(&window);
        }
        let mut complete = LaneLayout::new();
        push_all(&mut complete, &history);
        let mut all = RowWindow::new();
        complete.fill_window(0..complete.row_count(), &mut all);
        assert_eq!(owned(&all), seen, "seed {seed}");
    }
}
