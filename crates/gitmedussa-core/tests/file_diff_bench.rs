//! Measurements of the file-diff loading path through the details worker: time from request to
//! reply, resident memory, and the latency of commit details while a large read is in flight.
//!
//! Ignored by default; run in release mode on a quiet machine:
//!
//! ```sh
//! cargo test --release -p gitmedussa-core --test file_diff_bench -- --ignored --nocapture
//! ```
//!
//! Resident memory is read with `ps` (macOS and Linux); elsewhere it prints `n/a`.

mod support;

use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use gitmedussa_core::{
    ChangeStatus, DetailsEvent, DetailsReply, DetailsRequest, DetailsWorker, DiffOutcome,
    FileEvent, FileReply, FileRequest, Generation, Git, LineCounts, ObjectId,
};
use support::*;

const WAIT: Duration = Duration::from_secs(120);
const RUNS: usize = 7;

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

/// Resident memory in KiB of a process, from `ps`.
fn rss_kib(pid: u32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}

/// The `git` processes started by this process (direct children), with their resident memory.
fn child_git_kib() -> Vec<(u32, u64)> {
    let Ok(out) = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,rss=,comm="])
        .output()
    else {
        return Vec::new();
    };
    let me = std::process::id();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let pid: u32 = f.next()?.parse().ok()?;
            let ppid: u32 = f.next()?.parse().ok()?;
            let rss: u64 = f.next()?.parse().ok()?;
            let comm = f.collect::<Vec<_>>().join(" ");
            (ppid == me && comm.contains("git")).then_some((pid, rss))
        })
        .collect()
}

/// The physical footprint of this process from macOS `footprint` (what Activity Monitor shows;
/// unlike `ps` resident memory it does not count pages the allocator freed), else `n/a`.
fn footprint_text() -> String {
    let Ok(out) = Command::new("footprint")
        .args(["-p", &std::process::id().to_string()])
        .output()
    else {
        return "n/a".into();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(rest) = text.split("Footprint:").nth(1) else {
        return "n/a".into();
    };
    let mut words = rest.split_whitespace();
    match (words.next(), words.next()) {
        (Some(n), Some(unit)) => format!("{n} {unit}"),
        _ => "n/a".into(),
    }
}

/// Asks the macOS allocator to return the free pages it keeps for reuse, so that a figure taken
/// after it shows what is still allocated rather than what the allocator kept.
#[cfg(target_os = "macos")]
fn relieve_allocator() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // SAFETY: a null zone means all zones; a goal of 0 means as much as possible.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

#[cfg(not(target_os = "macos"))]
fn relieve_allocator() {}

fn rss_text() -> String {
    let rss = match rss_kib(std::process::id()) {
        Some(k) => format!("{:.1} MiB", k as f64 / 1024.0),
        None => "n/a".into(),
    };
    format!("resident {rss:>10}, footprint {:>8}", footprint_text())
}

fn text_lines(n: u32, tag: &str) -> Vec<u8> {
    (0..n)
        .map(|i| {
            if i % 40 == 20 {
                format!("    {tag} value_{i} = compute({i}); // changed\n")
            } else {
                format!("    let value_{i} = compute({i});\n")
            }
        })
        .collect::<String>()
        .into_bytes()
}

/// Writes `bytes` pseudo-random bytes to `path`, 64 KiB at a time (so the fixture does not raise
/// the memory figures).
fn write_binary(path: &Path, bytes: usize, seed: u64) {
    use std::io::Write;
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut x = seed;
    let mut chunk = vec![0u8; 64 * 1024];
    let mut left = bytes;
    while left > 0 {
        let n = left.min(chunk.len());
        for byte in &mut chunk[..n] {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *byte = x as u8;
        }
        file.write_all(&chunk[..n]).unwrap();
        left -= n;
    }
}

struct Fixture {
    _dir: TempDir,
    root: std::path::PathBuf,
    c1: ObjectId,
    c2: ObjectId,
    /// Commits with their first parents, each to be asked for once.
    fresh: Vec<(ObjectId, ObjectId)>,
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

fn fixture() -> Fixture {
    let dir = TempDir::new("file-diff-bench");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let files: [(&str, u32); 3] = [
        ("small.rs", 150),
        ("limit.rs", 10_000),
        ("huge.rs", 100_000),
    ];
    for (name, n) in files {
        std::fs::write(root.join(name), text_lines(n, "old")).unwrap();
    }
    write_binary(&root.join("blob.bin"), 50 * 1024 * 1024, 1);
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    let c1 = rev(&root, "HEAD");
    for (name, n) in files {
        std::fs::write(root.join(name), text_lines(n, "new")).unwrap();
    }
    write_binary(&root.join("blob.bin"), 50 * 1024 * 1024, 2);
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "two"]);
    let c2 = rev(&root, "HEAD");
    // Commits never asked for before, so the details cache cannot answer them.
    let mut fresh = Vec::new();
    let mut parent = c2;
    for i in 0..2 * RUNS {
        std::fs::write(root.join("small.rs"), text_lines(150 + i as u32, "more")).unwrap();
        git(&root, ["commit", "-q", "-a", "-m", &format!("more {i}")]);
        let commit = rev(&root, "HEAD");
        fresh.push((commit, parent));
        parent = commit;
    }
    Fixture {
        _dir: dir,
        root,
        c1,
        c2,
        fresh,
    }
}

impl Fixture {
    fn request(&self, path: &str, counts: LineCounts, force: bool) -> FileRequest {
        let blob = |c: ObjectId| rev(&self.root, &format!("{}:{path}", c.to_hex()));
        FileRequest {
            commit: self.c2,
            path: path.as_bytes().into(),
            status: ChangeStatus::Modified,
            old_blob: Some(blob(self.c1)),
            new_blob: Some(blob(self.c2)),
            old_mode: 0o100644,
            new_mode: 0o100644,
            counts,
            ignore_whitespace: false,
            force,
        }
    }
}

struct Bench {
    worker: DetailsWorker,
    details: Receiver<DetailsEvent>,
    files: Receiver<FileEvent>,
}

impl Bench {
    fn file_reply(&self, generation: Generation) -> FileReply {
        loop {
            let event = self.files.recv_timeout(WAIT).expect("a file reply");
            if event.generation == generation {
                return event.reply;
            }
        }
    }

    fn details_commit(&self, generation: Generation) {
        loop {
            let event = self.details.recv_timeout(WAIT).expect("a details reply");
            if event.generation == generation {
                assert!(matches!(event.reply, DetailsReply::Commit(Ok(_))));
                return;
            }
        }
    }

    fn details_done(&self, generation: Generation) {
        loop {
            let event = self.details.recv_timeout(WAIT).expect("a details reply");
            if event.generation == generation && matches!(event.reply, DetailsReply::FilesFinal(_))
            {
                return;
            }
        }
    }

    /// Times request to reply, `RUNS` times; the median and the last outcome's kind.
    fn time(&self, request: &FileRequest) -> (Duration, &'static str) {
        let mut times = Vec::new();
        let mut kind = "";
        for _ in 0..RUNS {
            let start = Instant::now();
            let generation = self.worker.request_file(request.clone());
            let reply = self.file_reply(generation);
            times.push(start.elapsed());
            kind = match reply {
                FileReply::Diff(DiffOutcome::Text(_)) => "text",
                FileReply::Diff(DiffOutcome::Binary { .. }) => "binary",
                FileReply::Diff(DiffOutcome::TooLarge { .. }) => "too large",
                FileReply::Diff(other) => panic!("unexpected {other:?}"),
                FileReply::Md5 { .. } => panic!("an md5"),
            };
        }
        (median(times), kind)
    }
}

#[test]
#[ignore = "a measurement, not a test; see the module documentation"]
fn file_diff_loading_figures() {
    eprintln!("\nresident at start              {}", rss_text());
    let f = fixture();
    eprintln!("resident after the fixture     {}", rss_text());
    let (tx, details) = mpsc::channel();
    let (ftx, files) = mpsc::channel();
    let root = f.root.clone();
    let worker = DetailsWorker::with_file_sink(
        move || Git::start(None)?.open(&root),
        move |e| tx.send(e).is_ok(),
        move |e| ftx.send(e).is_ok(),
    );
    let b = Bench {
        worker,
        details,
        files,
    };
    let commit = DetailsRequest {
        commit: f.c2,
        first_parent: Some(f.c1),
    };
    // Warm: the details thread, its reader and the repository.
    let g = b.worker.request(commit);
    b.details_done(g);
    let git_before = child_git_kib();
    let rss_before = rss_text();

    eprintln!("\n== request to reply (median of {RUNS}, release build)");
    eprintln!("{:<44} {:>10} {:>10}", "file", "ms", "outcome");
    let cases = [
        (
            "small (150 lines a side)",
            f.request("small.rs", LineCounts::Pending, false),
        ),
        (
            "at the limit (10,000 + 10,000 lines)",
            f.request("limit.rs", LineCounts::Pending, false),
        ),
        (
            "forced (100,000 + 100,000 lines)",
            f.request("huge.rs", LineCounts::Pending, true),
        ),
        (
            "50 MB binary, final count (sizes only)",
            f.request("blob.bin", LineCounts::Binary, false),
        ),
    ];
    for (name, request) in &cases {
        let (t, kind) = b.time(request);
        eprintln!("{name:<44} {:>10.2} {kind:>10}", ms(t));
    }
    let git_open = child_git_kib();

    // The cost of closing the file reader on release: the first file after a release starts the
    // two `cat-file` processes again.
    let mut reopen = Vec::new();
    for _ in 0..RUNS {
        b.worker.release_file();
        std::thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        let g = b.worker.request_file(cases[0].1.clone());
        b.file_reply(g);
        reopen.push(start.elapsed());
    }
    eprintln!(
        "{:<44} {:>10.2}",
        "small, first file after a release",
        ms(median(reopen))
    );

    // The MD5 of the 50 MB blob.
    let bin = f.request("blob.bin", LineCounts::Binary, false);
    let mut md5_times = Vec::new();
    for _ in 0..3 {
        let g = b.worker.request_file(bin.clone());
        b.file_reply(g);
        let start = Instant::now();
        b.worker.request_md5(bin.new_blob.unwrap());
        let FileReply::Md5 { digest, .. } = b.file_reply(g) else {
            panic!("not an md5")
        };
        assert!(digest.unwrap().is_some());
        md5_times.push(start.elapsed());
    }
    eprintln!(
        "{:<44} {:>10.2}",
        "MD5 of the 50 MB blob",
        ms(median(md5_times))
    );

    // Memory with the forced 200,000-line diff held, then after release.
    b.worker.release_file();
    std::thread::sleep(Duration::from_millis(300));
    relieve_allocator();
    let rss_idle = rss_text();
    let g = b.worker.request_file(cases[2].1.clone());
    let held = b.file_reply(g);
    std::thread::sleep(Duration::from_millis(200));
    let rss_held = rss_text();
    drop(held);
    b.worker.release_file();
    std::thread::sleep(Duration::from_millis(500));
    let rss_after = rss_text();
    relieve_allocator();
    let rss_relieved = rss_text();
    let git_after = child_git_kib();
    // The same cycle again: a leak would grow, the allocator keeping freed pages would not.
    let mut cycles = Vec::new();
    for _ in 0..5 {
        let g = b.worker.request_file(cases[2].1.clone());
        drop(b.file_reply(g));
        b.worker.release_file();
        std::thread::sleep(Duration::from_millis(300));
        cycles.push(rss_text());
    }

    eprintln!("\n== memory of this process");
    eprintln!("before any file request        {rss_before}");
    eprintln!("after the timings, released    {rss_idle}");
    eprintln!("with the forced diff held      {rss_held}");
    eprintln!("after drop and release         {rss_after}");
    eprintln!("the same, allocator relieved   {rss_relieved}");
    for (n, cycle) in cycles.iter().enumerate() {
        eprintln!("after open/close cycle {}       {cycle}", n + 1);
    }
    let sum = |v: &[(u32, u64)]| v.iter().map(|(_, k)| k).sum::<u64>() as f64 / 1024.0;
    eprintln!("\n== git child processes (count, resident MiB)");
    eprintln!(
        "details only                   {} {:.1}",
        git_before.len(),
        sum(&git_before)
    );
    eprintln!(
        "with a diff open               {} {:.1}",
        git_open.len(),
        sum(&git_open)
    );
    eprintln!(
        "after release                  {} {:.1}",
        git_after.len(),
        sum(&git_after)
    );

    // Details latency, normal and with a 50 MB MD5 stream in flight, each on a commit not asked
    // for before (no cache).
    let mut fresh = f.fresh.iter().map(|&(commit, parent)| DetailsRequest {
        commit,
        first_parent: Some(parent),
    });
    let mut normal = Vec::new();
    for _ in 0..RUNS {
        let request = fresh.next().unwrap();
        let start = Instant::now();
        let g = b.worker.request(request);
        b.details_commit(g);
        normal.push(start.elapsed());
        b.details_done(g);
    }
    let mut loaded = Vec::new();
    for _ in 0..RUNS {
        let g = b.worker.request_file(bin.clone());
        b.file_reply(g);
        b.worker.request_md5(bin.new_blob.unwrap());
        std::thread::sleep(Duration::from_millis(5)); // the stream is under way
        let request = fresh.next().unwrap();
        let start = Instant::now();
        let d = b.worker.request(request);
        b.details_commit(d);
        loaded.push(start.elapsed());
        b.details_done(d);
        while b.files.try_recv().is_ok() {}
    }
    eprintln!("\n== commit details: request to the commit reply (median of {RUNS})");
    eprintln!("{:<44} {:>10.2}", "no file work", ms(median(normal)));
    eprintln!(
        "{:<44} {:>10.2}",
        "a 50 MB MD5 stream in flight",
        ms(median(loaded))
    );
}
