//! What one redraw of the graph costs in allocations, in the wide and in the compact layout.
//!
//! GPUI allocates while it builds and draws a frame (the element tree), so a frame cannot be
//! asserted to be free. What is fixed here is a bound on the whole redraw of a full window, so
//! that nothing added to the graph's `render` (the column strips, say) adds work per frame
//! without a test failing. The allocations are counted on the test's own thread (a thread-local,
//! const-initialised counter, as in `diff_alloc.rs`).

mod common;

use common::*;
use gitmedussa::{open_main_window_with_loader, GraphView, MainView, Session, StartState};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{px, size, Entity, TestAppContext, VisualTestContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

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

const WIDE: (f32, f32) = (1800., 900.);
const COMPACT: (f32, f32) = (1280., 800.);

fn open_graph(
    cx: &mut TestAppContext,
    window_size: (f32, f32),
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 500, 500)))
        .unwrap();
    std::mem::forget(tx);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(window_size.0), px(window_size.1)));
    cx.run_until_parked();
    (view, cx)
}

/// The allocations of one redraw of the graph, after a few that warm the caches.
fn one_redraw(cx: &mut TestAppContext, window_size: (f32, f32)) -> u64 {
    let (view, cx) = open_graph(cx, window_size);
    let graph: Entity<GraphView> = view.read_with(cx, |m, _| m.graph().unwrap());
    let redraw = |cx: &mut VisualTestContext| {
        graph.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    for _ in 0..4 {
        redraw(cx);
    }
    allocations(|| redraw(cx))
}

#[gpui::test]
fn one_redraw_of_the_wide_graph_stays_within_its_bound(cx: &mut TestAppContext) {
    let n = one_redraw(cx, WIDE);
    eprintln!("ALLOC wide: {n}");
    assert!(n <= WIDE_BOUND, "wide: {n} allocations, bound {WIDE_BOUND}");
}

#[gpui::test]
fn one_redraw_of_the_compact_graph_stays_within_its_bound(cx: &mut TestAppContext) {
    let n = one_redraw(cx, COMPACT);
    eprintln!("ALLOC compact: {n}");
    assert!(
        n <= COMPACT_BOUND,
        "compact: {n} allocations, bound {COMPACT_BOUND}"
    );
}

/// The allocations of a redraw of the graph before the column edges got their visible line (`43bf659e`,
/// measured by this test) were 2641 wide and 1965 compact. The bounds are what the edges may add
/// to that: 5. (With a child element and three listeners on each strip it was 56 more wide and 34 more compact.)
const WIDE_BOUND: u64 = 2641 + 5;
const COMPACT_BOUND: u64 = 1965 + 5;
