//! Ranking rules, pinned on realistic lists.

use super::*;

fn candidates<'a>(kind: MatchKind, list: &[&'a str]) -> Vec<Candidate<'a>> {
    list.iter()
        .enumerate()
        .map(|(i, t)| Candidate::new(t, kind).with_order(i as u32))
        .collect()
}

/// The texts that match `query`, best first.
fn ranked<'a>(kind: MatchKind, query: &str, list: &[&'a str]) -> Vec<&'a str> {
    let candidates = candidates(kind, list);
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query(query);
    matcher
        .top(&candidates, 1000)
        .iter()
        .map(|h| list[h.index])
        .collect()
}

const REFS: &[&str] = &[
    "origin/main",
    "feature/unsynced-queue",
    "origin/feature/offline-sync",
    "feature/sync-engine",
    "v1.0.4",
    "v1.4.0-rc.1",
    "release/1.4",
    "hotfix/domain-model",
    "stash@{0}: WIP on feature/offline-sync",
];

#[test]
fn a_segment_start_beats_a_match_in_the_middle_of_a_word() {
    let r = ranked(MatchKind::Name, "sync", REFS);
    let engine = r.iter().position(|t| *t == "feature/sync-engine").unwrap();
    let unsynced = r
        .iter()
        .position(|t| *t == "feature/unsynced-queue")
        .unwrap();
    assert!(engine < unsynced, "{r:?}");
    assert!(!r.contains(&"origin/main"));
}

#[test]
fn the_start_of_a_segment_after_a_slash_beats_the_middle_of_a_word() {
    let r = ranked(MatchKind::Name, "main", REFS);
    assert_eq!(r.first(), Some(&"origin/main"), "{r:?}");
    let domain = r.iter().position(|t| *t == "hotfix/domain-model");
    assert!(domain.is_none_or(|d| d > 0));
}

#[test]
fn a_tag_prefix_run_beats_scattered_letters() {
    let r = ranked(MatchKind::Name, "v1.4", REFS);
    assert_eq!(r.first(), Some(&"v1.4.0-rc.1"), "{r:?}");
    assert!(
        r.contains(&"v1.0.4"),
        "scattered letters still match: {r:?}"
    );
}

#[test]
fn a_query_that_is_not_in_the_candidate_in_order_does_not_match() {
    assert!(ranked(MatchKind::Name, "ngis", &["origin/main"]).is_empty());
}

const FILES: &[&str] = &[
    "crates/diff/src/lib.rs",
    "crates/gitmedussa/src/main_window.rs",
    "crates/gitmedussa/src/diff.rs",
    "docs/design/mockup/main-window-notes.md",
    "crates/gitmedussa-core/src/diff/mod.rs",
    "crates/gitmedussa-core/tests/diff_traps.rs",
];

#[test]
fn the_file_name_counts_more_than_the_folders() {
    let r = ranked(MatchKind::Path, "diff", FILES);
    assert_eq!(r.first(), Some(&"crates/gitmedussa/src/diff.rs"), "{r:?}");
    let folder_only = r
        .iter()
        .position(|t| *t == "crates/diff/src/lib.rs")
        .unwrap();
    assert!(folder_only > 0);
}

#[test]
fn mw_and_mainwin_find_main_window() {
    for q in ["mw", "mainwin", "main_window"] {
        let r = ranked(MatchKind::Path, q, FILES);
        assert_eq!(
            r.first(),
            Some(&"crates/gitmedussa/src/main_window.rs"),
            "query {q}: {r:?}"
        );
    }
}

#[test]
fn a_path_hit_highlights_the_file_name_when_the_name_matches() {
    let list = ["crates/gitmedussa/src/main_window.rs"];
    let candidates = candidates(MatchKind::Path, &list);
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("mw");
    let hit = &matcher.top(&candidates, 5)[0];
    let name_start = list[0].rfind('/').unwrap() as u32 + 1;
    assert!(
        hit.positions.iter().all(|p| *p >= name_start),
        "{:?}",
        hit.positions
    );
    assert_eq!(hit.positions.len(), 2);
}

#[test]
fn a_path_query_with_a_folder_still_matches_through_the_whole_path() {
    let r = ranked(MatchKind::Path, "core/diff", FILES);
    assert_eq!(
        r.first(),
        Some(&"crates/gitmedussa-core/src/diff/mod.rs"),
        "{r:?}"
    );
}

const COMMANDS: &[&str] = &[
    "Open repository…",
    "Refresh",
    "Show details panel",
    "Close tab",
    "Focus commit search",
    "Copy commit hash",
];

#[test]
fn word_starts_find_a_command() {
    assert_eq!(
        ranked(MatchKind::Words, "sdp", COMMANDS).first(),
        Some(&"Show details panel")
    );
    assert_eq!(
        ranked(MatchKind::Words, "ct", COMMANDS).first(),
        Some(&"Close tab")
    );
}

#[test]
fn every_word_of_the_query_must_match() {
    let r = ranked(MatchKind::Words, "open repo", COMMANDS);
    assert_eq!(r, vec!["Open repository…"]);
    assert_eq!(
        ranked(MatchKind::Words, "commit hash", COMMANDS),
        vec!["Copy commit hash"]
    );
    assert!(ranked(MatchKind::Words, "open hash", COMMANDS).is_empty());
}

#[test]
fn a_repository_matches_by_name_before_folder() {
    let list = [
        "lumen-sync-server  ~/code/lumen-sync-server",
        "design-tokens  ~/code/design-tokens",
        "lumen-mobile  ~/code/lumen-mobile",
    ];
    let r = ranked(MatchKind::Words, "lumen mob", &list);
    assert_eq!(r, vec![list[2]]);
}

#[test]
fn a_lower_case_query_matches_any_case() {
    assert_eq!(
        ranked(MatchKind::Words, "readme", &["README.md", "readme.txt"]).len(),
        2
    );
}

#[test]
fn a_capital_in_the_query_must_match_case() {
    assert_eq!(
        ranked(MatchKind::Name, "Main", &["Main.rs", "main.rs"]),
        vec!["Main.rs"]
    );
    assert_eq!(
        ranked(MatchKind::Name, "main", &["Main.rs", "main.rs"]).len(),
        2
    );
}

#[test]
fn accents_are_normalised_one_way() {
    let list = ["café-menu", "cafe-menu", "Müller", "muller"];
    let r = ranked(MatchKind::Name, "cafe", &list);
    assert_eq!(r.len(), 2, "{r:?}");
    assert_eq!(ranked(MatchKind::Name, "café", &list), vec!["café-menu"]);
    assert_eq!(ranked(MatchKind::Name, "muller", &list).len(), 2);
    assert_eq!(ranked(MatchKind::Name, "ü", &list), vec!["Müller"]);
}

#[test]
fn positions_are_character_indices_and_convert_to_byte_ranges() {
    let text = "café/sync";
    let candidates = [Candidate::new(text, MatchKind::Name)];
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("cs");
    let hit = &matcher.top(&candidates, 5)[0];
    assert_eq!(hit.positions, vec![0, 5]);
    // `é` is two bytes: the character at index 5 starts at byte 6.
    assert_eq!(byte_ranges(text, &hit.positions), vec![0..1, 6..7]);
}

#[test]
fn byte_ranges_join_neighbours() {
    assert_eq!(byte_ranges("abcdef", &[1, 2, 3, 5]), vec![1..4, 5..6]);
    assert!(byte_ranges("abc", &[]).is_empty());
}

#[test]
fn equal_scores_go_by_the_callers_order() {
    let list = ["alpha", "alpha", "alpha"];
    let candidates: Vec<_> = list
        .iter()
        .zip([2u32, 0, 1])
        .map(|(t, o)| Candidate::new(t, MatchKind::Name).with_order(o))
        .collect();
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("alp");
    let order: Vec<usize> = matcher
        .top(&candidates, 10)
        .iter()
        .map(|h| h.index)
        .collect();
    assert_eq!(order, vec![1, 2, 0]);
}

#[test]
fn then_the_shorter_text_then_the_list_position() {
    // Same score, same order: the shorter first; identical texts keep the list order.
    let list = ["foo-bar-baz", "foo", "foo", "foo-b"];
    let candidates = candidates(MatchKind::Name, &["foo-bar-baz", "foo", "foo", "foo-b"])
        .into_iter()
        .map(|c| c.with_order(0))
        .collect::<Vec<_>>();
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("foo");
    let hits = matcher.top(&candidates, 10);
    let scores: Vec<u32> = hits.iter().map(|h| h.score).collect();
    assert!(
        scores.windows(2).all(|w| w[0] == w[1]),
        "equal scores expected: {scores:?}"
    );
    let order: Vec<usize> = hits.iter().map(|h| h.index).collect();
    assert_eq!(order, vec![1, 2, 3, 0], "{list:?}");
}

#[test]
fn the_order_does_not_change_between_keystrokes_for_the_same_candidates() {
    let candidates = candidates(MatchKind::Name, REFS);
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("fe");
    let first = matcher.top(&candidates, 50);
    matcher.set_query("fea");
    matcher.set_query("fe");
    assert_eq!(matcher.top(&candidates, 50), first);
}

#[test]
fn an_empty_query_returns_everything_in_the_callers_order_without_positions() {
    let list = ["c", "a", "b"];
    let candidates: Vec<_> = list
        .iter()
        .zip([2u32, 0, 1])
        .map(|(t, o)| Candidate::new(t, MatchKind::Name).with_order(o))
        .collect();
    let mut matcher = FuzzyMatcher::new();
    for q in ["", "   "] {
        matcher.set_query(q);
        assert!(matcher.is_empty_query());
        let hits = matcher.top(&candidates, 10);
        assert_eq!(
            hits.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![1, 2, 0]
        );
        assert!(hits.iter().all(|h| h.positions.is_empty() && h.score == 0));
    }
}

#[test]
fn an_empty_query_keeps_the_list_order_not_the_length() {
    let candidates = candidates(MatchKind::Name, &["long-long-name", "a", "medium"]);
    let mut matcher = FuzzyMatcher::new();
    let order: Vec<usize> = matcher
        .top(&candidates, 10)
        .iter()
        .map(|h| h.index)
        .collect();
    assert_eq!(order, vec![0, 1, 2]);
}

#[test]
fn a_lower_tier_comes_first_whatever_the_score() {
    let candidates = vec![
        Candidate::new("Commit changes", MatchKind::Words).with_tier(1),
        Candidate::new("Close tab (all the commits)", MatchKind::Words),
    ];
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("commit");
    let order: Vec<usize> = matcher
        .top(&candidates, 10)
        .iter()
        .map(|h| h.index)
        .collect();
    assert_eq!(order, vec![1, 0]);
    matcher.set_query("");
    let order: Vec<usize> = matcher
        .top(&candidates, 10)
        .iter()
        .map(|h| h.index)
        .collect();
    assert_eq!(order, vec![1, 0], "tiers apply to an empty query too");
}

fn long_list() -> Vec<String> {
    let dirs = [
        "src",
        "crates/core",
        "crates/app/src",
        "docs",
        "tests",
        "tools/bench",
    ];
    let names = [
        "main", "diff", "graph", "layout", "refs", "window", "panel", "store",
    ];
    let mut out = Vec::new();
    for i in 0..600 {
        out.push(format!(
            "{}/{}_{}{}.rs",
            dirs[i % dirs.len()],
            names[(i / 3) % names.len()],
            names[(i * 7) % names.len()],
            i
        ));
    }
    out
}

#[test]
fn the_top_n_equals_the_head_of_the_full_ranking() {
    let texts = long_list();
    let list: Vec<&str> = texts.iter().map(String::as_str).collect();
    let candidates = candidates(MatchKind::Path, &list);
    let mut matcher = FuzzyMatcher::new();
    for q in ["dif", "mw", "src gra", "store9", "zzz"] {
        matcher.set_query(q);
        let all = matcher.top(&candidates, usize::MAX);
        for n in [0, 1, 7, 50, 599] {
            let top = matcher.top(&candidates, n);
            assert_eq!(top, all[..n.min(all.len())], "query {q}, n {n}");
        }
    }
}

#[test]
fn the_full_ranking_is_sorted_by_the_rules() {
    let texts = long_list();
    let list: Vec<&str> = texts.iter().map(String::as_str).collect();
    let candidates = candidates(MatchKind::Path, &list);
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("grap");
    let all = matcher.top(&candidates, usize::MAX);
    assert!(all.len() > 50);
    for w in all.windows(2) {
        let key = |h: &Hit| {
            (
                u32::MAX - h.score,
                candidates[h.index].order,
                list[h.index].len(),
                h.index,
            )
        };
        assert!(key(&w[0]) < key(&w[1]));
    }
}

#[test]
fn score_and_positions_agree_with_the_ranking() {
    let candidates = candidates(MatchKind::Name, REFS);
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("sync");
    let hits = matcher.top(&candidates, 50);
    let mut buf = vec![99];
    for h in &hits {
        assert_eq!(matcher.score(&candidates[h.index]), Some(h.score));
        assert_eq!(
            matcher.positions(&candidates[h.index], &mut buf),
            Some(h.score)
        );
        assert_eq!(buf, h.positions);
    }
    assert_eq!(matcher.score(&candidates[0]), None);
    assert!(matcher.positions(&candidates[0], &mut buf).is_none());
    assert!(buf.is_empty());
}

#[test]
fn groups_come_in_order_with_counts_and_their_own_limits() {
    let list = [
        "feature/sync-engine", // 0 branch
        "src/sync.rs",         // 1 file
        "Sync now",            // 2 command
        "origin/sync",         // 3 branch
        "docs/sync-notes.md",  // 4 file
        "v2.0",                // 5 tag, no match
        "release/async",       // 6 branch
    ];
    let groups = [0u8, 2, 3, 0, 2, 1, 0];
    let candidates: Vec<_> = list
        .iter()
        .zip(groups)
        .map(|(t, g)| Candidate::new(t, MatchKind::Name).with_group(g))
        .collect();
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("sync");
    let result = matcher.top_by_group(&candidates, 2);
    assert_eq!(
        result.iter().map(|g| g.group).collect::<Vec<_>>(),
        vec![0, 2, 3]
    );
    assert_eq!(result[0].total, 3);
    assert_eq!(result[0].hits.len(), 2);
    assert_eq!(result[1].total, 2);
    assert_eq!(result[2].total, 1);
    assert!(result[0].hits.iter().all(|h| groups[h.index] == 0));
    // Within a group the order is the overall order.
    let overall = matcher.top(&candidates, 10);
    let in_group: Vec<usize> = overall
        .iter()
        .filter(|h| groups[h.index] == 0)
        .map(|h| h.index)
        .collect();
    let got: Vec<usize> = matcher.top_by_group(&candidates, 10)[0]
        .hits
        .iter()
        .map(|h| h.index)
        .collect();
    assert_eq!(got, in_group);
}

#[test]
fn groups_with_an_empty_query_list_everything() {
    let candidates = [
        Candidate::new("a", MatchKind::Name).with_group(1),
        Candidate::new("b", MatchKind::Name).with_group(0),
        Candidate::new("c", MatchKind::Name).with_group(1),
    ];
    let mut matcher = FuzzyMatcher::new();
    let result = matcher.top_by_group(&candidates, 5);
    assert_eq!(result.len(), 2);
    assert_eq!((result[0].group, result[0].total), (0, 1));
    assert_eq!(
        result[1].hits.iter().map(|h| h.index).collect::<Vec<_>>(),
        vec![0, 2]
    );
}

#[test]
fn a_very_long_candidate_does_not_panic() {
    let long = "x/".repeat(40_000) + "end.rs";
    let candidates = [Candidate::new(&long, MatchKind::Path)];
    let mut matcher = FuzzyMatcher::new();
    matcher.set_query("end");
    assert_eq!(matcher.top(&candidates, 3).len(), 1);
}
