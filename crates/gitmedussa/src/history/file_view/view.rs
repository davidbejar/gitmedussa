//! The File view: the file at the selected commit (or on disk) as lines, and the blame gutter.
//! See the module documentation of [`super`].

use super::points::FileSink;
use super::source::{FileMessage, FileSender, FileSource};
use crate::history::{HistoryView, ViewKind};
use futures::channel::mpsc::unbounded;
use gitmedussa_core::blame::{BlameModel, BlameOptions};
use gpui::{
    div, prelude::*, Context, FocusHandle, Focusable, Render, SharedString, WeakEntity, Window,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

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

/// Binds the keys of the File view: up and down scroll a line, Page Up and Page Down a screen,
/// Home and End go to the start and the end. They act while the view has the keyboard. Call once
/// at start-up (and in tests).
pub fn bind_file_view_keys(_cx: &mut gpui::App) {}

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

/// The File view.
pub struct FileView {
    focus: FocusHandle,
    draws: Cell<u64>,
    _painted: RefCell<Vec<PaintedLine>>,
    _history: WeakEntity<HistoryView>,
    _source: Rc<RefCell<Box<dyn FileSource>>>,
    _out: FileSender,
}

impl Focusable for FileView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FileView {
    /// A view that follows `history`.
    pub fn new(
        history: WeakEntity<HistoryView>,
        env: FileViewEnv,
        cx: &mut Context<Self>,
    ) -> FileView {
        let (out, _inbox) = unbounded::<FileMessage>();
        FileView {
            focus: cx.focus_handle(),
            draws: Cell::new(0),
            _painted: RefCell::default(),
            _history: history,
            _source: Rc::new(RefCell::new(env.source)),
            _out: out,
        }
    }

    /// What is shown.
    pub fn shown(&self) -> Shown {
        Shown::Nothing
    }

    /// Whether the File side of the screen is the one shown.
    pub fn side_shown(&self) -> bool {
        false
    }

    /// Whether "Show blame" is on.
    pub fn blame_on(&self) -> bool {
        false
    }

    /// Turns "Show blame" on or off.
    pub fn set_blame(&mut self, _on: bool, _cx: &mut Context<Self>) {}

    /// The "Detect moved lines" switch as the user left it.
    pub fn moved(&self) -> bool {
        false
    }

    /// The "Detect copied lines" switch as the user left it.
    pub fn copied(&self) -> bool {
        false
    }

    /// Sets "Detect moved lines".
    pub fn set_moved(&mut self, _on: bool, _cx: &mut Context<Self>) {}

    /// Sets "Detect copied lines".
    pub fn set_copied(&mut self, _on: bool, _cx: &mut Context<Self>) {}

    /// What git is asked for.
    pub fn options(&self) -> BlameOptions {
        BlameOptions::default()
    }

    /// What the blame is doing.
    pub fn blame_status(&self) -> BlameStatus {
        BlameStatus::Off
    }

    /// Stops the blame run, as the user asks.
    pub fn stop_blame(&mut self, _cx: &mut Context<Self>) {}

    /// "Load anyway" on a file that is too large.
    pub fn load_anyway(&mut self, _cx: &mut Context<Self>) {}

    /// The work tree changed (the automatic refresh read the status).
    pub fn work_tree_changed(&mut self, _cx: &mut Context<Self>) {}

    /// The blame as it is shown.
    pub fn gutter(&self) -> Option<&BlameModel> {
        None
    }

    /// Pixels scrolled down.
    pub fn scroll_top(&self) -> f64 {
        0.
    }

    /// The first line in view (from 0).
    pub fn top_line(&self) -> u32 {
        0
    }

    /// Scrolls so that `line` is the first in view.
    pub fn scroll_to_line(&mut self, _line: u32, _cx: &mut Context<Self>) {}

    /// Scrolls by `(right, down)` pixels, inside the content.
    pub fn scroll_by(&mut self, _right: f64, _down: f64, _cx: &mut Context<Self>) {}

    /// Starts or stops recording what each frame lays out (for tests).
    pub fn record_painted(&mut self, _on: bool) {}

    /// The lines of the last frame, while recording is on.
    pub fn painted(&self) -> std::cell::Ref<'_, Vec<PaintedLine>> {
        self._painted.borrow()
    }

    /// What the tooltip of the gutter entry at `line` says.
    pub fn tip_for(&self, _line: u32) -> Option<String> {
        None
    }

    /// The bytes the view holds on the heap: the text, the line index and the blame.
    pub fn heap_bytes(&self) -> usize {
        0
    }

    /// How many times the view was drawn.
    pub fn draws(&self) -> u64 {
        self.draws.get()
    }

    /// Follows the screen: reads what it has selected and which side it shows. Called once when
    /// the view is registered.
    pub fn sync_with_history(&mut self, _cx: &mut Context<Self>) {}

    /// What the screen's stop calls: stops every run of the source. It holds only the source, not
    /// the view.
    pub fn stopper(&self) -> Box<dyn FnOnce()> {
        let source = Rc::clone(&self._source);
        Box::new(move || {
            if let Ok(mut source) = source.try_borrow_mut() {
                source.stop();
            }
        })
    }

    /// The kind of side the screen shows.
    pub fn kind_wanted(&self) -> ViewKind {
        ViewKind::Diff
    }
}

impl Render for FileView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.draws.set(self.draws.get() + 1);
        div().size_full()
    }
}
