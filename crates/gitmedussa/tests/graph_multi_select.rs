//! Selecting several commits in the graph (DES-0137, DES-0156): Cmd-click (Ctrl-click on
//! Windows) adds or removes a commit, Shift-click selects the rows from the anchor, a plain click
//! and the arrow keys go back to one commit, Escape clears all. The comparison's ends go by
//! position: the lowest row is the oldest. On GPUI's test platform.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    Comparison, GraphView, MainView, Selection, SelectionChanged, Session, StartState,
    open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{
    Bounds, Entity, Hsla, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    TestAppContext,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;
type Seen = Rc<RefCell<Vec<Option<Selection>>>>;

fn history(commits: u32, work_tree: bool) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(work_tree, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, commits)),
    ]
}

struct Open<'a> {
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    seen: Seen,
    _tx: Tx,
    _view: Entity<MainView>,
}

fn open(cx: &mut TestAppContext, events: Vec<LoadEvent<CommitBatch>>) -> Open<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let work_tree = has_work_tree(&events);
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = view.read_with(cx, |m, _| m.graph().unwrap());
    if work_tree {
        show_dirty(&graph, cx);
    }
    let seen: Seen = Rc::default();
    let s = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, e: &SelectionChanged, _| {
            s.borrow_mut().push(e.0);
        })
        .detach();
    });
    Open {
        graph,
        cx,
        seen,
        _tx: tx,
        _view: view,
    }
}

fn row(n: u32) -> &'static str {
    leak(format!("graph-row-{n}"))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn click_with(cx: &mut VisualTestContext, selector: &'static str, modifiers: Modifiers) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, modifiers);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    click_with(cx, selector, Modifiers::none());
}

fn secondary(cx: &mut VisualTestContext) -> Modifiers {
    cx.update(|_, cx| Modifiers::secondary_key(cx))
}

fn cmd_click(cx: &mut VisualTestContext, selector: &'static str) {
    let m = secondary(cx);
    click_with(cx, selector, m);
}

fn shift_click(cx: &mut VisualTestContext, selector: &'static str) {
    click_with(cx, selector, Modifiers::shift());
}

impl Open<'_> {
    fn selection(&mut self) -> Option<Selection> {
        self.graph.read_with(self.cx, |g, _| g.selection())
    }

    fn picked(&mut self, rows: std::ops::Range<u32>) -> Vec<u32> {
        self.graph.read_with(self.cx, |g, _| {
            rows.filter(|&r| g.is_row_selected(r)).collect()
        })
    }

    fn last_seen(&self) -> Option<Option<Selection>> {
        self.seen.borrow().last().copied()
    }
}

fn several(oldest: u32, newest: u32, count: u32) -> Option<Selection> {
    Some(Selection::Several(Comparison {
        oldest,
        newest,
        count,
    }))
}

#[gpui::test]
fn cmd_click_adds_a_second_commit_and_the_selection_is_a_comparison(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    cmd_click(o.cx, row(5));
    // The lowest row is the oldest end.
    assert_eq!(o.selection(), several(5, 2, 2));
    assert_eq!(o.picked(0..50), vec![2, 5]);
    assert_eq!(o.last_seen(), Some(several(5, 2, 2)));
    // A third commit above both moves the newest end.
    cmd_click(o.cx, row(0));
    assert_eq!(o.selection(), several(5, 0, 3));
    assert_eq!(o.picked(0..50), vec![0, 2, 5]);
}

#[gpui::test]
fn cmd_click_on_a_selected_row_removes_only_it_and_one_left_is_a_single_selection(
    cx: &mut TestAppContext,
) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    cmd_click(o.cx, row(5));
    cmd_click(o.cx, row(7));
    assert_eq!(o.selection(), several(7, 2, 3));
    cmd_click(o.cx, row(5));
    assert_eq!(o.selection(), several(7, 2, 2));
    assert_eq!(o.picked(0..50), vec![2, 7]);
    cmd_click(o.cx, row(7));
    assert_eq!(o.selection(), Some(Selection::Commit(2)));
    assert_eq!(o.last_seen(), Some(Some(Selection::Commit(2))));
    assert_eq!(o.picked(0..50), vec![2]);
    // The last one taken out leaves nothing.
    cmd_click(o.cx, row(2));
    assert_eq!(o.selection(), None);
    assert_eq!(o.picked(0..50), Vec::<u32>::new());
}

#[gpui::test]
fn cmd_click_with_nothing_selected_selects_that_commit(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    cmd_click(o.cx, row(4));
    assert_eq!(o.selection(), Some(Selection::Commit(4)));
}

#[gpui::test]
fn two_quick_cmd_clicks_on_a_row_add_it_and_take_it_out_again(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    let m = secondary(o.cx);
    let at = bounds(o.cx, row(5)).center();
    for click_count in [1, 2] {
        o.cx.simulate_event(MouseDownEvent {
            position: at,
            modifiers: m,
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
        o.cx.simulate_event(MouseUpEvent {
            position: at,
            modifiers: m,
            button: MouseButton::Left,
            click_count,
        });
        o.cx.run_until_parked();
    }
    assert_eq!(o.selection(), Some(Selection::Commit(2)));
}

#[gpui::test]
fn the_uncommitted_row_cannot_be_added(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    cmd_click(o.cx, row(5));
    cmd_click(o.cx, "wip-row");
    assert_eq!(o.selection(), several(5, 2, 2));
}

#[gpui::test]
fn shift_click_selects_every_row_from_the_anchor(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(3));
    shift_click(o.cx, row(8));
    assert_eq!(o.selection(), several(8, 3, 6));
    assert_eq!(o.picked(0..50), vec![3, 4, 5, 6, 7, 8]);
    // The anchor stays: a second Shift-click makes the range from it again.
    shift_click(o.cx, row(1));
    assert_eq!(o.selection(), several(3, 1, 3));
    assert_eq!(o.picked(0..50), vec![1, 2, 3]);
}

#[gpui::test]
fn a_cmd_click_moves_the_anchor(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(3));
    cmd_click(o.cx, row(10));
    shift_click(o.cx, row(12));
    assert_eq!(o.selection(), several(12, 10, 3));
    assert_eq!(o.picked(0..50), vec![10, 11, 12]);
}

#[gpui::test]
fn a_shift_range_to_the_uncommitted_row_skips_it(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(3));
    shift_click(o.cx, "wip-row");
    assert_eq!(o.selection(), several(3, 0, 4));
    assert_eq!(o.picked(0..50), vec![0, 1, 2, 3]);
}

#[gpui::test]
fn shift_click_with_nothing_selected_selects_that_commit(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    shift_click(o.cx, row(6));
    assert_eq!(o.selection(), Some(Selection::Commit(6)));
}

#[gpui::test]
fn a_plain_click_on_one_of_several_selects_just_it(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    shift_click(o.cx, row(6));
    click(o.cx, row(4));
    assert_eq!(o.selection(), Some(Selection::Commit(4)));
    assert_eq!(o.picked(0..50), vec![4]);
    assert_eq!(o.last_seen(), Some(Some(Selection::Commit(4))));
}

#[gpui::test]
fn down_and_up_go_back_to_one_commit_next_to_the_last_clicked(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    cmd_click(o.cx, row(5));
    o.cx.simulate_keystrokes("down");
    assert_eq!(o.selection(), Some(Selection::Commit(6)));
    assert_eq!(o.picked(0..50), vec![6]);
    click(o.cx, row(9));
    shift_click(o.cx, row(12));
    o.cx.simulate_keystrokes("up");
    assert_eq!(o.selection(), Some(Selection::Commit(11)));
}

#[gpui::test]
fn escape_clears_the_whole_selection(cx: &mut TestAppContext) {
    let mut o = open(cx, history(50, true));
    click(o.cx, row(2));
    shift_click(o.cx, row(6));
    o.cx.simulate_keystrokes("escape");
    assert_eq!(o.selection(), None);
    assert_eq!(o.picked(0..50), Vec::<u32>::new());
    assert_eq!(o.last_seen(), Some(None));
}

#[gpui::test]
fn a_shift_range_over_rows_scrolled_out_of_view_holds_them_all(cx: &mut TestAppContext) {
    let mut o = open(cx, history(3000, false));
    click(o.cx, row(0));
    o.graph.update(o.cx, |g, cx| g.scroll_to_row(2800, cx));
    o.cx.run_until_parked();
    shift_click(o.cx, row(2805));
    assert_eq!(o.selection(), several(2805, 0, 2806));
    assert_eq!(o.picked(0..3000).len(), 2806);
}

fn washes(cx: &mut VisualTestContext, row_bounds: Bounds<Pixels>) -> usize {
    let f = |p: Pixels| f32::from(p);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|q| {
                let b = q.bounds;
                (b.origin.x.0 / scale - f(row_bounds.left())).abs() < 0.01
                    && (b.origin.y.0 / scale - f(row_bounds.top())).abs() < 0.01
                    && (b.size.width.0 / scale - f(row_bounds.size.width)).abs() < 0.01
                    && (b.size.height.0 / scale - f(row_bounds.size.height)).abs() < 0.01
                    && q.background
                        .as_solid()
                        .is_some_and(|c: Hsla| (c.a - 0.17).abs() < 0.01 && c.h > 0.4 && c.h < 0.5)
            })
            .count()
    })
}

#[gpui::test]
fn every_selected_row_is_washed_in_the_full_graph(cx: &mut TestAppContext) {
    let o = open(cx, history(50, true));
    click(o.cx, row(2));
    cmd_click(o.cx, row(5));
    let (b2, b3, b5) = (
        bounds(o.cx, row(2)),
        bounds(o.cx, row(3)),
        bounds(o.cx, row(5)),
    );
    assert_eq!(washes(o.cx, b2), 1);
    assert_eq!(washes(o.cx, b3), 0);
    assert_eq!(washes(o.cx, b5), 1);
}
