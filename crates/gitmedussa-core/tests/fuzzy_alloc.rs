//! Scoring a candidate allocates nothing once the matcher is warm. The allocator
//! (`counting/mod.rs`) counts per thread.
mod counting;

use counting::allocations;
use gitmedussa_core::fuzzy::{Candidate, FuzzyMatcher, MatchKind};

fn texts() -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..400 {
        out.push(format!("feature/topic-{i}/sync-engine-v{}", i % 9));
    }
    for i in 0..1_000 {
        out.push(format!(
            "crates/gitmedussa-core/src/module_{}/file_{i}.rs",
            i % 40
        ));
    }
    out.push("café/Müller/ünïcode_naïve.rs".to_string());
    out
}

#[test]
fn scoring_and_ranking_do_not_allocate_per_candidate_once_warm() {
    let texts = texts();
    let candidates: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let kind = if i < 400 {
                MatchKind::Name
            } else {
                MatchKind::Path
            };
            Candidate::new(t, kind).with_order(i as u32)
        })
        .collect();
    let mut matcher = FuzzyMatcher::new();
    let mut positions = Vec::new();
    let queries = ["sync", "mw", "ünï", "Modul file", "zzz"];
    // Warm up: one pass over everything per query, so the buffers reach their size.
    for q in queries {
        matcher.set_query(q);
        for c in &candidates {
            matcher.score(c);
        }
    }
    for q in queries {
        matcher.set_query(q);
        let before = allocations();
        let mut hits = 0;
        for c in &candidates {
            hits += usize::from(matcher.score(c).is_some());
        }
        let used = allocations() - before;
        eprintln!(
            "query {q:?}: {hits} matches, {used} allocations over {}",
            candidates.len()
        );
        assert_eq!(used, 0, "scoring allocated for query {q:?}");
        // Positions into a vector that has grown once allocate nothing either.
        for c in &candidates {
            matcher.positions(c, &mut positions);
        }
        let before = allocations();
        for c in &candidates {
            matcher.positions(c, &mut positions);
        }
        assert_eq!(
            allocations() - before,
            0,
            "positions allocated for query {q:?}"
        );
    }
    // Ranking: the scratch is reused; what is left is the result itself (one list and one
    // positions list per hit).
    matcher.set_query("sync");
    matcher.top(&candidates, 50);
    let before = allocations();
    let hits = matcher.top(&candidates, 50);
    let used = allocations() - before;
    eprintln!("top 50 of {}: {used} allocations", candidates.len());
    assert!(
        used <= 2 + 2 * hits.len(),
        "{used} allocations for {} hits",
        hits.len()
    );
}
