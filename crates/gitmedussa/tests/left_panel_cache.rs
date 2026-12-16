//! The left panel is drawn from GPUI's cache while nothing in it changed: a frame in which only the
//! graph scrolled does not build the panel again (about a fifth of a scrolled frame's work on the
//! large repository, `graph_scroll_cost.rs`). Everything that changes the panel still draws it
//! again, in the same frame as before: its own state (hover, filter, folds, its scroll, focus),
//! what the graph tells it (the selected commit, the hidden branches, new refs), and its size (a
//! resize of the window, a drag of its edge, a collapse and an open).
//!
//! "Drawn again" is counted with [`PanelView::renders`]: a frame that calls the panel's `render`
//! builds it from its state as it is then, so it cannot be stale.

mod common;
mod divider_common;

use common::*;
use divider_common::{press_and_move, release, wheel};
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, PanelBackend, PanelView, Session,
    StartState, TrackingSink,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{point, px, size, Entity, Modifiers, TestAppContext, VisualTestContext};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

struct Fake;

impl PanelBackend for Fake {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _: &Path,
        _: Option<String>,
        _: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        sink(Ok(Tracking::empty()));
        Some(Box::new(()))
    }
}

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

fn refs() -> Vec<GitRef> {
    let mut refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 5, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
        git_ref(RefKind::Tag, "v1", 9, false),
    ];
    // Enough branches for the panel's own list to scroll.
    refs.extend((0..60).map(|n| git_ref(RefKind::LocalBranch, &format!("topic-{n:02}"), n, false)));
    refs
}

struct Rig {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    panel: Entity<PanelView>,
    tx: UnboundedSender<LoadEvent<CommitBatch>>,
}

/// A window of 1280 x 800 on a history of 400 commits, so that the graph scrolls, with `refs()`.
fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    cx.update(gitmedussa::bind_text_input_keys);
    cx.update(gitmedussa::bind_main_keys);
    let (tx, session) = Session::injected();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1280.), px(800.)));
    main.update(cx, |main, cx| main.set_panel_backend(Arc::new(Fake), cx));
    let mut builder = CommitBatchBuilder::new();
    for event in [
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 400, 400)),
        LoadEvent::RefsKnown(refs()),
    ] {
        tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().expect("a graph"));
    let panel = main.read_with(cx, |m, _| m.left_panel().expect("a panel"));
    (
        Rig {
            main,
            graph,
            panel,
            tx,
        },
        cx,
    )
}

fn renders(rig: &Rig, cx: &mut VisualTestContext) -> u64 {
    rig.panel.read_with(cx, |p, _| p.renders())
}

/// Runs `change` and says whether the panel was drawn again by the frames it caused.
fn redraws(
    rig: &Rig,
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut VisualTestContext),
) -> bool {
    let before = renders(rig, cx);
    change(cx);
    cx.run_until_parked();
    renders(rig, cx) > before
}

fn row_of(rig: &Rig, cx: &mut VisualTestContext, label: &str) -> usize {
    rig.panel.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    })
}

fn row_bounds(cx: &mut VisualTestContext, ix: usize) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(leak(format!("lp-row-{ix}")))
}

/// What the panel shows: where each row and its marks are drawn, and the boxes painted inside it.
fn drawn(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = rig.panel.read_with(cx, |p, _| p.rows().len());
    let mut seen = Vec::new();
    for selector in [
        "left-panel",
        "lp-list",
        "lp-scrollbar",
        "lp-hidden-note",
        "lp-filter",
    ] {
        seen.push(format!("{selector} {:?}", cx.debug_bounds(selector)));
    }
    for ix in 0..rows {
        for kind in [
            "lp-row",
            "lp-eye",
            "lp-tick",
            "lp-count",
            "lp-ahead",
            "lp-behind",
        ] {
            if let Some(bounds) = cx.debug_bounds(leak(format!("{kind}-{ix}"))) {
                seen.push(format!("{kind}-{ix} {bounds:?}"));
            }
        }
    }
    if let Some(panel) = cx.debug_bounds("left-panel") {
        let quads = cx.update(|window, _| window.painted_quads());
        let scale = cx.update(|window, _| window.scale_factor());
        let (left, right) = (
            f32::from(panel.left()) * scale,
            f32::from(panel.right()) * scale,
        );
        seen.extend(
            quads
                .iter()
                .filter(|q| {
                    let x = q.bounds.origin.x.0;
                    x >= left && x < right
                })
                // The draw order is left out: a frame drawn from the cache may number it anew.
                .map(|q| {
                    format!(
                        "quad {:?} {:?} {:?} {:?} {:?}",
                        q.bounds, q.background, q.border_color, q.border_widths, q.content_mask
                    )
                }),
        );
    }
    seen
}

/// The oracle for the cache: what the panel shows now is what a frame that builds everything
/// again (a refresh, which no cache survives) shows.
fn assert_fresh(rig: &Rig, cx: &mut VisualTestContext) {
    let now = drawn(rig, cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let rebuilt = drawn(rig, cx);
    assert_eq!(now, rebuilt, "the panel showed something stale");
}

#[gpui::test]
fn a_frame_in_which_only_the_graph_scrolled_does_not_draw_the_panel_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // Warm: the panel's after-draw work (the ahead and behind step) has settled.
    for _ in 0..3 {
        rig.graph.update(cx, |g, cx| g.scroll_by(20., cx));
        cx.run_until_parked();
    }
    let top = rig.graph.read_with(cx, |g, _| g.scroll_top());
    let before = renders(&rig, cx);
    for _ in 0..10 {
        rig.graph.update(cx, |g, cx| g.scroll_by(20., cx));
        cx.run_until_parked();
    }
    assert!(
        rig.graph.read_with(cx, |g, _| g.scroll_top()) > top,
        "the graph scrolled"
    );
    assert_eq!(
        renders(&rig, cx),
        before,
        "the panel was built again in frames where only the graph scrolled"
    );
    assert_fresh(&rig, cx);
    // What the panel drew is still there to be clicked: a click on a branch's row selects its
    // commit in the graph.
    let main = row_of(&rig, cx, "main");
    let at = row_bounds(cx, main)
        .expect("the main row is drawn")
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(0))
    );
}

#[gpui::test]
fn the_panel_is_drawn_again_when_the_graph_selects_another_commit(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // A click gives the graph the keyboard (a change of focus redraws everything); the arrow key
    // after it changes only the selection, which the graph tells the panel.
    let at = cx.debug_bounds("graph-row-8").expect("a row").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(redraws(&rig, cx, |cx| cx.simulate_keystrokes("down")));
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.selected_commit()),
        Some(oid(9))
    );
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn the_panel_is_drawn_again_when_the_graph_hides_a_branch_and_shows_the_note(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    assert!(cx.debug_bounds("lp-hidden-note").is_none());
    let graph = rig.graph.clone();
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(redraws(&rig, cx, |cx| {
        graph.update(cx, |g, cx| g.hide(&feature, cx));
    }));
    assert!(
        cx.debug_bounds("lp-hidden-note").is_some(),
        "the \"1 branch hidden\" row is drawn"
    );
    assert!(redraws(&rig, cx, |cx| {
        graph.update(cx, |g, cx| g.show_all(cx));
    }));
    assert!(cx.debug_bounds("lp-hidden-note").is_none());
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn new_refs_and_a_new_head_announced_by_the_load_are_drawn(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let mut after = refs();
    after[0].is_checked_out = false;
    after.push(git_ref(RefKind::LocalBranch, "brand-new", 3, true));
    let tx = rig.tx.clone();
    assert!(redraws(&rig, cx, |_| {
        tx.unbounded_send(LoadEvent::RefsKnown(after)).unwrap();
    }));
    let ix = row_of(&rig, cx, "brand-new");
    assert!(
        row_bounds(cx, ix).is_some(),
        "the new branch's row is drawn"
    );
    assert!(
        cx.debug_bounds(leak(format!("lp-tick-{ix}"))).is_some(),
        "the tick is drawn on the new HEAD"
    );
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn hover_filter_and_folds_draw_the_panel_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // Hover: the eye of the row under the pointer.
    let ix = row_of(&rig, cx, "a");
    let at = row_bounds(cx, ix).expect("drawn").center();
    assert!(redraws(&rig, cx, |cx| {
        cx.simulate_mouse_move(at, None, Modifiers::none())
    }));
    assert!(
        cx.debug_bounds(leak(format!("lp-eye-{ix}"))).is_some(),
        "the eye shows"
    );
    // A fold: the LOCAL section closes.
    let local = row_of(&rig, cx, "LOCAL");
    let at = row_bounds(cx, local).expect("drawn").center();
    assert!(redraws(&rig, cx, |cx| cx.simulate_click(at, Modifiers::none())));
    let tags = row_of(&rig, cx, "TAGS");
    assert!(row_bounds(cx, tags).is_some());
    assert_eq!(row_of(&rig, cx, "REMOTE"), local + 1, "LOCAL is folded");
    // The filter: typing in the box.
    let input = cx
        .debug_bounds("lp-filter")
        .expect("the filter box")
        .center();
    cx.simulate_click(input, Modifiers::none());
    cx.run_until_parked();
    assert!(redraws(&rig, cx, |cx| cx.simulate_input("topic-07")));
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.filter_text().to_string()),
        "topic-07"
    );
    let found = row_of(&rig, cx, "topic-07");
    assert!(row_bounds(cx, found).is_some(), "the match is drawn");
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn the_panel_s_own_scroll_draws_it_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let list = cx.debug_bounds("lp-list").expect("the list").center();
    assert!(row_bounds(cx, 0).is_some());
    assert!(redraws(&rig, cx, |cx| wheel(cx, list, 600.)));
    assert!(row_bounds(cx, 0).is_none(), "the first row scrolled out");
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn a_resize_a_drag_of_the_edge_and_a_collapse_draw_the_panel_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    assert!(redraws(&rig, cx, |cx| cx.simulate_resize(size(px(1200.), px(700.)))));
    let width = |cx: &mut VisualTestContext| cx.debug_bounds("lp-list").expect("drawn").size.width;
    let before = width(cx);
    let from = cx
        .debug_bounds("left-panel-resize")
        .expect("the edge")
        .center();
    let to = point(from.x + px(60.), from.y);
    assert!(redraws(&rig, cx, |cx| {
        press_and_move(cx, from, &[to]);
        release(cx, to);
    }));
    assert!(width(cx) > before, "the list follows the panel's new width");
    let main = rig.main.clone();
    main.update(cx, |m, cx| m.set_left_panel_open(false, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("lp-list").is_none());
    assert!(redraws(&rig, cx, |cx| {
        main.update(cx, |m, cx| m.set_left_panel_open(true, cx))
    }));
    assert!(cx.debug_bounds("lp-list").is_some());
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn a_scale_change_draws_the_panel_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    assert!(redraws(&rig, cx, |cx| cx.simulate_scale_factor_change(1.5)));
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn the_thumb_of_the_panel_s_scrollbar_lights_up_and_goes_out_with_the_pointer(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    let track = cx
        .debug_bounds("lp-scrollbar")
        .expect("the panel's scrollbar");
    // The thumb starts at the top of the track: the pointer comes from the graph onto it.
    let on_thumb = point(track.center().x, track.top() + px(6.));
    let graph = cx.debug_bounds("graph-row-3").expect("a row").center();
    cx.simulate_mouse_move(graph, None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(on_thumb, None, Modifiers::none());
    cx.run_until_parked();
    assert_fresh(&rig, cx);
    cx.simulate_mouse_move(graph, None, Modifiers::none());
    cx.run_until_parked();
    assert_fresh(&rig, cx);
}
