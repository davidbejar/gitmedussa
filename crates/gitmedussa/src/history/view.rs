//! The file history screen: a view that takes the place of the graph in the centre of a tab.
//!
//! It owns the list ([`Model`]), the runs that fill it (a [`HistorySource`]), the diff of the
//! selected commit ([`DiffPane`]) and the strip. It tells whoever shows it what the user asked
//! through [`HistoryEvent`]: close, and show a commit in the graph. The window puts it in a page
//! (`MainView::open_file_history`) and closes it on those events.
//!
//! # What runs
//!
//! Everything that waits for Git runs on a worker of the source, which sends [`Message`]s. One
//! foreground task takes every message that is waiting, applies them in one update and notifies
//! once, so a burst of batches is one change of the list and one draw. Nothing on the main thread
//! costs more than appending a chunk, except the one pass over a chunk that looks for the start
//! commit in the first one. Closing the screen, or dropping it (a closed tab or window, a page
//! that was replaced) stops the source: every `git` child it started is killed.
//!
//! # The seams of the next packages
//!
//! - The extra top row: [`HistoryView::set_extra_row`] (package 4 fills it); selecting it shows
//!   a note in the diff pane until that package puts its own.
//! - The File view: [`HistoryView::set_file_view`] gives the screen a view for the File side. The
//!   Diff / File switch is drawn only while one is registered, so no placeholder ever shows;
//!   [`HistoryView::set_header_extra`] gives the header a place for the blame switches.
//! - What the File view needs to follow: [`HistoryView::selected_commit`] and
//!   [`HistoryEvent::SelectionChanged`].
//! - The entry function: `MainView::open_file_history` (packages 7 and 8 call it).

use super::chunk::Row;
use super::diff_pane::DiffPane;
use super::layout;
use super::list::{self, TextCache, ROW_H};
use super::model::{Extra, Item, Model, Selected, Status};
use super::points::{HistoryPoint, PointSink};
use super::source::{HistorySource, Message, Sender};
use super::strip::{self, Strip};
use super::text::lossy;
use crate::diff::{
    segment, segmented, DiffChoices, DiffDocument, DiffEvent, DiffHeader, DiffView, SharedChoices,
};
use crate::graph::scrollbar_view::{scrollbar, ScrollbarState};
use crate::graph::DetailsPort;
use crate::shell::divider::{Divider, Side, Sizes};
use crate::shell::left_panel::icons::{icon, Icon};
use crate::shell::messages::{error_text, ErrorText};
use crate::theme;
use futures::channel::mpsc::{unbounded, UnboundedReceiver};
use futures::StreamExt;
use gitmedussa_core::{
    DetailsEvent, Error, FileEvent, FileLogRequest, FileLogStatus, FileRequest,
    LaterCommitsRequest, ObjectId,
};
use gpui::{
    actions, div, point, prelude::*, px, uniform_list, AnyElement, AnyView, App, ClickEvent,
    Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyBinding, Render,
    ScrollStrategy, SharedString, Subscription, Task, UniformListScrollHandle, Window,
};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

actions!(
    file_history,
    [
        /// Select the commit above the selected one.
        SelectPreviousCommit,
        /// Select the commit below the selected one.
        SelectNextCommit,
        /// Select the commit a screen above.
        SelectPageUp,
        /// Select the commit a screen below.
        SelectPageDown,
        /// Select the first item of the list.
        SelectFirstItem,
        /// Select the last commit of the list.
        SelectLastItem,
        /// Close the history and go back to the graph.
        CloseHistory
    ]
);

/// The key context of the screen.
pub const KEY_CONTEXT: &str = "FileHistory";

/// Binds the keys of the screen: up and down move the selection, Escape closes the screen. Call
/// once at start-up (and in tests).
pub fn bind_history_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPreviousCommit, Some(KEY_CONTEXT)),
        KeyBinding::new("down", SelectNextCommit, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("home", SelectFirstItem, Some(KEY_CONTEXT)),
        KeyBinding::new("end", SelectLastItem, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseHistory, Some(KEY_CONTEXT)),
    ]);
}

/// Which side of the screen is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    /// What the selected commit did to the file.
    Diff,
    /// The file at the selected commit (package 6).
    File,
}

/// What the screen tells whoever shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryEvent {
    /// The user closed the screen (Escape, the X, the diff view's own close).
    Close,
    /// The user chose "Show in graph" for this commit.
    ShowInGraph(ObjectId),
    /// A choice of the diff view changed: the settings file keeps it.
    ChoicesChanged,
    /// The user chose "Show in graph" on the extra row: the graph's uncommitted-changes row is
    /// meant (the extra row is not a commit).
    ShowUncommittedInGraph,
    /// The selection moved to another row (or the first row was selected): what is selected now.
    SelectionChanged(HistorySelection),
    /// The user used a control of the diff view ("Load anyway", "Ignore whitespace", "Compute
    /// MD5") while the extra row's own diff is shown ([`HistoryView::show_extra_document`]): its
    /// owner answers, as the screen cannot.
    ExtraDiff(DiffEvent),
}

/// What is selected in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistorySelection {
    /// The extra row ([`HistoryView::set_extra_row`]).
    Extra,
    /// A commit of the history.
    Commit(SelectedCommit),
}

/// The diff view's worker of the screen, with the channels of its replies.
pub struct DiffWorker {
    /// The worker.
    pub port: Box<dyn DetailsPort>,
    /// Where the worker's file replies arrive.
    pub files: UnboundedReceiver<FileEvent>,
    /// Where its commit replies would arrive (never asked for; kept so the worker's sink stays
    /// open).
    pub details: UnboundedReceiver<DetailsEvent>,
}

/// What a screen is made from.
pub struct HistoryEnv {
    /// The path of the file at `start`: bytes relative to the top of the work tree.
    pub path: Vec<u8>,
    /// The commit the user came from.
    pub start: ObjectId,
    /// The commit `HEAD` named when the screen opened; `None` when there is none (an unborn
    /// branch, or the refs are not known): the later commits are then not looked for.
    pub head: Option<ObjectId>,
    /// Which side is shown first.
    pub initial: ViewKind,
    /// The File side is asked for with blame on (the menu's "File blame"). The screen only keeps
    /// the wish ([`HistoryView::blame_wanted`]); the File view acts on it.
    pub blame: bool,
    /// Select the "Uncommitted changes" row, when the file has one, instead of a commit: the
    /// first selection is held back until the owner of the row says whether it exists
    /// ([`HistoryView::uncommitted_answered`]). Used with `blame`.
    pub uncommitted_first: bool,
    /// The window's diff choices.
    pub choices: SharedChoices,
    /// Where the rows come from.
    pub source: Box<dyn HistorySource>,
    /// The diff view's worker; `None` for a window made without one.
    pub worker: Option<DiffWorker>,
    /// The benchmark's sink, if armed.
    pub points: Option<PointSink>,
    /// The window's wanted sizes: the list's width and the blame gutter's are in it.
    pub sizes: Entity<Sizes>,
}

/// The selected commit, for the views beside the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedCommit {
    /// The commit.
    pub id: ObjectId,
    /// Its first parent.
    pub parent: Option<ObjectId>,
    /// What it did to the file.
    pub status: FileLogStatus,
    /// The path of the file at the commit.
    pub path: Vec<u8>,
    /// For a rename or a copy, the path before.
    pub old_path: Option<Vec<u8>>,
}

/// The screen.
pub struct HistoryView {
    path: Vec<u8>,
    /// The start commit, kept for a later run that waits for `HEAD`.
    start: ObjectId,
    /// True while no later run was started and none was ruled out: `HEAD` was not known at open.
    waiting_for_head: bool,
    /// The path split for the header: the folders and the name.
    title: (SharedString, SharedString),
    model: Model,
    source: Box<dyn HistorySource>,
    out: Sender,
    pane: DiffPane,
    choices: SharedChoices,
    kind: ViewKind,
    /// The side the screen was asked to open in; the File side only once a view is registered.
    wanted: ViewKind,
    /// The screen was opened for blame (the File view reads it).
    blame: bool,
    file_view: Option<AnyView>,
    header_extra: Option<AnyView>,
    extra_note: Option<SharedString>,
    /// What the extra row's strip says under its title, when its owner has more to say.
    extra_detail: Option<SharedString>,
    /// True while the extra row's owner has its own document in the diff view: the controls of
    /// the diff view then go to the owner.
    owner_document: bool,
    stop_hooks: Vec<Box<dyn FnOnce()>>,
    strip: Option<Strip>,
    failure: Option<ErrorText>,
    texts: TextCache,
    scroll: UniformListScrollHandle,
    scrollbar: Rc<ScrollbarState>,
    focus: FocusHandle,
    /// The wanted sizes of the window, one set for all tabs.
    sizes: Entity<Sizes>,
    /// The width of the centre this frame, from the window (`0` until it says).
    centre_w: Cell<f32>,
    /// The width the Diff / File view has this frame (`0` until the screen is drawn).
    right_w: Cell<f32>,
    points: Option<PointSink>,
    first_reported: bool,
    complete_reported: bool,
    /// How many times the screen was drawn (tests of how often it is updated).
    draws: Cell<u64>,
    _tasks: Vec<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl Focusable for HistoryView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Drop for HistoryView {
    fn drop(&mut self) {
        self.stop();
    }
}

fn split_title(path: &[u8]) -> (SharedString, SharedString) {
    let text = lossy(path);
    match text.rfind('/') {
        Some(at) => (
            text[..=at].to_string().into(),
            text[at + 1..].to_string().into(),
        ),
        None => (SharedString::default(), text.to_string().into()),
    }
}

impl HistoryView {
    /// A screen for the history of `env.path` from `env.start`. It starts the runs at once.
    pub fn new(env: HistoryEnv, cx: &mut Context<Self>) -> HistoryView {
        let HistoryEnv {
            path,
            start,
            head,
            initial,
            blame,
            uncommitted_first,
            choices,
            mut source,
            worker,
            points,
            sizes,
        } = env;
        let (out, inbox) = unbounded::<Message>();
        let diff_view = cx.new(|cx| {
            let mut view = DiffView::new(choices.clone(), cx);
            view.set_closable(false, cx);
            view
        });
        let mut tasks = vec![cx.spawn(async move |this, cx| {
            let mut inbox = inbox;
            while let Some(first) = inbox.next().await {
                // Everything that is waiting goes in one update.
                let mut batch = vec![first];
                while let Ok(more) = inbox.try_recv() {
                    batch.push(more);
                }
                if this.update(cx, |this, cx| this.apply(batch, cx)).is_err() {
                    break;
                }
            }
        })];
        let port = worker.map(|worker| {
            let DiffWorker {
                port,
                files,
                details,
            } = worker;
            tasks.push(cx.spawn(async move |this, cx| {
                let (mut files, _details) = (files, details);
                while let Some(event) = files.next().await {
                    if this
                        .update(cx, |this, cx| this.pane.file_event(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }));
            port
        });
        let subscriptions = vec![
            cx.subscribe(
                &diff_view,
                |this: &mut HistoryView, _, event: &DiffEvent, cx| match event {
                    DiffEvent::CloseRequested => cx.emit(HistoryEvent::Close),
                    DiffEvent::ModeChanged(_)
                    | DiffEvent::WordDiffChanged(_)
                    | DiffEvent::WholeFileChanged(_) => cx.emit(HistoryEvent::ChoicesChanged),
                    DiffEvent::IgnoreWhitespaceChanged(_) => {
                        if this.owner_document {
                            cx.emit(HistoryEvent::ExtraDiff(event.clone()));
                        } else {
                            this.pane.diff_event(event, cx);
                        }
                        cx.emit(HistoryEvent::ChoicesChanged);
                    }
                    DiffEvent::LoadAnyway | DiffEvent::ComputeMd5(_) => {
                        if this.owner_document {
                            cx.emit(HistoryEvent::ExtraDiff(event.clone()));
                        } else {
                            this.pane.diff_event(event, cx);
                        }
                    }
                    // The history's own diff has no such button.
                    DiffEvent::HistoryRequested => {}
                },
            ),
            // A reset or a load of the saved sizes redraws the screen; a drag does by itself.
            cx.observe(&sizes, |_, _, cx| cx.notify()),
        ];
        source.start_log(
            FileLogRequest {
                start,
                path: path.clone(),
            },
            out.clone(),
        );
        // The later commits only make sense from a head that is not the start itself.
        if let Some(head) = head.filter(|head| *head != start) {
            source.start_later(
                LaterCommitsRequest {
                    start,
                    head,
                    path: path.clone(),
                },
                out.clone(),
            );
        }
        if let Some(sink) = &points {
            sink(HistoryPoint::Opened, Instant::now());
        }
        let mut model = Model::new(start);
        model.hold_selection(uncommitted_first);
        HistoryView {
            title: split_title(&path),
            start,
            waiting_for_head: head.is_none(),
            path,
            model,
            source,
            out,
            pane: DiffPane::new(diff_view, port),
            choices,
            kind: ViewKind::Diff,
            wanted: initial,
            blame,
            file_view: None,
            header_extra: None,
            extra_note: None,
            extra_detail: None,
            owner_document: false,
            stop_hooks: Vec::new(),
            strip: None,
            failure: None,
            texts: TextCache::default(),
            scroll: UniformListScrollHandle::new(),
            scrollbar: Rc::default(),
            focus: cx.focus_handle(),
            sizes,
            centre_w: Cell::new(0.),
            right_w: Cell::new(0.),
            points,
            first_reported: false,
            complete_reported: false,
            draws: Cell::new(0),
            _tasks: tasks,
            _subscriptions: subscriptions,
        }
    }

    /// The window's wanted sizes (tests and the File view read the widths through it).
    pub fn sizes(&self) -> &Entity<Sizes> {
        &self.sizes
    }

    /// The width the centre is about to be drawn at, from the window that lays it out: this frame
    /// shares the row out with it, not with a width measured in the last one (the graph gets its
    /// width the same way, see `GraphView::expect_width`).
    pub(crate) fn expect_width(&self, width: f32) {
        self.centre_w.set(width);
    }

    /// The width the Diff / File view has in the frame being drawn: `0` before the first draw.
    pub fn right_width(&self) -> f32 {
        self.right_w.get()
    }

    // ---- What the runs send -----------------------------------------------------------------

    /// Applies every message that was waiting, as one change of the screen.
    fn apply(&mut self, messages: Vec<Message>, cx: &mut Context<Self>) {
        let mut moved = false;
        let above = self.model.items_above_rows();
        for message in messages {
            match message {
                Message::Rows(chunk) => moved |= self.model.push(chunk).selection_changed,
                Message::Ended(Ok(())) => self.model.ended(Ok(())),
                Message::Ended(Err(Error::Cancelled { .. })) => self.model.ended(Ok(())),
                Message::Ended(Err(error)) => {
                    let text = error_text(&error);
                    self.model.ended(Err(text.heading.to_string()));
                    self.failure = Some(text);
                }
                Message::LaterRows(chunk) => self.model.push_later(chunk),
                Message::LaterEnded(Ok(())) => self.model.later_ended(),
                // The later commits are a convenience: a failure leaves no line.
                Message::LaterEnded(Err(_)) => self.model.later_dropped(),
                Message::Sides { job, result } => {
                    let choices = self.choices.get();
                    self.pane.sides_arrived(job, result, choices, cx);
                }
            }
        }
        // The run is over and the row's owner never answered: stop waiting for it.
        if self.model.is_held() && *self.model.status() != Status::Loading {
            moved |= self.model.release_selection();
        }
        self.keep_place(above);
        if moved {
            self.selection_moved(cx);
        }
        cx.notify();
    }

    /// The owner of the "Uncommitted changes" row has the answer to whether the file has one
    /// (`has_row`; the row itself is set with [`HistoryView::set_extra_row`] first). For a
    /// screen opened with [`HistoryEnv::uncommitted_first`] this ends the hold on the first
    /// selection: the row is selected when it exists, else the first commit as usual. Any other
    /// screen, a second answer, and a screen where the user already picked a row (which ended the
    /// hold) change nothing here: the row is only added.
    pub fn uncommitted_answered(&mut self, has_row: bool, cx: &mut Context<Self>) {
        if !self.model.is_held() {
            return;
        }
        let moved = if has_row && self.model.select_extra() {
            self.model.hold_selection(false);
            true
        } else {
            self.model.release_selection()
        };
        if moved {
            self.selection_moved(cx);
        }
        cx.notify();
    }

    /// Items were put above the rows (or taken away): when the list is scrolled, the offset moves
    /// by as much, so the rows in view stay where they are. At the top nothing is changed: the new
    /// item shows there.
    fn keep_place(&mut self, above_before: usize) {
        let delta = self.model.items_above_rows() as isize - above_before as isize;
        if delta == 0 || self.scroll_top() <= 0. {
            return;
        }
        let base = self.scroll.0.borrow().base_handle.clone();
        let offset = base.offset();
        let y = (offset.y - px(ROW_H * delta as f32)).min(px(0.));
        base.set_offset(point(offset.x, y));
    }

    /// The selection is on another row: the strip and the diff follow.
    fn selection_moved(&mut self, cx: &mut Context<Self>) {
        self.owner_document = false;
        let selection = match self.model.selected() {
            Some(Selected::Commit(_)) => {
                let Some(row) = self.model.selected_row() else {
                    return;
                };
                self.strip = Some(Strip::of(&row));
                let job = self.pane.show(&row, cx);
                self.source.start_sides(job, self.out.clone());
                HistorySelection::Commit(selected_commit_of(&row))
            }
            Some(Selected::Extra) => {
                self.strip = None;
                let note = self
                    .extra_note
                    .clone()
                    .unwrap_or_else(|| SharedString::new_static(NO_DIFF_YET));
                self.pane.show_nothing(note, cx);
                HistorySelection::Extra
            }
            None => return,
        };
        cx.emit(HistoryEvent::SelectionChanged(selection));
        cx.notify();
    }

    // ---- What the user does -----------------------------------------------------------------

    /// Selects the extra row, as a click on it does.
    pub fn select_extra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if self.model.select_extra() {
            self.model.hold_selection(false);
            self.selection_moved(cx);
        }
    }

    /// Selects commit `id` as a click on its row does. False when it is not a row.
    pub fn select_commit(
        &mut self,
        id: ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        window.focus(&self.focus, cx);
        if self.model.position(id).is_none() {
            return false;
        }
        if self.model.select_id(id) {
            // A pick of the user ends the hold: the answer then only adds the row.
            self.model.hold_selection(false);
            self.selection_moved(cx);
        }
        true
    }

    pub(super) fn show_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let before = self.model.selected();
        let Some(shift) = self.model.show_later() else {
            return;
        };
        // The rows went down by `items_down` items: the list is scrolled by as much, so what the
        // user looks at does not move.
        let base = self.scroll.0.borrow().base_handle.clone();
        let offset = base.offset();
        base.set_offset(point(
            offset.x,
            offset.y - px(ROW_H * shift.items_down as f32),
        ));
        if before.is_none() && self.model.selected().is_some() {
            self.selection_moved(cx);
        }
        cx.notify();
    }

    pub(super) fn show_in_graph(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        match self.model.selected() {
            Some(Selected::Commit(id)) => cx.emit(HistoryEvent::ShowInGraph(id)),
            Some(Selected::Extra) => cx.emit(HistoryEvent::ShowUncommittedInGraph),
            None => {}
        }
    }

    /// A key of the list: it acts only when the list itself has the keyboard. With the File view
    /// (or anything else inside the screen) focused the key is not the list's, and goes on to
    /// whoever else binds it.
    fn list_key(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        if self.focus.is_focused(window) {
            act(self, cx);
        } else {
            cx.propagate();
        }
    }

    /// How many rows a page key moves: the rows in view, less one so that one stays in common.
    fn page_rows(&self) -> isize {
        let height = f32::from(self.scroll.0.borrow().base_handle.bounds().size.height);
        ((height / ROW_H).floor() as isize - 1).max(1)
    }

    fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.model.move_selection(by) {
            self.model.hold_selection(false);
            if let Some(ix) = self.model.selected_item() {
                // The last item brings the footer into view with it.
                let ix = if ix + 1 == self.model.item_count() {
                    ix + self.footer_items()
                } else {
                    ix
                };
                self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
            self.selection_moved(cx);
        }
    }

    /// `HEAD` is known now (the refs arrived after the screen opened). The later commits are asked
    /// for, once: a screen that was told `HEAD` when it opened, or that already used this, does
    /// nothing.
    pub fn head_known(&mut self, head: ObjectId) {
        if !self.waiting_for_head {
            return;
        }
        self.waiting_for_head = false;
        if head != self.start {
            self.source.start_later(
                LaterCommitsRequest {
                    start: self.start,
                    head,
                    path: self.path.clone(),
                },
                self.out.clone(),
            );
        }
    }

    /// True while the screen waits for `HEAD` to start the later commits.
    pub fn is_waiting_for_head(&self) -> bool {
        self.waiting_for_head
    }

    // ---- Seams and accessors ----------------------------------------------------------------

    /// Stops every run the screen started. The screen does this itself when it is dropped.
    pub fn stop(&mut self) {
        self.source.stop();
        for hook in std::mem::take(&mut self.stop_hooks) {
            hook();
        }
    }

    /// Registers `hook` to be called, once, when the screen is stopped: by [`HistoryView::stop`],
    /// which every way of closing it uses, or when it is dropped. For whoever owns runs that go
    /// with the screen (the File view's blame).
    pub fn add_stop_hook(&mut self, hook: Box<dyn FnOnce()>) {
        self.stop_hooks.push(hook);
    }

    /// Shows `document` in the diff view while the extra row is selected: the owner of the row
    /// has its own diff. The controls of the diff view stay alive; their events come back as
    /// [`HistoryEvent::ExtraDiff`]. False, and nothing changes, when the extra row is not selected.
    pub fn show_extra_document(&mut self, document: DiffDocument, cx: &mut Context<Self>) -> bool {
        if self.model.selected() != Some(Selected::Extra) {
            return false;
        }
        self.owner_document = true;
        self.pane.show_document(document, cx);
        true
    }

    /// Asks the screen's diff worker for `request` and shows it under `header` while the extra
    /// row is selected. "Load anyway", "Ignore whitespace" and "Compute MD5" are answered by the
    /// screen as for a commit. False, and nothing changes, when the extra row is not selected.
    pub fn show_extra_request(
        &mut self,
        header: DiffHeader,
        request: FileRequest,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.model.selected() != Some(Selected::Extra) {
            return false;
        }
        self.owner_document = false;
        self.pane.show_request(header, request, cx);
        true
    }

    /// Sets (or takes away) the extra row above everything, "Uncommitted changes" for package 4.
    /// `note` is what the diff pane says while the row is selected.
    pub fn set_extra_row(
        &mut self,
        label: Option<String>,
        note: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.extra_note = note;
        let above = self.model.items_above_rows();
        // The model moves the selection off a row that goes away: the screen must follow it.
        let was_extra = self.model.selected() == Some(Selected::Extra);
        let changed = self.model.set_extra(label.map(|label| Extra { label }));
        if changed {
            self.keep_place(above);
            if was_extra
                || self.model.selected() == Some(Selected::Extra)
                || self.model.selected().is_none()
            {
                self.selection_moved(cx);
            }
            if was_extra && self.model.selected().is_none() {
                // No commit row to move to: the diff of the row that went away must not stay.
                self.owner_document = false;
                self.strip = None;
                self.pane
                    .show_nothing(SharedString::new_static(NO_DIFF_YET), cx);
            }
            cx.notify();
        }
    }

    /// What the extra row's strip says under its title: "The file on disk against HEAD" unless
    /// the owner of the row says something else ([`HistoryView::set_extra_detail`]).
    pub fn extra_detail(&self) -> SharedString {
        self.extra_detail
            .clone()
            .unwrap_or_else(|| SharedString::new_static(EXTRA_DETAIL))
    }

    /// Sets (or, with `None`, clears) what the extra row's strip says under its title.
    pub fn set_extra_detail(&mut self, detail: Option<SharedString>, cx: &mut Context<Self>) {
        if self.extra_detail != detail {
            self.extra_detail = detail;
            cx.notify();
        }
    }

    /// Registers the view of the File side (package 6). The Diff / File switch shows from then
    /// on, and the screen goes to the File side when it was asked to open in it.
    pub fn set_file_view(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.kind = if view.is_some() {
            self.wanted
        } else {
            ViewKind::Diff
        };
        self.file_view = view;
        cx.notify();
    }

    /// Gives the header a place for more controls (package 6's blame switches), before the close
    /// button.
    pub fn set_header_extra(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.header_extra = view;
        cx.notify();
    }

    /// Whether the screen was opened for blame (see [`HistoryEnv::blame`]).
    pub fn blame_wanted(&self) -> bool {
        self.blame
    }

    /// Which side is shown.
    pub fn view_kind(&self) -> ViewKind {
        self.kind
    }

    /// Shows a side. The File side needs a registered view.
    pub fn set_view_kind(&mut self, kind: ViewKind, cx: &mut Context<Self>) {
        let kind = if self.file_view.is_none() {
            ViewKind::Diff
        } else {
            kind
        };
        self.wanted = kind;
        if self.kind != kind {
            self.kind = kind;
            cx.notify();
        }
    }

    /// The path of the file at the commit the screen started from.
    pub fn path(&self) -> &[u8] {
        &self.path
    }

    /// The list.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The commit selected, if one is.
    pub fn selected_commit(&self) -> Option<SelectedCommit> {
        let row = self.model.selected_row()?;
        Some(selected_commit_of(&row))
    }

    /// The diff view of the screen.
    pub fn diff_view(&self) -> Entity<DiffView> {
        self.pane.view().clone()
    }

    /// The request the diff view's worker was last asked for the selected row.
    pub fn diff_request(&self) -> Option<&gitmedussa_core::FileRequest> {
        self.pane.request()
    }

    /// How many times the screen was drawn.
    pub fn draws(&self) -> u64 {
        self.draws.get()
    }

    /// How the list is scrolled: how far the first item is above the top, in pixels.
    pub fn scroll_top(&self) -> f32 {
        let base = self.scroll.0.borrow().base_handle.clone();
        (-f32::from(base.offset().y)).max(0.)
    }

    /// The failure of the earlier run, as shown.
    pub fn failure(&self) -> Option<&ErrorText> {
        self.failure.as_ref()
    }

    /// The window's diff choices.
    pub fn choices(&self) -> DiffChoices {
        self.choices.get()
    }

    fn items(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let selected = self.model.selected_item();
        range
            .map(|ix| {
                let is_selected = selected == Some(ix);
                match self.model.item(ix) {
                    Some(Item::Row(row)) => match self.model.row(row) {
                        Some(row) => {
                            let text = self.texts.get(&row, &self.path);
                            list::commit_row(ix, row.id(), &text, is_selected, cx)
                        }
                        None => list::gone(),
                    },
                    Some(Item::LaterLine(count)) => list::later_line(ix, count, cx),
                    Some(Item::Extra) => {
                        let label = self
                            .model
                            .extra()
                            .map(|extra| SharedString::from(extra.label.clone()))
                            .unwrap_or_default();
                        list::extra_row(ix, label, is_selected, cx)
                    }
                    None if ix == self.model.item_count() && self.footer_items() > 0 => {
                        self.footer().into_any_element()
                    }
                    None => list::gone(),
                }
            })
            .collect()
    }
}

/// What the screen says in the diff pane while the extra row is selected and its owner gave no
/// note.
/// What the extra row's strip says by default.
pub(crate) const EXTRA_DETAIL: &str = "The file on disk against HEAD";

const NO_DIFF_YET: &str = "There is nothing to show for this row yet.";

fn selected_commit_of(row: &Row<'_>) -> SelectedCommit {
    SelectedCommit {
        id: row.id(),
        parent: row.first_parent(),
        status: row.status(),
        path: row.path().to_vec(),
        old_path: row.old_path().map(<[u8]>::to_vec),
    }
}

// ---- Drawing --------------------------------------------------------------------------------

impl HistoryView {
    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let switch = self.file_view.is_some().then(|| {
            segmented(vec![
                segment(
                    "history-view-diff",
                    "Diff view",
                    self.kind == ViewKind::Diff,
                    Some(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.set_view_kind(ViewKind::Diff, cx)
                    })),
                ),
                segment(
                    "history-view-file",
                    "File view",
                    self.kind == ViewKind::File,
                    Some(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.set_view_kind(ViewKind::File, cx)
                    })),
                ),
            ])
        });
        div()
            .debug_selector(|| "history-header".into())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .min_h(px(46.))
            .py(px(6.))
            .pl(px(14.))
            .pr(px(8.))
            .bg(theme::left_panel())
            .border_b_1()
            .border_color(theme::border())
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(|| "history-header-icon".into())
                            .flex_none()
                            .child(icon(Icon::Clock, 15., 1.9, theme::muted())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("File history"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "history-path".into())
                            .flex()
                            .min_w_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(theme::muted())
                                    .child(self.title.0.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.title.1.clone()),
                            ),
                    ),
            )
            .children(switch)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .children(self.header_extra.clone())
                    .child(div().w(px(1.)).h(px(22.)).mx(px(4.)).bg(theme::border()))
                    .child(
                        div()
                            .id("history-close")
                            .debug_selector(|| "history-close".into())
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(30.))
                            .rounded(px(7.))
                            .text_size(px(15.))
                            .cursor_pointer()
                            .hover(|style| style.bg(theme::chip()))
                            .on_click(
                                cx.listener(|_, _: &ClickEvent, _, cx| {
                                    cx.emit(HistoryEvent::Close)
                                }),
                            )
                            .child("\u{2715}"),
                    ),
            )
    }

    fn message(&self, selector: &'static str, text: SharedString) -> gpui::Div {
        div()
            .debug_selector(move || selector.into())
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .p(px(16.))
            .text_size(px(12.5))
            .text_color(theme::muted())
            .child(text)
    }

    fn failure_box(&self) -> Option<gpui::Div> {
        let failure = self.failure.as_ref()?;
        Some(
            div()
                .debug_selector(|| "history-error".into())
                .flex_none()
                .m(px(10.))
                .p(px(10.))
                .rounded(px(8.))
                .bg(theme::diff_removed())
                .border_1()
                .border_color(theme::error_border())
                .text_size(px(12.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(failure.heading),
                )
                .child(div().mt(px(4.)).child(failure.body.clone())),
        )
    }

    /// The footer is the last item of the scrolled list: "Loading older commits" while the run
    /// goes, "End of history" when it ended. Nothing after a failure (the failure is shown).
    fn footer_items(&self) -> usize {
        match self.model.status() {
            Status::Loading | Status::Complete => 1,
            Status::Failed(_) => 0,
        }
    }

    /// The footer as an item of the list: one row high, the text centred in the part above the 16
    /// pixels of room under the list (the mockup's bottom padding).
    fn footer(&self) -> gpui::Div {
        let rule = || div().flex_1().h(px(1.)).bg(theme::border());
        let line = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(10.))
            .text_size(px(12.))
            .text_color(theme::muted());
        let line = match self.model.status() {
            Status::Complete => line
                .debug_selector(|| "history-end".into())
                .child(rule())
                .child("End of history")
                .child(rule()),
            _ => line
                .debug_selector(|| "history-loading-more".into())
                .child("Loading older commits\u{2026}"),
        };
        div()
            .flex()
            .flex_none()
            .h(px(ROW_H))
            .px(px(14.))
            .pb(px(16.))
            .child(line)
    }

    fn list_pane(&mut self, list_w: f32, cx: &mut Context<Self>) -> gpui::Div {
        let pane = div()
            .debug_selector(|| "history-list".into())
            .flex()
            .flex_col()
            .flex_none()
            .w(px(list_w))
            .h_full()
            .border_r_1()
            .border_color(theme::border());
        if self.model.item_count() == 0 {
            return match self.model.status() {
                Status::Loading => pane.child(self.message(
                    "history-loading",
                    SharedString::new_static("Loading the history\u{2026}"),
                )),
                Status::Complete => pane.child(self.message(
                    "history-empty",
                    SharedString::new_static("This file has no history at this commit."),
                )),
                Status::Failed(_) => pane.children(self.failure_box()),
            };
        }
        let list = uniform_list(
            "history-rows",
            self.model.item_count() + self.footer_items(),
            cx.processor(|this, range: Range<usize>, _window, cx| this.items(range, cx)),
        )
        .track_scroll(&self.scroll)
        .size_full();
        pane.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .pt(px(4.))
                .child(list)
                .child(scrollbar(self.scroll.clone(), Rc::clone(&self.scrollbar))),
        )
        .children(self.failure_box())
    }

    fn right_pane(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let mut pane = div().flex().flex_col().flex_1().min_w_0().h_full();
        if self.model.selected() == Some(Selected::Extra) {
            let title = self
                .model
                .extra()
                .map(|extra| SharedString::from(extra.label.clone()))
                .unwrap_or_default();
            pane = pane.child(strip::extra_strip(title, self.extra_detail(), cx));
        } else if let Some(strip) = &self.strip {
            pane = pane.child(strip::strip(strip, cx));
            if let Some(banner) = &strip.banner {
                pane = pane.child(strip::banner(banner));
            }
        }
        let content = match (&self.file_view, self.kind) {
            (Some(view), ViewKind::File) => view.clone().into_any_element(),
            _ => self.pane.view().clone().into_any_element(),
        };
        pane.child(div().flex_1().min_h_0().child(content))
    }

    /// Tells the benchmark's sink about the points that were reached, after the frame is
    /// presented.
    fn report_points(&mut self, cx: &mut Context<Self>) {
        let Some(sink) = &self.points else {
            return;
        };
        if !self.first_reported && self.model.row_count() > 0 {
            self.first_reported = true;
            let sink = Rc::clone(sink);
            cx.defer(move |_| sink(HistoryPoint::FirstEntryShown, Instant::now()));
        }
        if !self.complete_reported && !matches!(self.model.status(), Status::Loading) {
            self.complete_reported = true;
            let sink = Rc::clone(sink);
            cx.defer(move |_| sink(HistoryPoint::ListComplete, Instant::now()));
        }
    }
}

impl Render for HistoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draws.set(self.draws.get() + 1);
        self.report_points(cx);
        let header = self.header(cx);
        // The list's width in the row the window gave the screen; what is left is the view's.
        let wanted = self.sizes.read(cx).wanted(&layout::HISTORY_LIST);
        let width = layout::list_width(wanted, self.centre_w.get());
        self.right_w
            .set((self.centre_w.get() - width.shown).max(0.));
        let divider = Divider::new(
            "history-divider",
            &self.sizes,
            layout::HISTORY_LIST,
            Side::Left,
            width.shown,
        );
        let divider = match width.room {
            Some(room) => divider.room(room),
            None => divider,
        };
        let list = self.list_pane(width.shown, cx);
        let right = self.right_pane(cx);
        div()
            .debug_selector(|| "history-view".into())
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::centre())
            .text_color(theme::text())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectPreviousCommit, window, cx| {
                this.list_key(window, cx, |this, cx| this.move_selection(-1, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectNextCommit, window, cx| {
                this.list_key(window, cx, |this, cx| this.move_selection(1, cx))
            }))
            .on_action(cx.listener(|this, _: &SelectPageUp, window, cx| {
                this.list_key(window, cx, |this, cx| {
                    let page = this.page_rows();
                    this.move_selection(-page, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SelectPageDown, window, cx| {
                this.list_key(window, cx, |this, cx| {
                    let page = this.page_rows();
                    this.move_selection(page, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SelectFirstItem, window, cx| {
                this.list_key(window, cx, |this, cx| this.move_selection(-(1 << 30), cx))
            }))
            .on_action(cx.listener(|this, _: &SelectLastItem, window, cx| {
                this.list_key(window, cx, |this, cx| this.move_selection(1 << 30, cx))
            }))
            .on_action(cx.listener(|_, _: &CloseHistory, _, cx| cx.emit(HistoryEvent::Close)))
            .child(header)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(right)
                    .child(divider),
            )
    }
}
