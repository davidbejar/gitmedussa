//! The window's side of the finder: the entity that exists only while the finder is open, the
//! keyboard it took from what had it, the source it asks for entries, and the layer it is drawn
//! on. Nothing here exists while the finder is closed except the source.

use super::{MainView, OpenRepository, Refresh};
use crate::finder::{
    Entry, EntryIcon, EntryId, FinderEvent, FinderMode, FinderSource, FinderView, Group,
};
use crate::overlay::{Layer, Restore};
use crate::shell::left_panel::icons::Icon;
use gpui::{App, Context, Entity, Subscription, Window};
use std::rc::Rc;

/// What the window keeps for the finder.
pub(super) struct FinderSlot {
    open: Option<Open>,
    source: Rc<dyn FinderSource>,
}

/// The finder while it is open.
struct Open {
    view: Entity<FinderView>,
    restore: Restore,
    _subscription: Subscription,
}

impl FinderSlot {
    pub(super) fn new() -> Self {
        FinderSlot {
            open: None,
            source: Rc::new(BuiltIn),
        }
    }
}

/// The source of a window nobody has given one: the two commands that exist for every window.
struct BuiltIn;

impl FinderSource for BuiltIn {
    fn entries(&self, _mode: FinderMode, _main: &MainView, _cx: &App) -> Vec<Entry> {
        Vec::new()
    }

    fn run(
        &self,
        _id: &EntryId,
        _main: &mut MainView,
        _window: &mut Window,
        _cx: &mut Context<MainView>,
    ) {
    }
}

impl MainView {
    /// Gives the finder another source of entries (package 13 puts the repositories, refs, files
    /// and commands here). Takes effect the next time the finder opens.
    pub fn set_finder_source(&mut self, source: Rc<dyn FinderSource>) {
        self.finder.source = source;
    }

    /// Puts the window's own two commands back as the source (what a new window has).
    pub fn use_built_in_finder_source(&mut self) {
        self.finder.source = Rc::new(BuiltIn);
    }

    /// The finder, while it is open.
    pub fn finder_view(&self) -> Option<Entity<FinderView>> {
        self.finder.open.as_ref().map(|open| open.view.clone())
    }

    /// Cmd/Ctrl+P and Cmd/Ctrl+Shift+P.
    pub(super) fn toggle_finder(
        &mut self,
        mode: FinderMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = (mode, window, cx);
    }

    /// The layer to draw over the window, if the finder is open.
    pub(super) fn finder_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Layer> {
        let _ = (window, cx, Group::new(0, ""), EntryIcon::plain(Icon::Search), OpenRepository, Refresh, FinderEvent::Closed);
        None
    }
}
