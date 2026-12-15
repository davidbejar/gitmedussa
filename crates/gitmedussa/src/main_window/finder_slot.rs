//! The window's side of the finder: the entity that exists only while the finder is open, the
//! keyboard it took from what had it, the source it asks for entries, and the layer it is drawn
//! on. Nothing here exists while the finder is closed except the source.

use super::{MainView, OpenRepository, Refresh};
use crate::finder::commands::WindowState;
use crate::finder::{
    platform_keys, Entry, EntryIcon, EntryId, FinderEvent, FinderMode, FinderSource, FinderView,
    Group, RealSource, PANEL_TOP,
};
use crate::overlay::{keep_focus, Layer, Restore};
use crate::shell::left_panel::icons::Icon;
use gpui::{px, App, AppContext as _, Context, Entity, Focusable, Subscription, Window};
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
            source: Rc::new(RealSource::new()),
        }
    }
}

/// The source of a window nobody has given one: the two commands that exist for every window.
struct BuiltIn;

const OPEN: &str = "cmd:open";
const REFRESH: &str = "cmd:refresh";

impl FinderSource for BuiltIn {
    fn entries(&self, _mode: FinderMode, main: &MainView, _cx: &App) -> Vec<Entry> {
        let mut refresh = Entry::new(REFRESH, "Refresh", Group::COMMANDS)
            .description("Read the repository again")
            .icon(EntryIcon::plain(Icon::Fetch))
            .keys(platform_keys(&["\u{2318}", "R"], &["Ctrl", "R"]))
            .order(1);
        if !main.can_refresh() {
            refresh = refresh.disabled();
        }
        vec![
            Entry::new(OPEN, "Open repository\u{2026}", Group::COMMANDS)
                .description("Choose a folder with a Git repository")
                .icon(EntryIcon::plain(Icon::Folder))
                .keys(platform_keys(&["\u{2318}", "O"], &["Ctrl", "O"])),
            refresh,
        ]
    }

    fn run(
        &self,
        id: &EntryId,
        _main: &mut MainView,
        window: &mut Window,
        cx: &mut Context<MainView>,
    ) {
        // The same actions as the menu and the keys: the window's own handlers do the work.
        match id.as_str() {
            OPEN => window.dispatch_action(Box::new(OpenRepository), cx),
            REFRESH => window.dispatch_action(Box::new(Refresh), cx),
            _ => {}
        }
    }
}

impl MainView {
    /// Gives the finder another source of entries. Takes effect the next time the finder opens.
    /// A new window has the [`RealSource`]: repositories, refs, changed files and commands.
    pub fn set_finder_source(&mut self, source: Rc<dyn FinderSource>) {
        self.finder.source = source;
    }

    /// Puts the window's own two commands (Open repository and Refresh) as the source.
    pub fn use_built_in_finder_source(&mut self) {
        self.finder.source = Rc::new(BuiltIn);
    }

    /// What the finder's commands need to know to say which of them can run now. Cheap: a few
    /// reads, no Git run.
    pub(crate) fn finder_window_state(&self, cx: &App) -> WindowState {
        WindowState {
            tabs: self.pages.len(),
            can_refresh: self.can_refresh(),
            // The same condition as the handler of `FocusSearch` in `render`.
            can_search: self
                .shown()
                .is_some_and(|page| page.error_page().is_none() && page.graph.is_some()),
            branches_open: self.left_panel_open(cx),
            details_open: self.collapse.is_open(),
            commit_selected: self
                .shown()
                .and_then(|page| page.graph.as_ref())
                .is_some_and(|graph| graph.read(cx).selected_commit_id().is_some()),
            branches_hidden: self
                .shown()
                .and_then(|page| page.graph.as_ref())
                .is_some_and(|graph| graph.read(cx).hidden_count() > 0),
            diff: self.diff_choices.get(),
            files: self.panel_choices(cx).details.file_layout,
        }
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
        // The About dialog and the hidden-commit dialog hold the keyboard and the keys that open
        // the finder do nothing behind them, as the window's other keys do nothing behind the finder.
        if self.about_is_open() || self.hidden_dialog().is_some() {
            return;
        }
        self.close_file_menu(window, cx);
        if let Some(open) = &self.finder.open {
            let same = open.view.read(cx).mode() == mode;
            self.close_finder(window, cx);
            if same {
                return;
            }
        }
        self.open_finder(mode, window, cx);
    }

    /// Opens the finder: asks the source once, takes the keyboard and remembers who had it.
    fn open_finder(&mut self, mode: FinderMode, window: &mut Window, cx: &mut Context<Self>) {
        let restore = Restore::capture(window, cx, &self.focus);
        let source = Rc::clone(&self.finder.source);
        let entries = source.entries(mode, self, cx);
        let view = cx.new(|cx| FinderView::new(entries, mode, cx));
        let subscription =
            cx.subscribe_in(&view, window, |this, _, event: &FinderEvent, window, cx| {
                this.finder_event(event, window, cx)
            });
        let handle = view.focus_handle(cx);
        window.focus(&handle, cx);
        self.finder.open = Some(Open {
            view,
            restore,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Closes the finder, drops it and gives the keyboard back to what had it.
    pub(super) fn close_finder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.finder.open.take() {
            open.restore.give_back(window, cx);
            cx.notify();
        }
    }

    fn finder_event(&mut self, event: &FinderEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.close_finder(window, cx);
        if let FinderEvent::Run(id) = event {
            // The finder is gone and the keyboard is back: the source acts as if the user had
            // pressed the key.
            let source = Rc::clone(&self.finder.source);
            source.run(id, self, window, cx);
        }
    }

    /// The layer to draw over the window, if the finder is open.
    pub(super) fn finder_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Layer> {
        let open = self.finder.open.as_mut()?;
        let view = open.view.clone();
        // Something behind may have taken the keyboard since the last frame (a load that
        // finishes puts it on the graph, a page that changed puts it on the window): the finder
        // keeps it while it is open, and what took it is where it goes back to.
        if let Some(displaced) = keep_focus(&view.focus_handle(cx), window, cx) {
            open.restore.hand_over(&displaced);
        }
        let closing = view.clone();
        Some(
            Layer::new(view)
                .dim()
                .top(px(PANEL_TOP))
                .on_dismiss(move |_, cx| {
                    closing.update(cx, |_, cx| cx.emit(FinderEvent::Closed));
                }),
        )
    }
}
