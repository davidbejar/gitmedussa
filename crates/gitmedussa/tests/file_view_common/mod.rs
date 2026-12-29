//! The rig of the File view tests: the history screen's rig (the main window with a hand in place
//! of the history's source) and a hand in place of the File view's source. The hand records what
//! the view asked of Git and lets the test send the text and the blame, in any shape, itself.

#![allow(dead_code)]

#[path = "../history_common/mod.rs"]
mod history_common;

use crate::visual::VisualTestContext;
pub use gitmedussa::HistoryMessage;
use gitmedussa::{
    BlameJob, FileContent, FileIndexed, FileLoaded, FileMessage, FileSender, FileSource, FileView,
    FileWanted, HistoryView, StartFileView, TextJob, ViewKind,
};
use gitmedussa_core::blame::{
    Attribution, Author, BlameBatch, BlameFile, CommitInfo, Entry, FileText, Origin,
};
use gitmedussa_core::ObjectId;
use gpui::Entity;
pub use history_common::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// What the File view asked of its source.
#[derive(Default)]
pub struct FileCalls {
    pub loads: Vec<(TextJob, FileSender)>,
    pub blames: Vec<(BlameJob, FileSender)>,
    pub blame_stops: usize,
    pub releases: usize,
    pub stops: usize,
    pub made: usize,
    /// A text reader is alive: a load came and no release or stop since. The real source keeps
    /// one reader and drops an older request when a new one comes.
    pub text_alive: bool,
    /// A blame run is alive: it was started and not stopped since. The real source stops the
    /// one that runs before it starts the next.
    pub blame_alive: bool,
}

struct FileHand(Rc<RefCell<FileCalls>>);

impl FileSource for FileHand {
    fn load(&mut self, job: TextJob, out: FileSender) {
        let mut calls = self.0.borrow_mut();
        calls.text_alive = true;
        calls.loads.push((job, out));
    }

    fn start_blame(&mut self, job: BlameJob, out: FileSender) {
        let mut calls = self.0.borrow_mut();
        calls.blame_alive = true;
        calls.blames.push((job, out));
    }

    fn stop_blame(&mut self) {
        let mut calls = self.0.borrow_mut();
        calls.blame_stops += 1;
        calls.blame_alive = false;
    }

    fn release_text(&mut self) {
        let mut calls = self.0.borrow_mut();
        calls.releases += 1;
        calls.text_alive = false;
    }

    fn stop(&mut self) {
        let mut calls = self.0.borrow_mut();
        calls.stops += 1;
        calls.text_alive = false;
        calls.blame_alive = false;
    }
}

/// Puts a hand in place of the File view's source of the rig's window.
pub fn arm_files(rig: &Rig, cx: &mut VisualTestContext) -> Rc<RefCell<FileCalls>> {
    let calls: Rc<RefCell<FileCalls>> = Rc::default();
    let made = Rc::clone(&calls);
    let source: StartFileView = Rc::new(move |_: &Path| {
        made.borrow_mut().made += 1;
        Box::new(FileHand(Rc::clone(&made)))
    });
    rig.main
        .update(cx, |main, _| main.set_file_view_source(source));
    // The ages of the gutter are as of a fixed time.
    rig.main.update(cx, |main, _| {
        main.set_file_view_clock(Rc::new(|| NOW));
    });
    calls
}

/// The time of the tests: 2023-11-15 about 00:00 UTC.
pub const NOW: i64 = 1_700_006_400;

/// The author time of commit `n` of the tests: `n` hours before [`NOW`].
pub fn time_of(n: u32) -> i64 {
    NOW - i64::from(n) * 3600
}

/// A text of `lines` lines, `line 1`, `line 2`, ..., as the source makes it.
pub fn numbered_text(lines: u32) -> FileContent {
    let mut data = String::new();
    for n in 1..=lines {
        data.push_str(&format!("line {n}\n"));
    }
    content_of(data.into_bytes(), false)
}

/// The content for these bytes as the source makes it.
pub fn content_of(data: Vec<u8>, link: bool) -> FileContent {
    let indexed = FileIndexed::build(&data).expect("indexed");
    FileContent::Text(FileLoaded {
        text: FileText {
            lines: indexed.lines(),
            data,
            link,
        },
        indexed,
    })
}

/// Answers the last text request with `content` and lets the view take it.
pub fn answer(calls: &Rc<RefCell<FileCalls>>, cx: &mut VisualTestContext, content: FileContent) {
    let last = calls.borrow().loads.len() - 1;
    answer_job(calls, cx, last, content);
}

/// Answers text request number `n` (from 0).
pub fn answer_job(
    calls: &Rc<RefCell<FileCalls>>,
    cx: &mut VisualTestContext,
    n: usize,
    content: FileContent,
) {
    let (job, out) = calls.borrow().loads[n].clone();
    out.unbounded_send(FileMessage::Text {
        job: job.job,
        result: Ok(content),
    })
    .unwrap();
    cx.run_until_parked();
}

/// Answers the last text request with a state that is not text.
pub fn answer_other(calls: &Rc<RefCell<FileCalls>>, cx: &mut VisualTestContext, file: BlameFile) {
    answer(calls, cx, FileContent::Other(file));
}

/// Lets the settle time of the blame pass.
pub fn settle(cx: &mut VisualTestContext, by: std::time::Duration) {
    cx.advance_clock(by);
    cx.run_until_parked();
}

// ---- Blame batches ----------------------------------------------------------------------------

/// Makes the batches of one run the way the parser does: the tables are numbered from the start of
/// the run, and a batch holds the rows that are new.
#[derive(Default)]
pub struct Feed {
    authors: u32,
    commits: u32,
    files: u32,
    origins: u32,
}

impl Feed {
    /// A batch with a new commit `commit` (id `oid(commit)`, by `author`, at `time_of(commit)`,
    /// file named `file` there) blaming the `ranges` of `(first line, lines)`.
    pub fn commit(
        &mut self,
        commit: u32,
        author: &str,
        file: &str,
        ranges: &[(u32, u32)],
    ) -> BlameBatch {
        let mut batch = BlameBatch::default();
        batch.authors.push(Author {
            name: author.into(),
            mail: format!("{}@example.org", author.to_lowercase()).into(),
        });
        batch.commits.push(CommitInfo {
            id: oid(commit),
            author: self.authors,
            time: time_of(commit),
            tz_minutes: 0,
            summary: format!("Change {commit}").into(),
            boundary: false,
        });
        batch.files.push(file.as_bytes().into());
        batch.origins.push(Origin {
            attribution: Attribution::Commit(self.commits),
            file: self.files,
            previous: None,
        });
        for &(start, count) in ranges {
            batch.entries.push(Entry {
                origin: self.origins,
                source_start: start,
                result_start: start,
                count,
            });
        }
        self.authors += 1;
        self.commits += 1;
        self.files += 1;
        self.origins += 1;
        batch
    }

    /// A batch for lines not committed yet.
    pub fn uncommitted(&mut self, file: &str, ranges: &[(u32, u32)]) -> BlameBatch {
        let mut batch = BlameBatch::default();
        batch.files.push(file.as_bytes().into());
        batch.origins.push(Origin {
            attribution: Attribution::NotCommitted,
            file: self.files,
            previous: None,
        });
        for &(start, count) in ranges {
            batch.entries.push(Entry {
                origin: self.origins,
                source_start: start,
                result_start: start,
                count,
            });
        }
        self.files += 1;
        self.origins += 1;
        batch
    }
}

/// Sends `batch` for the last blame run and lets the view take it.
pub fn send_blame(calls: &Rc<RefCell<FileCalls>>, cx: &mut VisualTestContext, batch: BlameBatch) {
    push_blame(calls, batch);
    cx.run_until_parked();
}

/// Sends `batch` for the last blame run without letting the view run.
pub fn push_blame(calls: &Rc<RefCell<FileCalls>>, batch: BlameBatch) {
    let (job, out) = calls.borrow().blames.last().cloned().expect("a blame run");
    out.unbounded_send(FileMessage::Blame {
        run: job.run,
        batch,
    })
    .unwrap();
}

/// Ends the last blame run.
pub fn end_blame(
    calls: &Rc<RefCell<FileCalls>>,
    cx: &mut VisualTestContext,
    result: gitmedussa_core::Result<()>,
) {
    let (job, out) = calls.borrow().blames.last().cloned().expect("a blame run");
    out.unbounded_send(FileMessage::BlameEnded {
        run: job.run,
        result,
    })
    .unwrap();
    cx.run_until_parked();
}

// ---- The screen with the File view ------------------------------------------------------------

/// Everything a File view test starts from: the screen open on `a.rs` from commit 30, three rows
/// (commits 30, 29, 28), the File side shown, and the hand's calls.
pub struct Fv {
    pub rig: Rig,
    pub history: Entity<HistoryView>,
    pub view: Entity<FileView>,
    pub history_calls: Rc<RefCell<Calls>>,
    pub files: Rc<RefCell<FileCalls>>,
}

/// Opens the screen in `kind` and sends three rows.
pub fn open_fv(cx: &mut gpui::TestAppContext, kind: ViewKind) -> (Fv, &mut VisualTestContext) {
    open_fv_with(cx, kind, None)
}

/// [`open_fv`] with the benchmark's sink armed.
pub fn open_fv_with(
    cx: &mut gpui::TestAppContext,
    kind: ViewKind,
    points: Option<gitmedussa::FileSink>,
) -> (Fv, &mut VisualTestContext) {
    let (rig, cx) = open(cx);
    rig.main
        .update(cx, |main, _| main.set_file_view_points(points));
    cx.update(|_, app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_file_view_keys(app);
    });
    let history_calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, kind);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    send_log(&history_calls, cx, HistoryMessage::Rows(rows(30, 3)));
    (
        Fv {
            rig,
            history,
            view,
            history_calls,
            files,
        },
        cx,
    )
}

/// The wanted side of an opened screen is File.
pub fn open_file_side(cx: &mut gpui::TestAppContext) -> (Fv, &mut VisualTestContext) {
    open_fv(cx, ViewKind::File)
}

/// Selects commit `n` of the screen as a click on its row does.
pub fn select(fv: &Fv, cx: &mut VisualTestContext, n: u32) {
    cx.update(|window, app| {
        fv.history
            .update(app, |h, cx| h.select_commit(oid(n), window, cx))
    });
    cx.run_until_parked();
}

pub fn shown(fv: &Fv, cx: &mut VisualTestContext) -> gitmedussa::FileShown {
    fv.view.read_with(cx, |v, _| v.shown())
}

/// The ids of a commit as the history's rows hold them.
pub fn id(n: u32) -> ObjectId {
    oid(n)
}

pub fn wanted_commit(n: u32) -> FileWanted {
    FileWanted::Commit(oid(n))
}
