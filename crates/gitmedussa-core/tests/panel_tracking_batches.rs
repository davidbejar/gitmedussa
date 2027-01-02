//! The ahead and behind counts in batches, against the real `git` behind a recording stand-in:
//! how many processes each situation starts, the order of the batches, counts that arrive batch
//! by batch, a batch that fails, a stop, the budget, the bound on processes alive at once, and
//! names that must never go back to Git.
mod support;

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use gitmedussa_core::panel::{
    AheadBehind, BATCH_BRANCHES, BATCH_PROCESSES, Tracking, TrackingMode, TrackingPolicy,
    TrackingSession, TrackingStop, UpstreamState, compute_tracking, compute_tracking_in,
    start_tracking,
};
use gitmedussa_core::{Git, Repository};
use support::*;

/// A history of `commits` commits on one line, and `branches` branches `b000`, `b001`, ... each
/// tracking `origin/bNNN`. Branch `i` sits at commit `20 + i % 7`; its upstream sits at the same
/// commit when `i` is a multiple of `equal_every`, else at commit `10 + i % 5`.
struct Fixture {
    _dir: TempDir,
    root: PathBuf,
    proxy: PathBuf,
    commits: Vec<String>,
}

fn fixture(branches: usize, equal_every: usize) -> Fixture {
    let dir = TempDir::new("batches");
    let root = dir.path().join("repo");
    make_repo(&root, 0);
    let commits = 40;
    let mut stream = String::new();
    for i in 1..=commits {
        stream += &format!(
            "commit refs/heads/main\nmark :{i}\ncommitter T <t@x.test> {} +0000\ndata 2\nc\n\n",
            1_000_000_000 + i
        );
    }
    for b in 0..branches {
        let tip = 20 + b % 7;
        let up = if b % equal_every == 0 {
            tip
        } else {
            10 + b % 5
        };
        stream += &format!("reset refs/heads/b{b:03}\nfrom :{tip}\n\n");
        stream += &format!("reset refs/remotes/origin/b{b:03}\nfrom :{up}\n\n");
    }
    let mut child = Command::new(system_git())
        .current_dir(&root)
        .args(["fast-import", "--quiet", "--date-format=raw"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    let mut config = std::fs::read_to_string(root.join(".git/config")).unwrap();
    config += "[remote \"origin\"]\n\turl = https://example.invalid/x.git\n";
    config += "\tfetch = +refs/heads/*:refs/remotes/origin/*\n";
    for b in 0..branches {
        config +=
            &format!("[branch \"b{b:03}\"]\n\tremote = origin\n\tmerge = refs/heads/b{b:03}\n");
    }
    std::fs::write(root.join(".git/config"), config).unwrap();
    git(&root, ["symbolic-ref", "HEAD", "refs/heads/main"]);
    let commits = git(&root, ["rev-list", "--reverse", "main"])
        .lines()
        .map(str::to_string)
        .collect();
    let proxy = dir.path().join("proxy");
    Fixture {
        _dir: dir,
        root,
        proxy,
        commits,
    }
}

impl Fixture {
    /// The repository opened through the recording stand-in, with `directives` for it.
    fn open(&self, directives: &[&str]) -> Repository {
        let mut mode = format!("proxy\n{}\nrecord\n", system_git().display());
        for d in directives {
            mode += d;
            mode.push('\n');
        }
        let fake = install_fake_git(&self.proxy, &mode);
        warm_up(&fake);
        Git::start(Some(&fake)).unwrap().open(&self.root).unwrap()
    }

    /// The `for-each-ref` runs recorded since the last call, each as its arguments; the record
    /// is emptied.
    fn runs(&self) -> Vec<Vec<String>> {
        let file = self.proxy.join("record.txt");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_file(&file);
        text.split("--run--\n")
            .filter_map(|run| {
                let args: Vec<String> = run
                    .split("--env--\n")
                    .next()?
                    .lines()
                    .map(str::to_string)
                    .collect();
                args.iter().any(|a| a == "for-each-ref").then_some(args)
            })
            .collect()
    }

    /// Moves branch `b` to the commit `n` (1-based).
    fn move_branch(&self, b: usize, n: usize) {
        git(
            &self.root,
            [
                "update-ref",
                &format!("refs/heads/b{b:03}"),
                &self.commits[n - 1],
            ],
        );
    }
}

/// The names a batch run asked for, after `--`.
fn asked(run: &[String]) -> Vec<&str> {
    let end = run.iter().position(|a| a == "--").expect("a batch run");
    run[end + 1..].iter().map(String::as_str).collect()
}

fn is_batch(run: &[String]) -> bool {
    run.iter().any(|a| a == "--")
}

fn counts(ahead: u32, behind: u32) -> Option<UpstreamState> {
    Some(UpstreamState::Counts(AheadBehind { ahead, behind }))
}

fn auto() -> TrackingPolicy {
    TrackingPolicy::Auto {
        budget: Duration::from_secs(60),
    }
}

/// Runs one step and returns its result and every state it reported before.
fn step(
    repo: &Repository,
    checked_out: Option<&str>,
    policy: TrackingPolicy,
    session: &TrackingSession,
) -> (gitmedussa_core::Result<Option<Tracking>>, Vec<Tracking>) {
    let seen = Mutex::new(Vec::new());
    let result = compute_tracking_in(
        repo,
        checked_out,
        policy,
        session,
        &TrackingStop::new(),
        &|t: Tracking| seen.lock().unwrap().push(t),
    );
    (result, seen.into_inner().unwrap())
}

#[test]
fn the_batches_give_the_same_counts_as_one_full_count() {
    let f = fixture(80, 4);
    let repo = f.open(&[]);
    let full = compute_tracking(&repo, None, TrackingPolicy::All, &TrackingStop::new())
        .unwrap()
        .unwrap();
    let (batched, _) = step(&repo, Some("b007"), auto(), &TrackingSession::new());
    let batched = batched.unwrap().unwrap();
    assert!(batched.is_complete());
    assert_eq!(batched.mode(), TrackingMode::All);
    assert_eq!(batched.len(), 80);
    for b in 0..80 {
        let name = format!("b{b:03}");
        assert_eq!(batched.state(&name), full.state(&name), "{name}");
    }
    // Branch 1 sits at commit 21, its upstream at commit 11.
    assert_eq!(batched.state("b001"), counts(10, 0));
    assert_eq!(batched.state("b000"), counts(0, 0));
}

#[test]
fn a_refresh_counts_only_what_moved_and_nothing_when_nothing_moved() {
    // 100 branches, a quarter of them equal to their upstream: 75 to count.
    let f = fixture(100, 4);
    let repo = f.open(&[]);
    let session = TrackingSession::new();
    let _ = f.runs();
    let (first, _) = step(&repo, Some("b001"), auto(), &session);
    assert!(first.unwrap().unwrap().is_complete());
    let runs = f.runs();
    let batches = 75usize.div_ceil(BATCH_BRANCHES);
    assert_eq!(runs.len(), 1 + batches, "the listing and {batches} batches");
    assert_eq!(runs.iter().filter(|r| is_batch(r)).count(), batches);
    // Branches at the same two tips share one pair.
    let pairs: std::collections::HashSet<(usize, usize)> = (0..100)
        .filter(|b| b % 4 != 0)
        .map(|b| (b % 7, b % 5))
        .collect();
    assert_eq!(session.cached_pairs(), pairs.len());

    // Nothing moved: the listing alone.
    let (again, _) = step(&repo, Some("b001"), auto(), &session);
    let again = again.unwrap().unwrap();
    assert_eq!(
        f.runs().len(),
        1,
        "a refresh with nothing moved runs the listing only"
    );
    assert_eq!(again.state("b001"), counts(10, 0));
    assert!(again.is_complete());

    // Five branches moved: one batch of five.
    for b in [1, 2, 3, 5, 6] {
        f.move_branch(b, 30);
    }
    let (moved, _) = step(&repo, Some("b001"), auto(), &session);
    let moved = moved.unwrap().unwrap();
    let runs = f.runs();
    assert_eq!(runs.len(), 2, "the listing and one batch");
    let names = asked(&runs[1]);
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("refs/heads/"))
            .count(),
        5
    );
    assert_eq!(moved.state("b001"), counts(19, 0));
    assert_eq!(
        moved.state("b009"),
        counts(8, 0),
        "unchanged, from the cache"
    );
}

#[test]
fn the_first_batch_holds_the_checked_out_branch_then_the_branches_shown() {
    let f = fixture(60, 1000);
    let repo = f.open(&[]);
    let session = TrackingSession::new();
    let focus: Vec<String> = ["b030", "b031", "b032"].map(String::from).to_vec();
    session.set_focus(focus);
    let _ = f.runs();
    let (result, _) = step(&repo, Some("b045"), auto(), &session);
    assert!(result.unwrap().unwrap().is_complete());
    let runs = f.runs();
    let first = runs
        .iter()
        .find(|r| is_batch(r) && r.iter().any(|a| a == "refs/heads/b045"))
        .expect("a batch with the checked-out branch");
    let branches: Vec<&str> = asked(first)
        .into_iter()
        .filter(|n| n.starts_with("refs/heads/"))
        .collect();
    assert_eq!(branches.len(), BATCH_BRANCHES);
    assert_eq!(
        branches[..6],
        [
            "refs/heads/b045",
            "refs/heads/b030",
            "refs/heads/b031",
            "refs/heads/b032",
            "refs/heads/b001",
            "refs/heads/b002",
        ]
    );
    // Each branch is followed by the ref it tracks, so the run shows both tips.
    assert_eq!(
        asked(first)[..2],
        ["refs/heads/b045", "refs/remotes/origin/b045"]
    );
}

#[test]
fn the_counts_arrive_batch_by_batch_and_only_the_last_result_is_complete() {
    let f = fixture(60, 1000);
    let repo = f.open(&[]);
    let (result, seen) = step(&repo, None, auto(), &TrackingSession::new());
    let result = result.unwrap().unwrap();
    // 59 to count (b000 is equal): the listing's states, then one report per batch.
    let batches = 59usize.div_ceil(BATCH_BRANCHES);
    assert_eq!(seen.len(), 1 + batches);
    let counted = |t: &Tracking| {
        (0..60)
            .filter(|b| matches!(t.state(&format!("b{b:03}")), Some(UpstreamState::Counts(_))))
            .count()
    };
    assert_eq!(
        counted(&seen[0]),
        1,
        "only the equal branch before any batch"
    );
    for pair in seen.windows(2) {
        assert!(
            counted(&pair[1]) > counted(&pair[0]),
            "each batch adds counts"
        );
    }
    assert!(seen.iter().all(|t| !t.is_complete()));
    assert!(result.is_complete());
    assert_eq!(counted(&result), 60);
}

#[test]
fn a_failed_batch_leaves_its_branches_not_counted_and_the_others_shown() {
    let f = fixture(60, 1000);
    let repo = f.open(&["fail-batch-with refs/heads/b055"]);
    let (result, seen) = step(&repo, None, auto(), &TrackingSession::new());
    assert!(result.is_err(), "the step reports the failure at its end");
    let last = seen.last().expect("reports before the end");
    assert!(!last.is_complete());
    // b001 .. b025 are the first batch, b026 .. b050 the second, b051 .. b059 the third.
    assert_eq!(last.state("b010"), counts(13, 0));
    assert_eq!(last.state("b040"), counts(15, 0));
    assert_eq!(last.state("b055"), Some(UpstreamState::NotCounted));
    assert_eq!(last.state("b052"), Some(UpstreamState::NotCounted));
}

#[test]
fn a_stopped_step_kills_its_batches_and_reports_nothing_more() {
    let f = fixture(60, 1000);
    let repo = f.open(&["slow-batches 120000"]);
    let (tx, rx) = mpsc::channel();
    let handle = start_tracking(repo, None, auto(), TrackingSession::new(), move |result| {
        tx.send(result.is_ok()).ok();
    })
    .unwrap();
    // The listing's states arrive, then the batches sleep.
    assert_eq!(rx.recv_timeout(Duration::from_secs(30)), Ok(true));
    wait_for_batches(&f, BATCH_PROCESSES.min(3));
    let stopped = Instant::now();
    handle.cancel();
    handle.join();
    assert!(
        stopped.elapsed() < Duration::from_secs(30),
        "the batches were not killed"
    );
    assert_eq!(rx.try_iter().count(), 0, "nothing after the stop");
}

/// Waits until `n` batch runs have been recorded.
fn wait_for_batches(f: &Fixture, n: usize) {
    let file = f.proxy.join("record.txt");
    let start = Instant::now();
    loop {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let batches = text
            .split("--run--\n")
            .filter(|run| run.split("--env--").next().unwrap_or("").contains("\n--\n"))
            .count();
        if batches >= n {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{batches} batches started"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn past_the_budget_the_batches_stop_and_only_the_checked_out_branch_is_counted() {
    let f = fixture(60, 4);
    let repo = f.open(&["slow-batches 120000"]);
    let budget = Duration::from_millis(300);
    let started = Instant::now();
    let (result, _) = step(
        &repo,
        Some("b001"),
        TrackingPolicy::Auto { budget },
        &TrackingSession::new(),
    );
    let took = started.elapsed();
    let t = result.unwrap().unwrap();
    assert!(took >= budget);
    assert!(
        took < Duration::from_secs(60),
        "the slow batches were not killed: {took:?}"
    );
    assert!(t.is_complete());
    assert_eq!(t.mode(), TrackingMode::CheckedOutOnly);
    assert_eq!(t.state("b001"), counts(10, 0));
    assert_eq!(t.state("b002"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("b004"), counts(0, 0), "equal tips need no count");
}

/// A step that hit the budget keeps the counts its finished batches brought: the next step
/// counts only what is left and can end with every count, and the one after runs the listing
/// alone.
#[test]
fn after_the_budget_the_next_step_counts_only_what_is_left_and_can_finish() {
    // 30 branches: a first batch of 25 (b001 and b000 to b024) and a second of 5. The tip pairs
    // repeat every 35 branches, so no pair of the first batch is also in the second.
    let f = fixture(30, 1000);
    let session = TrackingSession::new();
    // The first batch does not end in time; the second does. The budget must be long enough for
    // the second on a busy machine (1.5 s was not sure to be), and the step lasts as long as it.
    let repo = f.open(&["slow-batch-with refs/heads/b010 120000"]);
    let budget = Duration::from_secs(6);
    let (result, _) = step(
        &repo,
        Some("b001"),
        TrackingPolicy::Auto { budget },
        &session,
    );
    let t = result.unwrap().unwrap();
    assert_eq!(t.mode(), TrackingMode::CheckedOutOnly, "the budget was hit");
    assert_eq!(
        t.state("b001"),
        counts(10, 0),
        "the safety net counted it alone"
    );
    assert_eq!(t.state("b010"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("b027"), counts(14, 0));
    let first = f.runs();
    let cut: Vec<&str> = first
        .iter()
        .filter(|run| is_batch(run) && asked(run).contains(&"refs/heads/b010"))
        .flat_map(|run| asked(run))
        .filter(|name| name.starts_with("refs/heads/"))
        .collect();
    assert!(!cut.is_empty());
    let kept = session.cached_pairs();
    assert!(kept > 0, "the finished batches were kept");

    // The next refresh: the batched count again, for the cut batch's branches only.
    let repo = f.open(&[]);
    let (result, _) = step(&repo, Some("b001"), auto(), &session);
    let t = result.unwrap().unwrap();
    assert_eq!(t.mode(), TrackingMode::All, "every count is in");
    assert_eq!(t.state("b010"), counts(13, 0));
    let second = f.runs();
    let batches: Vec<_> = second.iter().filter(|run| is_batch(run)).collect();
    assert_eq!(second.len(), 2, "the listing and one batch");
    assert_eq!(batches.len(), 1);
    let asked_again: Vec<&str> = batches
        .iter()
        .flat_map(|run| asked(run))
        .filter(|name| name.starts_with("refs/heads/"))
        .collect();
    for name in &asked_again {
        assert!(cut.contains(name), "{name} was counted before");
    }
    // b000's tips are equal: no pair to keep.
    assert_eq!(session.cached_pairs(), 29);
    assert!(kept < 29);

    // Nothing left: the listing alone.
    let (result, _) = step(&repo, Some("b001"), auto(), &session);
    assert_eq!(result.unwrap().unwrap().mode(), TrackingMode::All);
    assert_eq!(f.runs().len(), 1);
}

#[test]
fn no_more_than_four_counting_processes_are_alive_even_across_a_refresh() {
    let f = fixture(220, 1000);
    let repo = f.open(&["slow-batches 400"]);
    let session = TrackingSession::new();
    let (tx, rx) = mpsc::channel::<Option<bool>>();
    let first = {
        let tx = tx.clone();
        start_tracking(repo.clone(), None, auto(), session.clone(), move |r| {
            tx.send(r.ok().map(|t| t.is_complete())).ok();
        })
        .unwrap()
    };
    wait_for_batches(&f, BATCH_PROCESSES);
    // A refresh: the first step is dropped without waiting, the next starts at once.
    drop(first);
    let _ = rx.try_iter().count();
    let (done_tx, done_rx) = mpsc::channel();
    let _second = start_tracking(repo, None, auto(), session.clone(), move |r| {
        if let Ok(t) = r
            && t.is_complete()
        {
            done_tx.send(t).ok();
        }
    })
    .unwrap();
    let t = done_rx
        .recv_timeout(Duration::from_secs(60))
        .expect("the second step ends");
    assert_eq!(t.state("b219"), counts(8, 0));
    let most = session.most_processes();
    assert!(most <= BATCH_PROCESSES, "{most} processes at once");
    assert!(most >= 2, "the batches ran side by side: {most}");
}

#[test]
fn a_repository_without_upstreams_costs_the_listing_only() {
    let dir = TempDir::new("no-upstream");
    let root = make_repo(&dir.path().join("repo"), 2);
    git(&root, ["branch", "other"]);
    let fake = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nrecord\n", system_git().display()),
    );
    let repo = Git::start(Some(&fake)).unwrap().open(&root).unwrap();
    let _ = std::fs::remove_file(dir.path().join("proxy/record.txt"));
    let (result, seen) = step(&repo, Some("main"), auto(), &TrackingSession::new());
    let t = result.unwrap().unwrap();
    assert!(t.is_empty() && t.is_complete());
    assert!(seen.is_empty(), "nothing to report before the end");
    let text = std::fs::read_to_string(dir.path().join("proxy/record.txt")).unwrap();
    assert_eq!(text.matches("for-each-ref").count(), 1);
}

/// A branch whose name is not UTF-8 (written into `packed-refs`, which any file system takes)
/// is listed, shown not counted, and its name never goes back to Git.
#[test]
fn a_branch_name_that_is_not_utf8_is_never_asked_for() {
    let f = fixture(30, 1000);
    let tip = &f.commits[25];
    let packed = f.root.join(".git/packed-refs");
    let mut refs = std::fs::read(&packed).unwrap_or_default();
    refs.extend_from_slice(format!("{tip} refs/heads/caf").as_bytes());
    refs.extend_from_slice(b"\xe9\n");
    std::fs::write(&packed, refs).unwrap();
    let mut config = std::fs::read(f.root.join(".git/config")).unwrap();
    config
        .extend_from_slice(b"[branch \"caf\xe9\"]\n\tremote = origin\n\tmerge = refs/heads/b001\n");
    std::fs::write(f.root.join(".git/config"), config).unwrap();
    let repo = f.open(&[]);
    let _ = f.runs();
    let (result, _) = step(&repo, None, auto(), &TrackingSession::new());
    let t = result.unwrap().unwrap();
    assert_eq!(t.state("caf\u{fffd}"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("b001"), counts(10, 0));
    for run in f.runs() {
        assert!(
            !run.iter().any(|a| a.contains("caf")),
            "a name changed for showing went back to Git: {run:?}"
        );
    }
}

/// The states of every branch of `t`, for comparing two results.
#[allow(dead_code)]
fn all_states(t: &Tracking, n: usize) -> HashMap<String, Option<UpstreamState>> {
    (0..n)
        .map(|b| {
            let name = format!("b{b:03}");
            let state = t.state(&name);
            (name, state)
        })
        .collect()
}

#[allow(dead_code)]
fn unused(_: &Path) {}
