//! The window's side of the File views of the history screens: the source they read Git through,
//! the benchmark's sink, and the feeding of the automatic refresh to the view of the screen that
//! is open. The view itself is in [`crate::history::file_view`]; it goes with the screen.

use super::MainView;
use crate::graph::{GraphEvent, GraphView, VisibilityChanged};
use crate::history::file_view::attach;
use crate::history::file_view::lanes::LaneLookup;
use crate::history::file_view::points::FileSink;
use crate::history::file_view::source::{real_file_source, StartFileView};
use crate::history::file_view::view::{real_clock, Clock, FileView, FileViewEnv};
use crate::history::HistoryView;
use crate::page::PageId;
use crate::shell::uncommitted::{StatusApplied, UncommittedPanel};
use gpui::{Context, Entity, Subscription, WeakEntity};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

/// What the window keeps for the File views.
pub(super) struct FileViewSlot {
    source: StartFileView,
    points: Option<FileSink>,
    clock: Clock,
    /// The view of the screen of each page, weakly: a view goes with its screen.
    views: HashMap<PageId, WeakEntity<FileView>>,
}

impl FileViewSlot {
    pub(super) fn new() -> Self {
        FileViewSlot {
            source: real_file_source(),
            points: None,
            clock: real_clock(),
            views: HashMap::new(),
        }
    }
}

impl MainView {
    /// Sets how the File views of this window read Git. The application uses the installed `git`
    /// ([`real_file_source`]); a test puts a hand in its place.
    pub fn set_file_view_source(&mut self, source: StartFileView) {
        self.history.file_view.source = source;
    }

    /// Arms the benchmark's sink: the File views made after this tell it their timing points (see
    /// [`crate::history::file_view::points::FilePoint`]). Nothing is read while no sink is armed.
    pub fn set_file_view_points(&mut self, points: Option<FileSink>) {
        self.history.file_view.points = points;
    }

    /// Sets the clock of the File views made after this (tests fix it).
    pub fn set_file_view_clock(&mut self, clock: Clock) {
        self.history.file_view.clock = clock;
    }

    /// The File view of the history screen of the page shown, if one is open.
    pub fn history_file_view(&self) -> Option<Entity<FileView>> {
        let id = self.active_page()?;
        self.shown()?.history.as_ref()?;
        self.history.file_view.views.get(&id)?.upgrade()
    }

    /// The panel of the work tree's status of the page shown: what the automatic refresh feeds.
    /// For tests, which make the refresh happen by hand.
    pub fn uncommitted_panel(&self) -> Option<Entity<UncommittedPanel>> {
        let id = self.active_page()?;
        Some(self.page(id)?.panels.uncommitted.clone())
    }

    /// Gives the screen `history` of page `id` its File view, and has the page's automatic refresh
    /// reach it. The subscription goes with the screen.
    pub(super) fn attach_file_view(
        &mut self,
        id: PageId,
        history: &Entity<HistoryView>,
        folder: &Path,
        uncommitted: Entity<UncommittedPanel>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        let slot = &self.history.file_view;
        let env = FileViewEnv {
            source: (slot.source)(folder),
            points: slot.points.clone(),
            clock: slot.clock.clone(),
        };
        let view = attach(history, env, cx);
        self.history.file_view.views.insert(id, view.downgrade());
        let weak = view.downgrade();
        let lanes = self.page(id).and_then(|page| page.graph.clone());
        let lane_subscriptions = lanes.map(|graph| lane_colours(&graph, &view, cx));
        // The status of the work tree was read: the file on disk may have changed.
        let refresh = cx.subscribe(&uncommitted, move |_, _, _: &StatusApplied, cx| {
            if let Some(view) = weak.upgrade() {
                view.update(cx, |view, cx| view.work_tree_changed(cx));
            }
        });
        match lane_subscriptions {
            Some(lanes) => Subscription::join(refresh, lanes),
            None => refresh,
        }
    }
}

/// Gives `view` the lane colours of `graph` for its bands, and tells it when the graph's rows
/// change: rows loaded, a rebuild, branches hidden, soloed or shown. The view colours again at
/// its next frame, once, however many events came before it.
fn lane_colours(
    graph: &Entity<GraphView>,
    view: &Entity<FileView>,
    cx: &mut Context<MainView>,
) -> Subscription {
    let weak_graph = graph.downgrade();
    let lookup: LaneLookup = Rc::new(move |wanted, cx| {
        weak_graph
            .upgrade()
            .map(|graph| graph.update(cx, |graph, _| graph.lane_colours_of(wanted)))
            .unwrap_or_default()
    });
    view.update(cx, |view, cx| view.set_lane_lookup(Some(lookup), cx));
    let weak = view.downgrade();
    // Only the rows' count and generation are read here; the table is not scanned.
    view.update(cx, |view, cx| {
        let graph = graph.read(cx);
        let (generation, rows, loading) =
            (graph.generation(), graph.row_count(), graph.is_loading());
        view.graph_event(generation, rows, loading, cx);
    });
    let on_rows = cx.subscribe(graph, move |_, graph, _: &GraphEvent, cx| {
        let Some(view) = weak.upgrade() else { return };
        let graph = graph.read(cx);
        let (generation, rows, loading) =
            (graph.generation(), graph.row_count(), graph.is_loading());
        view.update(cx, |view, cx| {
            view.graph_event(generation, rows, loading, cx)
        });
    });
    let weak = view.downgrade();
    let on_visibility = cx.subscribe(graph, move |_, _, _: &VisibilityChanged, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |view, cx| view.graph_changed(cx));
        }
    });
    Subscription::join(on_rows, on_visibility)
}
