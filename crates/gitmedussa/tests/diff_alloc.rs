//! A frame that finds everything in the caches builds nothing: the same view drawn again with word
//! marks on allocates no more than with them off, in each layout.
//!
//! GPUI itself allocates while it builds and draws a frame (the element tree, for one), so the
//! whole frame cannot be asserted to be zero. What is isolated here is what the body adds: the
//! same rows are drawn twice, with and without marks, and the allocations are counted on the
//! test's own thread (a thread-local, const-initialised counter, so nothing else in the process
//! can disturb it).

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_common::*;
use gitmedussa::{DiffChoices, DiffMode};
use gpui::{Entity, TestAppContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn bump() {
    COUNT.with(|count| count.set(count.get() + 1));
}

// SAFETY: every call is passed straight to the system allocator; only a counter is touched.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        bump();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        bump();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        bump();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations(f: impl FnOnce()) -> u64 {
    let before = COUNT.with(Cell::get);
    f();
    COUNT.with(Cell::get) - before
}

fn redraw(view: &Entity<gitmedussa::DiffView>, cx: &mut VisualTestContext) {
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

/// The allocations of the draw alone, without those of the test context around it (which grow with
/// the number of windows of the test).
fn allocations_of_a_redraw(
    view: &Entity<gitmedussa::DiffView>,
    cx: &mut VisualTestContext,
) -> u64 {
    let cx: &mut gpui::VisualTestContext = cx;
    view.update(cx, |_, cx| cx.notify());
    let counted = cx.update(|window, app| {
        allocations(|| {
            window.draw(app);
        })
    });
    cx.run_until_parked();
    counted
}

/// A diff with a changed line every other line: every visible row is a changed one.
fn alternating() -> (String, String) {
    let old: String = (1..=400)
        .map(|i| format!("let value_{i} = compute({i}, alpha, beta);\n"))
        .collect();
    let new: String = (1..=400)
        .map(|i| {
            if i % 2 == 0 {
                format!("let value_{i} = compute({i}, gamma, beta);\n")
            } else {
                format!("let value_{i} = compute({i}, alpha, beta);\n")
            }
        })
        .collect();
    (old, new)
}

fn warm(view: &Entity<gitmedussa::DiffView>, cx: &mut VisualTestContext) {
    for _ in 0..4 {
        redraw(view, cx);
    }
}

#[gpui::test]
fn marks_on_a_frame_that_hits_the_caches_cost_no_allocation_in_unified_and_split(
    cx: &mut TestAppContext,
) {
    let (old, new) = alternating();
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let choices = DiffChoices {
            mode,
            word_diff: true,
            ..DiffChoices::default()
        };
        let (view, cx) = open_with(cx, choices, document(&old, &new, whole_file()));
        view.update(cx, |v, _| v.record_painted(false));
        warm(&view, cx);
        let marks: usize = {
            view.update(cx, |v, _| v.record_painted(true));
            redraw(&view, cx);
            let n = view.read_with(cx, |v, _| {
                v.painted().rows.iter().map(|r| r.marks.len()).sum()
            });
            view.update(cx, |v, _| v.record_painted(false));
            n
        };
        assert!(marks > 20, "{mode:?}: the visible rows have marks");
        warm(&view, cx);
        let with_marks = allocations_of_a_redraw(&view, cx);
        view.update(cx, |v, cx| v.set_word_diff(false, cx));
        warm(&view, cx);
        let without = allocations_of_a_redraw(&view, cx);
        eprintln!("ALLOC {mode:?}: {with_marks} with marks, {without} without ({marks} marks)");
        assert_eq!(
            with_marks, without,
            "{mode:?}: a frame with {marks} marks allocated more than the same frame without"
        );
    }
}

/// `every`th line changed, in 400 lines.
fn every(every: usize) -> (String, String) {
    let old: String = (1..=400)
        .map(|i| format!("let value_{i} = compute({i}, alpha, beta);\n"))
        .collect();
    let new: String = (1..=400)
        .map(|i| {
            if i % every == 0 {
                format!("let value_{i} = compute({i}, gamma, beta);\n")
            } else {
                format!("let value_{i} = compute({i}, alpha, beta);\n")
            }
        })
        .collect();
    (old, new)
}

#[gpui::test]
fn a_frame_of_the_inline_layout_does_not_allocate_for_each_merged_row(cx: &mut TestAppContext) {
    let inline = DiffChoices {
        mode: DiffMode::Inline,
        ..DiffChoices::default()
    };
    let mut counts = Vec::new();
    for step in [2, 5, 11] {
        let (old, new) = every(step);
        let (view, cx) = open_with(cx, inline, document(&old, &new, whole_file()));
        view.update(cx, |v, _| v.record_painted(false));
        warm(&view, cx);
        counts.push(allocations_of_a_redraw(&view, cx));
    }
    eprintln!("ALLOC inline by density: {counts:?}");
    assert!(
        counts.windows(2).all(|w| w[0] == w[1]),
        "allocations by number of merged rows on screen: {counts:?}"
    );
}
