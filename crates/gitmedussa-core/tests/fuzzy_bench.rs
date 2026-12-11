//! The finder's matching time on a realistic ceiling: 5,000 candidates (hundreds of branches and
//! a few thousand files). Ignored by default; run it in release mode on a quiet machine:
//!
//! ```sh
//! cargo test -p gitmedussa-core --release --test fuzzy_bench -- --ignored --nocapture
//! ```
//!
//! It prints the best of several runs per query and asserts nothing about time.
use std::time::{Duration, Instant};

use gitmedussa_core::fuzzy::{Candidate, FuzzyMatcher, MatchKind};

fn best<T>(runs: usize, mut f: impl FnMut() -> T) -> Duration {
    let mut best = Duration::MAX;
    for _ in 0..runs {
        let start = Instant::now();
        std::hint::black_box(f());
        best = best.min(start.elapsed());
    }
    best
}

#[test]
#[ignore = "benchmark"]
fn matching_5000_candidates() {
    let dirs = [
        "src",
        "crates/gitmedussa/src",
        "crates/gitmedussa-core/src/diff",
        "docs/design",
        "tools/bench",
    ];
    let words = [
        "main", "window", "diff", "graph", "layout", "refs", "panel", "store", "sync", "view",
    ];
    let mut texts = Vec::new();
    for i in 0..500 {
        texts.push(format!(
            "feature/{}-{}-{i}",
            words[i % 10],
            words[(i / 10) % 10]
        ));
    }
    for i in 0..4_500 {
        texts.push(format!(
            "{}/{}_{}_{i}.rs",
            dirs[i % 5],
            words[(i / 5) % 10],
            words[(i / 50) % 10]
        ));
    }
    let candidates: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let kind = if i < 500 {
                MatchKind::Name
            } else {
                MatchKind::Path
            };
            Candidate::new(t, kind)
                .with_order(i as u32)
                .with_group((i >= 500) as u8)
        })
        .collect();
    let mut matcher = FuzzyMatcher::new();
    for q in ["", "d", "mw", "diff", "sync vi", "src gra", "xqz"] {
        matcher.set_query(q);
        matcher.top(&candidates, 50);
        let score = best(30, || {
            candidates.iter().filter_map(|c| matcher.score(c)).count()
        });
        let top = best(30, || matcher.top(&candidates, 50).len());
        let groups = best(30, || matcher.top_by_group(&candidates, 50).len());
        let matches = candidates
            .iter()
            .filter(|c| matcher.score(c).is_some())
            .count();
        println!(
            "query {q:>8?}: {matches:>4} matches | score all {score:>9.2?} | top 50 {top:>9.2?} | by group {groups:>9.2?}"
        );
    }
}
