//! Speed of the diff engine on large inputs.
//!
//! `pathological_inputs_stay_fast` runs with the other tests, with generous bounds (CI builds in
//! debug mode on slow machines): it exists to catch quadratic behaviour, which would take minutes.
//! `measure` is the benchmark: ignored by default; run it in release mode on a quiet machine:
//!
//! ```sh
//! cargo test -p gitmedussa-core --release --test diff_bench -- --ignored --nocapture
//! ```

use std::time::{Duration, Instant};

use gitmedussa_core::diff::{
    md5_of_reader, Context, DiffOptions, FileDiff, SizeLimit, HISTOGRAM_MAX_LINES,
};

struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) % u64::from(bound)) as u32
    }
}

fn code_lines(n: u32) -> Vec<String> {
    (0..n)
        .map(|i| format!("    let value_{i} = compute(argument_{i}, \"some text {i}\");\n"))
        .collect()
}

/// `lines` with about `changes` scattered single-line replacements.
fn scatter(lines: &[String], changes: u32, rng: &mut Rng) -> Vec<String> {
    let mut out = lines.to_vec();
    for _ in 0..changes {
        let at = rng.below(out.len() as u32) as usize;
        out[at] = format!("    changed({at});\n");
    }
    out
}

fn best<T>(runs: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut last = None;
    for _ in 0..runs {
        let start = Instant::now();
        let value = f();
        best = best.min(start.elapsed());
        last = Some(value);
    }
    (best, last.unwrap())
}

fn run(old: &[u8], new: &[u8], options: DiffOptions) -> FileDiff {
    FileDiff::compute(Some(old), Some(new), options).unwrap()
}

/// Hard inputs of `n` lines a side.
fn pathological(n: u32, rng: &mut Rng) -> Vec<(&'static str, Vec<String>, Vec<String>)> {
    vec![
        // One repeated line with a few different ones scattered: every line equals most others.
        ("identical lines", vec!["x\n".to_string(); n as usize], {
            let mut v = vec!["x\n".to_string(); n as usize];
            for _ in 0..200 {
                let at = rng.below(n) as usize;
                v[at] = "y\n".to_string();
            }
            v
        }),
        // Two distinct lines, alternating, against a shifted and perturbed copy.
        (
            "alternating",
            (0..n).map(|i| format!("{}\n", i % 2)).collect(),
            {
                (0..n)
                    .map(|i| format!("{}\n", (i + 1 + (i / 997)) % 2))
                    .collect()
            },
        ),
        // Random lines from a tiny alphabet on both sides: nothing unique to anchor on, and about
        // a third of the lines differ. A real cost, so fewer lines to keep debug builds quick.
        (
            "tiny alphabet",
            { (0..n / 4).map(|_| format!("{}\n", rng.below(4))).collect() },
            { (0..n / 4).map(|_| format!("{}\n", rng.below(4))).collect() },
        ),
        // Blank lines and braces, as in real code, but a lot of them.
        (
            "braces",
            {
                (0..n)
                    .map(|i| {
                        if i % 3 == 0 {
                            "}\n".to_string()
                        } else {
                            "\n".to_string()
                        }
                    })
                    .collect()
            },
            {
                (0..n)
                    .map(|i| {
                        if i % 3 == 1 {
                            "}\n".to_string()
                        } else {
                            "\n".to_string()
                        }
                    })
                    .collect()
            },
        ),
    ]
}

/// Every hard input at 50,000 lines a side (100,000 in all: `HISTOGRAM_MAX_LINES`, the histogram
/// diff) and at 100,000 a side (the Myers diff).
#[test]
fn pathological_inputs_stay_fast() {
    let mut rng = Rng(7);
    let histogram = (HISTOGRAM_MAX_LINES / 2) as u32;
    for n in [histogram, 100_000] {
        eprintln!("== {n} lines a side");
        for case in pathological(n, &mut rng) {
            run_case(case);
        }
    }
}

fn run_case((name, old, new): (&str, Vec<String>, Vec<String>)) {
    {
        let (old, new) = (old.concat(), new.concat());
        for ignore_whitespace in [false, true] {
            let options = DiffOptions {
                ignore_whitespace,
                ..DiffOptions::default()
            };
            let start = Instant::now();
            let diff = run(old.as_bytes(), new.as_bytes(), options);
            let took = start.elapsed();
            eprintln!(
                "{name} (ws {ignore_whitespace}): {took:?}, {} blocks",
                diff.change_blocks().len()
            );
            assert!(took < Duration::from_secs(20), "{name} took {took:?}");
            // Whatever the algorithm found, the counts must be consistent.
            let stats = diff.stats();
            assert_eq!(
                i64::from(diff.new_line_count()) - i64::from(diff.old_line_count()),
                i64::from(stats.added) - i64::from(stats.removed)
            );
        }
    }
}

#[test]
#[ignore = "benchmark: run in release mode on a quiet machine"]
fn measure() {
    // The histogram diff, at its largest input.
    let mut rng = Rng(1);
    let half = (HISTOGRAM_MAX_LINES / 2) as u32;
    let old_lines = code_lines(half);
    let new_lines = scatter(&old_lines, half / 100, &mut rng);
    let (old, new) = (old_lines.concat(), new_lines.concat());
    let (time, diff) = best(7, || {
        run(old.as_bytes(), new.as_bytes(), DiffOptions::default())
    });
    eprintln!(
        "histogram, {half} lines a side, about {} scattered changes: {time:?} (best of 7); {} blocks",
        half / 100,
        diff.change_blocks().len()
    );

    // From here, 100,000 lines a side: above `HISTOGRAM_MAX_LINES`, the Myers diff.
    let mut rng = Rng(1);
    let old_lines = code_lines(100_000);
    let new_lines = scatter(&old_lines, 1_000, &mut rng);
    let (old, new) = (old_lines.concat(), new_lines.concat());
    eprintln!(
        "100,000 lines, about 1,000 scattered changes, {} + {} bytes",
        old.len(),
        new.len()
    );

    for (label, options) in [
        ("hunks, 3 lines of context", DiffOptions::default()),
        (
            "whole file",
            DiffOptions {
                context: Context::WholeFile,
                ..DiffOptions::default()
            },
        ),
        (
            "hunks, ignore whitespace",
            DiffOptions {
                ignore_whitespace: true,
                ..DiffOptions::default()
            },
        ),
    ] {
        let (time, diff) = best(7, || run(old.as_bytes(), new.as_bytes(), options));
        eprintln!(
            "diff, {label}: {time:?} (best of 7); {} blocks, {} hunks, {} unified rows",
            diff.change_blocks().len(),
            diff.hunks().len(),
            diff.unified_row_count()
        );
    }

    let diff = run(old.as_bytes(), new.as_bytes(), DiffOptions::default());
    let rows = diff.unified_row_count();
    let positions: Vec<u32> = (0..100_000).map(|_| rng.below(rows)).collect();
    let (time, sum) = best(7, || {
        let mut sum = 0u64;
        for &p in &positions {
            sum += u64::from(diff.unified_row(p).is_some());
        }
        sum
    });
    eprintln!(
        "unified_row: {:?} per row over 100,000 random rows (checksum {sum})",
        time / 100_000
    );

    let (time, _) = best(7, || {
        for start in (0..rows.saturating_sub(60)).step_by(60) {
            for p in start..start + 60 {
                std::hint::black_box(diff.unified_row(p));
            }
        }
    });
    eprintln!("walk all {rows} rows in windows of 60: {time:?}");

    let limit = SizeLimit::default();
    let (old_part, new_part) = (&old.as_bytes()[..1_000_000], &new.as_bytes()[..1_000_000]);
    let (time, answer) = best(7, || limit.check_content(Some(old_part), Some(new_part)));
    eprintln!("size check (lines counted) on 2,000,000 bytes: {time:?} ({answer:?})");

    let big = vec![0x61u8; 256 * 1024 * 1024];
    let (time, _) = best(1, || md5_of_reader(&big[..]).unwrap());
    eprintln!("md5 of 256 MiB: {time:?}");
}

#[test]
#[ignore = "benchmark: run in release mode on a quiet machine"]
fn measure_words() {
    use gitmedussa_core::diff::{word_diff, AlignedSplitLayout, InlineLayout, LinePair};

    let typical: [(&[u8], &[u8]); 4] = [
        (
            b"    let value = compute(argument, \"some text\");",
            b"    let value = calculate(argument, \"other text\");",
        ),
        (
            b"import { RECONNECT_DELAY_MS } from './constants';",
            b"import { nextDelay } from './backoff';",
        ),
        (
            b"    const delay = RECONNECT_DELAY_MS * (this.retries + 1);",
            b"    const delay = nextDelay(this.retries++, this.backoff);",
        ),
        (b"    return a;", b"    return b;"),
    ];
    for (i, (a, b)) in typical.iter().enumerate() {
        for ws in [false, true] {
            let (time, _) = best(7, || {
                for _ in 0..10_000 {
                    std::hint::black_box(word_diff(a, b, ws));
                }
            });
            eprintln!(
                "word_diff, typical pair {i} ({} + {} bytes, ws {ws}): {:?} per pair",
                a.len(),
                b.len(),
                time / 10_000
            );
        }
    }
    // A pair near the caps (about 1,000 tokens a side), one word different in the middle.
    let line = |tag: &str| {
        let mut s: String = (0..480).map(|i| format!("w{i} ")).collect();
        s.insert_str(s.len() / 2, tag);
        s.truncate(4000);
        s
    };
    let (a, b) = (line("aaa "), line("bbb "));
    let (time, d) = best(7, || word_diff(a.as_bytes(), b.as_bytes(), false));
    eprintln!(
        "word_diff at the caps ({} + {} bytes): {time:?} (marks: {})",
        a.len(),
        b.len(),
        d.is_some_and(|d| d.has_changes())
    );

    // 20,000 lines, a change in every 7th line, a rewrite in every 50th.
    let (mut old, mut new) = (String::new(), String::new());
    for i in 0..20_000u32 {
        let l = format!("    let value_{i} = compute(argument_{i}, \"text {i}\");\n");
        old.push_str(&l);
        if i % 50 == 3 {
            new.push_str(&format!("    // rewritten {i}\n    other.call({i} * 2);\n"));
        } else if i % 7 == 0 {
            new.push_str(&l.replace("compute", "calculate"));
        } else {
            new.push_str(&l);
        }
    }
    let mut diff = run(
        old.as_bytes(),
        new.as_bytes(),
        DiffOptions {
            context: Context::Lines(3),
            ..DiffOptions::default()
        },
    );
    eprintln!("20,000 lines: {} blocks", diff.change_blocks().len());
    let (time, layout) = best(7, || {
        InlineLayout::new(&diff, old.as_bytes(), new.as_bytes())
    });
    eprintln!(
        "InlineLayout::new (pairs every block): {time:?}, {} rows",
        layout.row_count()
    );
    let (time, aligned) = best(7, || {
        AlignedSplitLayout::new(&diff, old.as_bytes(), new.as_bytes())
    });
    eprintln!(
        "AlignedSplitLayout::new (pairs every block): {time:?}, {} rows (split_row layout: {})",
        aligned.row_count(),
        diff.split_row_count()
    );
    let rows = aligned.row_count();
    let (time, _) = best(7, || {
        for p in (0..rows).step_by(7) {
            std::hint::black_box(aligned.row(p));
        }
    });
    eprintln!(
        "AlignedSplitLayout::row: {:?} per row",
        time / rows.div_ceil(7)
    );
    let (time, _) = best(7, || {
        for b in diff.change_blocks() {
            std::hint::black_box(diff.pair_block(old.as_bytes(), new.as_bytes(), b));
        }
    });
    eprintln!("pair_block over all blocks: {time:?}");
    let (time, _) = best(7, || {
        for n in 0..diff.unified_row_count().min(60) {
            if let Some(gitmedussa_core::diff::UnifiedRow::Removed { old: o }) = diff.unified_row(n)
            {
                let _ = std::hint::black_box(diff.word_diff(
                    old.as_bytes(),
                    new.as_bytes(),
                    LinePair { old: o, new: o },
                ));
            }
        }
    });
    eprintln!("word_diff for the removed lines of the first 60 rows: {time:?}");
    let (time, _) = best(7, || {
        diff.set_context(Context::WholeFileWithHeaders);
        diff.set_context(Context::Lines(3));
    });
    eprintln!("set_context twice (whole file with headers, then hunks): {time:?}");
    let (time, _) = best(7, || {
        run(old.as_bytes(), new.as_bytes(), DiffOptions::default())
    });
    eprintln!("(a fresh compute for comparison: {time:?})");
}

/// The worst inputs just below `MAX_FORCED_LINES` (500,000 lines in all), the largest "Load
/// anyway" computes: 249,999 lines a side, Myers.
#[test]
#[ignore = "benchmark: run in release mode on a quiet machine"]
fn measure_forced_bound() {
    let n = 249_999u32;
    let mut rng = Rng(3);
    let mut cases = pathological(n, &mut rng);
    let old = code_lines(n);
    cases.push((
        "scattered, 1 in 100",
        old.clone(),
        scatter(&old, n / 100, &mut rng),
    ));
    let other: Vec<String> = (0..n).map(|i| format!("    other({i});\n")).collect();
    cases.push(("every line changed", old, other));
    // Both sides drawn at random from 16 lines: the longest edit script found (see `FileDiff`).
    let sixteen = |rng: &mut Rng| -> Vec<String> {
        (0..n)
            .map(|_| format!("    line {};\n", rng.below(16)))
            .collect()
    };
    let (a, b) = (sixteen(&mut rng), sixteen(&mut rng));
    cases.push(("random from 16 lines", a, b));
    for (name, old, new) in cases {
        let (old, new) = (old.concat(), new.concat());
        let (time, diff) = best(3, || {
            run(old.as_bytes(), new.as_bytes(), DiffOptions::default())
        });
        eprintln!(
            "{n} lines a side, {name}: {time:?} (best of 3), {} blocks",
            diff.change_blocks().len()
        );
    }
}
