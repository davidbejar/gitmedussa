//! What a comparison load holds at its peak. A refresh reads the whole history and keeps none of
//! it, so the buffers its loader fills must stay small: a big buffer, once freed, leaves pages the
//! allocator keeps for a long time.
//!
//! The loader allocates on its own threads, so this binary counts for the whole process (the
//! per-thread counter of `counting/mod.rs` would see none of it). It holds one test, so nothing
//! else in the process allocates meanwhile.
mod load_support;
mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc;

use gitmedussa_core::*;
use gitmedussa_testrepo::make_small_repo;
use load_support::*;
use support::*;

static LIVE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

struct Counting;

fn grew(by: usize) {
    let live = LIVE.fetch_add(by as isize, Relaxed) + by as isize;
    PEAK.fetch_max(live, Relaxed);
}

// SAFETY: every call is forwarded unchanged to the system allocator; only counters are touched.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        grew(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs a load to its end, dropping each batch as the comparison of a refresh does, and returns
/// the most the process held above what it held before the load started.
fn peak_of_a_load(repo: &Path, compare: bool) -> isize {
    let (tx, rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let handle = start_load(repo, LoadOptions::default(), move |event| {
        match event {
            LoadEvent::Opened(_) => {
                let _ = go_rx.recv();
            }
            // Dropped here, on the loader's thread, so a slow test thread cannot let them queue.
            LoadEvent::Commits(_) | LoadEvent::RefsKnown(_) | LoadEvent::StashesKnown(_) => {}
            end => return tx.send(end).is_ok(),
        }
        true
    })
    .expect("start thread");
    handle.set_compare_batches(compare);
    let before = LIVE.load(Relaxed);
    PEAK.store(before, Relaxed);
    go_tx.send(()).expect("the loader waits");
    match rx.recv_timeout(WAIT).expect("the end of the load") {
        LoadEvent::Finished { .. } => {}
        other => panic!("the load did not finish: {other:?}"),
    }
    handle.join();
    PEAK.load(Relaxed) - before
}

#[test]
fn a_comparison_load_holds_far_less_than_a_load_that_fills_a_store() {
    let dir = TempDir::new("compare-alloc");
    let repo = dir.path().join("repo");
    make_small_repo(&repo, 12_000, 9).expect("a repository");
    // Once for nothing, so one-time set-up (thread, Git's first run) is not in either figure.
    peak_of_a_load(&repo, false);
    let full = peak_of_a_load(&repo, false);
    let small = peak_of_a_load(&repo, true);
    eprintln!("peak held: full batches {full} bytes, comparison batches {small} bytes");
    assert!(
        small * 2 < full,
        "comparison {small} bytes against full {full} bytes"
    );
}
