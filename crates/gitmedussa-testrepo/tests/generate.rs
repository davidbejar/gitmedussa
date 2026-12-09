//! Tests run the real `git` on repositories of a few hundred to a few thousand commits.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use gitmedussa_testrepo::{generate, make_small_repo, Error, Options};

/// A folder under the system temp folder, removed when dropped. Only the folder it made.
struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "gm-testrepo-{}-{}-{tag}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        Temp(p)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    // Read the repository the way the generator wrote it: no user or system configuration.
    let out = Command::new("git")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn count(dir: &Path, args: &[&str]) -> u32 {
    git(dir, args).trim().parse().expect("a number")
}

fn lines(dir: &Path, args: &[&str]) -> Vec<String> {
    git(dir, args).lines().map(str::to_owned).collect()
}

#[test]
fn counts_match_git() {
    let t = Temp::new("counts");
    let s = make_small_repo(&t.0, 300, 7).unwrap();
    assert_eq!(s.commits, 300);
    assert_eq!(count(&t.0, &["rev-list", "--all", "--count"]), 300);
    assert_eq!(
        count(&t.0, &["rev-list", "--all", "--merges", "--count"]),
        s.merges
    );
    assert!(s.merges > 0);
    assert_eq!(git(&t.0, &["rev-parse", "HEAD"]).trim(), s.head);
    assert_eq!(
        git(&t.0, &["symbolic-ref", "--short", "HEAD"]).trim(),
        "main"
    );
}

#[test]
fn history_is_sound_and_working_tree_clean() {
    let t = Temp::new("sound");
    make_small_repo(&t.0, 400, 3).unwrap();
    git(&t.0, &["fsck", "--no-dangling", "--strict"]);
    assert_eq!(git(&t.0, &["status", "--porcelain"]), "");
}

#[test]
fn same_seed_same_history_other_seed_other_history() {
    let a = Temp::new("det-a");
    let b = Temp::new("det-b");
    let c = Temp::new("det-c");
    let sa = make_small_repo(&a.0, 500, 11).unwrap();
    let sb = make_small_repo(&b.0, 500, 11).unwrap();
    let sc = make_small_repo(&c.0, 500, 12).unwrap();
    assert_eq!(sa.head, sb.head);
    assert_ne!(sa.head, sc.head);
    let refs = |d: &Path| git(d, &["for-each-ref", "--format=%(refname) %(objectname)"]);
    assert_eq!(refs(&a.0), refs(&b.0));
}

#[test]
fn branches_remotes_and_tags_exist() {
    let t = Temp::new("refs");
    let o = Options {
        commits: 1000,
        branches: 40,
        tags: 6,
        ..Options::default()
    };
    let s = generate(&t.0, &o).unwrap();
    assert_eq!(s.branches, 40);
    assert_eq!(
        lines(&t.0, &["for-each-ref", "refs/heads"]).len() as u32,
        s.branches
    );
    assert!(s.remote_branches > 0);
    assert_eq!(
        lines(&t.0, &["for-each-ref", "refs/remotes/origin"]).len() as u32,
        s.remote_branches
    );
    assert_eq!(s.tags, 6);
    let kinds = lines(
        &t.0,
        &["for-each-ref", "--format=%(objecttype)", "refs/tags"],
    );
    assert_eq!(kinds.len(), 6);
    assert_eq!(
        kinds.iter().filter(|k| *k == "tag").count() as u32,
        s.annotated_tags
    );
    assert!(s.annotated_tags > 0 && s.annotated_tags < 6);
}

#[test]
fn merges_octopus_and_unmerged_branches() {
    let t = Temp::new("shape");
    let o = Options {
        commits: 2000,
        branches: 60,
        tags: 5,
        ..Options::default()
    };
    let s = generate(&t.0, &o).unwrap();
    assert!(
        s.merges * 20 > s.commits,
        "at least 5% merges, got {}",
        s.merges
    );
    assert!(s.octopus_merges >= 1);
    assert_eq!(
        count(&t.0, &["rev-list", "--all", "--min-parents=3", "--count"]),
        s.octopus_merges
    );
    assert!(s.unmerged_branches >= 1);
    let unmerged = lines(
        &t.0,
        &["branch", "--no-merged", "main", "--format=%(refname:short)"],
    );
    assert_eq!(unmerged.len() as u32, s.unmerged_branches);
}

#[test]
fn some_octopus_merge_has_exactly_three_parents() {
    let t = Temp::new("octopus3");
    let o = Options {
        commits: 2000,
        branches: 60,
        tags: 5,
        ..Options::default()
    };
    generate(&t.0, &o).unwrap();
    let three = count(
        &t.0,
        &[
            "rev-list",
            "--all",
            "--min-parents=3",
            "--max-parents=3",
            "--count",
        ],
    );
    assert!(three >= 1, "no merge with exactly three parents");
}

#[test]
fn authors_vary_and_include_non_ascii() {
    let t = Temp::new("authors");
    let s = make_small_repo(&t.0, 1000, 5).unwrap();
    let names: BTreeSet<String> = lines(&t.0, &["log", "--all", "--format=%an"])
        .into_iter()
        .collect();
    assert!(names.len() >= 12, "{} authors", names.len());
    assert_eq!(names.len() as u32, s.authors);
    assert!(names.iter().any(|n| !n.is_ascii()));
}

#[test]
fn subjects_vary_in_length() {
    let t = Temp::new("subjects");
    make_small_repo(&t.0, 1000, 5).unwrap();
    let lens: Vec<usize> = lines(&t.0, &["log", "--all", "--format=%s"])
        .iter()
        .map(|s| s.chars().count())
        .collect();
    assert!(lens.iter().min().unwrap() < &15);
    assert!(lens.iter().max().unwrap() > &80);
}

#[test]
fn dates_interleave_and_include_clock_skew() {
    let t = Temp::new("dates");
    make_small_repo(&t.0, 2000, 5).unwrap();
    let times: Vec<i64> = lines(&t.0, &["log", "--all", "--date-order", "--format=%ct"])
        .iter()
        .map(|s| s.parse().unwrap())
        .collect();
    assert!(
        times.windows(2).any(|w| w[0] < w[1]),
        "some commit is older than its parent"
    );
    // Clock skew proper: a commit whose author date is over an hour before its first parent's.
    let rows = lines(&t.0, &["log", "--all", "--format=%H %at %P"]);
    let at: std::collections::HashMap<&str, i64> = rows
        .iter()
        .map(|r| {
            let mut f = r.split(' ');
            (f.next().unwrap(), f.next().unwrap().parse().unwrap())
        })
        .collect();
    let skewed = rows
        .iter()
        .filter(|r| {
            let f: Vec<&str> = r.split(' ').collect();
            !f[2].is_empty() && at[f[2]] - f[1].parse::<i64>().unwrap() > 3_600
        })
        .count();
    assert!(
        skewed >= 10,
        "only {skewed} commits are dated before their parent"
    );
}

#[test]
fn commit_graph_written_or_not_as_asked() {
    let with = Temp::new("cg-on");
    let without = Temp::new("cg-off");
    let mut o = Options::small(200);
    let s = generate(&with.0, &o).unwrap();
    assert!(s.commit_graph && s.commit_graph_time.is_some());
    git(&with.0, &["commit-graph", "verify"]);
    assert!(with.0.join(".git/objects/info/commit-graph").exists());
    o.commit_graph = false;
    let s = generate(&without.0, &o).unwrap();
    assert!(!s.commit_graph && s.commit_graph_time.is_none());
    assert!(!without.0.join(".git/objects/info/commit-graph").exists());
    assert!(!without.0.join(".git/objects/info/commit-graphs").exists());
}

#[test]
fn same_history_with_and_without_commit_graph() {
    let a = Temp::new("cg-same-a");
    let b = Temp::new("cg-same-b");
    let mut o = Options::small(200);
    let sa = generate(&a.0, &o).unwrap();
    o.commit_graph = false;
    let sb = generate(&b.0, &o).unwrap();
    assert_eq!(sa.head, sb.head);
}

#[test]
fn refuses_a_folder_that_is_not_empty() {
    let t = Temp::new("busy");
    std::fs::create_dir_all(&t.0).unwrap();
    let keep = t.0.join("keep.txt");
    std::fs::write(&keep, "mine").unwrap();
    let err = make_small_repo(&t.0, 50, 1).unwrap_err();
    assert!(matches!(err, Error::NotEmpty(_)), "{err}");
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "mine");
    assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), 1);
}

#[test]
fn accepts_an_existing_empty_folder_and_a_missing_one() {
    let t = Temp::new("empty");
    std::fs::create_dir_all(&t.0).unwrap();
    make_small_repo(&t.0, 30, 1).unwrap();
    let u = Temp::new("missing");
    make_small_repo(&u.0.join("deep/er"), 30, 1).unwrap();
}

#[test]
fn tiny_and_degenerate_sizes_work() {
    for (commits, branches, tags) in [(1, 1, 0), (2, 1, 1), (5, 3, 2), (40, 400, 100)] {
        let t = Temp::new("tiny");
        let o = Options {
            commits,
            branches,
            tags,
            ..Options::default()
        };
        let s = generate(&t.0, &o).unwrap();
        assert_eq!(s.commits, commits);
        assert_eq!(count(&t.0, &["rev-list", "--all", "--count"]), commits);
        assert!(s.branches <= branches.max(1));
        assert!(s.tags <= tags);
    }
    let t = Temp::new("zero");
    let o = Options {
        commits: 0,
        ..Options::default()
    };
    assert!(matches!(generate(&t.0, &o), Err(Error::BadOptions(_))));
}

/// The benchmark dataset. Run with:
/// `cargo test --release -p gitmedussa-testrepo -- --ignored --nocapture full_synthetic_100k`
#[test]
#[ignore = "generates 100,000 commits; takes seconds and tens of megabytes"]
fn full_synthetic_100k() {
    let t = Temp::new("full");
    let start = std::time::Instant::now();
    let s = generate(&t.0, &Options::default()).unwrap();
    let elapsed = start.elapsed();
    let size = gitmedussa_testrepo::disk_bytes(&t.0).unwrap();
    println!("100k: {elapsed:?}, {size} bytes on disk, {s:#?}");
    assert_eq!(s.commits, 100_000);
    assert_eq!(s.head, "8542cb6c07617ff2992d57d6dcbdb2ea58f98612");
    assert_eq!(count(&t.0, &["rev-list", "--all", "--count"]), 100_000);
    assert!(s.branches >= 380 && s.branches <= 400);
}

/// The ids must not depend on the caller's environment: Git's own variables for identity, dates,
/// directories and configuration are all ignored.
#[test]
fn environment_of_the_caller_does_not_change_the_history() {
    let plain = Temp::new("env-plain");
    let hostile = Temp::new("env-hostile");
    let bin = env!("CARGO_BIN_EXE_gitmedussa-testrepo");
    let run = |dir: &Path, hostile: bool| {
        let mut c = Command::new(bin);
        c.args(["--commits", "300", "--seed", "3"]).arg(dir);
        if hostile {
            c.env("GIT_COMMITTER_DATE", "not a date")
                .env("GIT_AUTHOR_DATE", "not a date")
                .env("GIT_AUTHOR_NAME", "Somebody Else")
                .env("GIT_COMMITTER_EMAIL", "else@example.com")
                .env("GIT_DIR", dir.join("elsewhere"))
                .env("GIT_OBJECT_DIRECTORY", dir.join("elsewhere-objects"))
                .env("GIT_NAMESPACE", "ns")
                .env("GIT_INDEX_FILE", dir.join("elsewhere-index"))
                .env("GIT_COMMON_DIR", dir.join("elsewhere-common"))
                .env("GIT_CEILING_DIRECTORIES", "/")
                .env("GIT_DEFAULT_HASH", "sha256")
                .env("LC_ALL", "tr_TR.UTF-8")
                .env("TZ", "Asia/Tokyo");
        }
        let out = c.output().expect("run the binary");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .find_map(|l| l.strip_prefix("head: ").map(str::to_owned))
            .expect("a head line")
    };
    assert_eq!(run(&plain.0, false), run(&hostile.0, true));
}

/// Fixed ids, so that a change in the generator, or a platform that computes other ids (line
/// endings, configuration), fails loudly on every CI target. Update them only on purpose: the
/// benchmark datasets change with them.
#[test]
fn small_repository_has_the_same_ids_on_every_platform() {
    let t = Temp::new("golden");
    let s = make_small_repo(&t.0, 500, 11).unwrap();
    assert_eq!(s.head, "3b2610ec5714ba67bd9651206f720e3b8f9de09f");
}

// ---- The diff fixtures of the diff benchmark ------------------------------------------------

use gitmedussa_testrepo::DiffFixtures;

/// The head of `Options::small(50)` with seed 1 before the diff fixtures existed: they are opt-in,
/// so the commit ids of the `synthetic-100k` dataset (and every other repository) stay as they
/// were.
const HEAD_OF_SMALL_50: &str = "c0f2c99728ea49be5f60fa081d00c1bd433aff58";

fn small_fixtures() -> DiffFixtures {
    DiffFixtures {
        typical_lines: 120,
        near_limit_lines_per_side: 600,
        forced_lines_per_side: 1500,
    }
}

#[test]
fn without_fixtures_the_commit_ids_are_what_they_always_were() {
    let t = Temp::new("fixtures-off");
    let s = generate(
        &t.0,
        &Options {
            seed: 1,
            ..Options::small(50)
        },
    )
    .unwrap();
    assert_eq!(s.head, HEAD_OF_SMALL_50);
    assert_eq!(s.commits, 50);
    assert!(s.fixtures.is_none());
}

#[test]
fn fixtures_add_two_commits_on_top_of_main_and_leave_the_history_below_alone() {
    let t = Temp::new("fixtures-on");
    let s = generate(
        &t.0,
        &Options {
            seed: 1,
            diff_fixtures: Some(small_fixtures()),
            ..Options::small(50)
        },
    )
    .unwrap();
    assert_eq!(s.commits, 52, "the history and two fixture commits");
    assert_eq!(count(&t.0, &["rev-list", "--all", "--count"]), 52);
    let changed = git(&t.0, &["rev-parse", "HEAD"]).trim().to_owned();
    assert_eq!(s.head, changed);
    assert_ne!(s.head, HEAD_OF_SMALL_50);
    // Two commits above the old head, the second one the head.
    assert_eq!(git(&t.0, &["rev-parse", "HEAD~2"]).trim(), HEAD_OF_SMALL_50);
    let fixtures = s.fixtures.expect("the summary names the fixtures");
    assert_eq!(fixtures.changed, changed);
    assert_eq!(fixtures.added, git(&t.0, &["rev-parse", "HEAD~1"]).trim());
    assert_eq!(git(&t.0, &["status", "--porcelain"]), "");
    git(&t.0, &["fsck", "--no-dangling", "--strict"]);
}

#[test]
fn the_changed_commit_changes_three_files_of_the_sizes_asked_for() {
    let t = Temp::new("fixtures-sizes");
    generate(
        &t.0,
        &Options {
            diff_fixtures: Some(small_fixtures()),
            ..Options::small(30)
        },
    )
    .unwrap();
    let names = lines(&t.0, &["diff", "--name-only", "HEAD~1", "HEAD"]);
    assert_eq!(
        names,
        [
            "bench-diff/forced.rs",
            "bench-diff/near-limit.rs",
            "bench-diff/typical.rs"
        ]
    );
    let lines_of = |rev: &str, path: &str| -> usize {
        git(&t.0, &["show", &format!("{rev}:{path}")])
            .lines()
            .count()
    };
    for (path, per_side) in [
        ("bench-diff/typical.rs", 120),
        ("bench-diff/near-limit.rs", 600),
        ("bench-diff/forced.rs", 1500),
    ] {
        assert_eq!(lines_of("HEAD~1", path), per_side, "{path} before");
        assert_eq!(lines_of("HEAD", path), per_side, "{path} after");
    }
    // Changes are spread over the file: about one line in fifty.
    let stat = git(&t.0, &["diff", "--numstat", "HEAD~1", "HEAD"]);
    for line in stat.lines() {
        let mut f = line.split('\t');
        let added: usize = f.next().unwrap().parse().unwrap();
        assert!(added > 0, "{line}");
    }
}

#[test]
fn fixtures_are_the_newest_commits_so_they_are_the_first_rows() {
    let t = Temp::new("fixtures-newest");
    generate(
        &t.0,
        &Options {
            diff_fixtures: Some(small_fixtures()),
            ..Options::small(60)
        },
    )
    .unwrap();
    let newest = git(&t.0, &["log", "--all", "-1", "--format=%H", "--date-order"]);
    assert_eq!(newest.trim(), git(&t.0, &["rev-parse", "HEAD"]).trim());
}

#[test]
fn the_same_options_give_the_same_fixture_commits() {
    let a = Temp::new("fixtures-a");
    let b = Temp::new("fixtures-b");
    let o = Options {
        diff_fixtures: Some(small_fixtures()),
        ..Options::small(40)
    };
    assert_eq!(
        generate(&a.0, &o).unwrap().head,
        generate(&b.0, &o).unwrap().head
    );
}
