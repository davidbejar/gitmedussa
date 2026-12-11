//! The file history's cost on a large repository: the time to the first batch and to the end of
//! the earlier history (`--follow`), and of the later commits. Ignored by default; run it in
//! release mode on a quiet machine:
//!
//! ```sh
//! cargo test -p gitmedussa-core --release --test file_log_bench -- --ignored --nocapture
//! ```
//!
//! With no environment it writes the `synthetic-100k` dataset (100,000 commits) into a temporary
//! folder and asks for `notes/n0.txt`, which about one commit in nine changes. With
//! `GITMEDUSSA_FILE_LOG_REPO` (a repository folder) and `GITMEDUSSA_FILE_LOG_PATH` (a path in
//! it) it measures that file in that repository, from `HEAD`. It asserts nothing about time.
mod support;

use std::time::{Duration, Instant};

use gitmedussa_core::{FileLogRequest, FileLogRun, Git, LaterCommitsRequest, ObjectId};
use gitmedussa_testrepo::{generate, Options};
use support::*;

const RUNS: usize = 5;

fn rev(root: &std::path::Path, what: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", what])).unwrap()
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// First batch, end, entries and batches of one run.
fn measure(run: FileLogRun) -> (Duration, Duration, usize, usize) {
    let began = Instant::now();
    let mut first = None;
    let mut batches = 0;
    let count = run
        .collect_with(|_| {
            first.get_or_insert_with(|| began.elapsed());
            batches += 1;
            true
        })
        .expect("the run succeeds");
    (first.unwrap_or_default(), began.elapsed(), count, batches)
}

#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn the_cost_of_a_file_history_on_a_large_repository() {
    let _keep;
    let (root, path) = match std::env::var_os("GITMEDUSSA_FILE_LOG_REPO") {
        Some(root) => {
            let path = std::env::var("GITMEDUSSA_FILE_LOG_PATH").expect("a path in the repository");
            (std::path::PathBuf::from(root), path)
        }
        None => {
            let dir = TempDir::new("file-log-bench");
            let root = dir.path().join("repo");
            let options = Options {
                git: system_git(),
                ..Options::default()
            };
            let began = Instant::now();
            generate(&root, &options).expect("the dataset is written");
            println!("dataset written in {:?}", began.elapsed());
            _keep = dir;
            (root, "notes/n0.txt".to_string())
        }
    };
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    let head = rev(&root, "HEAD");
    let commits = git(&root, ["rev-list", "--count", "HEAD"]);
    println!(
        "repository: {commits} commits, commit-graph {:?}",
        repo.commit_graph()
    );

    let mut firsts = Vec::new();
    let mut ends = Vec::new();
    let mut shape = (0, 0);
    for _ in 0..RUNS {
        let run = FileLogRun::start(
            &repo,
            &FileLogRequest {
                start: head,
                path: path.clone().into_bytes(),
            },
        )
        .unwrap();
        let (first, end, count, batches) = measure(run);
        firsts.push(first);
        ends.push(end);
        shape = (count, batches);
    }
    println!(
        "earlier history of {path}: {} entries in {} batches; first batch {:?}, end {:?} (median of {RUNS})",
        shape.0,
        shape.1,
        median(firsts),
        median(ends)
    );

    // The later commits: from a start 2,000 commits back on the first-parent line.
    let start = rev(&root, "HEAD~2000");
    let mut firsts = Vec::new();
    let mut ends = Vec::new();
    let mut checks = Vec::new();
    for _ in 0..RUNS {
        let began = Instant::now();
        let run = FileLogRun::start_later(
            &repo,
            &LaterCommitsRequest {
                start,
                head,
                path: path.clone().into_bytes(),
            },
        )
        .unwrap()
        .expect("HEAD~2000 is part of HEAD");
        checks.push(began.elapsed());
        let (first, end, count, batches) = measure(run);
        firsts.push(first);
        ends.push(end);
        shape = (count, batches);
    }
    println!(
        "later commits of {path} after HEAD~2000: {} entries in {} batches; ancestor check {:?}, first batch {:?}, end {:?} (median of {RUNS})",
        shape.0,
        shape.1,
        median(checks),
        median(firsts),
        median(ends)
    );
}
