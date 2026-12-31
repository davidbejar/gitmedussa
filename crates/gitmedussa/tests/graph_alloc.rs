//! What one redraw of the graph costs in allocations, in the wide, the compact and the one-column
//! layout.
//!
//! GPUI allocates while it builds and draws a frame (the element tree), so a frame cannot be
//! asserted to be free. What is fixed here is a bound on the whole redraw of a full window, so
//! that nothing added to the graph's `render` (the column strips, say) adds work per frame
//! without a test failing. The allocations are counted on the test's own thread (a thread-local,
//! const-initialised counter, as in `diff_alloc.rs`).

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{open_main_window_with_loader, GraphView, MainView, Session, StartState};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{point, px, size, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn bump() {
    if !visual::checking_for_dirty_windows() {
        COUNT.with(|count| count.set(count.get() + 1));
    }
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
/// 1200 less the default panels (210 and 330) leaves a centre of 660, under the 734 that six
/// columns need.
const COMPACT: (f32, f32) = (1200., 800.);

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

/// `open_graph` with a branch on each of the first 40 commits, named by `name`.
fn open_graph_with_labels(
    cx: &mut TestAppContext,
    window_size: (f32, f32),
    name: impl Fn(u32) -> String,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let refs = (0..40)
        .map(|n| GitRef {
            kind: RefKind::LocalBranch,
            name: name(n),
            target: oid(n),
            is_checked_out: false,
        })
        .collect();
    open_graph_with_refs(cx, window_size, refs)
}

/// `open_graph` with `refs`.
fn open_graph_with_refs(
    cx: &mut TestAppContext,
    window_size: (f32, f32),
    refs: Vec<GitRef>,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 500, 500)))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(refs)).unwrap();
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

/// The allocations of a redraw of the wide graph whose labels are `name(n)`, after warm-up. With
/// `scrolled`, the measured frame is the one after the list scrolled back by a row, to rows the
/// cache of row texts still has.
fn redraw_with_labels(
    cx: &mut TestAppContext,
    name: impl Fn(u32) -> String,
    scrolled: bool,
) -> u64 {
    let (view, cx) = open_graph_with_labels(cx, WIDE, name);
    let graph: Entity<GraphView> = view.read_with(cx, |m, _| m.graph().unwrap());
    let redraw = |cx: &mut VisualTestContext| {
        graph.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    for _ in 0..4 {
        redraw(cx);
    }
    if !scrolled {
        return allocations(|| redraw(cx));
    }
    for _ in 0..2 {
        graph.update(cx, |g, cx| g.scroll_by(34., cx));
        cx.run_until_parked();
    }
    allocations(|| {
        graph.update(cx, |g, cx| g.scroll_by(-34., cx));
        cx.run_until_parked();
    })
}

#[gpui::test]
fn labels_cut_in_the_middle_are_not_cut_again_when_their_rows_scroll_back_into_view(
    cx: &mut TestAppContext,
) {
    let n = redraw_with_labels(
        cx,
        |n| format!("origin/feature/selection-hide-solo-{n:02}"),
        true,
    );
    eprintln!("ALLOC scrolled back by a row, labels cut in the middle: {n}");
    assert!(
        n <= SCROLLED_BACK_BOUND,
        "scrolled back: {n} allocations, bound {SCROLLED_BACK_BOUND}"
    );
}

#[gpui::test]
fn a_redraw_of_labels_cut_in_the_middle_costs_no_more_than_one_of_labels_that_fit(
    cx: &mut TestAppContext,
) {
    // The column is 184 wide: room for about 23 characters. The long names are cut, the short
    // ones fit; every label has a name of its own, so no text is shared between rows.
    let fits = redraw_with_labels(cx, |n| format!("topic-{n:02}"), false);
    let cut = redraw_with_labels(
        cx,
        |n| format!("origin/feature/selection-hide-solo-{n:02}"),
        false,
    );
    eprintln!("ALLOC labels that fit: {fits}, labels cut in the middle: {cut}");
    assert!(
        cut <= fits + 5,
        "cut labels cost {cut} allocations in a redraw, labels that fit {fits}"
    );
}

/// The allocations of one redraw of the graph, after a few that warm the caches, with the left
/// panel open or collapsed to its strip.
fn one_redraw(cx: &mut TestAppContext, window_size: (f32, f32), left_open: bool) -> u64 {
    let (view, cx) = open_graph(cx, window_size);
    if !left_open {
        view.update(cx, |m, cx| m.set_left_panel_open(false, cx));
        cx.run_until_parked();
    }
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

/// The allocations of a redraw of the graph with the uncommitted row in the list, scrolled so
/// that the row is half in view (the lines leave it out in two pieces).
fn redraw_with_the_uncommitted_row(cx: &mut TestAppContext, window_size: (f32, f32)) -> u64 {
    let (view, cx) = open_graph(cx, window_size);
    let graph: Entity<GraphView> = view.read_with(cx, |m, _| m.graph().unwrap());
    show_dirty(&graph, cx);
    graph.update(cx, |g, cx| g.scroll_by(17., cx));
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
fn the_uncommitted_rows_gap_in_the_edges_costs_no_allocation(cx: &mut TestAppContext) {
    let n = redraw_with_the_uncommitted_row(cx, WIDE);
    eprintln!("ALLOC wide, uncommitted row half in view: {n}");
    assert!(
        n <= WIDE_UNCOMMITTED_BOUND,
        "wide with the uncommitted row: {n} allocations, bound {WIDE_UNCOMMITTED_BOUND}"
    );
}

#[gpui::test]
fn one_redraw_of_the_wide_graph_stays_within_its_bound(cx: &mut TestAppContext) {
    let n = one_redraw(cx, WIDE, true);
    eprintln!("ALLOC wide: {n}");
    assert!(n <= WIDE_BOUND, "wide: {n} allocations, bound {WIDE_BOUND}");
}

#[gpui::test]
fn one_redraw_of_the_compact_graph_stays_within_its_bound(cx: &mut TestAppContext) {
    let n = one_redraw(cx, COMPACT, true);
    eprintln!("ALLOC compact: {n}");
    assert!(
        n <= COMPACT_BOUND,
        "compact: {n} allocations, bound {COMPACT_BOUND}"
    );
}

#[gpui::test]
fn one_redraw_of_the_wide_graph_with_the_left_panel_collapsed_stays_within_its_bound(
    cx: &mut TestAppContext,
) {
    let n = one_redraw(cx, WIDE, false);
    eprintln!("ALLOC wide, left panel collapsed: {n}");
    assert!(
        n <= WIDE_COLLAPSED_BOUND,
        "wide, left collapsed: {n} allocations, bound {WIDE_COLLAPSED_BOUND}"
    );
}

#[gpui::test]
fn one_redraw_of_the_compact_graph_with_the_left_panel_collapsed_stays_within_its_bound(
    cx: &mut TestAppContext,
) {
    let n = one_redraw(cx, COMPACT, false);
    eprintln!("ALLOC compact, left panel collapsed: {n}");
    assert!(
        n <= COMPACT_COLLAPSED_BOUND,
        "compact, left collapsed: {n} allocations, bound {COMPACT_COLLAPSED_BOUND}"
    );
}

/// The bounds on one redraw of the full window, 500 commits, in each layout and with the left
/// panel open or collapsed to its strip: what this test measured last, plus 5.
///
/// The history of the figures (wide / compact, left panel open): 2641 / 1965 in 0.5.0 (`43bf659e`);
/// 2713 / 2036 with the side panels' strips and collapse controls (`c1a84306`); 2715 / 2039 with
/// the graph's column edges (`721b0bf4`); 2459 / 1784 once an icon's path is built once per place
/// and kept (a cache of two generations of 128), an icon is its own small element instead of a
/// canvas with two boxed closures, and the panels' click listeners are not boxed a second time.
/// With the left panel collapsed: 2230 / 1555 (2298 / 1622 at `721b0bf4`, measured with this test).
/// In round 0.6.2 the move of the GPUI pin to `8033604e` alone took them to 1866 / 1348, and to
/// 1682 / 1165 with the left panel collapsed.
///
/// What is left is GPUI's own work for the 30 or so rows in view (elements, their children and
/// styles, text shaping, the painted paths binned for the display), the labels and the
/// `debug_selector` strings that exist only in this test build, and the paint of each icon's path
/// (GPUI bins it into tiles on every frame).
const WIDE_BOUND: u64 = 1866 + 5;
const COMPACT_BOUND: u64 = 1348 + 5;
const WIDE_COLLAPSED_BOUND: u64 = 1682 + 5;
const COMPACT_COLLAPSED_BOUND: u64 = 1165 + 5;

/// One redraw of the one-column graph (what the graph is while a diff is open beside it), drawn
/// in the wide window, after a few that warm the caches.
fn one_redraw_of_one_column(cx: &mut TestAppContext) -> u64 {
    let (view, cx) = open_graph(cx, WIDE);
    let graph: Entity<GraphView> = view.read_with(cx, |m, _| m.graph().unwrap());
    graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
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
fn one_redraw_of_the_one_column_graph_stays_within_its_bound(cx: &mut TestAppContext) {
    let n = one_redraw_of_one_column(cx);
    eprintln!("ALLOC one-column: {n}");
    assert!(
        n <= ONE_COLUMN_BOUND,
        "one-column: {n} allocations, bound {ONE_COLUMN_BOUND}"
    );
}

/// The bound on one redraw of the one-column graph, as the others: measured, plus 5. 1495 on the
/// iteration branch of fix round 0.6.1 before the row menu (`42389c9d`); 1496 with it, the one
/// boxed listener that hears the right-click (fix round 0.6.1, package P1). The full graph pays
/// for that listener with the edges' hitboxes copied instead of shared (`b4e2ec3f`); this
/// layout has no edges to take it from. 1125 with the GPUI pin of round 0.6.2.
const ONE_COLUMN_BOUND: u64 = 1125 + 5;
/// A redraw with the uncommitted row half scrolled out, plus 5: the gap must cost no allocation.
/// 2582 at the base of fix round 0.6.1, before the lines left that row out, and no more after it;
/// 1968 with the GPUI pin of round 0.6.2.
const WIDE_UNCOMMITTED_BOUND: u64 = 1968 + 5;
/// A redraw after the list scrolled back by a row, with 38-character branch names that the chips
/// cut: measured, plus 5. The cuts are made once for a row text that the cache keeps, so scrolling
/// back must not make them again. 3707 in fix round 0.6.1, which is also what the names drawn whole
/// and ellipsised at their end cost before the labels were cut (over 3750 without the memo); 2860
/// with the GPUI pin of round 0.6.2 (2908 without the memo).
const SCROLLED_BACK_BOUND: u64 = 2860 + 5;

// ---- the pointer on an edge does not redraw the graph ----------------------------------------------

/// A redraw of the graph costs thousands of allocations (see the bounds above); an event that
/// does not redraw costs a handful. Anything under this per move is "no redraw".
const NO_REDRAW: u64 = 6;
/// What a move that does redraw costs at least, in this window.
const A_REDRAW: u64 = 1_000;

fn strip_at(cx: &mut VisualTestContext) -> Point<Pixels> {
    let strip = cx.debug_bounds("graph-column-resize").expect("a strip");
    let row = cx.debug_bounds("graph-row-3").expect("a row");
    point(strip.center().x, row.center().y)
}

fn moves(cx: &mut VisualTestContext, to: &[Point<Pixels>]) -> u64 {
    allocations(|| {
        for at in to {
            cx.simulate_mouse_move(*at, None, Modifiers::none());
        }
        cx.run_until_parked();
    })
}

#[gpui::test]
fn many_moves_resting_on_an_edge_do_not_redraw_the_graph(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let on = strip_at(cx);
    // Onto the edge (one redraw: the line appears), then rest on it and warm up.
    moves(cx, &[on]);
    moves(cx, &[on + point(px(1.), px(0.))]);
    let resting: Vec<_> = (0..20)
        .map(|i| point(on.x + px((i % 3) as f32 - 1.), on.y + px((i % 7) as f32)))
        .collect();
    let n = moves(cx, &resting);
    eprintln!("ALLOC 20 moves resting on an edge: {n}");
    assert!(
        n <= NO_REDRAW * 20,
        "20 moves resting on an edge cost {n} allocations: the graph was redrawn"
    );
}

#[gpui::test]
fn a_move_onto_an_edge_and_a_move_off_it_redraw_once_each(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let on = strip_at(cx);
    let away = point(px(2.), px(2.));
    // Warm up with one round trip.
    moves(cx, &[on]);
    moves(cx, &[away]);
    let onto = moves(cx, &[on]);
    let off = moves(cx, &[away]);
    eprintln!("ALLOC onto an edge: {onto}, off it: {off}");
    assert!(
        onto >= A_REDRAW,
        "onto an edge costs {onto}: no redraw, no line"
    );
    assert!(
        off >= A_REDRAW,
        "off an edge costs {off}: no redraw, the line stays"
    );
    // Once each: a second frame would double it.
    assert!(onto <= 3000 && off <= 3000, "onto {onto}, off {off}");
}

#[gpui::test]
fn moves_over_rows_away_from_every_edge_do_not_redraw_from_the_edges(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    // Inside the message cell of one row, far from every strip.
    let row = cx.debug_bounds("graph-row-3-message").expect("a cell");
    let y = row.center().y;
    let at = |i: usize| point(row.left() + px(40. + 5. * i as f32), y);
    moves(cx, &[at(0)]);
    moves(cx, &[at(1)]);
    let all: Vec<_> = (2..22).map(at).collect();
    let n = moves(cx, &all);
    eprintln!("ALLOC 20 moves over a row: {n}");
    assert!(
        n <= NO_REDRAW * 20,
        "20 moves over a row cost {n} allocations: the graph was redrawn"
    );
}

// ---- an open menu with a submenu does not redraw while the pointer rests -------------------------

/// The row menu of a commit with five branches is open with a submenu shown, and the pointer
/// rests on the submenu's item: once the wait to open it is over, nothing draws again, neither
/// as time passes nor on small moves over the same item.
#[gpui::test]
fn an_open_submenu_under_a_resting_pointer_does_not_redraw(cx: &mut TestAppContext) {
    let refs = (0..5)
        .map(|n| GitRef {
            kind: RefKind::LocalBranch,
            name: format!("b{n}"),
            target: oid(0),
            is_checked_out: false,
        })
        .collect();
    let (view, cx) = open_graph_with_refs(cx, WIDE, refs);
    let row = cx.debug_bounds("graph-row-0").expect("a row");
    let at = point(row.right() - px(60.), row.center().y);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |m, _| m.file_menu().is_some()),
        "the menu is open"
    );
    let item = cx
        .debug_bounds("context-menu-item-0")
        .expect("an item")
        .center();
    moves(cx, &[item]);
    cx.advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("context-menu-submenu").is_some(),
        "the submenu is shown"
    );
    moves(cx, &[item + point(px(1.), px(0.))]);
    let waited = allocations(|| {
        cx.advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    });
    let resting: Vec<_> = (0..20)
        .map(|i| {
            point(
                item.x + px((i % 3) as f32 - 1.),
                item.y + px((i % 5) as f32 - 2.),
            )
        })
        .collect();
    let moved = moves(cx, &resting);
    eprintln!("ALLOC open submenu, 2 s resting: {waited}, 20 moves on its item: {moved}");
    assert!(
        waited <= NO_REDRAW,
        "time passing redrew: {waited} allocations"
    );
    assert!(
        moved <= NO_REDRAW * 20,
        "20 moves resting on the item cost {moved} allocations: something redrew"
    );
}
