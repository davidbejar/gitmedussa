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

#[test]
fn every_window_start_and_end_around_checkpoints_equals_the_full_layout() {
    // Every range over a small history with a short interval, in an order that makes each fill
    // follow a different earlier one: starting at, just before and just after a checkpoint,
    // spanning several, in the last partial interval, empty, inverted and past the end.
    for seed in [3, 8, 13] {
        let history = history(seed);
        let history = &history[..history.len().min(150)];
        let mut layout = LaneLayout::new().with_checkpoint_interval(7);
        push_all(&mut layout, history);
        let rows = layout.row_count();
        let mut window = RowWindow::new();
        layout.fill_window(0..rows, &mut window);
        let all = owned(&window);
        let mut ranges = Vec::new();
        for start in 0..rows + 3 {
            for end in start.saturating_sub(1)..rows + 3 {
                ranges.push(start..end);
            }
        }
        let mut rng = Rng::new(seed);
        for pass in 0..3 {
            if pass == 1 {
                ranges.reverse();
            } else if pass == 2 {
                for i in (1..ranges.len()).rev() {
                    ranges.swap(i, rng.below(i + 1));
                }
            }
            for range in &ranges {
                layout.fill_window(range.clone(), &mut window);
                let (s, e) = (range.start.min(rows) as usize, range.end.min(rows) as usize);
                assert_eq!(owned(&window), all[s..e.max(s)], "seed {seed}, {range:?}");
            }
        }
    }
}

#[test]
fn ids_that_share_their_first_eight_bytes_are_still_different_commits() {
    // The id index hashes the first eight bytes only; equality must still use the whole id.
    let id = |tail: u8| {
        let mut bytes = [7u8; 20];
        bytes[19] = tail;
        gitmedussa_core::ObjectId::from_bytes(bytes)
    };
    let mut layout = LaneLayout::new();
    // Two tips waiting for two different parents that collide in the first eight bytes.
    layout.push_commit(id(10), &[id(1)]);
    layout.push_commit(id(11), &[id(2)]);
    layout.push_commit(id(1), &[]);
    layout.push_commit(id(2), &[]);
    let history: Vec<Commit> = vec![
        (id(10), vec![id(1)]),
        (id(11), vec![id(2)]),
        (id(1), vec![]),
        (id(2), vec![]),
    ];
    check_layout(&mut layout).unwrap();
    let mut window = RowWindow::new();
    layout.fill_window(0..4, &mut window);
    oracle(&window, &history).unwrap();
    let lanes: Vec<u16> = window.iter().map(|r| r.node_lane).collect();
    assert_eq!(lanes, [0, 1, 0, 1]);
}

#[test]
fn folded_layouts_keep_the_contract_and_replay_the_same_rows() {
    for seed in 0..SEEDS / 3 {
        let history = history(seed);
        let mut rng = Rng::new(seed ^ 0xf01d);
        let max_lane = rng.below(12) as u16;
        let interval = 1 + rng.below(100) as u32;
        let mut layout = LaneLayout::new()
            .with_max_lane(max_lane)
            .with_checkpoint_interval(interval);
        push_all(&mut layout, &history);
        check_layout(&mut layout).unwrap_or_else(|v| panic!("seed {seed}: {v}"));
        assert!(layout.max_width() <= u32::from(max_lane) + 1);
        let rows = layout.row_count();
        let mut window = RowWindow::new();
        layout.fill_window(0..rows, &mut window);
        let all = owned(&window);
        assert_eq!(layout.max_width(), window.max_width(), "seed {seed}");
        for _ in 0..20 {
            let start = rng.below(rows as usize + 1) as u32;
            let end = start + rng.below(70) as u32;
            layout.fill_window(start..end, &mut window);
            let (s, e) = (start.min(rows) as usize, end.min(rows) as usize);
            assert_eq!(owned(&window), all[s..e.max(s)], "seed {seed}");
        }
    }
}

/// The widest row among rows `0..=row`, found by laying the rows out.
fn brute_width(layout: &mut LaneLayout, row: u32) -> u32 {
    let mut window = RowWindow::new();
    layout.fill_window(0..row + 1, &mut window);
    window.max_width()
}

#[test]
fn the_width_through_a_row_equals_a_scan_for_every_interval() {
    for interval in [1u32, 3, 7, 64, 256] {
        for seed in 0..40u64 {
            let history = history(seed);
            let mut layout = LaneLayout::new().with_checkpoint_interval(interval);
            push_all(&mut layout, &history);
            let rows = layout.row_count();
            let mut rng = Rng::new(seed ^ u64::from(interval));
            let mut probes = vec![0, rows - 1, rows / 2];
            probes.extend((0..12).map(|_| rng.below(rows as usize) as u32));
            // The rows just around every checkpoint boundary.
            probes.extend([interval - 1, interval, interval + 1].map(|r| r.min(rows - 1)));
            for row in probes {
                let exact = brute_width(&mut layout, row);
                assert_eq!(
                    layout.max_width_through(row),
                    exact,
                    "seed {seed}, interval {interval}, row {row}"
                );
            }
        }
    }
}

#[test]
fn the_width_through_a_row_is_exact_while_commits_stream_in() {
    for interval in [1u32, 3, 7, 64, 256] {
        for seed in 0..12u64 {
            let history = history(seed);
            let mut layout = LaneLayout::new().with_checkpoint_interval(interval);
            let mut rng = Rng::new(seed + 1000);
            for chunk in history.chunks(97) {
                push_all(&mut layout, chunk);
                let rows = layout.row_count();
                for _ in 0..4 {
                    let row = rng.below(rows as usize) as u32;
                    let exact = brute_width(&mut layout, row);
                    assert_eq!(
                        layout.max_width_through(row),
                        exact,
                        "seed {seed}, interval {interval}, {rows} rows, row {row}"
                    );
                }
                let last = rows - 1;
                let exact = brute_width(&mut layout, last);
                assert_eq!(layout.max_width_through(last), exact);
            }
        }
    }
}
