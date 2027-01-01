//! The seams of the history screen for the packages that come next: what is selected (told to
//! whoever shows the screen), the extra row's own diff with the diff controls alive, the keys
//! when a File view is shown, and the stop hook. The hand stands in for Git.

mod history_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{
    DiffBody, DiffDocument, DiffEvent, DiffHeader, HistoryEvent, HistoryMessage, HistorySelection,
    HistorySide, HistorySides, HistoryView, TooLargeDiff, ViewKind,
};
use gitmedussa_core::diff::{Exceeded, SizeLimit};
use gitmedussa_core::{DiffOutcome, FileLogStatus, FileRequest, ObjectId};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyBinding, Render, Styled, TestAppContext, Window, actions, div,
};
use history_common::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = history_common::open(cx);
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    (rig, cx)
}

fn side(digit: u8) -> HistorySide {
    HistorySide {
        blob: ObjectId::from_bytes([digit; 20]),
        mode: 0o100644,
    }
}

fn answer_sides(
    calls: &Rc<RefCell<Calls>>,
    cx: &mut VisualTestContext,
    old: Option<HistorySide>,
    new: Option<HistorySide>,
) {
    let (job, out) = calls.borrow().sides.last().cloned().expect("a sides job");
    out.unbounded_send(HistoryMessage::Sides {
        job: job.job,
        result: Ok(HistorySides { old, new }),
    })
    .unwrap();
    cx.run_until_parked();
}

fn selected(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> Option<ObjectId> {
    history
        .read_with(cx, |h, _| h.selected_commit())
        .map(|commit| commit.id)
}

/// What the screen tells, kept for the test.
fn listen(
    history: &Entity<HistoryView>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<HistoryEvent>>> {
    let seen: Rc<RefCell<Vec<HistoryEvent>>> = Rc::default();
    let log = Rc::clone(&seen);
    let subscription = cx.update(|_, app| {
        app.subscribe(history, move |_, event: &HistoryEvent, _| {
            log.borrow_mut().push(event.clone())
        })
    });
    std::mem::forget(subscription);
    seen
}

fn selections(seen: &Rc<RefCell<Vec<HistoryEvent>>>) -> Vec<HistorySelection> {
    seen.borrow()
        .iter()
        .filter_map(|event| match event {
            HistoryEvent::SelectionChanged(selection) => Some(selection.clone()),
            _ => None,
        })
        .collect()
}

fn with_rows(
    rig: &Rig,
    cx: &mut VisualTestContext,
    count: u32,
) -> (Entity<HistoryView>, Rc<RefCell<Calls>>) {
    let calls = arm(rig, cx);
    let history = open_history(rig, cx, "a.rs", 30, ViewKind::Diff);
    send_log(&calls, cx, HistoryMessage::Rows(rows(30, count)));
    (history, calls)
}

// ---- What is selected -----------------------------------------------------------------------

#[gpui::test]
fn the_selection_event_says_what_is_selected(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    let seen = listen(&history, cx);
    let mut renamed = rows(30, 1);
    let mut row = new_row(29, FileLogStatus::Renamed);
    row.path = b"src/new.rs";
    row.old_path = b"src/old.rs";
    renamed.push(&row);
    send_log(&calls, cx, HistoryMessage::Rows(renamed));
    let first = &selections(&seen)[0];
    let HistorySelection::Commit(commit) = first else {
        panic!("a commit: {first:?}");
    };
    assert_eq!(commit.id, oid(30));
    assert_eq!(commit.parent, Some(oid(29)));
    assert_eq!(commit.status, FileLogStatus::Modified);
    assert_eq!(commit.path, b"src/sync/socket.ts");
    assert_eq!(commit.old_path, None);
    history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted".into()), None, cx)
    });
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(29), window, cx)));
    let HistorySelection::Commit(renamed) = selections(&seen).pop().unwrap() else {
        panic!("a commit");
    };
    assert_eq!(renamed.id, oid(29));
    assert_eq!(renamed.status, FileLogStatus::Renamed);
    assert_eq!(renamed.path, b"src/new.rs");
    assert_eq!(renamed.old_path.as_deref(), Some(&b"src/old.rs"[..]));
    cx.update(|window, app| history.update(app, |h, cx| h.select_extra(window, cx)));
    assert_eq!(selections(&seen).pop(), Some(HistorySelection::Extra));
}

// ---- The extra row's own diff ---------------------------------------------------------------

fn too_large_document() -> DiffDocument {
    DiffDocument::new(
        DiffHeader::new("a.rs", gitmedussa::ChangeStatus::Modified),
        DiffBody::TooLarge(TooLargeDiff {
            old_size: Some(3_000_000),
            new_size: Some(4_000_000),
            old_lines: None,
            new_lines: None,
            limit: SizeLimit::default(),
            exceeded: Exceeded::Bytes,
            lines: None,
            forcible: true,
        }),
    )
}

fn body_is_too_large(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> bool {
    let view = history.read_with(cx, |h, _| h.diff_view());
    view.read_with(cx, |v, _| {
        matches!(v.document().map(|d| &d.body), Some(DiffBody::TooLarge(_)))
    })
}

fn extra_selected(history: &Entity<HistoryView>, cx: &mut VisualTestContext) {
    history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted".into()), None, cx)
    });
    cx.update(|window, app| history.update(app, |h, cx| h.select_extra(window, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_owner_of_the_extra_row_puts_its_own_document_in_the_diff_view(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 3);
    let refused = history.update(cx, |h, cx| h.show_extra_document(too_large_document(), cx));
    assert!(!refused, "a commit is selected, not the extra row");
    assert!(!body_is_too_large(&history, cx));
    extra_selected(&history, cx);
    assert!(history.update(cx, |h, cx| h.show_extra_document(too_large_document(), cx)));
    assert!(body_is_too_large(&history, cx));
    assert!(drawn(cx, "diff-load-anyway"), "the controls are alive");
}

#[gpui::test]
fn the_controls_of_the_owners_document_go_to_the_owner_not_to_the_worker(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 3);
    let seen = listen(&history, cx);
    extra_selected(&history, cx);
    let files_before = rig.log().file_count();
    history.update(cx, |h, cx| h.show_extra_document(too_large_document(), cx));
    click(cx, "diff-load-anyway");
    assert!(
        seen.borrow()
            .contains(&HistoryEvent::ExtraDiff(DiffEvent::LoadAnyway))
    );
    assert_eq!(
        rig.log().file_count(),
        files_before,
        "the worker was not asked"
    );
    // The whitespace switch is not drawn for this body; the view's event is the same.
    let view = history.read_with(cx, |h, _| h.diff_view());
    view.update(cx, |_, cx| {
        cx.emit(DiffEvent::IgnoreWhitespaceChanged(true))
    });
    cx.run_until_parked();
    assert!(seen.borrow().contains(&HistoryEvent::ExtraDiff(
        DiffEvent::IgnoreWhitespaceChanged(true)
    )));
    assert_eq!(rig.log().file_count(), files_before, "still not asked");
}

#[gpui::test]
fn after_the_selection_moved_the_controls_go_to_the_screen_again(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, calls) = with_rows(&rig, cx, 3);
    answer_sides(&calls, cx, Some(side(1)), Some(side(2)));
    let seen = listen(&history, cx);
    extra_selected(&history, cx);
    history.update(cx, |h, cx| h.show_extra_document(too_large_document(), cx));
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(29), window, cx)));
    cx.run_until_parked();
    answer_sides(&calls, cx, Some(side(3)), Some(side(4)));
    rig.answer(
        cx,
        DiffOutcome::TooLarge {
            old_size: Some(3_000_000),
            new_size: Some(4_000_000),
            lines: None,
            forcible: true,
        },
    );
    click(cx, "diff-load-anyway");
    assert!(
        rig.log().last_file().1.force,
        "the screen answered for its commit"
    );
    assert!(
        !seen
            .borrow()
            .iter()
            .any(|event| matches!(event, HistoryEvent::ExtraDiff(_)))
    );
}

fn extra_request() -> (DiffHeader, FileRequest) {
    let request = FileRequest {
        commit: oid(30),
        path: b"a.rs".to_vec().into(),
        status: gitmedussa_core::ChangeStatus::Modified,
        old_blob: Some(blob('1')),
        new_blob: Some(blob('2')),
        old_mode: 0o100644,
        new_mode: 0o100644,
        counts: gitmedussa_core::LineCounts::Pending,
        ignore_whitespace: false,
        force: false,
    };
    (
        DiffHeader::new("a.rs", gitmedussa::ChangeStatus::Modified),
        request,
    )
}

#[gpui::test]
fn the_owner_can_ask_the_screens_worker_and_the_controls_are_answered_by_the_screen(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 3);
    let (header, request) = extra_request();
    assert!(!history.update(cx, |h, cx| h.show_extra_request(
        header.clone(),
        request.clone(),
        cx
    )));
    extra_selected(&history, cx);
    let before = rig.log().file_count();
    assert!(history.update(cx, |h, cx| h.show_extra_request(
        header,
        request.clone(),
        cx
    )));
    assert_eq!(rig.log().file_count(), before + 1);
    assert_eq!(rig.log().last_file().1, request);
    rig.answer(
        cx,
        DiffOutcome::TooLarge {
            old_size: Some(3_000_000),
            new_size: Some(4_000_000),
            lines: None,
            forcible: true,
        },
    );
    assert!(body_is_too_large(&history, cx));
    click(cx, "diff-load-anyway");
    assert_eq!(rig.log().file_count(), before + 2);
    assert!(rig.log().last_file().1.force);
    assert_eq!(rig.log().last_file().1.commit, oid(30));
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, "diff-ignore-whitespace");
    assert!(rig.log().last_file().1.ignore_whitespace);
    assert!(rig.log().last_file().1.force);
}

// ---- Keys with a File view ------------------------------------------------------------------

actions!(history_seams_probe, [ProbeDown]);

/// A stand-in for the File view: it has its own focus and, when asked, its own key for down.
struct Probe {
    focus: FocusHandle,
    downs: Rc<Cell<u32>>,
}

impl Focusable for Probe {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let downs = Rc::clone(&self.downs);
        div()
            .key_context("Probe")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(move |_, _: &ProbeDown, _, _| downs.set(downs.get() + 1)))
    }
}

fn file_view(
    history: &Entity<HistoryView>,
    cx: &mut VisualTestContext,
    own_down: bool,
) -> (Entity<Probe>, Rc<Cell<u32>>) {
    let downs = Rc::new(Cell::new(0));
    let probe = cx.update(|_, app| {
        if own_down {
            app.bind_keys([KeyBinding::new("down", ProbeDown, Some("Probe"))]);
        }
        let downs = Rc::clone(&downs);
        app.new(|cx| Probe {
            focus: cx.focus_handle(),
            downs,
        })
    });
    history.update(cx, |h, cx| {
        h.set_file_view(Some(probe.clone().into()), cx);
        h.set_view_kind(ViewKind::File, cx);
    });
    cx.run_until_parked();
    (probe, downs)
}

fn focus_probe(probe: &Entity<Probe>, cx: &mut VisualTestContext) {
    let probe = probe.clone();
    cx.update(|window, app| {
        let handle = probe.focus_handle(app);
        window.focus(&handle, app);
    });
}

#[gpui::test]
fn the_list_keys_move_the_selection_only_when_the_list_has_the_focus(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 5);
    let (probe, _) = file_view(&history, cx, false);
    assert_eq!(selected(&history, cx), Some(oid(30)));
    focus_probe(&probe, cx);
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("pagedown");
    cx.simulate_keystrokes("end");
    assert_eq!(
        selected(&history, cx),
        Some(oid(30)),
        "the File view had the keys"
    );
    cx.update(|window, app| {
        let handle = history.focus_handle(app);
        window.focus(&handle, app);
    });
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&history, cx), Some(oid(29)));
}

#[gpui::test]
fn the_file_view_takes_its_own_keys_and_escape_still_closes_the_screen(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 5);
    let (probe, downs) = file_view(&history, cx, true);
    focus_probe(&probe, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(downs.get(), 1, "the File view got the key");
    assert_eq!(
        selected(&history, cx),
        Some(oid(30)),
        "and the list did not"
    );
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

// ---- The stop hook --------------------------------------------------------------------------

fn counting_hook(history: &Entity<HistoryView>, cx: &mut VisualTestContext) -> Rc<Cell<u32>> {
    let count = Rc::new(Cell::new(0));
    let hook = Rc::clone(&count);
    history.update(cx, |h, _| {
        h.add_stop_hook(Box::new(move || hook.set(hook.get() + 1)))
    });
    count
}

#[gpui::test]
fn a_stop_hook_runs_once_when_the_screen_is_stopped(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 2);
    let count = counting_hook(&history, cx);
    assert_eq!(count.get(), 0);
    history.update(cx, |h, _| h.stop());
    assert_eq!(count.get(), 1);
    history.update(cx, |h, _| h.stop());
    assert_eq!(count.get(), 1, "once");
}

#[gpui::test]
fn a_stop_hook_runs_on_every_way_of_closing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 2);
    // Escape.
    let count = counting_hook(&history, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(count.get(), 1, "Escape");
    // The X of the header.
    let (history, _calls) = {
        let calls = arm(&rig, cx);
        (open_history(&rig, cx, "a.rs", 30, ViewKind::Diff), calls)
    };
    let count = counting_hook(&history, cx);
    click(cx, "history-close");
    assert_eq!(count.get(), 1, "the X");
    // Another screen in its place.
    let _ = arm(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::Diff);
    let count = counting_hook(&history, cx);
    open_history(&rig, cx, "b.rs", 30, ViewKind::Diff);
    assert_eq!(count.get(), 1, "replaced");
}

#[gpui::test]
fn a_stop_hook_runs_when_the_tab_is_closed(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 2);
    let count = counting_hook(&history, cx);
    let id = rig.main.read_with(cx, |m, _| m.tabs()[0].id);
    rig.main.update(cx, |m, cx| m.close_tab(id, cx));
    cx.run_until_parked();
    assert_eq!(count.get(), 1);
}

#[gpui::test]
fn a_stop_hook_does_not_run_twice_when_the_closed_screen_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let (history, _calls) = with_rows(&rig, cx, 2);
    let count = counting_hook(&history, cx);
    // Whatever drops the entity, the hook is called: closing the screen leaves the entity to be
    // dropped once the last handle goes.
    cx.simulate_keystrokes("escape");
    drop(history);
    cx.run_until_parked();
    assert_eq!(count.get(), 1, "not twice");
}

/// A source that does nothing but count its stops.
struct Idle;

impl gitmedussa::HistorySource for Idle {
    fn start_log(&mut self, _: gitmedussa_core::FileLogRequest, _: gitmedussa::HistorySender) {}
    fn start_later(
        &mut self,
        _: gitmedussa_core::LaterCommitsRequest,
        _: gitmedussa::HistorySender,
    ) {
    }
    fn start_sides(&mut self, _: gitmedussa::SidesJob, _: gitmedussa::HistorySender) {}
    fn stop(&mut self) {}
}

#[gpui::test]
fn a_stop_hook_runs_once_when_the_screen_is_dropped_without_being_closed(cx: &mut TestAppContext) {
    let (_rig, cx) = ready(cx);
    let history = cx.update(|_, app| {
        app.new(|cx| {
            HistoryView::new(
                gitmedussa::HistoryEnv {
                    uncommitted_first: false,
                    path: b"a.rs".to_vec(),
                    start: oid(30),
                    head: None,
                    initial: ViewKind::Diff,
                    blame: false,
                    choices: gitmedussa::SharedChoices::new(),
                    source: Box::new(Idle),
                    worker: None,
                    points: None,
                    sizes: cx.new(|_| gitmedussa::divider::Sizes::new(Default::default())),
                },
                cx,
            )
        })
    });
    let count = counting_hook(&history, cx);
    assert_eq!(count.get(), 0);
    // Nothing closes it: the last handle goes, as when a window is removed.
    drop(history);
    cx.update(|_, _| {});
    cx.run_until_parked();
    assert_eq!(count.get(), 1);
}
