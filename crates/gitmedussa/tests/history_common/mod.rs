//! The rig of the history screen tests: the diff wiring's rig (the main window with a hand in
//! place of the details worker) and a hand in place of the history's source, which records what
//! the screen asked of Git and lets the test send the rows, in any shape, itself.

#![allow(dead_code)]

#[path = "../diff_wiring_common/mod.rs"]
mod diff_wiring_common;

use crate::visual::VisualTestContext;
pub use diff_wiring_common::*;
use gitmedussa::{
    HistoryChunk, HistoryMessage, HistoryRow, HistorySender, HistorySource, HistoryView, SidesJob,
    StartHistory, ViewKind,
};
use gitmedussa_core::{FileLogRequest, FileLogStatus, LaterCommitsRequest, LoadEvent, Result};
use gpui::Entity;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// What the screen asked of its source.
#[derive(Default)]
pub struct Calls {
    pub logs: Vec<(FileLogRequest, HistorySender)>,
    pub laters: Vec<(LaterCommitsRequest, HistorySender)>,
    pub sides: Vec<(SidesJob, HistorySender)>,
    pub stops: usize,
    pub made: usize,
}

struct Hand(Rc<RefCell<Calls>>);

impl HistorySource for Hand {
    fn start_log(&mut self, request: FileLogRequest, out: HistorySender) {
        self.0.borrow_mut().logs.push((request, out));
    }

    fn start_later(&mut self, request: LaterCommitsRequest, out: HistorySender) {
        self.0.borrow_mut().laters.push((request, out));
    }

    fn start_sides(&mut self, job: SidesJob, out: HistorySender) {
        self.0.borrow_mut().sides.push((job, out));
    }

    fn stop(&mut self) {
        self.0.borrow_mut().stops += 1;
    }
}

/// A File view source that does nothing: the tests of the screen itself must not start the real
/// one, whose worker thread would wake the test scheduler from outside. The File view's own tests
/// put a hand that records in its place.
struct Inert;

impl gitmedussa::FileSource for Inert {
    fn load(&mut self, _: gitmedussa::TextJob, _: gitmedussa::FileSender) {}
    fn start_blame(&mut self, _: gitmedussa::BlameJob, _: gitmedussa::FileSender) {}
    fn stop_blame(&mut self) {}
    fn release_text(&mut self) {}
    fn stop(&mut self) {}
}

/// Puts a hand in place of the history's source of the rig's window (and an inert one in place of
/// the File view's).
pub fn arm(rig: &Rig, cx: &mut VisualTestContext) -> Rc<RefCell<Calls>> {
    rig.main.update(cx, |main, _| {
        main.set_file_view_source(Rc::new(|_: &Path| Box::new(Inert)))
    });
    let calls: Rc<RefCell<Calls>> = Rc::default();
    let made = Rc::clone(&calls);
    let source: StartHistory = Rc::new(move |_: &Path| {
        made.borrow_mut().made += 1;
        Box::new(Hand(Rc::clone(&made)))
    });
    rig.main
        .update(cx, |main, _| main.set_history_source(source));
    calls
}

/// Tells the graph that `main` is checked out at commit `head` (the refs are known).
pub fn checked_out(rig: &Rig, cx: &mut VisualTestContext, head: u32) {
    rig.loads
        .unbounded_send(LoadEvent::RefsKnown(vec![branch("main", head, true)]))
        .unwrap();
    cx.run_until_parked();
}

/// Opens the history of `path` from commit `start` of the rig's history.
pub fn open_history(
    rig: &Rig,
    cx: &mut VisualTestContext,
    path: &str,
    start: u32,
    kind: ViewKind,
) -> Entity<HistoryView> {
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_history(path.as_bytes(), oid(start), kind, window, cx)
        })
    });
    assert!(opened, "the history opened");
    cx.run_until_parked();
    rig.main
        .read_with(cx, |main, _| main.history_view())
        .expect("the history is open")
}

/// A row of the list for commit `n` (its first parent is `n - 1`; the ids are the rig's).
pub fn new_row(n: u32, status: FileLogStatus) -> HistoryRow<'static> {
    HistoryRow {
        id: oid(n),
        parent: (n > 0).then(|| oid(n - 1)),
        time: 1_700_000_000 - i64::from(n) * 3600,
        utc_offset_minutes: 60,
        author: b"Ada Lovelace",
        subject: b"Change the socket",
        status,
        path: b"src/sync/socket.ts",
        old_path: b"",
    }
}

/// Rows for the commits `from` down to `from - count + 1`.
pub fn rows(from: u32, count: u32) -> HistoryChunk {
    let mut chunk = HistoryChunk::default();
    for n in 0..count {
        chunk.push(&new_row(from - n, FileLogStatus::Modified));
    }
    chunk
}

/// Sends `message` on the earlier history's channel and lets the screen take it.
pub fn send_log(calls: &Rc<RefCell<Calls>>, cx: &mut VisualTestContext, message: HistoryMessage) {
    calls.borrow().logs[0].1.unbounded_send(message).unwrap();
    cx.run_until_parked();
}

/// Sends `message` on the later commits' channel.
pub fn send_later(calls: &Rc<RefCell<Calls>>, cx: &mut VisualTestContext, message: HistoryMessage) {
    calls.borrow().laters[0].1.unbounded_send(message).unwrap();
    cx.run_until_parked();
}

pub fn ended() -> HistoryMessage {
    HistoryMessage::Ended(Result::Ok(()))
}

pub fn later_ended() -> HistoryMessage {
    HistoryMessage::LaterEnded(Result::Ok(()))
}

pub fn short(n: u32) -> String {
    oid(n).short_hex(7).to_string()
}

pub fn row_selector(n: u32) -> String {
    format!("history-row-{}", oid(n))
}

pub fn bounds_of(
    cx: &mut VisualTestContext,
    selector: String,
) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(leak(selector))
}

/// A failure of a `git` run, as the core reports one.
pub fn failure() -> gitmedussa_core::Error {
    gitmedussa_core::Error::GitFailed {
        command: "git log".into(),
        exit_code: Some(128),
        stderr: "fatal: bad object".into(),
    }
}

/// Checks that the element `selector` is painted as the mockup paints the target row of a menu
/// (`Menus.dc.html`, `fileRow`): the accent at 0.14 alpha, inside a 1 px ring of the accent at
/// 0.7 alpha.
pub fn assert_target_look(cx: &mut VisualTestContext, selector: &'static str) {
    let element = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is drawn"));
    // The mockup's accent, rgb(53, 211, 154).
    let accent = |alpha: f32| {
        gpui::Hsla::from(gpui::Rgba {
            a: alpha,
            ..gpui::rgb(0x35d39a)
        })
    };
    let (fill, ring) = (accent(0.14), accent(0.7));
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let want = element.scale(scale);
        let quads = window.painted_quads();
        let found = quads.iter().find(|quad| {
            (quad.bounds.origin.x - want.origin.x).0.abs() <= 1.
                && (quad.bounds.origin.y - want.origin.y).0.abs() <= 1.
                && (quad.bounds.size.width - want.size.width).0.abs() <= 1.
                && (quad.bounds.size.height - want.size.height).0.abs() <= 1.
                && quad.background.as_solid() == Some(fill)
        });
        assert!(
            found.is_some(),
            "`{selector}` is filled with the accent at 0.14"
        );
        // The ring is drawn as four copies of the quad of the ring colour, each masked to one
        // strip: the top one is as wide as the element and 1 px high.
        let top = quads.iter().any(|quad| {
            let strip = quad.content_mask.bounds;
            quad.background.as_solid() == Some(ring)
                && (quad.bounds.size.width - want.size.width).0.abs() <= 1.
                && (strip.origin.y - want.origin.y).0.abs() <= 1.
                && (strip.size.width - want.size.width).0.abs() <= 1.
                && (strip.size.height.0 - scale).abs() <= 0.01
        });
        assert!(top, "`{selector}` has a 1 px ring of the accent at 0.7");
    });
}
