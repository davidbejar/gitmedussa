//! The File view: the file at the selected commit (or on disk) as lines, and the blame gutter.
//!
//! # What it keeps
//!
//! The text, once, with where each line starts (built by the worker, see [`super::index`]). The
//! blame as a [`BlameModel`], which the run fills while the view shows what has arrived. Nothing
//! that grows with the file is done in a frame: [`super::body`] builds the lines in view only.
//!
//! # When things start and stop
//!
//! - The text is read only while the File side of the screen is shown, and let go when it is not.
//! - Blame starts only after the frame that shows the text was presented, and after a short
//!   settle time when the cause was the selection or the automatic refresh, so that moving down
//!   the list, or a burst of saves, starts one run.
//! - A run is stopped when the selection moves, when the Diff side is shown, when blame is turned
//!   off, when the user stops it, and (through the screen's stop hook) when the screen closes.
//! - A change of a switch clears the gutter and the new run's results show as they arrive (the
//!   maintainer's words, decision 7). One blame model is held at a time. The alternative, keeping
//!   the old gutter until the new run is complete, is open in
//!   docs/decisions/design/0116-open-keep-old-gutter.md.

use super::index::Indexed;
use super::points::{FilePoint, FileSink};
use super::source::{
    BlameJob, FileContent, FileMessage, FileSender, FileSource, Loaded, TextJob, Wanted,
};
use super::words::{self, Notice, effective};
use crate::diff::{LINE_H, ScrollState};
use crate::history::model::Selected;
use crate::history::{HistoryEvent, HistorySelection, HistoryView, ViewKind};
use crate::shell::messages::error_text;
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use gitmedussa_core::blame::{BlameModel, BlameOptions, BlameSource};
use gitmedussa_core::{Error, FileLogStatus, ObjectId};
use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyBinding, Pixels, Point, ScrollEvent, SharedString,
    Subscription, Task, WeakEntity, actions, px, size,
};
use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The key context of the File view.
pub const KEY_CONTEXT: &str = "FileView";

actions!(
    file_view,
    [
        /// Scroll up by a line.
        LineUp,
        /// Scroll down by a line.
        LineDown,
        /// Scroll up by a page.
        PageUp,
        /// Scroll down by a page.
        PageDown,
        /// Go to the first line.
        ScrollHome,
        /// Go to the last line.
        ScrollEnd
    ]
);

/// Binds the keys of the File view: up and down scroll a line, Page Up and Page Down a screen,
/// Home and End go to the start and the end. They act while the view has the keyboard. Call once
/// at start-up (and in tests).
pub fn bind_file_view_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        KeyBinding::new("up", LineUp, Some(KEY_CONTEXT)),
        KeyBinding::new("down", LineDown, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("home", ScrollHome, Some(KEY_CONTEXT)),
        KeyBinding::new("end", ScrollEnd, Some(KEY_CONTEXT)),
    ]);
}

/// The clock of the view: seconds since 1970, "now" for the ages of the gutter.
pub type Clock = Rc<dyn Fn() -> i64>;

/// The clock of the application.
pub fn real_clock() -> Clock {
    Rc::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    })
}

/// How long after the text of a file was shown the blame starts when the selection moved: so
/// that moving down the list does not start a run for each commit passed.
pub const SELECTION_SETTLE: Duration = Duration::from_millis(200);

/// How long after the text of the file on disk changed the blame starts again: a burst of
/// changes starts one run.
pub const REFRESH_SETTLE: Duration = Duration::from_millis(1000);

/// What a view is made from.
pub struct FileViewEnv {
    /// Where the text and the blame come from.
    pub source: Box<dyn FileSource>,
    /// The benchmark's sink, if armed.
    pub points: Option<FileSink>,
    /// "Now", for the ages in the gutter.
    pub clock: Clock,
}

/// What the view shows in place of the lines, or the lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Nothing asked for yet, or the File side is not shown.
    Nothing,
    /// The first text is being read.
    Loading,
    /// The lines of a text.
    Text {
        /// How many.
        lines: u32,
    },
    /// A panel, by its name.
    Notice(&'static str),
}

/// What the blame is doing, for the header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlameStatus {
    /// Blame is off, or there is nothing to blame.
    Off,
    /// Blame is on and waits for the text to be shown or for the settle time.
    Waiting,
    /// A run is reading: lines blamed of lines.
    Running {
        /// Lines attributed so far.
        done: u32,
        /// Lines of the file.
        total: u32,
    },
    /// Every line is blamed.
    Done,
    /// The user stopped the run.
    Stopped,
    /// The run failed, for this reason.
    Failed(SharedString),
}

/// One line of the last frame, as the view laid it out.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedLine {
    /// The line, from 0.
    pub line: u32,
    /// Its top, in pixels from the top of the body.
    pub top: f32,
    /// The text as drawn (tabs and control characters made visible).
    pub text: SharedString,
    /// The gutter entry, at the first line of a run.
    pub gutter: Option<PaintedGutter>,
    /// The colour of the band at the edge of the gutter, for a line that is blamed.
    pub band: Option<u32>,
    /// Whether the line is blamed on the commit that is selected.
    pub of_selected: bool,
    /// Whether the line is in the run under the pointer.
    pub hot: bool,
    /// Whether a line marks where a run starts (not above the first line of the file).
    pub boundary: bool,
}

/// The entry pinned at the top of the gutter in the last frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedPin {
    /// The first line of the run it belongs to.
    pub line: u32,
    /// Its top, in pixels from the top of the body: `0`, or negative while it is pushed out.
    pub top: f32,
    /// What it says.
    pub gutter: PaintedGutter,
    /// Whether it draws the mark that a block's first line has above it. The pin sits at the top
    /// of the body, so it never does.
    pub boundary: bool,
}

/// What the gutter says at the first line of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedGutter {
    /// The author.
    pub author: SharedString,
    /// "2h ago".
    pub ago: SharedString,
    /// The short id.
    pub short: SharedString,
    /// True for a line that is not committed yet (the other fields are then empty).
    pub not_committed: bool,
}

/// What the view shows once something was read.
pub(super) enum Content {
    /// Nothing is asked for.
    Nothing,
    /// The first text is being read.
    Loading,
    /// Text with its lines indexed.
    Text(Loaded),
    /// A panel in place of the lines.
    Notice(Notice),
}

/// Which file the view reads and blames.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    wanted: Wanted,
    path: Vec<u8>,
    /// The commit deleted the file: there is no text to read.
    deleted: bool,
}

impl Target {
    fn source(&self) -> BlameSource {
        match self.wanted {
            Wanted::Commit(id) => BlameSource::Commit(id),
            Wanted::WorkTree => BlameSource::WorkTree,
        }
    }
}

/// Which text and which switches a run is for: a run of the same key is never started again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RunKey {
    text_gen: u64,
    options: BlameOptions,
}

/// The run that was started last.
struct Run {
    number: u64,
    key: RunKey,
    /// The run is over (it ended, failed, or was stopped).
    ended: bool,
}

/// What the status line says, apart from the progress of a running run.
enum State {
    Off,
    Waiting,
    Running,
    Done,
    Stopped,
    Failed(SharedString),
}

/// What a frame measures and the view reads: shared with the canvas that measures.
#[derive(Default)]
pub(super) struct Geometry {
    pub lines: Cell<u32>,
    pub widest: Cell<u32>,
    pub gutter_w: Cell<f32>,
    pub cell: Cell<f32>,
    pub origin: Cell<(f32, f32)>,
    /// `(top, left, viewport height)` the rows of the frame were built for.
    pub built: Cell<(f64, f64, f32)>,
}

/// The File view.
pub struct FileView {
    focus: FocusHandle,
    history: WeakEntity<HistoryView>,
    source: Rc<RefCell<Box<dyn FileSource>>>,
    out: FileSender,
    points: Option<FileSink>,
    clock: Clock,
    _subscriptions: Vec<Subscription>,
    _inbox: Task<()>,
    // What the screen shows and selects.
    seen: Option<(ViewKind, Option<Selected>)>,
    side_shown: bool,
    target: Option<Target>,
    selected_id: Option<ObjectId>,
    // The text.
    content: Content,
    job: u64,
    reading: bool,
    reload_queued: bool,
    /// The number of the request that is a reload for the refresh: if it brings the same bytes,
    /// nothing changes.
    refresh_job: Option<u64>,
    force: bool,
    text_gen: u64,
    announced_text: u64,
    /// The text of the view is to be given the keyboard when it is next drawn.
    want_focus: bool,
    presented_gen: u64,
    next_delay: Duration,
    // The blame.
    blame_on: bool,
    moved: bool,
    copied: bool,
    gutter: Option<BlameModel>,
    lanes: super::lanes::Lanes,
    run: Option<Run>,
    run_counter: u64,
    state: State,
    settle: Option<Task<()>>,
    announced_first: u64,
    announced_complete: u64,
    // Looking at it.
    pub(super) focus_handle: FocusHandle,
    pub(super) scroll: Rc<ScrollState>,
    pub(super) geometry: Rc<Geometry>,
    pub(super) pointer: Option<Point<Pixels>>,
    pub(super) hover_line: Option<u32>,
    draws: Cell<u64>,
    tips_built: Cell<u64>,
    record: bool,
    painted: RefCell<Vec<PaintedLine>>,
    painted_pin: RefCell<Option<PaintedPin>>,
}

impl Focusable for FileView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FileView {
    /// A view that follows `history`.
    pub fn new(
        history: &Entity<HistoryView>,
        env: FileViewEnv,
        cx: &mut Context<Self>,
    ) -> FileView {
        let (out, mut inbox) = unbounded::<FileMessage>();
        let inbox_task = cx.spawn(async move |this, cx| {
            while let Some(first) = inbox.next().await {
                let mut messages = vec![first];
                while let Ok(more) = inbox.try_recv() {
                    messages.push(more);
                }
                let gone = this
                    .update(cx, |this, cx| {
                        for message in messages {
                            this.receive(message, cx);
                        }
                        cx.notify();
                    })
                    .is_err();
                if gone {
                    break;
                }
            }
        });
        let subscriptions = vec![
            cx.observe(history, |this, _, cx| this.sync(cx)),
            cx.subscribe(history, |this, _, event: &HistoryEvent, cx| {
                if let HistoryEvent::SelectionChanged(selection) = event {
                    this.selection_event(selection, cx);
                }
            }),
        ];
        let focus = cx.focus_handle();
        FileView {
            focus_handle: focus.clone(),
            focus,
            history: history.downgrade(),
            source: Rc::new(RefCell::new(env.source)),
            out,
            points: env.points,
            clock: env.clock,
            _subscriptions: subscriptions,
            _inbox: inbox_task,
            seen: None,
            side_shown: false,
            target: None,
            selected_id: None,
            content: Content::Nothing,
            job: 0,
            reading: false,
            reload_queued: false,
            refresh_job: None,
            force: false,
            text_gen: 0,
            announced_text: 0,
            want_focus: false,
            presented_gen: 0,
            next_delay: SELECTION_SETTLE,
            blame_on: false,
            moved: false,
            copied: false,
            gutter: None,
            lanes: super::lanes::Lanes::default(),
            run: None,
            run_counter: 0,
            state: State::Off,
            settle: None,
            announced_first: 0,
            announced_complete: 0,
            scroll: Rc::new(ScrollState::default()),
            geometry: Rc::new(Geometry::default()),
            pointer: None,
            hover_line: None,
            draws: Cell::new(0),
            tips_built: Cell::new(0),
            record: false,
            painted: RefCell::default(),
            painted_pin: RefCell::default(),
        }
    }

    /// Follows the screen: reads what it has selected and which side it shows. Called once when
    /// the view is registered.
    pub fn sync_with_history(&mut self, cx: &mut Context<Self>) {
        self.sync(cx);
    }

    // ---- What the screen shows ---------------------------------------------------------------

    /// What is shown.
    pub fn shown(&self) -> Shown {
        match &self.content {
            Content::Nothing => Shown::Nothing,
            Content::Loading => Shown::Loading,
            Content::Text(loaded) => Shown::Text {
                lines: loaded.text.lines,
            },
            Content::Notice(notice) => Shown::Notice(notice.selector),
        }
    }

    /// Whether the File side of the screen is the one shown.
    pub fn side_shown(&self) -> bool {
        self.side_shown
    }

    pub(super) fn content(&self) -> &Content {
        &self.content
    }

    /// The commit selected in the list, for the highlight of its lines.
    pub(super) fn selected_id(&self) -> Option<ObjectId> {
        self.selected_id
    }

    pub(super) fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Looks at what the screen shows and selects, and does what changed.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(history) = self.history.upgrade() else {
            return;
        };
        let (kind, selected) = {
            let history = history.read(cx);
            (history.view_kind(), history.model().selected())
        };
        if self.seen == Some((kind, selected)) {
            return;
        }
        self.seen = Some((kind, selected));
        let side = kind == ViewKind::File;
        if side != self.side_shown {
            self.side_shown = side;
            self.want_focus = side;
            cx.notify();
            if !side {
                self.release(cx);
                return;
            }
        }
        if !side {
            return;
        }
        let target = history.read_with(cx, |history, _| target_of(history, selected));
        self.selected_id = match selected {
            Some(Selected::Commit(id)) => Some(id),
            _ => None,
        };
        if target != self.target {
            self.target = target;
            self.selection_changed(cx);
        }
    }

    /// The screen's event for a selection: the same as what [`FileView::sync`] finds, which the
    /// observation brings too; this is the early path.
    fn selection_event(&mut self, _selection: &HistorySelection, cx: &mut Context<Self>) {
        self.sync(cx);
    }

    /// The File side is not shown any more: nothing is read, nothing runs, nothing is held. The
    /// place in the file stays.
    fn release(&mut self, cx: &mut Context<Self>) {
        self.stop_run();
        // The reader of the text (a thread and a `cat-file`) goes too; the next read makes it.
        self.source.borrow_mut().release_text();
        self.settle = None;
        self.job += 1;
        self.reading = false;
        self.reload_queued = false;
        self.refresh_job = None;
        self.content = Content::Nothing;
        self.gutter = None;
        self.run = None;
        self.target = None;
        self.hover_line = None;
        self.force = false;
        self.state = if self.blame_on {
            State::Waiting
        } else {
            State::Off
        };
        cx.notify();
    }

    /// The selection moved to another file or commit: its text is read, the run for the old one
    /// is stopped.
    fn selection_changed(&mut self, cx: &mut Context<Self>) {
        self.stop_run();
        self.settle = None;
        self.force = false;
        self.hover_line = None;
        self.refresh_job = None;
        self.reload_queued = false;
        self.next_delay = SELECTION_SETTLE;
        if self.blame_on {
            self.state = State::Waiting;
        }
        match self.target.clone() {
            None => {
                self.job += 1;
                self.reading = false;
                self.content = Content::Nothing;
                self.clear_blame();
            }
            Some(target) if target.deleted => {
                self.job += 1;
                self.reading = false;
                self.content = Content::Notice(words::deleted_notice());
                self.clear_blame();
                self.state = State::Off;
            }
            Some(_) => {
                if matches!(self.content, Content::Nothing) {
                    self.content = Content::Loading;
                }
                self.request_text(cx);
            }
        }
        cx.notify();
    }

    fn clear_blame(&mut self) {
        self.gutter = None;
        self.run = None;
        self.state = State::Off;
    }

    fn request_text(&mut self, _cx: &mut Context<Self>) {
        let Some(target) = self.target.clone() else {
            return;
        };
        self.job += 1;
        self.reading = true;
        let job = TextJob {
            job: self.job,
            wanted: target.wanted,
            path: target.path,
            force: self.force,
        };
        self.source.borrow_mut().load(job, self.out.clone());
    }

    /// "Load anyway" on a file that is too large.
    pub fn load_anyway(&mut self, cx: &mut Context<Self>) {
        if self.target.is_none() || !self.side_shown {
            return;
        }
        self.force = true;
        self.refresh_job = None;
        self.request_text(cx);
        cx.notify();
    }

    /// The work tree changed (the automatic refresh read the status): when the file on disk is
    /// shown, it is read again, and nothing happens if the bytes are the same.
    pub fn work_tree_changed(&mut self, cx: &mut Context<Self>) {
        let on_disk = self
            .target
            .as_ref()
            .is_some_and(|t| t.wanted == Wanted::WorkTree);
        if !self.side_shown || !on_disk {
            return;
        }
        if self.reading {
            self.reload_queued = true;
            return;
        }
        self.reload(cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.next_delay = REFRESH_SETTLE;
        self.request_text(cx);
        self.refresh_job = Some(self.job);
    }

    // ---- Messages from the source ------------------------------------------------------------

    /// Takes a message as if the source had sent it (the inbox does this for each message; a
    /// test does it to put what it likes between two frames).
    pub fn receive(&mut self, message: FileMessage, cx: &mut Context<Self>) {
        match message {
            FileMessage::Text { job, result } => {
                if job != self.job {
                    return;
                }
                self.reading = false;
                let refresh = self.refresh_job.take() == Some(job);
                self.text_arrived(result, refresh, cx);
                if std::mem::take(&mut self.reload_queued) {
                    self.work_tree_changed(cx);
                }
            }
            FileMessage::Blame { run, batch } => {
                if !self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.number == run && !r.ended)
                {
                    return;
                }
                self.lanes.commits_arrived();
                if let Some(Err(error)) = self.gutter.as_mut().map(|model| model.apply(batch)) {
                    self.stop_run();
                    self.state = State::Failed(error_text(&error).body.into());
                }
            }
            FileMessage::BlameEnded { run, result } => {
                if !self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.number == run && !r.ended)
                {
                    return;
                }
                self.blame_ended(result, cx);
            }
        }
    }

    fn text_arrived(
        &mut self,
        result: gitmedussa_core::Result<FileContent>,
        refresh: bool,
        cx: &mut Context<Self>,
    ) {
        let content = match result {
            Ok(FileContent::Text(loaded)) => {
                if refresh
                    && matches!(&self.content, Content::Text(old) if old.text.data == loaded.text.data)
                {
                    return;
                }
                if loaded.text.link {
                    let target = String::from_utf8_lossy(&loaded.text.data);
                    Content::Notice(words::link_notice(target.trim_end()))
                } else if loaded.text.lines == 0 {
                    Content::Notice(words::empty_notice())
                } else {
                    Content::Text(loaded)
                }
            }
            Ok(FileContent::Other(file)) => {
                let on_disk = self
                    .target
                    .as_ref()
                    .is_some_and(|t| t.wanted == Wanted::WorkTree);
                match words::notice_for(&file, on_disk) {
                    Some(notice) => Content::Notice(notice),
                    None => Content::Nothing,
                }
            }
            Err(error) => Content::Notice(error_notice(&error)),
        };
        // Whatever was blamed was the text before.
        self.stop_run();
        self.settle = None;
        self.gutter = None;
        self.run = None;
        self.hover_line = None;
        self.text_gen += 1;
        self.state = State::Off;
        let is_text = matches!(content, Content::Text(_));
        self.content = content;
        if is_text {
            self.plan_blame(self.next_delay, cx);
        }
        cx.notify();
    }

    fn blame_ended(&mut self, result: gitmedussa_core::Result<()>, cx: &mut Context<Self>) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.ended = true;
        match result {
            Ok(()) => {
                if self.gutter.as_ref().is_some_and(|m| m.is_complete()) {
                    self.state = State::Done;
                } else {
                    // Git ended without covering the file: it is not the file that was read. The
                    // file on disk is read again, in case it changed in between.
                    self.state = State::Failed(
                        "The blame did not cover every line. The file may have changed.".into(),
                    );
                    if self
                        .target
                        .as_ref()
                        .is_some_and(|t| t.wanted == Wanted::WorkTree)
                    {
                        self.work_tree_changed(cx);
                    }
                }
            }
            Err(Error::Cancelled { .. }) => {
                self.state = State::Stopped;
            }
            Err(error) => {
                self.state = State::Failed(error_text(&error).body.into());
            }
        }
    }

    // ---- The blame ---------------------------------------------------------------------------

    /// Whether "Show blame" is on.
    pub fn blame_on(&self) -> bool {
        self.blame_on
    }

    /// Turns "Show blame" on or off.
    pub fn set_blame(&mut self, on: bool, cx: &mut Context<Self>) {
        if on == self.blame_on {
            return;
        }
        self.blame_on = on;
        if on {
            self.state = State::Waiting;
            self.plan_blame(Duration::ZERO, cx);
        } else {
            self.stop_run();
            self.settle = None;
            self.clear_blame();
        }
        cx.notify();
    }

    /// The click on "Show blame" from the Diff side: blame is turned on and the screen switches to
    /// the File side, where the text is read and blame starts as usual.
    pub fn show_blame(&mut self, cx: &mut Context<Self>) {
        self.set_blame(true, cx);
        if let Some(history) = self.history.upgrade() {
            history.update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
        }
    }

    /// The "Detect moved lines" switch as the user left it.
    pub fn moved(&self) -> bool {
        self.moved
    }

    /// The "Detect copied lines" switch as the user left it.
    pub fn copied(&self) -> bool {
        self.copied
    }

    /// Sets "Detect moved lines".
    pub fn set_moved(&mut self, on: bool, cx: &mut Context<Self>) {
        if on != self.moved {
            self.moved = on;
            self.switches_changed(cx);
        }
    }

    /// Sets "Detect copied lines". Copied lines include moved lines in Git, so the run is the
    /// same with the other switch on or off while this one is on.
    pub fn set_copied(&mut self, on: bool, cx: &mut Context<Self>) {
        if on != self.copied {
            self.copied = on;
            self.switches_changed(cx);
        }
    }

    fn switches_changed(&mut self, cx: &mut Context<Self>) {
        if self.blame_on {
            self.plan_blame(Duration::ZERO, cx);
        }
        cx.notify();
    }

    /// What git is asked for.
    pub fn options(&self) -> BlameOptions {
        effective(self.moved, self.copied)
    }

    /// What the blame is doing.
    pub fn blame_status(&self) -> BlameStatus {
        match &self.state {
            State::Off => BlameStatus::Off,
            State::Waiting => BlameStatus::Waiting,
            State::Done => BlameStatus::Done,
            State::Stopped => BlameStatus::Stopped,
            State::Failed(why) => BlameStatus::Failed(why.clone()),
            State::Running => {
                let filling = self.gutter.as_ref();
                BlameStatus::Running {
                    done: filling.map_or(0, |m| m.attributed_lines()),
                    total: filling.map_or(0, |m| m.line_count()),
                }
            }
        }
    }

    /// Stops the blame run, as the user asks. What arrived stays shown.
    pub fn stop_blame(&mut self, cx: &mut Context<Self>) {
        if self.run.as_ref().is_some_and(|r| !r.ended) {
            self.stop_run();
            self.state = State::Stopped;
            cx.notify();
        }
    }

    /// Stops the run that goes, if one does: its `git` is killed.
    fn stop_run(&mut self) {
        if let Some(run) = self.run.as_mut() {
            if !run.ended {
                run.ended = true;
                self.source.borrow_mut().stop_blame();
            }
        }
    }

    /// Decides whether a run is to start now, later or not, from what is shown and wanted.
    fn plan_blame(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.settle = None;
        if !self.blame_on || !self.side_shown {
            return;
        }
        let Content::Text(_) = &self.content else {
            // Nothing to blame yet (or ever, for a panel).
            self.state = match self.content {
                Content::Nothing | Content::Loading => State::Waiting,
                _ => State::Off,
            };
            return;
        };
        let key = RunKey {
            text_gen: self.text_gen,
            options: self.options(),
        };
        if self.run.as_ref().is_some_and(|r| r.key == key) {
            return;
        }
        if self.presented_gen != self.text_gen {
            // The frame that shows the text has not been presented: it calls this again.
            self.state = State::Waiting;
            return;
        }
        if delay.is_zero() {
            self.start_run(key);
        } else {
            self.state = State::Waiting;
            self.settle = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                this.update(cx, |this, cx| {
                    this.plan_blame(Duration::ZERO, cx);
                    cx.notify();
                })
                .ok();
            }));
        }
    }

    fn start_run(&mut self, key: RunKey) {
        let (Some(target), Content::Text(loaded)) = (self.target.clone(), &self.content) else {
            return;
        };
        let lines = loaded.text.lines;
        self.stop_run();
        self.run_counter += 1;
        // A change of a switch clears the gutter: the results of the new run show as they
        // arrive, and one model is held at a time.
        self.gutter = Some(BlameModel::new(lines));
        self.run = Some(Run {
            number: self.run_counter,
            key,
            ended: false,
        });
        self.state = State::Running;
        let job = BlameJob {
            run: self.run_counter,
            source: target.source(),
            path: target.path,
            options: key.options,
        };
        self.source.borrow_mut().start_blame(job, self.out.clone());
    }

    /// Gives the view where the lane colours of the bands come from (the graph), or takes it
    /// away. The bands are grey until the graph answers.
    pub fn set_lane_lookup(
        &mut self,
        lookup: Option<super::lanes::LaneLookup>,
        cx: &mut Context<Self>,
    ) {
        self.lanes.set_lookup(lookup);
        cx.notify();
    }

    /// The graph's rows changed (a load, a rebuild, hide, solo, show): the bands are coloured
    /// again at the next frame.
    pub fn graph_changed(&mut self, cx: &mut Context<Self>) {
        self.lanes.graph_changed();
        cx.notify();
    }

    /// The graph said its rows changed: see [`Lanes::graph_event`](super::lanes::Lanes::graph_event).
    pub fn graph_event(
        &mut self,
        generation: u32,
        rows: u32,
        loading: bool,
        cx: &mut Context<Self>,
    ) {
        if self.lanes.graph_event(generation, rows, loading) {
            cx.notify();
        }
    }

    /// Brings the lane colours up to date, if blame results or the graph changed since the last
    /// frame: at most once per frame, from the start of the frame.
    pub(super) fn refresh_lanes(&mut self, cx: &mut Context<Self>) {
        self.lanes.refresh(self.gutter.as_ref(), cx);
    }

    /// The colour of the band of commit `id`: its lane in the graph, or grey.
    pub(super) fn band_of(&self, id: &ObjectId) -> u32 {
        self.lanes.band(id)
    }

    /// The blame as it is shown.
    pub fn gutter(&self) -> Option<&BlameModel> {
        self.gutter.as_ref()
    }

    // ---- Presented frames and points ---------------------------------------------------------

    /// The frame that shows the text of generation `text_gen` (if given) was presented, and so were
    /// the frames of the `due` points.
    pub(super) fn presented(
        &mut self,
        text_gen: Option<u64>,
        due: Vec<FilePoint>,
        cx: &mut Context<Self>,
    ) {
        if let Some(text_gen) = text_gen.filter(|&g| g == self.text_gen) {
            self.presented_gen = text_gen;
            self.point(FilePoint::TextShown);
            self.plan_blame(self.next_delay, cx);
        }
        for point in due {
            self.point(point);
        }
    }

    fn point(&self, point: FilePoint) {
        if let Some(sink) = &self.points {
            sink(point, Instant::now());
        }
    }

    pub(super) fn points_armed(&self) -> bool {
        self.points.is_some()
    }

    /// The points this frame makes due, and marks them told.
    pub(super) fn due_points(&mut self) -> Vec<FilePoint> {
        let mut due = Vec::new();
        let Some(run) = &self.run else {
            return due;
        };
        let number = run.number;
        if self.announced_first != number
            && self
                .gutter
                .as_ref()
                .is_some_and(|g| g.attributed_lines() > 0)
        {
            self.announced_first = number;
            due.push(FilePoint::FirstBlameShown);
        }
        if self.announced_complete != number && matches!(self.state, State::Done) {
            self.announced_complete = number;
            due.push(FilePoint::BlameComplete);
        }
        due
    }

    /// The text of generation `text_gen` is in this frame: true once for each.
    pub(super) fn announce_text(&mut self) -> Option<u64> {
        if matches!(self.content, Content::Text(_)) && self.announced_text != self.text_gen {
            self.announced_text = self.text_gen;
            Some(self.text_gen)
        } else {
            None
        }
    }

    // ---- Scrolling ---------------------------------------------------------------------------

    /// Pixels scrolled down.
    pub fn scroll_top(&self) -> f64 {
        self.scroll.top()
    }

    /// The first line in view (from 0).
    pub fn top_line(&self) -> u32 {
        (self.scroll.top() / LINE_H).floor() as u32
    }

    /// The size of the viewport of the last frame.
    pub fn viewport(&self) -> (f32, f32) {
        self.scroll.viewport()
    }

    /// Scrolls so that `line` is the first in view, as far as the end of the file allows.
    pub fn scroll_to_line(&mut self, line: u32, cx: &mut Context<Self>) {
        self.scroll.force_top(f64::from(line) * LINE_H);
        self.refresh_hover(cx);
        cx.notify();
    }

    /// Scrolls by `(right, down)` pixels, inside the content.
    pub fn scroll_by(&mut self, right: f64, down: f64, cx: &mut Context<Self>) {
        if self.scroll.scroll_by(right, down) {
            self.refresh_hover(cx);
            cx.notify();
        }
    }

    pub(super) fn page(&self) -> f64 {
        f64::from(self.scroll.viewport().1).max(2. * LINE_H) - LINE_H
    }

    pub(super) fn on_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let (width, height) = self.scroll.viewport();
        let delta = event
            .delta
            .pixel_delta(px(LINE_H as f32), size(px(width), px(height)));
        let (mut dx, mut dy) = (f64::from(f32::from(delta.x)), f64::from(f32::from(delta.y)));
        if event.modifiers.shift && dx == 0. {
            (dx, dy) = (dy, 0.);
        }
        // The wheel reports how far the content moved: scrolling down is a negative delta.
        self.scroll_by(-dx, -dy, cx);
    }

    pub(super) fn hover_at(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.pointer = Some(position);
        let (_, origin_y) = self.geometry.origin.get();
        let y =
            f64::from(f32::from(position.y) - origin_y) + self.scroll.top() - super::body::PAD_TOP;
        let line = (y >= 0.)
            .then(|| (y / LINE_H) as u32)
            .filter(|&n| n < self.geometry.lines.get());
        if line != self.hover_line {
            self.hover_line = line;
            cx.notify();
        }
    }

    pub(super) fn hover_gone(&mut self, cx: &mut Context<Self>) {
        self.pointer = None;
        if self.hover_line.take().is_some() {
            cx.notify();
        }
    }

    fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        if let Some(position) = self.pointer {
            self.hover_at(position, cx);
        }
    }

    pub(super) fn key_scroll(&mut self, down: f64, cx: &mut Context<Self>) {
        self.scroll_by(0., down, cx);
    }

    pub(super) fn key_to(&mut self, top: f64, cx: &mut Context<Self>) {
        self.scroll.set_top(top);
        self.refresh_hover(cx);
        cx.notify();
    }

    // ---- The gutter --------------------------------------------------------------------------

    /// A click on the gutter entry of `commit`: that commit is selected in the list, when it is
    /// one of its rows; otherwise nothing happens.
    pub(super) fn select_blamed(
        &mut self,
        commit: ObjectId,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(history) = self.history.upgrade() else {
            return;
        };
        history.update(cx, |history, cx| {
            if history.model().position(commit).is_some() {
                history.select_commit(commit, window, cx);
            }
        });
    }

    /// What the tooltip of the gutter at `line` says: the message, the author and the day, the
    /// short id, and the name the file had there when it is not the one shown.
    pub fn tip_for(&self, line: u32) -> Option<String> {
        self.tips_built.set(self.tips_built.get() + 1);
        let gutter = self.gutter.as_ref()?;
        let blame = gutter.line(line)?;
        let Some(commit) = blame.commit else {
            return Some(words::NOT_COMMITTED.to_string());
        };
        let shown = self.target.as_ref().map(|t| t.path.as_slice());
        let origin = (shown != Some(blame.file)).then_some(blame.file);
        Some(words::tip(&commit, origin))
    }

    // ---- For tests and the benchmark ---------------------------------------------------------

    /// How many tooltip texts were built so far: only a tooltip that is shown builds one.
    pub fn tip_builds(&self) -> u64 {
        self.tips_built.get()
    }

    /// Starts or stops recording what each frame lays out (for tests).
    pub fn record_painted(&mut self, on: bool) {
        self.record = on;
    }

    pub(super) fn recording(&self) -> bool {
        self.record
    }

    /// The lines of the last frame, while recording is on.
    pub fn painted(&self) -> Ref<'_, Vec<PaintedLine>> {
        self.painted.borrow()
    }

    /// The entry pinned at the top of the gutter in the last frame, while recording is on.
    pub fn painted_pin(&self) -> Option<PaintedPin> {
        self.painted_pin.borrow().clone()
    }

    pub(super) fn set_painted_pin(&self, pin: Option<PaintedPin>) {
        *self.painted_pin.borrow_mut() = pin;
    }

    pub(super) fn set_painted(&self, lines: Vec<PaintedLine>) {
        *self.painted.borrow_mut() = lines;
    }

    /// The bytes the view holds on the heap: the text, the line index and the blame.
    pub fn heap_bytes(&self) -> usize {
        let text = match &self.content {
            Content::Text(loaded) => loaded.text.data.capacity() + loaded.indexed.heap_bytes(),
            _ => 0,
        };
        text + self.gutter.as_ref().map_or(0, |g| g.heap_bytes())
    }

    /// The screen this view lives in, while it is open.
    pub(super) fn history_entity(&self) -> Option<Entity<HistoryView>> {
        self.history.upgrade()
    }

    /// How many times the view was drawn.
    pub fn draws(&self) -> u64 {
        self.draws.get()
    }

    /// True once after the File side was shown: the frame gives the keyboard to the view, so
    /// that the arrow and page keys scroll at once.
    pub(super) fn take_focus_request(&mut self) -> bool {
        std::mem::take(&mut self.want_focus)
    }

    pub(super) fn count_draw(&self) {
        self.draws.set(self.draws.get() + 1);
    }

    /// What the screen's stop calls: stops every run of the source. It holds only the source, not
    /// the view.
    pub fn stopper(&self) -> Box<dyn FnOnce()> {
        let source = Rc::clone(&self.source);
        Box::new(move || {
            if let Ok(mut source) = source.try_borrow_mut() {
                source.stop();
            }
        })
    }

    /// The kind of side the screen shows.
    pub fn kind_wanted(&self) -> ViewKind {
        if self.side_shown {
            ViewKind::File
        } else {
            ViewKind::Diff
        }
    }

    /// The text and its index, when text is shown.
    pub(super) fn text(&self) -> Option<(&[u8], &Indexed)> {
        match &self.content {
            Content::Text(loaded) => Some((&loaded.text.data, &loaded.indexed)),
            _ => None,
        }
    }
}

/// What the screen has selected, as a target for the view.
fn target_of(history: &HistoryView, selected: Option<Selected>) -> Option<Target> {
    match selected? {
        Selected::Extra => Some(Target {
            wanted: Wanted::WorkTree,
            path: history.path().to_vec(),
            deleted: false,
        }),
        Selected::Commit(_) => {
            let commit = history.selected_commit()?;
            Some(Target {
                wanted: Wanted::Commit(commit.id),
                path: commit.path,
                deleted: commit.status == FileLogStatus::Deleted,
            })
        }
    }
}

/// The panel for a file that could not be read.
fn error_notice(error: &Error) -> Notice {
    let text = error_text(error);
    Notice {
        selector: "file-state-error",
        title: "This file could not be shown".to_string(),
        lines: vec![format!("{}. {}", text.heading, text.body)],
        load_anyway: false,
    }
}
