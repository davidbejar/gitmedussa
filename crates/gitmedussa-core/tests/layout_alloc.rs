//! The lane layout allocates nothing per commit in the steady state and nothing per window once
//! warm. One test only in this binary, so no other test thread allocates while it counts.
//!
//! Counting needs a global allocator, and `GlobalAlloc` is an unsafe trait: this file is the one
//! place with `unsafe` in the crate, test code only, and it only forwards to the system
//! allocator.
mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{generate, push_all, Rng, Shape};
use gitmedussa_core::{GraphLayout, LaneLayout, RowWindow};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is forwarded unchanged to the system allocator, which upholds the
// `GlobalAlloc` contract; the counter has no effect on the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `ptr` came from this allocator with `layout`; same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> usize {
    ALLOCATIONS.load(Ordering::Relaxed)
}

#[test]
fn pushing_and_window_fills_do_not_allocate_per_commit_or_per_frame() {
    let history = generate(
        77,
        Shape {
            commits: 40_000,
            branches: 200,
            ..Shape::large()
        },
    );
    let (first, second) = history.split_at(20_000);
    let mut layout = LaneLayout::new();
    push_all(&mut layout, first);

    // Steady state: 20,000 more commits cost only the amortised growth of the row store, the
    // checkpoints and the id index (a few dozen reallocations), not one per commit.
    let before = allocations();
    push_all(&mut layout, second);
    let pushing = allocations() - before;
    eprintln!("allocations while pushing 20,000 commits: {pushing}");
    assert!(pushing < 100, "{pushing} allocations for 20,000 commits");

    // Warm up: every window once, so the scratch state and the window reach their full size.
    let rows = layout.row_count();
    let mut window = RowWindow::new();
    let mut start = 0;
    while start < rows {
        layout.fill_window(start..start + 60, &mut window);
        start += 60;
    }
    let mut rng = Rng::new(1);
    let positions: Vec<u32> = (0..2000).map(|_| rng.below(rows as usize) as u32).collect();
    let before = allocations();
    for &at in &positions {
        layout.fill_window(at..at + 60, &mut window);
    }
    for k in 0..1000 {
        layout.fill_window(k..k + 60, &mut window);
    }
    assert_eq!(allocations() - before, 0, "window fills allocated");
}
