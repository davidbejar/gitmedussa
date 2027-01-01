//! Measures the process footprint after a very large diff is opened and closed, on macOS.
//!
//! ```text
//! cargo run --release -p gitmedussa-core --example diff-memory -- \
//!     <scratch folder> [lines] [cycles]
//! ```
//!
//! It makes a repository of two commits in the scratch folder (a file of `lines` lines, 200,000
//! by default, with about one line in 20 changed; made by the first run, measured by the next).
//! Then, `cycles` times (3 by default), it asks the details worker for the diff (forced), builds
//! both whole-file row layouts, drops everything and releases the file reader. After each step it
//! prints the `footprint` tool's total and its categories of one megabyte or more, so a footprint
//! kept by our data can be told from one the allocator keeps (the "Reclaimable" and "Malloc"
//! columns). It also prints the live heap, counted by the allocator below, and the allocations of
//! 2 KiB and more per power-of-two size class.
//!
//! Freed memory is kept by the system allocator: the footprint stays near its peak after the diff
//! is dropped, although the live heap is back to almost nothing. The allocator gives it back only
//! partly, and after a delay that varied between runs (seconds to tens of seconds), so a
//! reading taken soon after a close is not the level the process settles at.
//!
//! Environment variables, all optional: `QUIET=<seconds>` sleeps without allocating after the last
//! cycle and then prints (look from outside meanwhile with `footprint <pid>`), `WAIT=<seconds>`
//! prints at intervals while waiting, `RELIEF=1` calls `malloc_zone_pressure_relief` after each
//! cycle, `TRACE=1` prints the owner of every allocation of 1 MiB or more (build with
//! `CARGO_PROFILE_RELEASE_DEBUG=1` for names).

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("this tool reads the macOS `footprint` tool and runs on macOS only");
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(target_os = "macos")]
mod mac {

    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::mpsc;
    use std::time::Duration;

    use gitmedussa_core::diff::{AlignedSplitLayout, InlineLayout};
    use gitmedussa_core::{
        ChangeStatus, DetailsWorker, DiffOutcome, FileReply, FileRequest, Git, LineCounts, ObjectId,
    };

    mod histogram {
        //! A global allocator that counts, per size class of a power of two, the allocations,
        //! reallocations and bytes, so that what the footprint is made of can be read.
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

        const CLASSES: usize = 40;
        static ALLOCS: [AtomicUsize; CLASSES] = [const { AtomicUsize::new(0) }; CLASSES];
        static REALLOCS: [AtomicUsize; CLASSES] = [const { AtomicUsize::new(0) }; CLASSES];
        static BYTES: [AtomicUsize; CLASSES] = [const { AtomicUsize::new(0) }; CLASSES];

        fn class(size: usize) -> usize {
            (usize::BITS - size.max(1).leading_zeros()) as usize
        }

        /// With `TRACE` set: prints the owner of every allocation of 1 MiB or more.
        fn trace(what: &str, from: usize, to: usize) {
            thread_local!(static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
            if to >= 1 << 20 && std::env::var_os("TRACE").is_some() && !BUSY.replace(true) {
                let trace = std::backtrace::Backtrace::force_capture().to_string();
                let frames: Vec<&str> = trace
                    .lines()
                    .filter(|l| l.contains("gitmedussa_core") || l.contains("gix_imara"))
                    .filter(|l| !l.trim_start().starts_with("at "))
                    .take(3)
                    .collect();
                eprintln!("TRACE {what} {from} -> {to}: {}", frames.join(" | "));
                BUSY.set(false);
            }
        }

        pub static LIVE: AtomicUsize = AtomicUsize::new(0);

        pub struct Counting;

        unsafe impl GlobalAlloc for Counting {
            unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
                let c = class(layout.size());
                trace("ALLOC", 0, layout.size());
                ALLOCS[c].fetch_add(1, Relaxed);
                BYTES[c].fetch_add(layout.size(), Relaxed);
                LIVE.fetch_add(layout.size(), Relaxed);
                unsafe { System.alloc(layout) }
            }
            unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
                LIVE.fetch_sub(layout.size(), Relaxed);
                unsafe { System.dealloc(ptr, layout) }
            }
            unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
                let c = class(new_size);
                trace("REALLOC", layout.size(), new_size);
                REALLOCS[c].fetch_add(1, Relaxed);
                BYTES[c].fetch_add(new_size, Relaxed);
                LIVE.fetch_add(new_size.wrapping_sub(layout.size()), Relaxed);
                unsafe { System.realloc(ptr, layout, new_size) }
            }
        }

        /// Prints the classes of 2 KiB and more that were used since the last call, then resets.
        pub fn print_and_reset() {
            for c in 11..CLASSES {
                let (a, r, b) = (
                    ALLOCS[c].swap(0, Relaxed),
                    REALLOCS[c].swap(0, Relaxed),
                    BYTES[c].swap(0, Relaxed),
                );
                if a + r > 0 {
                    println!(
                        "      size < 2^{c:<2} allocs {a:>7} reallocs {r:>5} total {:>7.2} MB",
                        b as f64 / 1e6
                    );
                }
            }
        }
    }

    #[global_allocator]
    static ALLOCATOR: histogram::Counting = histogram::Counting;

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
                // A line added in the new side only.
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

    /// The footprint tool's report of this process: the total and the categories of 1 MB or more.
    fn footprint() -> String {
        let out = Command::new("footprint")
            .arg(std::process::id().to_string())
            .output()
            .expect("footprint runs");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mut report = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.contains("Footprint:") || line.contains("MB ") || line.contains("GB ") {
                report.push(line.to_string());
            }
        }
        report.join("\n    ")
    }

    unsafe extern "C" {
        fn malloc_default_zone() -> *mut std::ffi::c_void;
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }

    fn step(label: &str) {
        println!(
            "{label}\n    live heap {:.2} MB\n    {}",
            histogram::LIVE.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6,
            footprint()
        );
        histogram::print_and_reset();
    }

    pub fn main() {
        let mut args = std::env::args().skip(1);
        let scratch = PathBuf::from(args.next().expect("a scratch folder"));
        let lines: u32 = args.next().map_or(200_000, |s| s.parse().unwrap());
        let cycles: u32 = args.next().map_or(3, |s| s.parse().unwrap());
        let root = scratch.join("repo");
        if !root.join(".git").exists() {
            // Made in a run of its own: the big strings would leave freed memory behind that the
            // measured runs must not carry.
            std::fs::create_dir_all(&root).unwrap();
            git(&root, &["init", "-q"]);
            std::fs::write(root.join("big.txt"), content(lines, false)).unwrap();
            git(&root, &["add", "-A"]);
            git(&root, &["commit", "-q", "-m", "one"]);
            std::fs::write(root.join("big.txt"), content(lines, true)).unwrap();
            git(&root, &["add", "-A"]);
            git(&root, &["commit", "-q", "-m", "two"]);
            println!(
                "repository made in {}; run again to measure",
                root.display()
            );
            return;
        }
        let old_blob = ObjectId::from_hex(&git(&root, &["rev-parse", "HEAD~1:big.txt"])).unwrap();
        let new_blob = ObjectId::from_hex(&git(&root, &["rev-parse", "HEAD:big.txt"])).unwrap();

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
            let request = FileRequest {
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
            };
            worker.request_file(request);
            let event = files
                .recv_timeout(Duration::from_secs(60))
                .expect("a reply");
            let FileReply::Diff(DiffOutcome::Text(text)) = event.reply else {
                panic!("not a text diff");
            };
            step(&format!("cycle {cycle}: diff received"));
            let split = AlignedSplitLayout::new(&text.diff, &text.old, &text.new);
            let inline = InlineLayout::new(&text.diff, &text.old, &text.new);
            step(&format!("cycle {cycle}: layouts built"));
            drop((split, inline, text));
            step(&format!("cycle {cycle}: dropped"));
            worker.release_file();
            std::thread::sleep(Duration::from_millis(500));
            step(&format!("cycle {cycle}: reader released"));
            if let Some(seconds) = std::env::var("QUIET")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
            {
                // Sleeps without allocating, so that only a look from outside (`footprint <pid>`)
                // is made meanwhile.
                println!("quiet for {seconds} s, pid {}", std::process::id());
                std::thread::sleep(Duration::from_secs(seconds));
                step("after the quiet time");
            }
            if let Some(seconds) = std::env::var("WAIT")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
            {
                for waited in 1..=seconds {
                    std::thread::sleep(Duration::from_secs(1));
                    if [1, 2, 3, 5, 8, 12, 20, 30, 60].contains(&waited) {
                        step(&format!("cycle {cycle}: {waited} s later"));
                    }
                }
            }
            if std::env::var_os("RELIEF").is_some() {
                // SAFETY: a null zone means all zones; the call frees memory the allocator holds.
                let freed = unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
                step(&format!(
                    "cycle {cycle}: after pressure relief, all zones ({freed} bytes)"
                ));
                // SAFETY: the default zone is always valid.
                let freed = unsafe { malloc_zone_pressure_relief(malloc_default_zone(), 1 << 30) };
                step(&format!(
                    "cycle {cycle}: after pressure relief, default zone ({freed} bytes)"
                ));
            }
        }
    }
}
