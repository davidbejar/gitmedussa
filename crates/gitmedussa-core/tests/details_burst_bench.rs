//! A burst of commit selections with no gap between them (a key held down in the graph), through
//! the details worker: the time from the last request to its commit reply and to its final list.
//!
//! Ignored by default; run in release mode on a quiet machine:
//!
//! ```sh
//! cargo test --release -p gitmedussa-core --test details_burst_bench -- --ignored --nocapture
//! ```

mod support;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use gitmedussa_core::{DetailsReply, DetailsRequest, DetailsWorker, Git, ObjectId};
use support::*;

const SELECTIONS: usize = 200;
const RUNS: usize = 20;
const WAIT: Duration = Duration::from_secs(60);

/// Waits `d` without sleeping (a sleep is at least about a millisecond).
fn spin(d: Duration) {
    let start = Instant::now();
    while start.elapsed() < d {
        std::hint::spin_loop();
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

#[test]
#[ignore = "a measurement, not a test; see the module documentation"]
fn a_burst_of_selections() {
    let dir = TempDir::new("details-burst");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    // One commit per selection, each changing one file: a fast-import stream makes them at once.
    let mut stream = String::new();
    for i in 0..SELECTIONS + 1 {
        let body = format!("line {i}\n");
        stream.push_str(&format!(
            "commit refs/heads/main\ncommitter T <t@e> {} +0000\ndata 4\nc{:02}\nM 100644 inline f{}.txt\ndata {}\n{body}\n",
            1_700_000_000 + i,
            i % 100,
            i % 7,
            body.len()
        ));
    }
    let mut child = std::process::Command::new(system_git())
        .current_dir(&root)
        .args(["fast-import", "--quiet"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    let list = git(&root, ["rev-list", "--reverse", "main"]);
    let ids: Vec<ObjectId> = list
        .lines()
        .map(|l| ObjectId::from_hex(l).unwrap())
        .collect();
    let requests: Vec<DetailsRequest> = ids
        .windows(2)
        .map(|w| DetailsRequest {
            commit: w[1],
            first_parent: Some(w[0]),
        })
        .collect();
    assert_eq!(requests.len(), SELECTIONS);

    let (tx, rx) = mpsc::channel();
    let open_root = root.clone();
    let worker = DetailsWorker::new(
        move || Git::start(None)?.open(&open_root),
        move |e| tx.send(e).is_ok(),
    );
    // Warm up: the thread, the repository, the reader.
    let g = worker.request(requests[0]);
    while !matches!(rx.recv_timeout(WAIT).unwrap(), e if e.generation == g && matches!(e.reply, DetailsReply::FilesFinal(_)))
    {
    }

    // `BURST_GAP_US`: a busy wait between two requests, in microseconds (default 0).
    let gap = Duration::from_micros(
        std::env::var("BURST_GAP_US")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
    );
    let (mut commit_times, mut final_times) = (Vec::new(), Vec::new());
    for run in 0..RUNS {
        // Each run walks the commits in its own order, so the cache (8 answers) rarely helps.
        let order: Vec<DetailsRequest> = (0..SELECTIONS)
            .map(|i| requests[(i * 7 + run * 13) % SELECTIONS])
            .collect();
        let (rest, tail) = order.split_at(SELECTIONS - 1);
        for request in rest {
            worker.request(*request);
            spin(gap);
        }
        let start = Instant::now();
        let last = worker.request(tail[0]);
        let mut commit = None;
        loop {
            let event = rx.recv_timeout(WAIT).expect("a reply");
            if event.generation != last {
                continue;
            }
            match event.reply {
                DetailsReply::Commit(_) => commit = Some(start.elapsed()),
                DetailsReply::FilesFinal(_) => break,
                _ => {}
            }
        }
        commit_times.push(commit.expect("the commit reply came first"));
        final_times.push(start.elapsed());
        std::thread::sleep(Duration::from_millis(50));
        while rx.try_recv().is_ok() {}
    }
    eprintln!(
        "\n== {SELECTIONS} selections, {} us apart, {RUNS} runs, timed from the last request",
        gap.as_micros()
    );
    eprintln!("commit reply median   {:>8.2} ms", ms(median(commit_times)));
    eprintln!("final list median     {:>8.2} ms", ms(median(final_times)));
}
