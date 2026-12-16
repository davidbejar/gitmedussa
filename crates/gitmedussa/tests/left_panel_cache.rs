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
use gitmedussa_core::panel::{AheadBehind, Tracking, TrackingMode, TrackingPolicy, UpstreamState};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{
    point, px, size, Entity, Focusable, Modifiers, MouseButton, TestAppContext, VisualTestContext,
};
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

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
    open_with(cx, Arc::new(Fake))
}

fn open_with(
    cx: &mut TestAppContext,
    backend: Arc<dyn PanelBackend>,
) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    cx.update(gitmedussa::bind_text_input_keys);
    cx.update(gitmedussa::bind_main_keys);
    cx.update(gitmedussa::bind_menu_keys);
    cx.update(gitmedussa::bind_overlay_keys);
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
    main.update(cx, |main, cx| main.set_panel_backend(backend, cx));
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

// ---- the panel still answers the pointer and the keys on frames that did not build it ----------

/// Frames in which only the graph scrolled, after the panel's work after a draw has settled: the
/// panel must not be built in any of them (so what follows is tried on a replayed frame).
fn cached_frames(rig: &Rig, cx: &mut VisualTestContext) {
    for _ in 0..3 {
        rig.graph.update(cx, |g, cx| g.scroll_by(20., cx));
        cx.run_until_parked();
    }
    let before = renders(rig, cx);
    for _ in 0..6 {
        rig.graph.update(cx, |g, cx| g.scroll_by(20., cx));
        cx.run_until_parked();
    }
    assert_eq!(
        renders(rig, cx),
        before,
        "a frame in which only the graph scrolled built the panel"
    );
}

fn eye_of(cx: &mut VisualTestContext, ix: usize) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(leak(format!("lp-eye-{ix}")))
}

#[gpui::test]
fn on_replayed_frames_hover_shows_the_eye_and_its_tooltip_comes_after_the_delay(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let ix = row_of(&rig, cx, "a");
    let at = row_bounds(cx, ix).expect("drawn").center();
    assert!(redraws(&rig, cx, |cx| {
        cx.simulate_mouse_move(at, None, Modifiers::none())
    }));
    let eye = eye_of(cx, ix).expect("the eye shows").center();
    // The eye and the hover stay through frames that replay the panel.
    cached_frames(&rig, cx);
    assert!(
        eye_of(cx, ix).is_some(),
        "the eye vanished on a replayed frame"
    );
    // The pointer rests on the eye: its tooltip comes after the delay, and is still there on
    // replayed frames.
    cx.simulate_mouse_move(eye, None, Modifiers::none());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(cx.debug_bounds("text-tip: Hide from the graph").is_some());
    cached_frames(&rig, cx);
    assert!(
        cx.debug_bounds("text-tip: Hide from the graph").is_some(),
        "the tooltip went on a replayed frame"
    );
    // The pointer goes to the graph: the tooltip and the eye go.
    let away = cx.debug_bounds("centre-slot").expect("the graph").center();
    cx.simulate_mouse_move(away, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert!(cx.debug_bounds("text-tip: Hide from the graph").is_none());
    assert!(eye_of(cx, ix).is_none());
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_the_eye_hides_a_branch_and_a_row_click_still_jumps(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let ix = row_of(&rig, cx, "a");
    let at = row_bounds(cx, ix).expect("drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let eye = eye_of(cx, ix).expect("the eye shows").center();
    cached_frames(&rig, cx);
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert!(cx.debug_bounds("lp-hidden-note").is_some());
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        None,
        "the click on the eye is not a click on the row"
    );
    // The panel was built again for that; the next replayed frames keep the new look.
    cached_frames(&rig, cx);
    assert!(cx.debug_bounds("lp-hidden-note").is_some());
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_a_right_click_opens_the_menu_where_the_pointer_is(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let ix = row_of(&rig, cx, "a");
    let row = row_bounds(cx, ix).expect("drawn");
    let at = point(row.left() + px(40.), row.center().y);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert!(
        rig.main.read_with(cx, |m, _| m.file_menu()).is_some(),
        "the menu did not open"
    );
    let menu = cx.debug_bounds("context-menu").expect("the menu is drawn");
    assert!(
        (menu.origin.x - at.x).abs() < px(2.) && (menu.origin.y - at.y).abs() < px(2.),
        "the menu is at {:?}, the click at {at:?}",
        menu.origin
    );
    // Escape closes it, and the panel behind it is still alive.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.file_menu()).is_none());
    cached_frames(&rig, cx);
    let at = row_bounds(cx, ix).expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(5))
    );
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_the_filter_box_keeps_the_keyboard_and_the_keys_reach_it(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let input = cx
        .debug_bounds("lp-filter")
        .expect("the filter box")
        .center();
    cx.simulate_click(input, Modifiers::none());
    cx.run_until_parked();
    // The keyboard is inside the replayed subtree for these frames.
    cached_frames(&rig, cx);
    cx.simulate_input("topic-07");
    cx.run_until_parked();
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.filter_text().to_string()),
        "topic-07"
    );
    let found = row_of(&rig, cx, "topic-07");
    assert!(row_bounds(cx, found).is_some());
    cached_frames(&rig, cx);
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.filter_text().to_string()),
        "topic-0"
    );
    // Escape clears the text; a second one gives the keyboard back to the graph.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.filter_text().to_string()),
        ""
    );
    cached_frames(&rig, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let graph_has_keys = {
        let graph = rig.graph.clone();
        cx.update(|window, cx| graph.focus_handle(cx).is_focused(window))
    };
    assert!(graph_has_keys, "Escape did not give the keys to the graph");
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_the_panel_scrolls_folds_and_clicks(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    // A fold on a replayed frame.
    let local = row_of(&rig, cx, "LOCAL");
    let at = row_bounds(cx, local).expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(row_of(&rig, cx, "REMOTE"), local + 1, "LOCAL is folded");
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    cached_frames(&rig, cx);
    // The wheel over the list.
    let list = cx.debug_bounds("lp-list").expect("the list").center();
    wheel(cx, list, 600.);
    assert!(row_bounds(cx, 0).is_none(), "the first row scrolled out");
    cached_frames(&rig, cx);
    // A click on a row after the scroll jumps to its commit.
    let topic = row_of(&rig, cx, "topic-30");
    let at = row_bounds(cx, topic)
        .expect("drawn after the scroll")
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(30))
    );
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_the_thumb_of_the_panel_s_scrollbar_drags_the_list(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let track = cx.debug_bounds("lp-scrollbar").expect("the scrollbar");
    let from = point(track.center().x, track.top() + px(6.));
    let to = point(from.x, from.y + px(120.));
    press_and_move(cx, from, &[to]);
    release(cx, to);
    let offset = rig.panel.read_with(cx, |p, _| {
        p.scroll_handle().0.borrow().base_handle.offset().y
    });
    assert!(
        offset < px(0.),
        "the drag did not scroll the list: {offset:?}"
    );
    assert!(row_bounds(cx, 0).is_none());
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_the_divider_beside_the_panel_resizes_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let width = |cx: &mut VisualTestContext| cx.debug_bounds("lp-list").expect("drawn").size.width;
    let before = width(cx);
    let from = cx
        .debug_bounds("left-panel-resize")
        .expect("the edge")
        .center();
    let to = point(from.x + px(60.), from.y);
    press_and_move(cx, from, &[to]);
    release(cx, to);
    assert!(width(cx) > before, "the list did not follow the edge");
    cached_frames(&rig, cx);
    assert_fresh(&rig, cx);
}

#[gpui::test]
fn on_replayed_frames_a_selection_made_in_the_graph_marks_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    // A click on the graph's row 5 selects commit 5, which is feature/a's tip.
    let at = cx.debug_bounds("graph-row-5").expect("a row").center();
    assert!(redraws(&rig, cx, |cx| cx.simulate_click(at, Modifiers::none())));
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.selected_commit()),
        Some(oid(5))
    );
    cached_frames(&rig, cx);
    assert_fresh(&rig, cx);
}

/// Git's stand-in that keeps the sinks (the test answers by hand) and the branches in view it was
/// told of.
#[derive(Default)]
struct Held {
    sinks: Mutex<Vec<gitmedussa::TrackingSink>>,
    focus: Mutex<Vec<Vec<String>>>,
}

impl PanelBackend for Held {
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
        self.sinks.lock().unwrap().push(sink);
        Some(Box::new(()))
    }

    fn focus_tracking(&self, _folder: &Path, branches: Vec<String>) {
        self.focus.lock().unwrap().push(branches);
    }
}

impl Held {
    fn send_last(&self, result: gitmedussa_core::Result<Tracking>) {
        let sinks = self.sinks.lock().unwrap();
        (sinks.last().expect("a step was started"))(result);
    }

    fn last_focus(&self) -> Vec<String> {
        self.focus
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default()
    }
}

#[gpui::test]
fn ahead_and_behind_counts_that_arrive_while_the_panel_is_replayed_are_drawn(
    cx: &mut TestAppContext,
) {
    let held = Arc::new(Held::default());
    let (rig, cx) = open_with(cx, held.clone());
    cached_frames(&rig, cx);
    let ix = row_of(&rig, cx, "a");
    assert!(cx.debug_bounds(leak(format!("lp-ahead-{ix}"))).is_none());
    let states: HashMap<String, UpstreamState> = [(
        "feature/a".to_string(),
        UpstreamState::Counts(AheadBehind {
            ahead: 2,
            behind: 1,
        }),
    )]
    .into();
    assert!(redraws(&rig, cx, |_| {
        held.send_last(Ok(Tracking::from_states(TrackingMode::All, states, false)));
    }));
    assert!(cx.debug_bounds(leak(format!("lp-ahead-{ix}"))).is_some());
    assert!(cx.debug_bounds(leak(format!("lp-behind-{ix}"))).is_some());
    assert_fresh(&rig, cx);
}

/// What the step is told is the branches in view at the moment the view changes, also when the
/// frames after it replay the panel: the panel is built before its list is laid out, so a change
/// of the list's size is seen by a build only after the frame that laid it out.
#[gpui::test]
fn the_step_hears_the_branches_in_view_after_a_resize_and_frames_that_replay_the_panel(
    cx: &mut TestAppContext,
) {
    let held = Arc::new(Held::default());
    let (rig, cx) = open_with(cx, held.clone());
    cached_frames(&rig, cx);
    cx.simulate_resize(size(px(1280.), px(1700.)));
    cx.run_until_parked();
    cached_frames(&rig, cx);
    let told = held.last_focus();
    let drawn_rows: Vec<usize> = (0..rig.panel.read_with(cx, |p, _| p.rows().len()))
        .filter(|ix| cx.debug_bounds(leak(format!("lp-row-{ix}"))).is_some())
        .collect();
    let last_branch = rig.panel.read_with(cx, |p, _| {
        drawn_rows
            .iter()
            .rev()
            .find(|ix| p.rows()[**ix].kind == gitmedussa_core::panel::RowKind::Branch)
            .and_then(|ix| p.rows()[*ix].full_name.clone())
    });
    let last_branch = last_branch.expect("a branch row is drawn");
    assert!(
        told.contains(&last_branch),
        "the step was not told of {last_branch}: {told:?}"
    );
}

/// The thumb draws again once when the pointer comes onto the track and once when it leaves, and
/// never in between or while it rests elsewhere (no frame of its own on every move).
#[gpui::test]
fn the_scrollbar_redraws_its_view_once_when_the_pointer_crosses_the_track(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cached_frames(&rig, cx);
    let track = cx.debug_bounds("lp-scrollbar").expect("the scrollbar");
    let graph = cx.debug_bounds("centre-slot").expect("the graph").center();
    cx.simulate_mouse_move(graph, None, Modifiers::none());
    cx.run_until_parked();
    // Away from the track: moves cost the panel nothing.
    assert!(!redraws(&rig, cx, |cx| {
        for dx in 0..5 {
            cx.simulate_mouse_move(
                graph + point(px(dx as f32), px(0.)),
                None,
                Modifiers::none(),
            );
        }
    }));
    let on = point(track.center().x, track.top() + px(40.));
    assert!(redraws(&rig, cx, |cx| {
        cx.simulate_mouse_move(on, None, Modifiers::none())
    }));
    // On the track, moving along it changes nothing more.
    assert!(!redraws(&rig, cx, |cx| {
        for dy in 0..5 {
            cx.simulate_mouse_move(on + point(px(0.), px(dy as f32)), None, Modifiers::none());
        }
    }));
    assert!(redraws(&rig, cx, |cx| {
        cx.simulate_mouse_move(graph, None, Modifiers::none())
    }));
    assert!(!redraws(&rig, cx, |cx| {
        cx.simulate_mouse_move(graph + point(px(3.), px(0.)), None, Modifiers::none())
    }));
}
