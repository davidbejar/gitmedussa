//! The diff does not copy the text. One test only in this binary, so no other test thread
//! allocates while it counts.
//!
//! Counting needs a global allocator, and `GlobalAlloc` is an unsafe trait: test code only, and it
//! only forwards to the system allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use gitmedussa_core::diff::{DiffOptions, FileDiff};

struct Counting;

/// Bytes currently allocated, and the highest value seen since the last reset.
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let now = LIVE.fetch_add(by, Ordering::Relaxed) + by;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// SAFETY: every call is forwarded unchanged to the system allocator, which upholds the
// `GlobalAlloc` contract; the counters have no effect on the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: `ptr` came from `System.alloc` above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        grew(new_size);
        // SAFETY: `ptr` came from this allocator with `layout`; same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// 100,000 lines of `width` padding bytes plus a numbered part, and the same with one line in 50
/// changed.
fn files(width: usize) -> (Vec<u8>, Vec<u8>) {
    let mut old = Vec::new();
    let mut new = Vec::new();
    let pad = "p".repeat(width);
    for i in 0..100_000u32 {
        let line = format!("    let value_{i} = compute(argument_{i}, \"{pad} {i}\");\n");
        old.extend_from_slice(line.as_bytes());
        if i % 50 == 25 {
            new.extend_from_slice(format!("    let changed_{i} = 0;\n").as_bytes());
        } else {
            new.extend_from_slice(line.as_bytes());
        }
    }
    (old, new)
}

/// Computes the diff and returns the extra bytes allocated at the peak and the bytes kept.
fn measure(old: &[u8], new: &[u8]) -> (usize, usize) {
    let input = old.len() + new.len();
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let diff = FileDiff::compute(Some(old), Some(new), DiffOptions::default()).unwrap();
    let peak = PEAK.load(Ordering::Relaxed) - before;
    let kept = LIVE.load(Ordering::Relaxed) - before;
    eprintln!(
        "input {input} bytes: peak extra {peak} bytes ({:.1}%), kept {kept} bytes ({:.1}%), \
         {} change blocks, {} unified rows",
        100.0 * peak as f64 / input as f64,
        100.0 * kept as f64 / input as f64,
        diff.change_blocks().len(),
        diff.unified_row_count()
    );
    assert_eq!(diff.change_blocks().len(), 2000);
    (peak, kept)
}

#[test]
fn memory_depends_on_the_number_of_lines_not_on_their_length() {
    let (old, new) = files(10);
    let (peak_short, kept_short) = measure(&old, &new);
    let input_short = old.len() + new.len();
    // Two line tables of 4 bytes per line plus the blocks, hunks and segments.
    assert!(
        kept_short * 10 < input_short,
        "kept {kept_short} of {input_short}"
    );
    drop((old, new));

    // Lines ten times longer: if the text were copied, the peak would grow with the input.
    let (old, new) = files(400);
    let (peak_long, kept_long) = measure(&old, &new);
    let input_long = old.len() + new.len();
    assert!(input_long > 4 * input_short);
    assert!(
        peak_long * 10 < input_long,
        "peak {peak_long} of {input_long}"
    );
    assert!(
        kept_long * 40 < input_long,
        "kept {kept_long} of {input_long}"
    );
    assert!(
        peak_long < peak_short + peak_short / 4,
        "{peak_long} against {peak_short}"
    );
    assert!(
        kept_long < kept_short + kept_short / 4,
        "{kept_long} against {kept_short}"
    );
}
