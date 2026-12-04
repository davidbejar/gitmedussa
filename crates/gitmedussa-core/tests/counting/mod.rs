//! A counting global allocator for the allocation tests: `mod counting;` in a test binary makes it
//! that binary's allocator. Test code only; it forwards every call to the system allocator.
//!
//! The counts are **per thread**: a thread sees only the allocations it makes itself. A counter
//! shared by the whole process also counts what the test harness and the other tests of the
//! binary allocate meanwhile (the harness thread reports each finished test, for one), which
//! made an exact count flaky. The counters are `const`-initialised thread-locals of a type without
//! a destructor, so reading or bumping them never allocates and never registers anything.
//!
//! Memory freed by a thread that another thread allocated makes that thread's `live` go down, so
//! `live` is signed; the tests measure what their own thread allocates and frees.
#![allow(dead_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Stats {
    allocations: Cell<usize>,
    live: Cell<isize>,
    peak: Cell<isize>,
}

thread_local! {
    static STATS: Stats = const {
        Stats { allocations: Cell::new(0), live: Cell::new(0), peak: Cell::new(0) }
    };
}

fn grew(by: usize) {
    // `try_with`: an allocation while the thread is shutting down is not counted, not a panic.
    let _ = STATS.try_with(|s| {
        s.allocations.set(s.allocations.get() + 1);
        let live = s.live.get() + by as isize;
        s.live.set(live);
        if live > s.peak.get() {
            s.peak.set(live);
        }
    });
}

fn shrank(by: usize) {
    let _ = STATS.try_with(|s| s.live.set(s.live.get() - by as isize));
}

struct Counting;

// SAFETY: every call is forwarded unchanged to the system allocator, which upholds the
// `GlobalAlloc` contract; the counters have no effect on the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        shrank(layout.size());
        // SAFETY: `ptr` came from `System.alloc` above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        shrank(layout.size());
        grew(new_size);
        // SAFETY: `ptr` came from this allocator with `layout`; same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// The number of allocations (and reallocations) this thread has made so far.
pub fn allocations() -> usize {
    STATS.with(|s| s.allocations.get())
}

/// The bytes this thread has allocated and not freed, relative to the start of the thread.
pub fn live() -> isize {
    STATS.with(|s| s.live.get())
}

/// Starts measuring the peak of this thread's live bytes from now on.
pub fn reset_peak() {
    STATS.with(|s| s.peak.set(s.live.get()));
}

/// The highest value of [`live`] since [`reset_peak`].
pub fn peak() -> isize {
    STATS.with(|s| s.peak.get())
}

/// Allocations made by `other` threads while the closure runs on this one, as the counter of this
/// thread sees them: always 0 for a per-thread counter.
#[cfg(test)]
pub fn count_other_threads_for_the_self_test() -> usize {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let go = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let helper = {
        let (go, done) = (go.clone(), done.clone());
        std::thread::spawn(move || {
            while !go.load(Ordering::Acquire) {
                std::hint::spin_loop();
            }
            for i in 0..50usize {
                std::hint::black_box(vec![i; 10]);
            }
            done.store(true, Ordering::Release);
        })
    };
    let before = allocations();
    go.store(true, Ordering::Release);
    while !done.load(Ordering::Acquire) {
        std::hint::spin_loop();
    }
    let seen = allocations() - before;
    helper.join().unwrap();
    seen
}
