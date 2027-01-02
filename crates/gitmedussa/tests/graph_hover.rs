//! The graph's one tooltip in the full graph: over an avatar (the author, and the co-authors once
//! the reader answers) and over the "+N" chip of the labels (every label of the commit). On
//! GPUI's test platform, with a hand in place of the co-author reader (see `peek_common`).
//!
//! The history is 50 commits, commit `k` at row `k`; commits cycle through Ada Lovelace (rows 0,
//! 3, 6, ..), Grace Hopper and Linus Torvalds. Commit 3 carries three branches, so its labels
//! cell shows one and a "+2" chip; commit 5 carries one.

mod common;
#[path = "common/visual.rs"]
mod visual;

mod peek_common;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    About, GraphView, MainView, PeekWanted, Session, StartState, open_main_window_with_peek,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, ObjectId, PeekAnswer};
use gpui::{Entity, Modifiers, Pixels, Point, TestAppContext, point, px};
use peek_common::{Peek, co_authors, peek};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// The delay of GPUI's own tooltips, which the graph's follows.
const DELAY: Duration = Duration::from_millis(500);

pub struct Rig {
    pub main: Entity<MainView>,
    pub graph: Entity<GraphView>,
    pub peek: Peek,
    pub wants: Rc<RefCell<Vec<Option<ObjectId>>>>,
}

fn refs() -> Vec<GitRef> {
    vec![
        branch("main", 3, true),
        branch("feature/search-index", 3, false),
        branch("release/2.0", 3, false),
        branch("solo", 5, false),
    ]
}

fn load(refs: Vec<GitRef>) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)),
        LoadEvent::RefsKnown(refs),
        LoadEvent::Finished {
            total: 50,
            stashes_unresolved: false,
        },
    ]
}

fn open_with(cx: &mut TestAppContext, refs: Vec<GitRef>) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    for event in load(refs) {
        tx.unbounded_send(event).unwrap();
    }
    std::mem::forget(tx);
    let peek = peek();
    let start = peek.start.clone();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_peek(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            None,
            None,
            start,
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let wants: Rc<RefCell<Vec<Option<ObjectId>>>> = Rc::default();
    let log = wants.clone();
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, event: &PeekWanted, _| {
            log.borrow_mut().push(event.0)
        })
        .detach();
    });
    (
        Rig {
            main,
            graph,
            peek,
            wants,
        },
        cx,
    )
}

fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    open_with(cx, refs())
}

fn centre(cx: &mut VisualTestContext, selector: &str) -> Point<Pixels> {
    cx.debug_bounds(leak(selector.to_string()))
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center()
}

fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

fn wait(cx: &mut VisualTestContext, by: Duration) {
    cx.advance_clock(by);
    cx.run_until_parked();
}

fn lines(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rig.graph.read_with(cx, |g, _| g.tooltip_lines())
}

fn shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("graph-tip").is_some()
}

/// The pointer on the avatar of row `row`, the tooltip about to show.
fn rest_on_avatar(cx: &mut VisualTestContext, row: u32) {
    let at = centre(cx, &format!("graph-row-{row}-avatar"));
    move_to(cx, at);
}

// ---- the avatar --------------------------------------------------------------------------------

#[gpui::test]
fn resting_on_an_avatar_shows_the_author_after_the_usual_delay(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    assert!(!shown(cx), "not at once");
    wait(cx, DELAY - Duration::from_millis(1));
    assert!(!shown(cx), "not before the delay");
    wait(cx, Duration::from_millis(1));
    assert!(shown(cx));
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
}

#[gpui::test]
fn the_tooltip_sits_by_the_pointer(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    let at = centre(cx, "graph-row-3-avatar");
    wait(cx, DELAY);
    let tip = cx.debug_bounds("graph-tip").expect("the tooltip");
    assert!(
        tip.left() >= at.x && tip.left() <= at.x + px(24.),
        "{tip:?}"
    );
    assert!(tip.top() >= at.y && tip.top() <= at.y + px(30.), "{tip:?}");
}

#[gpui::test]
fn passing_over_rows_sends_no_request_and_shows_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    for row in 3..9 {
        rest_on_avatar(cx, row);
        wait(cx, Duration::from_millis(100));
    }
    wait(cx, Duration::from_millis(100));
    assert!(rig.peek.log.requests.borrow().is_empty(), "no request");
    assert!(rig.wants.borrow().is_empty(), "nothing wanted");
    assert!(!shown(cx));
}

#[gpui::test]
fn the_request_is_sent_when_the_tooltip_shows(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY - Duration::from_millis(1));
    assert!(rig.peek.log.requests.borrow().is_empty());
    wait(cx, Duration::from_millis(1));
    assert_eq!(rig.peek.log.commits(), [oid(3)]);
}

#[gpui::test]
fn the_co_authors_join_the_author_when_they_arrive(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
    rig.peek
        .answer_last(cx, &["Claude Opus 5.5", "Grace Hopper"]);
    assert_eq!(
        lines(&rig, cx),
        [
            "Author: Ada Lovelace",
            "Co-authors: Claude Opus 5.5, Grace Hopper"
        ]
    );
    assert!(cx.debug_bounds("graph-tip-co-authors").is_some());
}

#[gpui::test]
fn a_commit_without_co_authors_keeps_the_author_line_alone(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    rig.peek.answer_last(cx, &[]);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
}

#[gpui::test]
fn an_error_answer_keeps_the_author_line_alone_and_raises_no_note(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let (generation, commit) = rig.peek.log.requests.borrow()[0];
    rig.peek.answer(cx, generation, commit, PeekAnswer::Absent);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
    assert_eq!(
        rig.main
            .read_with(cx, |m, _| m.status_note().map(str::to_owned)),
        None
    );
}

#[gpui::test]
fn a_message_that_was_cut_shows_what_is_known(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let (generation, commit) = rig.peek.log.requests.borrow()[0];
    let cut = PeekAnswer::CoAuthors(gitmedussa_core::CoAuthors::MessageTruncated);
    rig.peek.answer(cx, generation, commit, cut);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
}

#[gpui::test]
fn an_answer_for_a_commit_no_longer_hovered_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let (generation, commit) = rig.peek.log.requests.borrow()[0];
    // The pointer goes to the next row's avatar: the tooltip follows at once.
    rest_on_avatar(cx, 4);
    assert_eq!(lines(&rig, cx), ["Author: Grace Hopper"]);
    rig.peek
        .answer(cx, generation, commit, co_authors(&["Somebody"]));
    assert_eq!(lines(&rig, cx), ["Author: Grace Hopper"]);
}

#[gpui::test]
fn an_answer_after_the_pointer_left_shows_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let (generation, commit) = rig.peek.log.requests.borrow()[0];
    let away = centre(cx, "graph-row-3-message");
    move_to(cx, away);
    assert!(!shown(cx));
    rig.peek
        .answer(cx, generation, commit, co_authors(&["Somebody"]));
    assert!(!shown(cx));
    assert!(lines(&rig, cx).is_empty());
}

#[gpui::test]
fn the_tooltip_follows_the_pointer_to_the_next_row_at_once(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let first = cx.debug_bounds("graph-tip").unwrap();
    rest_on_avatar(cx, 4);
    assert!(shown(cx), "no new delay");
    assert_eq!(lines(&rig, cx), ["Author: Grace Hopper"]);
    let second = cx.debug_bounds("graph-tip").unwrap();
    assert!(second.top() > first.top(), "it moved down with the pointer");
    assert_eq!(rig.peek.log.commits(), [oid(3), oid(4)]);
}

#[gpui::test]
fn moving_inside_the_avatar_changes_nothing_and_redraws_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let redraws = Rc::new(RefCell::new(0));
    let counter = redraws.clone();
    let graph = rig.graph.clone();
    cx.update(|_, cx| {
        cx.observe(&graph, move |_, _| *counter.borrow_mut() += 1)
            .detach();
    });
    let at = centre(cx, "graph-row-3-avatar");
    for i in 0..6 {
        move_to(cx, at + point(px((i % 3) as f32), px((i % 2) as f32)));
    }
    assert_eq!(*redraws.borrow(), 0);
    assert_eq!(rig.peek.log.commits(), [oid(3)], "no second request");
}

#[gpui::test]
fn leaving_the_list_hides_it_and_forgets_the_request(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    move_to(cx, point(px(2.), px(2.)));
    assert!(!shown(cx));
    assert_eq!(rig.wants.borrow().last(), Some(&None));
    assert_eq!(rig.peek.log.supersedes.borrow().len(), 1);
}

#[gpui::test]
fn scrolling_hides_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    assert!(shown(cx));
    rig.graph.update(cx, |g, cx| g.scroll_by(40., cx));
    cx.run_until_parked();
    assert!(!shown(cx));
    assert!(lines(&rig, cx).is_empty());
}

#[gpui::test]
fn scrolling_before_the_delay_shows_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, Duration::from_millis(200));
    rig.graph.update(cx, |g, cx| g.scroll_by(40., cx));
    cx.run_until_parked();
    wait(cx, DELAY);
    assert!(!shown(cx));
    assert!(rig.peek.log.requests.borrow().is_empty());
}

#[gpui::test]
fn a_press_hides_it(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let at = centre(cx, "graph-row-3-avatar");
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(!shown(cx));
}

#[gpui::test]
fn nothing_shows_over_the_message_or_the_date(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    for selector in ["graph-row-3-message", "graph-row-3-date"] {
        let at = centre(cx, selector);
        move_to(cx, at);
        wait(cx, DELAY);
        assert!(!shown(cx), "{selector}");
    }
}

#[gpui::test]
fn a_new_load_ends_the_tooltip(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    rig.graph.update(cx, |g, cx| g.stop(cx));
    cx.run_until_parked();
    assert!(!shown(cx));
}

// ---- the "+N" chip --------------------------------------------------------------------------------

#[gpui::test]
fn resting_on_the_more_chip_lists_every_label_of_the_commit(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let at = centre(cx, "graph-row-3-more");
    move_to(cx, at);
    assert!(!shown(cx));
    wait(cx, DELAY);
    assert!(shown(cx));
    assert_eq!(
        lines(&rig, cx),
        ["Labels: main, feature/search-index, release/2.0"]
    );
    for i in 0..3 {
        assert!(
            cx.debug_bounds(leak(format!("graph-tip-label-{i}")))
                .is_some(),
            "chip {i}"
        );
    }
    assert!(cx.debug_bounds("graph-tip-label-3").is_none());
    assert!(cx.debug_bounds("graph-tip-author").is_none(), "labels only");
}

#[gpui::test]
fn the_more_chip_asks_nobody_for_co_authors(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let at = centre(cx, "graph-row-3-more");
    move_to(cx, at);
    wait(cx, DELAY);
    assert!(rig.peek.log.requests.borrow().is_empty());
    assert!(rig.wants.borrow().is_empty());
}

#[gpui::test]
fn a_chip_that_is_drawn_has_no_tooltip(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    let at = centre(cx, "graph-row-3-label-0");
    move_to(cx, at);
    wait(cx, DELAY);
    assert!(!shown(cx));
}

#[gpui::test]
fn the_labels_of_a_hidden_branch_are_not_listed(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let hidden = refs()[2].clone();
    rig.graph.update(cx, |g, cx| g.hide(&hidden, cx));
    cx.run_until_parked();
    // Nothing shown reaches the three commits above commit 3, so it is the first row now. Main and
    // the feature are left on it, and only one of them fits: the chip stays.
    let at = centre(cx, "graph-row-0-more");
    move_to(cx, at);
    wait(cx, DELAY);
    assert_eq!(lines(&rig, cx), ["Labels: main, feature/search-index"]);
    assert!(cx.debug_bounds("graph-tip-label-2").is_none());
}

#[gpui::test]
fn a_tooltip_shown_ends_when_a_branch_is_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let at = centre(cx, "graph-row-3-more");
    move_to(cx, at);
    wait(cx, DELAY);
    assert!(shown(cx));
    let hidden = refs()[1].clone();
    rig.graph.update(cx, |g, cx| g.hide(&hidden, cx));
    cx.run_until_parked();
    assert!(!shown(cx));
}

#[gpui::test]
fn a_commit_with_one_label_has_no_chip_to_rest_on(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx);
    assert!(cx.debug_bounds("graph-row-5-more").is_none());
}

#[gpui::test]
fn the_zones_are_where_the_elements_are(cx: &mut TestAppContext) {
    // The geometry the handler works from agrees with what is drawn: the edges of the chip and
    // of the avatar are inside their zones, a pixel beyond is not.
    let (rig, cx) = open(cx);
    let more = cx.debug_bounds("graph-row-3-more").unwrap();
    let y = more.center().y;
    for x in [more.left() + px(1.), more.right() - px(1.)] {
        move_to(cx, point(px(2.), px(2.)));
        wait(cx, DELAY);
        move_to(cx, point(x, y));
        wait(cx, DELAY);
        assert!(shown(cx), "edge of the chip at {x:?}");
    }
    for x in [more.left() - px(3.), more.right() + px(3.)] {
        move_to(cx, point(x, y));
        wait(cx, DELAY);
        assert!(!shown(cx), "beyond the chip at {x:?}");
    }
    let avatar = cx.debug_bounds("graph-row-3-avatar").unwrap();
    for at in [
        point(avatar.center().x, avatar.top() + px(2.)),
        point(avatar.center().x, avatar.bottom() - px(2.)),
        point(avatar.left() + px(2.), avatar.center().y),
    ] {
        move_to(cx, point(px(2.), px(2.)));
        move_to(cx, at);
        wait(cx, DELAY);
        assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"], "{at:?}");
    }
}

// ---- what else ends it -------------------------------------------------------------------------

#[gpui::test]
fn a_key_press_hides_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    assert!(shown(cx));
    cx.simulate_keystrokes("a");
    cx.run_until_parked();
    assert!(!shown(cx), "a key press ends the tooltip");
    assert!(lines(&rig, cx).is_empty());
    assert_eq!(rig.wants.borrow().last(), Some(&None), "and what it asked");
}

#[gpui::test]
fn the_keys_that_move_the_selection_hide_it_too(cx: &mut TestAppContext) {
    for keys in ["down", "j", "k", "pagedown", "home", "end"] {
        let (rig, cx) = open(cx);
        // The graph has the keys, as after a click on a row elsewhere.
        let focus = rig.graph.read_with(cx, gpui::Focusable::focus_handle);
        cx.update(|window, cx| window.focus(&focus, cx));
        rest_on_avatar(cx, 3);
        wait(cx, DELAY);
        assert!(shown(cx), "{keys}");
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert!(!shown(cx), "{keys} ends the tooltip");
    }
}

#[gpui::test]
fn a_modal_opened_over_it_hides_it_and_none_shows_over_the_modal(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    assert!(shown(cx));
    // The pointer has not moved: the About card opens under it by a menu's action.
    cx.dispatch_action(About);
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.about_card().is_some()));
    assert!(!shown(cx), "the tooltip does not stay over a modal");
    // Resting again, still over the modal, shows nothing.
    let at = centre(cx, "graph-row-3-avatar");
    move_to(cx, at);
    wait(cx, DELAY);
    assert!(!shown(cx));
}

#[gpui::test]
fn the_uncommitted_row_coming_shifts_the_rows_and_ends_it(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    assert_eq!(lines(&rig, cx), ["Author: Ada Lovelace"]);
    rig.graph
        .update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(0))), cx));
    cx.run_until_parked();
    assert!(
        !shown(cx),
        "the row under the pointer is another commit now"
    );
}

#[gpui::test]
fn many_co_authors_are_cut_and_wrapped_inside_the_tooltip_and_the_window(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rest_on_avatar(cx, 3);
    wait(cx, DELAY);
    let names: Vec<String> = (0..40)
        .map(|n| format!("A Contributor With A Rather Long Name {n}"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    rig.peek.answer_last(cx, &names);
    let lines = lines(&rig, cx);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1].starts_with("Co-authors: A Contributor With A Rather Long Name 0, "));
    assert!(lines[1].ends_with(", and 32 more"), "{}", lines[1]);
    let tip = cx.debug_bounds("graph-tip").expect("the tooltip");
    let line = cx.debug_bounds("graph-tip-co-authors").expect("the line");
    let window = cx.update(|window, _| window.viewport_size());
    assert!(tip.right() <= window.width, "{tip:?} in {window:?}");
    assert!(line.right() <= tip.right(), "{line:?} in {tip:?}");
    assert!(line.bottom() <= tip.bottom(), "{line:?} in {tip:?}");
}
