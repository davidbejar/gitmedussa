//! The panel's git runs against the real `git`: the remote names and the ahead/behind step, in a
//! small repository whose "remote" branches are made with `update-ref` (nothing is fetched).
mod load_support;
mod support;

use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gitmedussa_core::panel::{
    AheadBehind, TrackingMode, TrackingPolicy, TrackingSession, TrackingStop, UpstreamState,
    compute_tracking, list_remotes, start_tracking,
};
use gitmedussa_core::{Git, Repository};
use support::*;

fn commit(dir: &Path, name: &str) -> String {
    git(dir, ["commit", "-q", "--allow-empty", "-m", name]);
    git(dir, ["rev-parse", "HEAD"])
}

/// Gives `branch` an upstream `origin/<branch>`, and makes that remote branch point at `at`
/// unless `at` is `None` (a gone upstream).
fn track(dir: &Path, branch: &str, at: Option<&str>) {
    git(
        dir,
        ["config", &format!("branch.{branch}.remote"), "origin"],
    );
    git(
        dir,
        [
            "config",
            &format!("branch.{branch}.merge"),
            &format!("refs/heads/{branch}"),
        ],
    );
    if let Some(at) = at {
        git(
            dir,
            ["update-ref", &format!("refs/remotes/origin/{branch}"), at],
        );
    }
}

/// `main` (checked out) at c3 with origin/main at c1; `dev` at c3 with origin/dev on a side
/// commit; `sync` in sync; `old` with a gone upstream; `feature/nested` two ahead; `local-only`.
fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new("tracking");
    let root = dir.path().join("repo");
    make_repo(&root, 0);
    git(
        &root,
        [
            "config",
            "remote.origin.url",
            "https://example.invalid/x.git",
        ],
    );
    git(
        &root,
        [
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    );
    git(
        &root,
        [
            "config",
            "remote.my/fork.url",
            "https://example.invalid/f.git",
        ],
    );
    let c1 = commit(&root, "c1");
    let c2 = commit(&root, "c2");
    let c3 = commit(&root, "c3");
    git(&root, ["checkout", "-q", "-b", "side", &c1]);
    let side = commit(&root, "side");
    git(&root, ["checkout", "-q", "main"]);
    track(&root, "main", Some(&c1));
    git(&root, ["branch", "dev", &c3]);
    track(&root, "dev", Some(&side));
    git(&root, ["branch", "sync", &c2]);
    track(&root, "sync", Some(&c2));
    git(&root, ["branch", "old", &c2]);
    track(&root, "old", None);
    git(&root, ["branch", "feature/nested", &c3]);
    track(&root, "feature/nested", Some(&c1));
    git(&root, ["branch", "local-only", &c1]);
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    (dir, repo)
}

fn counts(ahead: u32, behind: u32) -> Option<UpstreamState> {
    Some(UpstreamState::Counts(AheadBehind { ahead, behind }))
}

#[test]
fn every_branch_with_an_upstream_gets_counts_in_the_all_path() {
    let (_dir, repo) = fixture();
    let t = compute_tracking(
        &repo,
        Some("main"),
        TrackingPolicy::All,
        &TrackingStop::new(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(t.mode(), TrackingMode::All);
    assert_eq!(t.state("main"), counts(2, 0));
    assert_eq!(t.state("dev"), counts(2, 1));
    assert_eq!(t.state("sync"), counts(0, 0));
    assert_eq!(t.state("feature/nested"), counts(2, 0));
    assert_eq!(t.state("old"), Some(UpstreamState::Gone));
    assert_eq!(t.state("local-only"), None);
    assert_eq!(t.state("side"), None);
    assert_eq!(t.len(), 5);
    assert!(t.elapsed() > Duration::ZERO);
}

#[test]
fn only_the_checked_out_branch_gets_counts_in_the_cheap_path() {
    let (_dir, repo) = fixture();
    let policy = TrackingPolicy::CheckedOutOnly;
    let t = compute_tracking(&repo, Some("main"), policy, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.mode(), TrackingMode::CheckedOutOnly);
    assert_eq!(t.state("main"), counts(2, 0));
    assert_eq!(t.state("dev"), Some(UpstreamState::NotCounted));
    // In sync: the listing shows equal tips, so no count is needed.
    assert_eq!(t.state("sync"), counts(0, 0));
    assert_eq!(t.state("feature/nested"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("old"), Some(UpstreamState::Gone));
    assert_eq!(t.state("local-only"), None);
    assert_eq!(t.len(), 5);
    // A checked-out branch inside a folder, and a detached HEAD.
    let t = compute_tracking(&repo, Some("feature/nested"), policy, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.state("feature/nested"), counts(2, 0));
    assert_eq!(t.state("main"), Some(UpstreamState::NotCounted));
    let t = compute_tracking(&repo, None, policy, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.state("main"), Some(UpstreamState::NotCounted));
    // A checked-out branch with no upstream, or whose upstream is gone, costs no counting run.
    let t = compute_tracking(&repo, Some("old"), policy, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.state("old"), Some(UpstreamState::Gone));
    let t = compute_tracking(&repo, Some("local-only"), policy, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.state("local-only"), None);
}

#[test]
fn the_auto_policy_counts_everything_within_the_budget_and_falls_back_beyond_it() {
    let (_dir, repo) = fixture();
    let generous = TrackingPolicy::Auto {
        budget: Duration::from_secs(60),
    };
    let t = compute_tracking(&repo, Some("main"), generous, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.mode(), TrackingMode::All);
    assert_eq!(t.state("dev"), counts(2, 1));
    let none = TrackingPolicy::Auto {
        budget: Duration::ZERO,
    };
    let t = compute_tracking(&repo, Some("main"), none, &TrackingStop::new())
        .unwrap()
        .unwrap();
    assert_eq!(t.mode(), TrackingMode::CheckedOutOnly);
    assert_eq!(t.state("main"), counts(2, 0));
    assert_eq!(t.state("dev"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("old"), Some(UpstreamState::Gone));
}

#[test]
fn a_stopped_step_produces_no_result() {
    let (_dir, repo) = fixture();
    let stop = TrackingStop::new();
    assert!(!stop.is_stopped());
    stop.stop();
    assert!(stop.is_stopped());
    for policy in [TrackingPolicy::All, TrackingPolicy::CheckedOutOnly] {
        assert!(
            compute_tracking(&repo, Some("main"), policy, &stop)
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn the_step_runs_in_the_background_and_calls_the_sink_once() {
    let (_dir, repo) = fixture();
    let (tx, rx) = mpsc::channel();
    let handle = start_tracking(
        repo,
        Some("main".into()),
        TrackingPolicy::All,
        TrackingSession::new(),
        move |result| {
            tx.send(result).unwrap();
        },
    )
    .unwrap();
    let t = rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
    assert_eq!(t.state("dev"), counts(2, 1));
    handle.join();
    assert!(rx.try_recv().is_err(), "the sink is called once");
}

#[test]
fn a_failing_run_is_the_sinks_error_and_not_a_panic() {
    let (dir, repo) = fixture();
    std::fs::remove_dir_all(dir.path().join("repo")).unwrap();
    let result = compute_tracking(
        &repo,
        Some("main"),
        TrackingPolicy::All,
        &TrackingStop::new(),
    );
    assert!(result.is_err());
    let (tx, rx) = mpsc::channel();
    let handle = start_tracking(
        repo,
        None,
        TrackingPolicy::CheckedOutOnly,
        TrackingSession::new(),
        move |r| {
            tx.send(r).unwrap();
        },
    )
    .unwrap();
    assert!(rx.recv_timeout(Duration::from_secs(30)).unwrap().is_err());
    handle.join();
}

#[test]
fn the_configured_remotes_are_listed_including_a_name_with_a_slash() {
    let (_dir, repo) = fixture();
    let mut names = list_remotes(&repo).unwrap();
    names.sort();
    assert_eq!(names, ["my/fork", "origin"]);
}

#[test]
fn a_repository_without_remotes_lists_none() {
    let dir = TempDir::new("noremote");
    let root = make_repo(&dir.path().join("repo"), 1);
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    assert!(list_remotes(&repo).unwrap().is_empty());
}

/// The whole chain on a real repository: the loader's refs, the configured remotes, the model.
#[test]
fn the_model_built_from_the_loaded_refs_and_the_real_remotes_splits_and_counts() {
    use gitmedussa_core::LoadOptions;
    use gitmedussa_core::panel::{PanelModel, Section};

    let (_dir, repo) = fixture();
    let root = repo.work_tree().unwrap().to_path_buf();
    let head = git(&root, ["rev-parse", "HEAD"]);
    git(&root, ["update-ref", "refs/remotes/my/fork/dev", &head]);
    git(
        &root,
        ["update-ref", "refs/remotes/my/fork/feature/x", &head],
    );
    git(&root, ["update-ref", "refs/remotes/origin/HEAD", &head]);
    git(&root, ["tag", "v1.0.0"]);
    git(&root, ["tag", "-a", "-m", "release", "v1.10.0"]);
    git(&root, ["tag", "v1.9.0"]);
    let loaded = load_support::load(&root, LoadOptions::default());
    let refs = loaded
        .refs()
        .into_iter()
        .next()
        .expect("refs were sent")
        .clone();
    let remotes = list_remotes(&repo).unwrap();
    let model = PanelModel::build(&refs, &remotes);
    let groups: Vec<_> = model
        .remotes
        .iter()
        .map(|g| (g.name.as_str(), g.tree.branch_count()))
        .collect();
    // origin has main, dev, sync, feature/nested (the gone `old` has no remote ref).
    // Its HEAD pointer is hidden.
    assert_eq!(groups, [("my/fork", 2), ("origin", 4)]);
    assert_eq!(model.count(Section::Remote), 6);
    // main, dev, sync, old, feature/nested, local-only, side.
    assert_eq!(model.count(Section::Local), 7);
    let tags: Vec<_> = model.tags.iter().map(|e| e.full_name.as_str()).collect();
    assert_eq!(tags, ["v1.10.0", "v1.9.0", "v1.0.0"]);
    // The annotated tag is peeled to the commit.
    assert_eq!(model.tags[0].target.to_hex().as_str(), head);
    assert!(model.detached.is_none());
}

/// Batches that take two minutes unless they are killed: the fake `git` sleeps before each batch
/// run (the other runs are the real `git`'s). The budget is a small fraction of that, so the
/// outcome does not depend on the speed of the machine: the budget always expires while the
/// batches sleep, and only a kill brings the call back in far less than the sleep. The
/// checked-out branch is then counted alone, as before the batches.
#[test]
fn the_budget_kills_slow_batches_and_the_fallback_comes_back_early() {
    const SLEEP: Duration = Duration::from_secs(120);
    let (dir, repo) = fixture();
    let root = repo.work_tree().unwrap().to_path_buf();
    let fake = install_fake_git(
        &dir.path().join("proxy"),
        &format!(
            "proxy\n{}\nslow-batches {}\n",
            system_git().display(),
            SLEEP.as_millis()
        ),
    );
    warm_up(&fake);
    let repo = Git::start(Some(&fake)).unwrap().open(&root).unwrap();
    let budget = Duration::from_millis(300);
    let auto = TrackingPolicy::Auto { budget };
    let started = Instant::now();
    let t = compute_tracking(&repo, Some("main"), auto, &TrackingStop::new())
        .unwrap()
        .unwrap();
    let took = started.elapsed();
    assert_eq!(t.mode(), TrackingMode::CheckedOutOnly);
    assert_eq!(t.state("main"), counts(2, 0));
    assert_eq!(t.state("dev"), Some(UpstreamState::NotCounted));
    assert_eq!(t.state("old"), Some(UpstreamState::Gone));
    // In sync: equal tips need no count.
    assert_eq!(t.state("sync"), counts(0, 0));
    assert!(
        took >= budget,
        "the run was given up before the budget: {took:?} < {budget:?}"
    );
    // Half the sleep: a count that was not killed would take all of it.
    assert!(
        took < SLEEP / 2,
        "the fallback came back after {took:?}: the slow batches were not killed"
    );
}

/// A stop while the full count runs ends it at once and calls nothing. The count is a fake `git`
/// that sleeps two minutes unless it is killed, as in the budget test above, so the outcome does
/// not depend on the speed of the machine or on a time measured before: the stop comes when the
/// fake says its count has started (a file it writes), and only a kill brings the join back in
/// far less than the sleep. (The test timed a real count of a long history first, and stopped
/// after a fifth of that time; a slow measurement or a stalled thread made both its checks
/// wrong.)
#[test]
fn a_step_stopped_while_the_count_runs_stops_git_at_once_and_never_calls_the_sink() {
    const SLEEP: Duration = Duration::from_secs(120);
    let (dir, repo) = fixture();
    let root = repo.work_tree().unwrap().to_path_buf();
    let proxy = dir.path().join("proxy");
    let fake = install_fake_git(
        &proxy,
        &format!(
            "proxy\n{}\nslow-counting {}\n",
            system_git().display(),
            SLEEP.as_millis()
        ),
    );
    warm_up(&fake);
    let repo = Git::start(Some(&fake)).unwrap().open(&root).unwrap();
    let (tx, rx) = mpsc::channel();
    let handle = start_tracking(
        repo,
        Some("main".into()),
        TrackingPolicy::All,
        TrackingSession::new(),
        move |result| {
            tx.send(result).unwrap();
        },
    )
    .unwrap();
    // The count run is going on: from here only a kill ends it before the sleep does.
    let end = Instant::now() + Duration::from_secs(60);
    while !proxy.join("counting-started").exists() {
        assert!(Instant::now() < end, "the count run never started");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!handle.is_finished(), "the count ended while it sleeps");
    let stopped = Instant::now();
    handle.cancel();
    handle.join();
    let joined_in = stopped.elapsed();
    // A kill takes milliseconds. The bound is far above that, for a loaded machine, and far
    // below the sleep (the fake also ends by itself after 45 s, so a bound near that would let
    // a count that was never killed pass).
    assert!(
        joined_in < Duration::from_secs(10),
        "joined {joined_in:?} after the stop, the count sleeps {SLEEP:?}: git was not killed"
    );
    // The count process itself is gone, not left running after the join.
    #[cfg(unix)]
    {
        let pid = std::fs::read_to_string(proxy.join("counting-pid")).unwrap();
        let alive = std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(
            !alive,
            "the count process {pid} is still running after the join"
        );
    }
    assert_eq!(rx.try_iter().count(), 0, "the sink must not be called");
}
