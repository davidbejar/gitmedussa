//! The window's side of the file history screen: opening it in a page, what its events do, and
//! closing it. The screen itself is in [`crate::history`]; a page holds at most one, and it goes
//! with the page.

use super::MainView;
use crate::graph::{GraphEvent, GraphView};
use crate::history::{
    real_source, DiffWorker, HistoryEnv, HistoryEvent, HistoryView, PointSink, StartHistory,
    ViewKind,
};
use crate::page::PageId;
use gitmedussa_core::{ObjectId, RefKind};
use gpui::{AppContext as _, Context, Entity, Focusable, Subscription, Window};

/// What `HEAD` names, as the graph knows the refs: the checked-out branch or a detached `HEAD`.
/// `None` for an unborn branch and while the refs are not known.
fn head_of(graph: &GraphView) -> Option<ObjectId> {
    graph
        .refs()
        .iter()
        .find(|git_ref| git_ref.kind == RefKind::Head || git_ref.is_checked_out)
        .map(|git_ref| git_ref.target)
}

impl MainView {
    /// [`head_of`] for the graph of page `id`; `None` when the page has no graph.
    pub(crate) fn head_of_page(&self, id: PageId, cx: &Context<Self>) -> Option<ObjectId> {
        head_of(self.page(id)?.graph.as_ref()?.read(cx))
    }
}

/// What the window keeps for the file history screens.
pub(super) struct HistorySlot {
    source: StartHistory,
    points: Option<PointSink>,
    pub(super) file_view: super::history_file_view::FileViewSlot,
}

impl HistorySlot {
    pub(super) fn new() -> Self {
        HistorySlot {
            source: real_source(),
            points: None,
            file_view: super::history_file_view::FileViewSlot::new(),
        }
    }
}

impl MainView {
    /// Sets how the history screens of this window read Git. The application uses the installed
    /// `git` ([`real_source`]); a test puts a hand in its place.
    pub fn set_history_source(&mut self, source: StartHistory) {
        self.history.source = source;
    }

    /// Arms the benchmark's sink: the screens opened after this tell it their timing points (see
    /// [`crate::history::HistoryPoint`]). Nothing is read while no sink is armed.
    pub fn set_history_points(&mut self, points: Option<PointSink>) {
        self.history.points = points;
    }

    /// The file history screen of the page shown, if one is open.
    pub fn history_view(&self) -> Option<Entity<HistoryView>> {
        let (view, _) = self.shown()?.history.as_ref()?;
        Some(view.clone())
    }

    /// Whether the page shown has a file history screen open.
    pub fn has_history(&self) -> bool {
        self.shown().is_some_and(|page| page.history.is_some())
    }

    /// Opens the history of the file at `path` (bytes, relative to the top of the work tree) in
    /// the page shown, in place of the graph, from the commit `start` the user came from. `initial`
    /// is the side shown first. An open history of the page is replaced. False, and nothing
    /// changes, when no repository is shown or `path` is empty.
    ///
    /// This is the one way in: the History button of the diff view, the row icon of the changed
    /// files and the right-click menu call it. The history is not saved and not restored.
    pub fn open_file_history(
        &mut self,
        path: &[u8],
        start: ObjectId,
        initial: ViewKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_history(path, start, initial, false, false, window, cx)
    }

    /// [`MainView::open_file_history`] for the menu's "File blame": the File side is asked for
    /// and the screen is told that blame is wanted ([`HistoryView::blame_wanted`]). The File view
    /// and blame are another package's: until a File view is registered
    /// ([`HistoryView::set_file_view`]) the screen shows the Diff side.
    pub fn open_file_blame(
        &mut self,
        path: &[u8],
        start: ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_history(path, start, ViewKind::File, true, false, window, cx)
    }

    /// [`MainView::open_file_blame`] for a file of the work tree that differs from `HEAD`: the
    /// screen opens with the "Uncommitted changes" row selected (File side, blame on), so the
    /// file on disk shows with its "Not committed yet" lines. `start` is `HEAD`'s commit, where
    /// the history starts. Until the row's check has answered, nothing is selected and nothing
    /// is read; if the check says the file does not differ after all, `start` is selected as
    /// for [`MainView::open_file_blame`].
    pub fn open_file_blame_uncommitted(
        &mut self,
        path: &[u8],
        start: ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_history(path, start, ViewKind::File, true, true, window, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn open_history(
        &mut self,
        path: &[u8],
        start: ObjectId,
        initial: ViewKind,
        blame: bool,
        uncommitted_first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.active_page() else {
            return false;
        };
        if path.is_empty() {
            return false;
        }
        let Some(page) = self.page(id) else {
            return false;
        };
        let folder = page.identity().to_path_buf();
        // HEAD as the graph knows it: the checked-out branch or a detached HEAD. No such ref (an
        // unborn branch, or the refs are not read yet): no later commits are looked for.
        let head = page
            .graph
            .as_ref()
            .and_then(|graph| head_of(graph.read(cx)));
        let graph = page.graph.clone();
        let uncommitted = page.panels.uncommitted.clone();
        let worker = self
            .starters()
            .and_then(|starters| starters.start_details.clone())
            .map(|start_worker| {
                let (details_tx, details) = futures::channel::mpsc::unbounded();
                let (files_tx, files) = futures::channel::mpsc::unbounded();
                DiffWorker {
                    port: start_worker(&folder, details_tx, files_tx),
                    files,
                    details,
                }
            });
        let env = HistoryEnv {
            path: path.to_vec(),
            start,
            head,
            initial,
            blame,
            uncommitted_first,
            choices: self.diff_choices(),
            source: (self.history.source)(&folder),
            worker,
            points: self.history.points.clone(),
            sizes: self.sizes.clone(),
        };
        // One screen at a time: the one that was open ends its runs first.
        self.drop_page_history(id, cx);
        let view = cx.new(|cx| HistoryView::new(env, cx));
        let subscription = cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &HistoryEvent, window, cx| {
                this.history_event(id, event, window, cx)
            },
        );
        // The File side and the blame switches of the screen, fed by the automatic refresh.
        let file_view = self.attach_file_view(id, &view, &folder, uncommitted, cx);
        let subscription = Subscription::join(subscription, file_view);
        // `HEAD` unknown now (the refs are not read yet): the later commits are asked for when
        // the graph knows it, once.
        let subscription = match graph.filter(|_| head.is_none()) {
            Some(graph) => {
                let waiting = view.downgrade();
                let on_refs = cx.subscribe(&graph, move |_, graph, _: &GraphEvent, cx| {
                    let Some(history) = waiting.upgrade() else {
                        return;
                    };
                    if !history.read(cx).is_waiting_for_head() {
                        return;
                    }
                    if let Some(head) = head_of(graph.read(cx)) {
                        history.update(cx, |history, _| history.head_known(head));
                    }
                });
                Subscription::join(subscription, on_refs)
            }
            None => subscription,
        };
        // The "Uncommitted changes" row follows the page's work tree while the screen is open.
        let subscription = match super::history_uncommitted::attach(self, id, &view, cx) {
            Some(attached) => Subscription::join(subscription, attached),
            None => {
                // No work-tree port: nothing will say whether the row exists. It does not.
                view.update(cx, |history, cx| history.uncommitted_answered(false, cx));
                subscription
            }
        };
        let active = self.is_active(id);
        let Some(page) = self.page_mut(id) else {
            return false;
        };
        if active {
            window.focus(&view.focus_handle(cx), cx);
        }
        page.history = Some((view, subscription));
        self.notify_page(id, cx);
        true
    }

    /// Closes the history of the page shown; the graph (and a diff that was open) shows again as it
    /// was.
    pub fn close_file_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active_page() {
            self.close_page_history(id, window, cx);
        }
    }

    /// Ends the screen of page `id`, if there is one, and stops its runs.
    fn drop_page_history(
        &mut self,
        id: PageId,
        cx: &mut Context<Self>,
    ) -> Option<Entity<HistoryView>> {
        let (view, _subscription) = self.page_mut(id)?.history.take()?;
        view.update(cx, |history, _| history.stop());
        Some(view)
    }

    /// [`MainView::close_file_history`] for page `id`. The keyboard moves only when the page is
    /// the one shown and the history had it.
    pub(crate) fn close_page_history(
        &mut self,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.is_active(id);
        let Some(view) = self.drop_page_history(id, cx) else {
            return;
        };
        let had_keyboard = view.focus_handle(cx).contains_focused(window, cx);
        if active && had_keyboard {
            let focus = self.page_focus(cx);
            window.focus(&focus, cx);
        }
        self.notify_page(id, cx);
    }

    fn history_event(
        &mut self,
        id: PageId,
        event: &HistoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HistoryEvent::Close => self.close_page_history(id, window, cx),
            HistoryEvent::ShowInGraph(commit) => {
                self.close_page_history(id, window, cx);
                // A diff that was open under the history goes: the graph is full width to show
                // the commit.
                self.clear_page_diff(id, window, cx);
                // A commit the graph has not loaded is a quiet no-op: the history is closed and
                // the graph is as it was.
                if let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) {
                    graph.update(cx, |graph, cx| {
                        graph.select_commit_id(commit, window, cx);
                    });
                }
            }
            // A choice of the diff view: the settings file keeps it.
            HistoryEvent::ChoicesChanged => self.request_save(cx),
            HistoryEvent::ShowUncommittedInGraph => {
                self.close_page_history(id, window, cx);
                self.clear_page_diff(id, window, cx);
                // The row exists whenever the file has uncommitted changes (the same state feeds
                // the graph's row); if the graph has none, the history is just closed.
                if let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) {
                    graph.update(cx, |graph, cx| {
                        graph.select_wip(window, cx);
                    });
                }
            }
            HistoryEvent::SelectionChanged(_) | HistoryEvent::ExtraDiff(_) => {}
        }
    }
}
