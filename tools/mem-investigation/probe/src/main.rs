//! Scratch probe of the memory investigation (iteration 3, package A): headless reproductions of
//! the history load and of the large diff, with the memory options under test. macOS only.
//!
//! ```text
//! ALLOC=<system|zone|zone-destroy|arena|mmap> [RELIEF=1] [SETTLE=s] [WAIT=s] \
//!     mem-probe load <repository> [refreshes]
//! ALLOC=... mem-probe diff <scratch folder> [cycles] [lines]
//! ```
//!
//! `load`: one history load that fills a store and a lane layout, as the window does, then
//! `refreshes` loads compared with it (the refresh's `HistoryCheck`), each dropped at the end.
//! `diff`: the large forced diff of `diff-memory.rs` (the details worker, both whole-file
//! layouts), opened and closed `cycles` times. The first `diff` run on a folder makes its
//! repository and stops.
//!
//! Each step prints the physical footprint (`proc_pid_rusage`, the number `footprint` reports as
//! `phys_footprint`, which the gate reads), the live heap counted by the allocator, and what all
//! malloc zones hold (`malloc_zone_statistics`: in use, and allocated from the system).
//! `RELIEF=1` calls `malloc_zone_pressure_relief` on every zone after each job. `SETTLE` (default
//! 3) is the rest before the reading after a job; `WAIT` adds readings while resting at the end.

mod alloc;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc;
use std::time::Duration;

use gitmedussa_core::diff::{AlignedSplitLayout, InlineLayout};
use gitmedussa_core::refresh::{HistoryCheck, Step};
use gitmedussa_core::{
    start_load, ChangeStatus, CommitBatch, CommitRows, CommitStore, CommitTable, DetailsWorker,
    DiffOutcome, FileReply, FileRequest, Git, GraphLayout, LaneLayout, LineCounts, LoadEvent,
    LoadOptions, ObjectId, RunOrigin,
};

#[global_allocator]
static ALLOCATOR: alloc::Probe = alloc::Probe;

extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut c_void) -> i32;
}

/// The physical footprint of this process, in bytes (`ri_phys_footprint` of `rusage_info_v2`).
fn phys_footprint() -> u64 {
    let mut buf = [0u64; 32];
    // SAFETY: flavor 2 is RUSAGE_INFO_V2, smaller than the buffer.
    let rc = unsafe { proc_pid_rusage(std::process::id() as i32, 2, buf.as_mut_ptr().cast()) };
    assert_eq!(rc, 0, "proc_pid_rusage failed");
    // uuid (16 bytes), user, system, idle wakeups, interrupt wakeups, pageins, wired, resident,
    // then phys_footprint.
    buf[9]
}

fn mb(n: impl Into<f64>) -> String {
    format!("{:7.2} MB", n.into() / 1e6)
}

fn step(label: &str) {
    let all = alloc::zone_stats(std::ptr::null_mut());
    println!(
        "{label:<38} footprint {}  live {}  zones: in use {}, from system {}",
        mb(phys_footprint() as f64),
        mb(alloc::LIVE.load(Relaxed) as f64),
        mb(all.size_in_use as f64),
        mb(all.size_allocated as f64),
    );
    if let Some(dir) = std::env::var_os("VMMAP") {
        // `vmmap --summary` of this process, one file per step, to see which regions hold it.
        let name: String = label
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let out = Command::new("/usr/bin/vmmap")
            .args(["--summary", &std::process::id().to_string()])
            .output()
            .expect("vmmap runs");
        std::fs::write(Path::new(&dir).join(format!("{name}.txt")), out.stdout).unwrap();
    }
}

fn settle() {
    let s = std::env::var("SETTLE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    std::thread::sleep(Duration::from_secs(s));
}

fn relief_if_asked(label: &str) {
    if std::env::var_os("RELIEF").is_some() {
        // SAFETY: a null zone means every zone; the call only gives free pages back.
        let freed = unsafe { alloc::malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
        step(&format!("{label}: relief ({:.2} MB)", freed as f64 / 1e6));
    }
}

fn wait_at_end() {
    let Some(secs) = std::env::var("WAIT")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return;
    };
    for s in 1..=secs {
        std::thread::sleep(Duration::from_secs(1));
        if [5, 10, 20, 30, 45, 60, 90, 120].contains(&s) {
            step(&format!("rest {s} s"));
        }
    }
}

fn main() {
    alloc::init();
    let mut args = std::env::args().skip(1);
    let cmd = args.next().expect("load or diff");
    println!("option: {}", alloc::mode_name());
    match cmd.as_str() {
        "load" => {
            let repo = PathBuf::from(args.next().expect("a repository"));
            let n = args.next().map_or(3, |s| s.parse().unwrap());
            load(&repo, n);
        }
        "diff" => {
            let scratch = PathBuf::from(args.next().expect("a scratch folder"));
            let cycles = args.next().map_or(3, |s| s.parse().unwrap());
            let lines = args.next().map_or(200_000, |s| s.parse().unwrap());
            diff(&scratch, cycles, lines);
        }
        _ => panic!("load or diff"),
    }
    wait_at_end();
}

// ---- the history load ------------------------------------------------------------------------

/// Runs one load to its end, handing each event to `on` until it returns false.
fn run_load(repo: &Path, origin: RunOrigin, mut on: impl FnMut(LoadEvent<CommitBatch>) -> bool) {
    let (tx, rx) = mpsc::channel();
    let mut options = LoadOptions {
        origin,
        ..LoadOptions::default()
    };
    // `BATCH=n`: the batch size of the refresh loads (the window uses the default, 4,096).
    if origin == RunOrigin::Refresh {
        if let Some(n) = std::env::var("BATCH").ok().and_then(|s| s.parse().ok()) {
            options.batch = n;
        }
    }
    let handle = start_load(repo, options, move |e| tx.send(e).is_ok()).expect("load starts");
    for event in rx.iter() {
        if !on(event) {
            break;
        }
    }
    handle.join();
}

/// A load that fills a new store and lane layout, as the window does on open and on a rebuild.
fn full_load(repo: &Path, origin: RunOrigin, label: &str) -> (CommitTable, LaneLayout) {
    let mut table = CommitTable::new();
    let mut layout = LaneLayout::new();
    run_load(repo, origin, |event| match event {
        LoadEvent::Commits(batch) => {
            for row in table.append(batch) {
                if let Some(c) = table.commit(row) {
                    layout.push_commit(c.id, c.parents);
                }
            }
            true
        }
        LoadEvent::RefsKnown(refs) => {
            table.set_refs(refs);
            true
        }
        LoadEvent::Finished { total, .. } => {
            println!("{label}: {total} commits");
            false
        }
        LoadEvent::Failed(e) => panic!("load failed: {e}"),
        _ => true,
    });
    (table, layout)
}

fn load(repo: &Path, refreshes: u32) {
    let mode = alloc::MODE.load(Relaxed);
    let loader_zone =
        (mode == alloc::ZONE || mode == alloc::ZONE_REFRESH).then(|| alloc::new_zone(b"loader\0"));
    if let (Some(zone), alloc::ZONE) = (loader_zone, mode) {
        // The one loader zone takes every load, the first (the store) included.
        alloc::CURRENT_ZONE.store(zone, Relaxed);
    }
    step("start");
    eprintln!("PHASE first load");
    let (mut table, mut layout) = full_load(repo, RunOrigin::User, "first load");
    if std::env::var_os("HIST").is_some() {
        println!("  allocations on the loader threads during the first load:");
        alloc::print_hist();
    }
    step("first load done");
    settle();
    step("first load, rested");
    if let Some(zone) = loader_zone {
        let s = alloc::zone_stats(zone);
        println!(
            "  loader zone: in use {}, from system {}",
            mb(s.size_in_use as f64),
            mb(s.size_allocated as f64)
        );
    }

    for r in 1..=refreshes {
        alloc::PEAK.store(alloc::LIVE.load(Relaxed), Relaxed);
        alloc::SCOPED_ASKED.store(0, Relaxed);
        let job_zone = (mode == alloc::ZONE_DESTROY).then(|| alloc::new_zone(b"refresh-load\0"));
        if let Some(zone) = job_zone {
            alloc::CURRENT_ZONE.store(zone, Relaxed);
        }
        if let (Some(zone), alloc::ZONE_REFRESH) = (loader_zone, mode) {
            alloc::CURRENT_ZONE.store(zone, Relaxed);
        }
        if mode == alloc::ARENA {
            alloc::arena_start();
        }
        let base = alloc::LIVE.load(Relaxed);
        eprintln!("PHASE refresh {r}");
        if std::env::var_os("REBUILD").is_some() {
            // `REBUILD=1`: every refresh is a rebuild: the old store and layout are dropped and the
            // same kind of load fills new ones (what the window does when the rows differ).
            // The window drops the graph shown when the first batch differs, then fills a new one.
            drop(std::mem::replace(&mut table, CommitTable::new()));
            drop(std::mem::replace(&mut layout, LaneLayout::new()));
            let (t, l) = full_load(repo, RunOrigin::Refresh, &format!("refresh {r} (rebuild)"));
            table = t;
            layout = l;
            println!(
                "refresh {r}: rebuilt; live peak above the old store {}",
                mb((alloc::PEAK.load(Relaxed) - base) as f64)
            );
            step(&format!("refresh {r} done"));
            settle();
            step(&format!("refresh {r}, rested"));
            continue;
        }
        let mut check = HistoryCheck::new();
        let mut outcome = String::new();
        run_load(repo, RunOrigin::Refresh, |event| {
            match check.feed(&table, event) {
                Step::Continue => true,
                Step::Same { refs, stashes } => {
                    outcome = format!("same rows ({} refs, {} stashes)", refs.len(), stashes.len());
                    false
                }
                Step::Rebuild { .. } => {
                    outcome = "rebuild".into();
                    false
                }
                other => {
                    outcome = format!("{other:?}");
                    false
                }
            }
        });
        drop(check);
        if mode == alloc::ZONE_REFRESH {
            alloc::CURRENT_ZONE.store(std::ptr::null_mut(), Relaxed);
        }
        let peak = alloc::PEAK.load(Relaxed) - base;
        println!(
            "refresh {r}: {outcome}; live peak above the store {}, asked on the loader threads {}",
            mb(peak as f64),
            mb(alloc::SCOPED_ASKED.load(Relaxed) as f64)
        );
        if std::env::var_os("HIST").is_some() {
            println!("  allocations on the loader threads during refresh {r} (new size of reallocations):");
            alloc::print_hist();
        }
        step(&format!("refresh {r} done"));
        if let Some(zone) = job_zone {
            alloc::CURRENT_ZONE.store(std::ptr::null_mut(), Relaxed);
            let s = alloc::zone_stats(zone);
            if s.size_in_use == 0 {
                // SAFETY: nothing in the zone is alive any more.
                unsafe { alloc::malloc_destroy_zone(zone) };
                step(&format!(
                    "refresh {r}: zone destroyed ({} held)",
                    mb(s.size_allocated as f64)
                ));
            } else {
                println!(
                    "  refresh zone still holds {} in {} blocks: NOT destroyed (it leaks)",
                    mb(s.size_in_use as f64),
                    s.blocks_in_use
                );
            }
        }
        if mode == alloc::ARENA {
            match alloc::arena_end() {
                Ok(used) => step(&format!(
                    "refresh {r}: arena unmapped ({} used)",
                    mb(used as f64)
                )),
                Err(live) => println!("  arena still holds {}: NOT unmapped", mb(live as f64)),
            }
        }
        if let Some(zone) = loader_zone {
            // SAFETY: the loader zone is valid; the call only gives free pages back.
            let freed = unsafe { alloc::malloc_zone_pressure_relief(zone, 0) };
            let z = alloc::zone_stats(zone);
            step(&format!(
                "refresh {r}: loader zone relief ({:.2} MB; zone in use {}, from system {})",
                freed as f64 / 1e6,
                mb(z.size_in_use as f64),
                mb(z.size_allocated as f64)
            ));
        }
        relief_if_asked(&format!("refresh {r}"));
        settle();
        step(&format!("refresh {r}, rested"));
    }
    drop((table, layout));
}

// ---- the large diff --------------------------------------------------------------------------

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=m", "-c", "user.email=m@example.invalid"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn content(lines: u32, new: bool) -> String {
    let mut text = String::with_capacity(lines as usize * 60);
    for i in 0..lines {
        if new && i % 20 == 7 {
            text.push_str(&format!(
                "    let edited_{i} = compute(argument_{i}, \"edit {i}\");\n"
            ));
        } else if new && i % 20 == 8 {
            text.push_str(&format!("    // added {i}\n"));
            text.push_str(&format!(
                "    let value_{i} = compute(argument_{i}, \"text {i}\");\n"
            ));
        } else {
            text.push_str(&format!(
                "    let value_{i} = compute(argument_{i}, \"text {i}\");\n"
            ));
        }
    }
    text
}

fn diff(scratch: &Path, cycles: u32, lines: u32) {
    let root = scratch.join("repo");
    if !root.join(".git").exists() {
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        std::fs::write(root.join("big.txt"), content(lines, false)).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "one"]);
        std::fs::write(root.join("big.txt"), content(lines, true)).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "two"]);
        println!("repository made; run again to measure");
        return;
    }
    let old_blob = ObjectId::from_hex(&git(&root, &["rev-parse", "HEAD~1:big.txt"])).unwrap();
    let new_blob = ObjectId::from_hex(&git(&root, &["rev-parse", "HEAD:big.txt"])).unwrap();
    let mode = alloc::MODE.load(Relaxed);
    let diff_zone = (mode == alloc::ZONE).then(|| alloc::new_zone(b"diff\0"));
    if let Some(zone) = diff_zone {
        alloc::CURRENT_ZONE.store(zone, Relaxed);
    }

    let (tx, _details) = mpsc::channel();
    let (ftx, files) = mpsc::channel();
    let open_root = root.clone();
    let worker = DetailsWorker::with_file_sink(
        move || Ok(Git::start(None).unwrap().open(&open_root).unwrap()),
        move |event| tx.send(event).is_ok(),
        move |event| ftx.send(event).is_ok(),
    );
    step("start");
    for cycle in 1..=cycles {
        let job_zone = (mode == alloc::ZONE_DESTROY).then(|| alloc::new_zone(b"diff-job\0"));
        if let Some(zone) = job_zone {
            alloc::CURRENT_ZONE.store(zone, Relaxed);
        }
        if mode == alloc::ARENA {
            alloc::arena_start();
        }
        alloc::PEAK.store(alloc::LIVE.load(Relaxed), Relaxed);
        let base = alloc::LIVE.load(Relaxed);
        worker.request_file(FileRequest {
            commit: ObjectId::from_bytes([9; 20]),
            path: b"big.txt".as_slice().into(),
            status: ChangeStatus::Modified,
            old_blob: Some(old_blob),
            new_blob: Some(new_blob),
            old_mode: 0o100644,
            new_mode: 0o100644,
            counts: LineCounts::Pending,
            ignore_whitespace: false,
            force: true,
        });
        let event = files
            .recv_timeout(Duration::from_secs(60))
            .expect("a reply");
        let FileReply::Diff(DiffOutcome::Text(text)) = event.reply else {
            panic!("not a text diff");
        };
        // The window builds the layouts on a background thread: here, in scope on this thread.
        let (split, inline) = alloc::scoped(|| {
            (
                AlignedSplitLayout::new(&text.diff, &text.old, &text.new),
                InlineLayout::new(&text.diff, &text.old, &text.new),
            )
        });
        step(&format!("cycle {cycle}: open (diff and layouts)"));
        for (name, zone) in [("job zone", job_zone), ("diff zone", diff_zone)] {
            if let Some(zone) = zone {
                let z = alloc::zone_stats(zone);
                println!(
                    "  {name}: in use {}, from system {}",
                    mb(z.size_in_use as f64),
                    mb(z.size_allocated as f64)
                );
            }
        }
        if mode == alloc::ARENA {
            println!(
                "  arena live {}",
                mb(alloc::ARENA_LIVE.load(Relaxed) as f64)
            );
        }
        alloc::scoped(|| drop((split, inline, text)));
        worker.release_file();
        std::thread::sleep(Duration::from_millis(500));
        println!(
            "cycle {cycle}: live peak above the start {}",
            mb((alloc::PEAK.load(Relaxed) - base) as f64)
        );
        step(&format!("cycle {cycle}: closed"));
        if let Some(zone) = job_zone {
            alloc::CURRENT_ZONE.store(std::ptr::null_mut(), Relaxed);
            let s = alloc::zone_stats(zone);
            if s.size_in_use == 0 {
                // SAFETY: nothing in the zone is alive any more.
                unsafe { alloc::malloc_destroy_zone(zone) };
                step(&format!(
                    "cycle {cycle}: zone destroyed ({} held)",
                    mb(s.size_allocated as f64)
                ));
            } else {
                println!(
                    "  diff zone still holds {} in {} blocks: NOT destroyed (it leaks)",
                    mb(s.size_in_use as f64),
                    s.blocks_in_use
                );
            }
        }
        if mode == alloc::ARENA {
            match alloc::arena_end() {
                Ok(used) => step(&format!(
                    "cycle {cycle}: arena unmapped ({} used)",
                    mb(used as f64)
                )),
                Err(live) => println!("  arena still holds {}: NOT unmapped", mb(live as f64)),
            }
        }
        if let Some(zone) = diff_zone {
            // SAFETY: the zone is valid; the call only gives free pages back.
            let freed = unsafe { alloc::malloc_zone_pressure_relief(zone, 0) };
            step(&format!(
                "cycle {cycle}: diff zone relief ({:.2} MB)",
                freed as f64 / 1e6
            ));
        }
        relief_if_asked(&format!("cycle {cycle}"));
        settle();
        step(&format!("cycle {cycle}: closed, rested"));
    }
    drop(worker);
}

#[allow(dead_code)]
fn unused(_: &dyn GraphLayout) {}
