//! The commit details panel in the main window: selecting in the graph fills it through the
//! per-repository worker, and what the user does in it comes back to the graph. The window is the
//! product's (a worker that serves the diff view too); the worker is the hand of the diff wiring
//! tests, and the test keeps the sender the replies go to.

#[path = "common/visual.rs"]
mod visual;
#[path = "diff_wiring_common/mod.rs"]
mod worker;

use crate::visual::VisualTestContext;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    CommitDetailsPanel, DetailsChoices, FileLayout, FileSelected, GraphView, MainView, Selection,
};
use gitmedussa_core::{
    changed_files_from_output, CommitBatch, CommitBatchBuilder, CommitGraph, CommitObject,
    DetailsEvent, DetailsReply, FileListing, LoadEvent,
};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use worker::{chain_batch, history_from, info, oid};

type LoadTx = UnboundedSender<LoadEvent<CommitBatch>>;
type ReplyTx = UnboundedSender<DetailsEvent>;

struct Rig {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    panel: Entity<CommitDetailsPanel>,
    /// The sender of the replies of the worker of the open repository, once it was made.
    replies: Rc<RefCell<Vec<ReplyTx>>>,
    loads: LoadTx,
}

fn open(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = worker::open_with(cx, events);
    (
        Rig {
            main: rig.main,
            graph: rig.graph,
            panel: rig.panel,
            replies: rig.details,
            loads: rig.loads,
        },
        cx,
    )
}

fn chain(commits: u32, total: u32) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, total)),
    ]
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

/// The details panel of the repository open now, if one is: each repository has a panel of its
/// own, so after another is opened `rig.panel` is the old one.
fn current_panel(rig: &Rig, cx: &mut VisualTestContext) -> Option<Entity<CommitDetailsPanel>> {
    rig.main.read_with(cx, |m, _| m.details())
}

/// The commit the details show; none with no repository open.
fn shown_id(rig: &Rig, cx: &mut VisualTestContext) -> Option<gitmedussa_core::ObjectId> {
    current_panel(rig, cx)?.read_with(cx, |p, _| p.shown().map(|s| s.summary.id))
}

fn generation(rig: &Rig, cx: &mut VisualTestContext) -> Option<u64> {
    current_panel(rig, cx)?.read_with(cx, |p, _| p.shown().map(|s| s.generation))
}

fn reply(rig: &Rig, cx: &mut VisualTestContext, generation: u64, reply: DetailsReply) {
    let sender = rig
        .replies
        .borrow()
        .last()
        .cloned()
        .expect("a worker was made");
    sender
        .unbounded_send(DetailsEvent { generation, reply })
        .unwrap();
    cx.run_until_parked();
}

fn files() -> FileListing {
    let raw = format!(
        ":100644 100644 {} {} M\0src/lib.rs\0:000000 100644 {} {} A\0src/new.rs\0",
        "1".repeat(40),
        "2".repeat(40),
        "0".repeat(40),
        "3".repeat(40)
    );
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

// ---- selecting fills the panel ---------------------------------------------------------------------

#[gpui::test]
fn selecting_a_commit_shows_what_the_store_knows_at_once(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    // Nothing selected: the right panel is collapsed to its strip (since 2026-12-10).
    assert!(!drawn(cx, "staging-form"));
    assert!(drawn(cx, "right-panel-strip"));
    click(cx, "graph-row-3");
    assert_eq!(shown_id(&rig, cx), Some(oid(3)));
    assert!(!drawn(cx, "staging-form"));
    assert!(drawn(cx, "details-summary"));
    assert_eq!(generation(&rig, cx), Some(1));
    assert_eq!(
        rig.replies.borrow().len(),
        1,
        "one worker, made lazily at the first selection"
    );
}

#[gpui::test]
fn the_replies_of_the_worker_fill_in_the_rest(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let object = CommitObject {
        subject: "Commit number 3".into(),
        body: "The body.".into(),
        ..CommitObject::default()
    };
    reply(&rig, cx, 1, DetailsReply::Commit(Ok(object)));
    assert!(drawn(cx, "details-body"));
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    assert!(drawn(cx, "details-row-1"));
}

#[gpui::test]
fn a_reply_for_an_earlier_selection_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    click(cx, "graph-row-4");
    assert_eq!(shown_id(&rig, cx), Some(oid(4)));
    assert_eq!(generation(&rig, cx), Some(2));
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    assert!(!drawn(cx, "details-row-0"));
    reply(&rig, cx, 2, DetailsReply::Files(files()));
    assert!(drawn(cx, "details-row-0"));
}

#[gpui::test]
fn the_work_tree_row_brings_the_uncommitted_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    click(cx, "wip-row");
    assert_eq!(shown_id(&rig, cx), None);
    assert!(drawn(cx, "uncommitted-panel"));
    assert!(!drawn(cx, "commit-details"));
    // What the worker was still sending is dropped.
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    assert!(drawn(cx, "uncommitted-panel"));
    assert!(!drawn(cx, "commit-details"));
    // And the next selection is a new generation, and the details come back.
    click(cx, "graph-row-5");
    assert!(generation(&rig, cx).unwrap() >= 2);
    assert!(!drawn(cx, "uncommitted-panel"));
}

#[gpui::test]
fn the_keys_move_the_details_with_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    cx.simulate_keystrokes("down down");
    assert_eq!(shown_id(&rig, cx), Some(oid(5)));
    assert_eq!(generation(&rig, cx), Some(3));
}

#[gpui::test]
fn the_panel_keeps_the_width_of_the_right_panel_with_a_commit_shown(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    // Opened by hand with nothing selected, as a click on its strip does.
    rig.main
        .update(cx, |m, cx| m.set_right_panel_open(true, cx));
    cx.run_until_parked();
    let before = cx.debug_bounds("right-panel").unwrap();
    click(cx, "graph-row-3");
    let object = CommitObject {
        subject: "Commit number 3".into(),
        body: "word ".repeat(2000),
        ..CommitObject::default()
    };
    reply(&rig, cx, 1, DetailsReply::Commit(Ok(object)));
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    assert_eq!(cx.debug_bounds("right-panel").unwrap(), before);
}

// ---- parents -------------------------------------------------------------------------------------

#[gpui::test]
fn clicking_a_parent_selects_it_in_the_graph_and_the_keys_go_on_from_there(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    click(cx, "details-parent-0");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(4))
    );
    assert_eq!(shown_id(&rig, cx), Some(oid(4)));
    assert_eq!(generation(&rig, cx), Some(2));
    cx.simulate_keystrokes("down");
    assert_eq!(
        shown_id(&rig, cx),
        Some(oid(5)),
        "the graph has the keys again"
    );
}

/// Shows the chain `first..total` (with `main` on its first commit) as a rebuild of the graph.
fn rebuild_as(rig: &Rig, cx: &mut VisualTestContext, first: u32, total: u32) {
    let (tx, session) = gitmedussa::Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut builder,
        first,
        total - first,
        total,
    )))
    .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: total - first,
        stashes_unresolved: false,
    })
    .unwrap();
    rig.graph.update(cx, |g, cx| g.rebuild(session, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_rebuild_that_keeps_the_selected_commit_keeps_the_file_list_where_it_was(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let mut raw = String::new();
    for i in 0..200 {
        raw.push_str(&format!(
            ":100644 100644 {} {} M\0src/file-{i:03}.rs\0",
            "1".repeat(40),
            "2".repeat(40)
        ));
    }
    let many = FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap());
    reply(&rig, cx, 1, DetailsReply::Files(many));
    let offset = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.panel.read_with(cx, |p, _| {
            f32::from(p.files_scroll().0.borrow().base_handle.offset().y)
        })
    };
    rig.panel.read_with(cx, |p, _| {
        p.files_scroll()
            .0
            .borrow()
            .base_handle
            .set_offset(gpui::point(gpui::px(0.), gpui::px(-280.)));
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(offset(&rig, cx), -280.);
    rebuild_as(&rig, cx, 2, 50);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(offset(&rig, cx), -280., "the file list stays where it was");
    assert!(
        rig.panel.read_with(cx, |p, _| matches!(
            p.shown().map(|s| &s.files),
            Some(gitmedussa::Files::Listed { .. })
        )),
        "the files listed stay listed"
    );
    assert!(drawn(cx, "details-files-area"));
}

#[gpui::test]
fn a_rebuild_that_keeps_the_selected_commit_moves_its_rows_without_asking_again(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let asked = generation(&rig, cx);
    // Commits 0 and 1 are gone: commit 3 is at row 1 now, its parent at row 2.
    rebuild_as(&rig, cx, 2, 50);
    assert_eq!(
        generation(&rig, cx),
        asked,
        "the same commit is not asked for again"
    );
    let summary = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.summary.clone()))
        .unwrap();
    assert_eq!((summary.id, summary.row), (oid(3), 1));
    assert_eq!(summary.parents[0].row, Some(2));
}

#[gpui::test]
fn a_parent_clicked_after_a_rebuild_selects_that_commit(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    rebuild_as(&rig, cx, 2, 50);
    click(cx, "details-parent-0");
    assert_eq!(shown_id(&rig, cx), Some(oid(4)));
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(2))
    );
}

#[gpui::test]
fn a_parent_far_below_is_scrolled_to(cx: &mut TestAppContext) {
    // Commit 0 has a parent 1500 rows down, far off the screen.
    let table: Vec<Vec<u32>> = (0..2000u32)
        .map(|k| match k {
            0 => vec![1500],
            k if k + 1 < 2000 => vec![k + 1],
            _ => vec![],
        })
        .collect();
    let slices: Vec<&[u32]> = table.iter().map(Vec::as_slice).collect();
    let (rig, cx) = open(cx, history_from(&slices, true));
    click(cx, "graph-row-0");
    assert!(!drawn(cx, "graph-row-1500"));
    click(cx, "details-parent-0");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(1500))
    );
    assert!(drawn(cx, "graph-row-1500"), "scrolled into view");
    assert_eq!(shown_id(&rig, cx), Some(oid(1500)));
}

#[gpui::test]
fn a_parent_that_arrives_later_becomes_a_link(cx: &mut TestAppContext) {
    let mut builder = CommitBatchBuilder::new();
    let events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 10, 20)),
    ];
    let (rig, cx) = open(cx, events);
    click(cx, "graph-row-9");
    assert!(
        !drawn(cx, "details-parent-0"),
        "its parent is not loaded yet"
    );
    assert!(drawn(cx, "details-parent-text-0"));
    let more = chain_batch(&mut builder, 10, 10, 20);
    rig.loads.unbounded_send(LoadEvent::Commits(more)).unwrap();
    cx.run_until_parked();
    assert!(drawn(cx, "details-parent-0"), "found after the next batch");
}

// ---- files -------------------------------------------------------------------------------------

#[gpui::test]
fn clicking_a_file_tells_who_listens_and_gives_the_keys_to_its_diff(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    let seen: Rc<RefCell<Vec<FileSelected>>> = Rc::default();
    let sink = Rc::clone(&seen);
    cx.update(|_, app| {
        app.subscribe(&rig.panel, move |_, e: &FileSelected, _| {
            sink.borrow_mut().push(e.clone())
        })
        .detach();
    });
    click(cx, "details-row-1");
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(seen.borrow()[0].path, b"src/new.rs");
    assert!(rig.main.read_with(cx, |m, _| m.has_diff()));
    cx.simulate_keystrokes("down");
    assert_eq!(
        shown_id(&rig, cx),
        Some(oid(3)),
        "the keys are the diff's: the graph does not move"
    );
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_diff()));
    cx.simulate_keystrokes("down");
    assert_eq!(
        shown_id(&rig, cx),
        Some(oid(4)),
        "the diff closed, the graph has the keys again"
    );
    // A file of the old commit is not marked in the new one.
    assert!(!drawn(cx, "details-row-selected"));
}

// ---- the repository goes away -----------------------------------------------------------------

#[gpui::test]
fn closing_the_repository_clears_the_panel_and_stops_listening(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let sender = rig.replies.borrow().last().cloned().unwrap();
    assert!(!sender.is_closed());
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert_eq!(shown_id(&rig, cx), None);
    assert!(
        sender.is_closed(),
        "nobody drains the replies of the closed repository"
    );
}

#[gpui::test]
fn the_choices_of_the_panel_belong_to_the_window_and_outlive_the_repository(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    click(cx, "details-layout-tree");
    // Through the welcome screen: the window keeps the choice while no repository is open, and
    // the next repository's own panel starts with it.
    rig.main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    assert!(rig.main.read_with(cx, |m, _| m.details().is_none()));
    rig.main
        .update(cx, |m, cx| m.open_repository(PathBuf::from("other"), cx));
    cx.run_until_parked();
    let panel = rig.main.read_with(cx, |m, _| m.details().unwrap());
    assert_eq!(
        panel.read_with(cx, |p, _| p.choices()),
        DetailsChoices {
            file_layout: FileLayout::Tree
        }
    );
}

#[gpui::test]
fn the_next_repository_shows_its_files_in_the_layout_chosen_before(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    reply(&rig, cx, 1, DetailsReply::Files(files()));
    click(cx, "details-layout-tree");
    rig.main
        .update(cx, |m, cx| m.open_repository(PathBuf::from("other"), cx));
    cx.run_until_parked();
    let panel = rig.main.read_with(cx, |m, _| m.details().unwrap());
    assert_eq!(
        panel.read_with(cx, |p, _| p.choices()),
        DetailsChoices {
            file_layout: FileLayout::Tree
        }
    );
}

#[gpui::test]
fn a_second_repository_gets_its_own_worker(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let first = rig.replies.borrow().last().cloned().unwrap();
    rig.main
        .update(cx, |m, cx| m.open_repository(PathBuf::from("other"), cx));
    cx.run_until_parked();
    assert_eq!(
        shown_id(&rig, cx),
        None,
        "the old commit is gone with the old repository"
    );
    assert!(
        !first.is_closed(),
        "the first repository goes on in its tab"
    );
    rig.main.update(cx, |m, cx| {
        let id = m.tabs()[0].id;
        m.close_tab(id, cx);
    });
    cx.run_until_parked();
    assert!(first.is_closed(), "and its worker stops with the tab");
    // Nothing is selected in the new repository: the right panel is collapsed (since
    // 2026-12-10), and opened it shows the panel of no selection.
    assert!(drawn(cx, "right-panel-strip"));
    rig.main
        .update(cx, |m, cx| m.set_right_panel_open(true, cx));
    cx.run_until_parked();
    assert!(drawn(cx, "staging-form"));
}

// ---- the keys stay with the graph whatever is clicked in the panel ---------------------------------

fn keys_stay_with_the_graph_after(cx: &mut TestAppContext, setup: bool, clicked: &'static str) {
    let (rig, cx) = open(cx, chain(50, 50));
    click(cx, "graph-row-3");
    let object = CommitObject {
        subject: "Commit number 3".into(),
        body: "A body.".into(),
        ..CommitObject::default()
    };
    reply(&rig, cx, 1, DetailsReply::Commit(Ok(object)));
    if setup {
        reply(&rig, cx, 1, DetailsReply::Files(files()));
        click(cx, "details-layout-tree");
    }
    click(cx, clicked);
    cx.simulate_keystrokes("down");
    assert_eq!(
        shown_id(&rig, cx),
        Some(oid(4)),
        "the graph has the keys after a click on {clicked}"
    );
}

#[gpui::test]
fn the_keys_stay_with_the_graph_after_the_switch(cx: &mut TestAppContext) {
    keys_stay_with_the_graph_after(cx, true, "details-layout-path");
}

#[gpui::test]
fn the_keys_stay_with_the_graph_after_the_copy_button(cx: &mut TestAppContext) {
    keys_stay_with_the_graph_after(cx, false, "details-copy-sha");
}

#[gpui::test]
fn the_keys_stay_with_the_graph_after_a_directory_row(cx: &mut TestAppContext) {
    keys_stay_with_the_graph_after(cx, true, "details-folder-0");
}

#[gpui::test]
fn the_keys_stay_with_the_graph_after_the_message(cx: &mut TestAppContext) {
    keys_stay_with_the_graph_after(cx, false, "details-body");
}
