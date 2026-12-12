//! The "Uncommitted changes" row of the file history screen, on the window's side.
//!
//! [`crate::history::uncommitted`] decides whether the file has uncommitted changes and builds
//! the request. This owner keeps the row current and shows its diff:
//!
//! - It reads the state the uncommitted-changes panel already holds, so the row costs no status
//!   run. Every refresh of the work tree ends in the panel's `StatusApplied`, and so ends here:
//!   the row appears, disappears, or (while it is selected) its diff is read again.
//! - The diff is a work-tree read of `HEAD`'s file against the file on disk, through the
//!   window's work-tree port, on a background thread. A new selection, a newer read and closing
//!   the screen stop it ([`WorkTreePort::diff_stoppable`]); what a stopped read still sends is
//!   never applied.
//! - A read that finds what the diff view shows already changes nothing, so a refresh with no
//!   change does not rebuild the view or move its reading position.
//! - The diff view's controls ("Load anyway", "Ignore whitespace", "Compute MD5") come back as
//!   [`HistoryEvent::ExtraDiff`] and are answered here, as the window answers them for a working
//!   file in the graph.

use super::MainView;
use crate::diff::{status_of, work_tree_document, DiffDocument, DiffEvent, DiffHeader, Md5State};
use crate::graph::wip_diff::same_document;
use crate::history::uncommitted::{file_of, UncommittedFile};
use crate::history::{HistoryEvent, HistorySelection, HistoryView, Stop};
use crate::page::PageId;
use crate::shell::uncommitted::{StatusApplied, UncommittedPanel, WorkTreePort};
use gitmedussa_core::RunOrigin;
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, Task, WeakEntity};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// The label of the row.
pub const LABEL: &str = "Uncommitted changes";

/// What the diff pane says for the row before its diff is there (never seen: the diff is asked
/// for the moment the row is selected).
const NOTE: &str = "Reading the uncommitted changes of this file\u{2026}";

/// Gives the screen `history` its "Uncommitted changes" row, and keeps it current. The returned
/// subscription keeps the row's owner alive: it ends with the screen. `None` when the page has
/// no work-tree port (a window made without one).
pub(super) fn attach(
    main: &mut MainView,
    id: PageId,
    history: &Entity<HistoryView>,
    cx: &mut Context<MainView>,
) -> Option<Subscription> {
    let port = main.scope(id)?.work_tree_port()?;
    let panel = main.panels(id)?.uncommitted;
    let current: Shared = Rc::default();
    let owner = cx.new(|cx| Owner::new(history, panel, port, Rc::clone(&current), cx));
    let hook = Rc::clone(&current);
    history.update(cx, |history, _| {
        history.add_stop_hook(Box::new(move || {
            if let Some(stop) = hook.borrow().as_ref() {
                stop.stop();
            }
        }))
    });
    owner.update(cx, |owner, cx| owner.sync(RunOrigin::User, cx));
    // The subscription holds the owner: it lives as long as the screen's subscription does.
    Some(cx.observe_release(history, move |_, _, _| {
        let _ = &owner;
    }))
}

/// The stop of the read in flight, shared with the screen's stop hook.
type Shared = Rc<RefCell<Option<Stop>>>;

/// The read in flight.
struct Read {
    _task: Task<()>,
    stop: Stop,
}

struct Owner {
    history: WeakEntity<HistoryView>,
    panel: Entity<UncommittedPanel>,
    port: Arc<dyn WorkTreePort>,
    /// The path the screen was opened for (at `HEAD` and on disk, the file the row is about).
    path: Vec<u8>,
    /// The file as the last status had it; `None` when the row is not there.
    file: Option<UncommittedFile>,
    /// Whether the row is the selection.
    selected: bool,
    /// "Load anyway" was chosen for the row's file.
    force: bool,
    read: Option<Read>,
    current: Shared,
    _subscriptions: Vec<Subscription>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.stop_read();
    }
}

impl Owner {
    fn new(
        history: &Entity<HistoryView>,
        panel: Entity<UncommittedPanel>,
        port: Arc<dyn WorkTreePort>,
        current: Shared,
        cx: &mut Context<Self>,
    ) -> Owner {
        let path = history.read(cx).path().to_vec();
        let subscriptions = vec![
            cx.subscribe(&panel, |this, _, applied: &StatusApplied, cx| {
                this.sync(applied.origin, cx)
            }),
            cx.subscribe(history, |this, _, event: &HistoryEvent, cx| {
                this.history_event(event, cx)
            }),
        ];
        Owner {
            history: history.downgrade(),
            panel,
            port,
            path,
            file: None,
            selected: false,
            force: false,
            read: None,
            current,
            _subscriptions: subscriptions,
        }
    }

    /// Ends the read in flight, if there is one: its process is killed and its answer dropped.
    fn stop_read(&mut self) {
        if let Some(read) = self.read.take() {
            read.stop.stop();
        }
        *self.current.borrow_mut() = None;
    }

    /// The state of the work tree is what the panel holds now: the row follows it.
    fn sync(&mut self, origin: RunOrigin, cx: &mut Context<Self>) {
        // The panel holds a state once its first read of the work tree has been applied.
        let (answered, file) = match self.panel.read(cx).snapshot() {
            Some(snapshot) => (true, file_of(snapshot, &self.path)),
            None => (false, None),
        };
        let appears = file.is_some() != self.file.is_some();
        let detail = file.as_ref().and_then(|file| {
            file.renamed_to
                .as_ref()
                .map(|to| SharedString::from(format!("Renamed to {}", String::from_utf8_lossy(to))))
        });
        self.file = file;
        let Some(history) = self.history.upgrade() else {
            return;
        };
        if appears {
            let label = self.file.is_some().then(|| LABEL.to_string());
            if self.file.is_none() {
                // The screen moves a selection of the row to the first commit by itself.
                self.selected = false;
                self.stop_read();
            }
            history.update(cx, |history, cx| {
                history.set_extra_row(label, Some(SharedString::new_static(NOTE)), cx)
            });
        }
        history.update(cx, |history, cx| history.set_extra_detail(detail, cx));
        if answered {
            // A screen opened to show the row selected (File blame of a changed file) waits for
            // this: the row is selected if it is there, else the first commit.
            let has_row = self.file.is_some();
            history.update(cx, |history, cx| history.uncommitted_answered(has_row, cx));
        }
        if self.file.is_some() && self.selected {
            self.load(false, origin, cx);
        }
    }

    fn history_event(&mut self, event: &HistoryEvent, cx: &mut Context<Self>) {
        match event {
            HistoryEvent::SelectionChanged(HistorySelection::Extra) => {
                if !self.selected {
                    self.selected = true;
                    self.force = false;
                }
                self.load(true, RunOrigin::User, cx);
            }
            HistoryEvent::SelectionChanged(HistorySelection::Commit(_)) => {
                self.selected = false;
                self.stop_read();
            }
            HistoryEvent::ExtraDiff(event) => self.control(event, cx),
            _ => {}
        }
    }

    /// A control of the diff view, used while the row's diff is shown.
    fn control(&mut self, event: &DiffEvent, cx: &mut Context<Self>) {
        match event {
            DiffEvent::LoadAnyway => self.force = true,
            // The choice is in the window's diff choices; the read takes it from there.
            DiffEvent::IgnoreWhitespaceChanged(_) => {}
            DiffEvent::ComputeMd5(side) => {
                let side = *side;
                if let Some(history) = self.history.upgrade() {
                    let view = history.read(cx).diff_view();
                    view.update(cx, |view, cx| {
                        view.set_md5(
                            side,
                            Md5State::Failed(
                                "The MD5 of an uncommitted file is not available.".into(),
                            ),
                            cx,
                        )
                    });
                }
                return;
            }
            _ => return,
        }
        self.load(true, RunOrigin::User, cx);
    }

    fn header(&self, file: &UncommittedFile) -> DiffHeader {
        // A file renamed in the index is read, and named, where it is on disk.
        let name = file.renamed_to.as_deref().unwrap_or(&self.path);
        DiffHeader::new(
            String::from_utf8_lossy(name).into_owned(),
            status_of(file.status),
        )
    }

    /// Reads the diff of the row's file and shows it when it arrives. With `loading` the view
    /// shows the file loading meanwhile; without it (a refresh) the view keeps what it shows, and
    /// keeps it still when the answer is the same.
    fn load(&mut self, loading: bool, origin: RunOrigin, cx: &mut Context<Self>) {
        let (Some(file), Some(history)) = (self.file.clone(), self.history.upgrade()) else {
            return;
        };
        let header = self.header(&file);
        let mut request = file.request;
        request.ignore_whitespace = history.read(cx).choices().ignore_whitespace;
        request.force = self.force;
        if loading {
            let document = DiffDocument::loading(header.clone());
            history.update(cx, |history, cx| history.show_extra_document(document, cx));
        }
        self.stop_read();
        let stop = Stop::new();
        *self.current.borrow_mut() = Some(stop.clone());
        let shown = history.read(cx).diff_view().read(cx).document().cloned();
        let (port, status, read_stop) = (self.port.clone(), file.status, stop.clone());
        // A read that waits on Git can wait long: it has a thread of its own (not the shared
        // pool), and its answer comes back over a channel.
        let (answer, answered) = futures::channel::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("history-uncommitted-diff".into())
            .spawn(move || {
                let diff = port.diff_stoppable(&request, origin, &read_stop);
                let document = work_tree_document(header, &request, status, diff);
                let same = shown.is_some_and(|shown| same_document(&shown, &document));
                let _ = answer.send((!same && !read_stop.is_stopped()).then_some(document));
            });
        if spawned.is_err() {
            self.read = None;
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            let document = answered.await.ok().flatten();
            this.update(cx, |this, cx| this.arrived(document, cx)).ok();
        });
        self.read = Some(Read { _task: task, stop });
    }

    fn arrived(&mut self, document: Option<DiffDocument>, cx: &mut Context<Self>) {
        self.read = None;
        *self.current.borrow_mut() = None;
        let (Some(document), Some(history)) = (document, self.history.upgrade()) else {
            return;
        };
        if self.selected {
            history.update(cx, |history, cx| history.show_extra_document(document, cx));
        }
    }
}
