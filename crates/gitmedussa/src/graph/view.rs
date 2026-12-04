//! The graph view: the long-lived entity in the centre slot. It owns the [`Session`] of the
//! current load and replaces it as a whole when another repository is opened.

use super::session::{LoadStatus, Session};
use gitmedussa_core::{CommitGraph, CommitRows};
use gpui::{div, prelude::*, Context, EventEmitter, Render, Task, Window};
use std::task::Poll;

/// Emitted once for every drain of the loader's channel that changed something, and when a new
/// load starts: the owner of the status bar reads the view's counters and status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphEvent;

/// The commit graph view.
pub struct GraphView {
    session: Option<Session>,
    /// The foreground task that drains the session's channel. Dropped (cancelled) with the
    /// session it belongs to: both are replaced in one assignment.
    drain_task: Option<Task<()>>,
}

impl EventEmitter<GraphEvent> for GraphView {}

impl GraphView {
    /// An empty view, showing no repository.
    pub fn new(_cx: &mut Context<Self>) -> GraphView {
        GraphView {
            session: None,
            drain_task: None,
        }
    }

    /// Shows the load of `session`, replacing the one before as a whole: its loader is stopped
    /// (its handle and receiver are dropped) and its task cancelled.
    ///
    /// What is already queued is applied at once, without waiting, so that a load started before
    /// the window existed has its first rows in the first frame.
    pub fn start(&mut self, mut session: Session, cx: &mut Context<Self>) {
        // Cancel the old task before the old session goes: it must not run against the new one.
        self.drain_task = None;
        self.session = None;
        session.drain_now();
        let still_open = session.is_open();
        self.session = Some(session);
        if still_open {
            self.drain_task = Some(cx.spawn(async move |this, cx| {
                std::future::poll_fn(|task_cx| {
                    match this.update(cx, |view, cx| view.poll_session(task_cx, cx)) {
                        Ok(poll) => poll,
                        Err(_) => Poll::Ready(()),
                    }
                })
                .await
            }));
        }
        cx.emit(GraphEvent);
        cx.notify();
    }

    /// Applies what is queued and registers the task's waker for the next event. `Ready` when
    /// the load has ended.
    fn poll_session(
        &mut self,
        task_cx: &mut std::task::Context<'_>,
        cx: &mut Context<Self>,
    ) -> Poll<()> {
        let Some(session) = self.session.as_mut() else {
            return Poll::Ready(());
        };
        if session.drain(task_cx) {
            cx.emit(GraphEvent);
            cx.notify();
        }
        if session.is_open() {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }

    /// The number of commits loaded so far.
    pub fn row_count(&self) -> u32 {
        self.session.as_ref().map_or(0, |s| s.store().row_count())
    }

    /// True once the loader has said it finished.
    pub fn load_finished(&self) -> bool {
        matches!(self.load_status(), LoadStatus::Finished { .. })
    }

    /// Where the load stands. `Loading` when there is no session yet.
    pub fn load_status(&self) -> &LoadStatus {
        const LOADING: LoadStatus = LoadStatus::Loading;
        self.session.as_ref().map_or(&LOADING, |s| s.status())
    }

    /// True when the repository has no commit-graph file (the first rows come late and the
    /// window shows its hint).
    pub fn commit_graph_missing(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|s| s.info())
            .is_some_and(|info| info.commit_graph == CommitGraph::Missing)
    }
}

impl Render for GraphView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().debug_selector(|| "graph-view".into())
    }
}
