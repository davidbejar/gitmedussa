//! A large text the window does not take (a reply for a request that was replaced, or one that
//! arrives after the diff closed) is freed off the UI thread too. Such a reply owns its contents
//! outright (no shared buffer to watch), so this test binary counts the frees of blocks of one
//! marked size with its own allocator.

mod diff_wiring_common;

use diff_wiring_common::*;
use gitmedussa::MainView;
use gitmedussa_core::{DiffOutcome, FileDiff, FileEvent, FileReply, TextDiff};
use gpui::{TestAppContext, VisualTestContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The marked sizes, one per test (the tests run side by side): odd, so nothing else frees them
/// (the small one only in this binary's tests, which free no other block of that size).
const REPLACED: usize = 3_000_017;
const CLOSED: usize = 3_000_029;
const SMALL: usize = 1_009;

static FREED_REPLACED: AtomicUsize = AtomicUsize::new(0);
static FREED_CLOSED: AtomicUsize = AtomicUsize::new(0);
static FREED_SMALL: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        match layout.size() {
            REPLACED => FREED_REPLACED.fetch_add(1, Ordering::SeqCst),
            CLOSED => FREED_CLOSED.fetch_add(1, Ordering::SeqCst),
            SMALL => FREED_SMALL.fetch_add(1, Ordering::SeqCst),
            _ => 0,
        };
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A text reply whose old content is one block of `size` bytes.
fn marked_text(size: usize) -> FileReply {
    let diff = FileDiff::compute(Some(b"a\n"), Some(b"b\n"), Default::default()).unwrap();
    FileReply::Diff(DiffOutcome::Text(Box::new(TextDiff {
        diff,
        old: vec![b'x'; size],
        new: Vec::new(),
    })))
}

/// Hands `event` to the window in one update, without letting background tasks run.
fn take_now(rig: &Rig, cx: &mut VisualTestContext, event: FileEvent) {
    let main = rig.main.clone();
    cx.update(|_, app| main.update(app, |m: &mut MainView, cx| m.take_file_event(event, cx)));
}

#[gpui::test]
fn a_large_reply_for_a_replaced_request_is_freed_off_the_ui_thread(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (first, _) = rig.log().last_file();
    click(cx, "details-row-1");
    let stale = FileEvent {
        generation: first,
        reply: marked_text(REPLACED),
    };
    take_now(&rig, cx, stale);
    assert_eq!(
        FREED_REPLACED.load(Ordering::SeqCst),
        0,
        "the text waits for a background task, not freed in the UI update"
    );
    cx.run_until_parked();
    assert_eq!(
        FREED_REPLACED.load(Ordering::SeqCst),
        1,
        "and is freed by it"
    );
}

#[gpui::test]
fn a_large_reply_after_the_diff_closed_is_freed_off_the_ui_thread(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (generation, _) = rig.log().last_file();
    cx.simulate_keystrokes("escape");
    assert!(!rig.has_diff(cx));
    let late = FileEvent {
        generation,
        reply: marked_text(CLOSED),
    };
    take_now(&rig, cx, late);
    assert_eq!(FREED_CLOSED.load(Ordering::SeqCst), 0);
    cx.run_until_parked();
    assert_eq!(FREED_CLOSED.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_small_reply_the_window_does_not_take_is_freed_at_once(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    select_commit(&rig, cx);
    click(cx, "details-row-0");
    let (first, _) = rig.log().last_file();
    click(cx, "details-row-1");
    let stale = FileEvent {
        generation: first,
        reply: marked_text(SMALL),
    };
    take_now(&rig, cx, stale);
    assert_eq!(
        FREED_SMALL.load(Ordering::SeqCst),
        1,
        "no background task for a small text"
    );
}
