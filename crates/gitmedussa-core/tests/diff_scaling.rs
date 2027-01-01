//! How `FileDiff::compute` scales with the number of lines, phase by phase.
//!
//! Ignored by default (it takes minutes at 1,000,000 lines); run in release mode on a quiet
//! machine:
//!
//! ```sh
//! cargo test --release -p gitmedussa-core --test diff_scaling -- --ignored --nocapture
//! ```
//!
//! `SCALING_SIZES=100000,250000` and `SCALING_CASES=a,c` narrow the run; `SCALING_MYERS=1` also
//! times the Myers algorithm (which `FileDiff::compute` uses above `HISTOGRAM_MAX_LINES`). Each
//! phase is timed on its own with the calls `FileDiff::compute` makes (the crate's token source is
//! private, so the interning here uses the same `byte_lines` tokens, which hash and compare the
//! same bytes).

mod counting;

use std::time::{Duration, Instant};

use gitmedussa_core::diff::{Context, DiffOptions, FileDiff, LineIndex};
use gix_imara_diff::{Algorithm, Diff, InternedInput};

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// A small deterministic generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
}

/// Source-like text: a quarter of the lines are unique, the rest come from a few repeated ones.
fn source_line(i: u32) -> String {
    match i % 8 {
        0 | 3 | 5 => format!("    let value_{i} = compute({i});\n"),
        1 => "}\n".to_string(),
        2 => "\n".to_string(),
        4 => "    }\n".to_string(),
        6 => "    {\n".to_string(),
        _ => "    return;\n".to_string(),
    }
}

fn build(case: char, n: u32) -> (Vec<u8>, Vec<u8>) {
    let line = |i: u32| -> String {
        match case {
            'b' => source_line(i),
            _ => format!("line {i}\n"),
        }
    };
    let mut old = String::new();
    let mut new = String::new();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut next_random_change = 0u32;
    for i in 0..n {
        let l = line(i);
        old.push_str(&l);
        match case {
            // Every 40th line changed.
            'a' | 'b' if i % 40 == 20 => new.push_str(&format!("changed {i}\n")),
            // One changed line, in the middle.
            'c' if i == n / 2 => new.push_str("changed\n"),
            // 1,000 inserted lines in the middle.
            'd' if i == n / 2 => {
                new.push_str(&l);
                for k in 0..1000 {
                    new.push_str(&format!("inserted {k}\n"));
                }
            }
            // Every line different (all unique: the crate's preprocessing removes them at once).
            'f' => new.push_str(&format!("other {i}\n")),
            // Both sides drawn independently from 16 repeated lines: a long edit script that
            // no preprocessing removes, the hard case for Myers.
            'g' => {
                old.truncate(old.len() - l.len());
                old.push_str(&format!("token {}\n", rng.next() % 16));
                new.push_str(&format!("token {}\n", rng.next() % 16));
            }
            // About one change in 40 lines, but at random distances (1..=79).
            'e' if i == next_random_change => {
                new.push_str(&format!("changed {i}\n"));
                next_random_change = i + 1 + (rng.next() % 79) as u32;
            }
            _ => new.push_str(&l),
        }
    }
    (old.into_bytes(), new.into_bytes())
}

struct Phases {
    split: Duration,
    intern: Duration,
    diff: Duration,
    post: Duration,
    hunks: Duration,
    blocks: usize,
    /// `FileDiff::compute` as a whole, and `set_context` (the layout alone) after it.
    total: Duration,
    layout: Duration,
    peak_bytes: usize,
    myers_diff: Option<Duration>,
    myers_blocks: Option<usize>,
}

fn measure(old: &[u8], new: &[u8], with_myers: bool) -> Phases {
    let t = Instant::now();
    let a = LineIndex::new(old).unwrap();
    let b = LineIndex::new(new).unwrap();
    let split = t.elapsed();
    std::hint::black_box((&a, &b));

    let t = Instant::now();
    let input = InternedInput::new(old, new);
    let intern = t.elapsed();

    let t = Instant::now();
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    let diff_time = t.elapsed();
    let unprocessed = diff.count_additions() + diff.count_removals();

    let (myers_diff, myers_blocks) = if with_myers {
        let t = Instant::now();
        let mut m = Diff::compute(Algorithm::Myers, &input);
        let d = t.elapsed();
        m.postprocess_lines(&input);
        // Not part of the timing: whether Myers, post-processed the same way, finds the same
        // blocks.
        let mut histogram = Diff::compute(Algorithm::Histogram, &input);
        histogram.postprocess_lines(&input);
        let same = m.hunks().eq(histogram.hunks());
        eprintln!("   (myers blocks identical to histogram blocks: {same})");
        (Some(d), Some(m.hunks().count()))
    } else {
        (None, None)
    };

    let t = Instant::now();
    diff.postprocess_lines(&input);
    let post = t.elapsed();

    let t = Instant::now();
    let blocks = diff.hunks().count();
    let hunks = t.elapsed();
    std::hint::black_box(unprocessed);

    let before = counting::live();
    counting::reset_peak();
    let t = Instant::now();
    let mut file = FileDiff::compute(Some(old), Some(new), DiffOptions::default()).unwrap();
    let total = t.elapsed();
    let peak_bytes = (counting::peak() - before) as usize;
    assert_eq!(file.change_blocks().len(), blocks);

    let t = Instant::now();
    file.set_context(Context::Lines(3));
    let layout = t.elapsed();

    Phases {
        split,
        intern,
        diff: diff_time,
        post,
        hunks,
        blocks,
        total,
        layout,
        peak_bytes,
        myers_diff,
        myers_blocks,
    }
}

#[test]
#[ignore = "a measurement, not a test: minutes of work; see the module documentation"]
fn scaling_series() {
    let sizes: Vec<u32> = std::env::var("SCALING_SIZES")
        .map(|s| s.split(',').map(|n| n.trim().parse().unwrap()).collect())
        .unwrap_or_else(|_| vec![100_000, 250_000, 500_000, 1_000_000]);
    let cases: Vec<char> = std::env::var("SCALING_CASES")
        .map(|s| {
            s.split(',')
                .map(|c| c.trim().chars().next().unwrap())
                .collect()
        })
        .unwrap_or_else(|_| vec!['a', 'b', 'c', 'd', 'e', 'f', 'g']);
    let with_myers = std::env::var("SCALING_MYERS").is_ok();
    for case in cases {
        let name = match case {
            'a' => "a: unique lines, change every 40th",
            'b' => "b: source-like repeated lines, change every 40th",
            'c' => "c: one changed line",
            'd' => "d: 1,000 inserted lines in the middle",
            'e' => "e: unique lines, a change every 1..79 lines at random",
            'f' => "f: every line different",
            'g' => "g: both sides random over 16 repeated lines (hard for Myers)",
            _ => panic!("unknown case {case}"),
        };
        eprintln!("\n== {name}");
        eprintln!(
            "{:>9} {:>9} | {:>9} {:>9} {:>11} {:>9} {:>9} | {:>11} {:>9} {:>9} | growth(diff) growth(total) | myers diff ms",
            "lines",
            "blocks",
            "split ms",
            "intern ms",
            "diff ms",
            "post ms",
            "hunks ms",
            "compute ms",
            "layout ms",
            "peak MiB"
        );
        let mut last: Option<(u32, Duration, Duration)> = None;
        for &n in &sizes {
            let (old, new) = build(case, n);
            let p = measure(&old, &new, with_myers);
            let growth = |now: Duration, then: Duration| {
                format!("{:.2}", now.as_secs_f64() / then.as_secs_f64().max(1e-9))
            };
            let (g_diff, g_total) = match last {
                Some((_, d, t)) => (growth(p.diff, d), growth(p.total, t)),
                None => ("-".into(), "-".into()),
            };
            let size_ratio = last.map_or(String::new(), |(m, _, _)| {
                format!(" (size x{:.2})", f64::from(n) / f64::from(m))
            });
            eprintln!(
                "{:>9} {:>9} | {:>9.1} {:>9.1} {:>11.1} {:>9.1} {:>9.1} | {:>11.1} {:>9.1} {:>9.1} | {:>6} {:>6}{} | {}",
                n,
                p.blocks,
                ms(p.split),
                ms(p.intern),
                ms(p.diff),
                ms(p.post),
                ms(p.hunks),
                ms(p.total),
                ms(p.layout),
                p.peak_bytes as f64 / 1_048_576.0,
                g_diff,
                g_total,
                size_ratio,
                match (p.myers_diff, p.myers_blocks) {
                    (Some(d), Some(b)) => format!("{:.1} ({b} blocks)", ms(d)),
                    _ => "-".into(),
                }
            );
            last = Some((n, p.diff, p.total));
        }
    }
}
