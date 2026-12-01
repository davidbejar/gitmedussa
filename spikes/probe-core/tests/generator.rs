//! The synthetic repository generator, end to end with `git fast-import`.

mod common;

use common::{git, hermetic_env, TempDir};
use probe_core::generate::{generate_repo, GenOptions};

fn small(seed: u64, commit_graph: bool) -> GenOptions {
    GenOptions {
        commits: 1_500,
        branches: 24,
        tags: 6,
        seed,
        commit_graph,
        extra_env: hermetic_env(),
        ..GenOptions::default()
    }
}

fn refs(dir: &std::path::Path) -> String {
    git(dir, &["for-each-ref", "--format=%(objectname) %(refname)"])
}

fn count(dir: &std::path::Path, prefix: &str) -> usize {
    let out = git(dir, &["for-each-ref", "--format=%(refname)", prefix]);
    out.lines().filter(|l| !l.is_empty()).count()
}

fn has_commit_graph(dir: &std::path::Path) -> bool {
    let info = dir.join(".git").join("objects").join("info");
    info.join("commit-graph").exists() || info.join("commit-graphs").exists()
}

#[test]
fn same_seed_gives_identical_repositories() {
    let a = TempDir::new("gen-a");
    let b = TempDir::new("gen-b");
    let ra = generate_repo(a.path(), &small(7, true)).unwrap();
    let rb = generate_repo(b.path(), &small(7, false)).unwrap();
    assert_eq!(refs(a.path()), refs(b.path()));
    assert_eq!(ra.stats, rb.stats);
    // Commit-graph on request only.
    assert!(has_commit_graph(a.path()));
    assert!(!has_commit_graph(b.path()));

    let c = TempDir::new("gen-c");
    generate_repo(c.path(), &small(8, false)).unwrap();
    assert_ne!(
        refs(a.path()),
        refs(c.path()),
        "a different seed gives a different history"
    );
}

#[test]
fn repository_has_the_requested_shape() {
    let dir = TempDir::new("gen-shape");
    let report = generate_repo(dir.path(), &small(3, true)).unwrap();
    let d = dir.path();
    assert_eq!(git(d, &["rev-list", "--all", "--count"]), "1500");
    assert_eq!(report.stats.commits, 1500);
    assert_eq!(count(d, "refs/heads/"), 24);
    assert_eq!(report.stats.branches, 24);
    assert_eq!(count(d, "refs/tags/"), 6);
    assert!(count(d, "refs/remotes/") >= 5);
    assert_eq!(count(d, "refs/gen/"), 0, "scratch refs are removed");
    let merges: usize = git(d, &["rev-list", "--all", "--min-parents=2", "--count"])
        .parse()
        .unwrap();
    let octopus: usize = git(d, &["rev-list", "--all", "--min-parents=3", "--count"])
        .parse()
        .unwrap();
    let roots: usize = git(d, &["rev-list", "--all", "--max-parents=0", "--count"])
        .parse()
        .unwrap();
    assert!(merges >= 100, "{merges} merges");
    assert!(octopus >= 1, "{octopus} octopus merges");
    assert!(roots >= 2, "{roots} roots");
    assert_eq!(git(d, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    let authors = git(d, &["log", "--all", "--format=%an <%ae>"]);
    let mut distinct: Vec<&str> = authors.lines().collect();
    distinct.sort_unstable();
    distinct.dedup();
    assert!(distinct.len() >= 30, "{} authors", distinct.len());
    // Author times never decrease from parent to child.
    let lines = git(d, &["log", "--all", "--format=%at %P"]);
    let times: std::collections::HashMap<String, i64> =
        git(d, &["log", "--all", "--format=%H %at"])
            .lines()
            .map(|l| {
                let (h, t) = l.split_once(' ').unwrap();
                (h.to_string(), t.parse().unwrap())
            })
            .collect();
    for l in lines.lines() {
        let mut it = l.split(' ');
        let t: i64 = it.next().unwrap().parse().unwrap();
        for p in it.filter(|p| !p.is_empty()) {
            assert!(times[p] <= t, "parent newer than child");
        }
    }
}
