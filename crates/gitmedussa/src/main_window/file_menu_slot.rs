//! The window's side of the right-click menu on a file row: opening it from a panel's request,
//! keeping the keyboard in it while it is open, and doing what the user chose. The menu itself
//! is [`crate::overlay::menu_view::ContextMenu`]; what the three items offer for a file is in
//! [`crate::shell::file_menu`]. A menu belongs to the tab it was opened in: it closes when
//! another tab is shown or its own is closed, and with the finder or the About dialog.
//!
//! What the menu does is decided when it opens: the path, the commit and which items work are
//! values held here, never read again from a list that a refresh may have changed.

use super::MainView;
use crate::history::ViewKind;
use crate::overlay::menu::MenuItem;
use crate::overlay::menu_view::{ContextMenu, MenuEvent};
use crate::overlay::{keep_focus, Restore};
use crate::page::{PageId, PagePanels};
use crate::shell::branch_visibility::{
    self, menu_command, menu_items, row_menu, BranchMenuRequested, RowMenuCommands,
    RowMenuRequested,
};
use crate::shell::file_menu::{
    FileMenuAction, FileMenuRequested, FileMenuTarget, RowMark, ACTIONS,
};
use gitmedussa_core::GitRef;
use gpui::{
    AppContext as _, ClipboardItem, ClipboardKind, Context, Entity, Focusable, Subscription, Window,
};

/// What the window keeps for the file menu.
pub(super) struct FileMenuSlot {
    open: Option<Open>,
}

/// What the open menu is about.
#[derive(Clone)]
enum Target {
    /// A file row: History, Blame, Copy path.
    File(FileMenuTarget),
    /// A branch: Hide or Show, Solo, Show all. `hidden` is whether it was hidden when the menu
    /// opened.
    Branch { branch: GitRef, hidden: bool },
    /// A commit row: Hide or Show and Solo of each of its branches, Show all. What each line
    /// does was decided when the menu opened.
    Row(RowMenuCommands),
}

/// The menu while it is open.
struct Open {
    /// The tab it belongs to.
    page: PageId,
    menu: Entity<ContextMenu>,
    target: Target,
    /// The row shown as its target (a file menu only).
    mark: Option<RowMark>,
    restore: Restore,
    _subscription: Subscription,
}

impl FileMenuSlot {
    pub(super) fn new() -> Self {
        FileMenuSlot { open: None }
    }
}

impl MainView {
    /// The open right-click menu of the tab shown, if any.
    pub fn file_menu(&self) -> Option<Entity<ContextMenu>> {
        let open = self.file_menu.open.as_ref()?;
        self.is_active(open.page).then(|| open.menu.clone())
    }

    /// Opens the menu a panel of page `id` asked for, closing the one that was open (a second
    /// right-click moves the menu). Nothing happens for a page that is not the one shown.
    pub(crate) fn open_file_menu(
        &mut self,
        id: PageId,
        request: FileMenuRequested,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_active(id) {
            return;
        }
        self.close_file_menu(window, cx);
        let restore = Restore::capture(window, cx, &self.focus);
        // A work tree file's history starts where `HEAD` is (the one helper the History button
        // uses too).
        let request = FileMenuRequested {
            target: request.target.with_head(self.head_of_page(id, cx)),
            ..request
        };
        let items = request.target.items();
        let position = request.position;
        let menu = cx.new(|cx| ContextMenu::new(items, position, window, cx));
        let subscription =
            cx.subscribe_in(&menu, window, |this, _, event: &MenuEvent, window, cx| {
                this.file_menu_event(*event, window, cx)
            });
        window.focus(&menu.focus_handle(cx), cx);
        self.set_row_mark(id, &request.mark, cx);
        self.file_menu.open = Some(Open {
            page: id,
            menu,
            target: Target::File(request.target),
            mark: Some(request.mark),
            restore,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Opens the menu of Hide, Solo and Show all for the branch a right-click named, in page
    /// `id`. Which items work is decided now, from what the graph hides.
    pub(crate) fn open_branch_menu(
        &mut self,
        id: PageId,
        request: BranchMenuRequested,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_active(id) {
            return;
        }
        let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) else {
            return;
        };
        let (hidden, any_hidden) = {
            let graph = graph.read(cx);
            (graph.is_hidden(&request.branch), graph.hidden_count() > 0)
        };
        let items = menu_items(hidden, any_hidden);
        let target = Target::Branch {
            branch: request.branch,
            hidden,
        };
        self.open_menu(id, items, request.position, target, window, cx);
    }

    /// Opens the menu of a right-click on a commit row of page `id`: Hide and Solo of each
    /// branch at the commit, and Show all (DES-0157). What each line does is decided now.
    pub(crate) fn open_row_menu(
        &mut self,
        id: PageId,
        request: RowMenuRequested,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_active(id) {
            return;
        }
        let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) else {
            return;
        };
        let any_hidden = graph.read(cx).hidden_count() > 0;
        let (items, commands) = row_menu(&request.branches, any_hidden);
        self.open_menu(
            id,
            items,
            request.position,
            Target::Row(commands),
            window,
            cx,
        );
    }

    /// Opens a menu of `items` about `target` at `position`, in place of the one that was open.
    /// It takes the keyboard, and gives it back when it closes. Not for a file row (it marks one).
    fn open_menu(
        &mut self,
        id: PageId,
        items: Vec<MenuItem>,
        position: gpui::Point<gpui::Pixels>,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_file_menu(window, cx);
        let restore = Restore::capture(window, cx, &self.focus);
        let menu = cx.new(|cx| ContextMenu::new(items, position, window, cx));
        let subscription =
            cx.subscribe_in(&menu, window, |this, _, event: &MenuEvent, window, cx| {
                this.file_menu_event(*event, window, cx)
            });
        window.focus(&menu.focus_handle(cx), cx);
        self.file_menu.open = Some(Open {
            page: id,
            menu,
            target,
            mark: None,
            restore,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Closes the menu and gives the keyboard back to what had it.
    pub(crate) fn close_file_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.file_menu.open.take() {
            if let Some(mark) = &open.mark {
                self.clear_row_mark(open.page, mark, cx);
            }
            open.restore.give_back(window, cx);
            cx.notify();
        }
    }

    /// Drops the menu without a window at hand (a tab changed or closed): the keyboard is
    /// taken by the page that is shown now.
    pub(crate) fn drop_file_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.file_menu.open.take() {
            if let Some(mark) = &open.mark {
                self.clear_row_mark(open.page, mark, cx);
            }
            cx.notify();
        }
    }

    /// [`MainView::drop_file_menu`] when the menu belongs to page `id`.
    pub(crate) fn drop_file_menu_of(&mut self, id: PageId, cx: &mut Context<Self>) {
        if self
            .file_menu
            .open
            .as_ref()
            .is_some_and(|open| open.page == id)
        {
            self.drop_file_menu(cx);
        }
    }

    /// The menu to draw over the window, if one is open in the tab shown. While it is open it
    /// keeps the keyboard: something behind may have taken it since the last frame.
    pub(super) fn file_menu_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ContextMenu>> {
        let menu = self.file_menu()?;
        if let Some(open) = self.file_menu.open.as_mut() {
            if let Some(displaced) = keep_focus(&menu.focus_handle(cx), window, cx) {
                open.restore.hand_over(&displaced);
            }
        }
        Some(menu)
    }

    fn file_menu_event(&mut self, event: MenuEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            MenuEvent::Closed => self.close_file_menu(window, cx),
            MenuEvent::Chosen(_) | MenuEvent::ChosenInSubmenu { .. } => {
                let open = self
                    .file_menu
                    .open
                    .as_ref()
                    .map(|open| (open.page, open.target.clone()));
                // The menu goes and the keyboard is back first, as with the finder: what the
                // choice opens takes the keyboard from there.
                self.close_file_menu(window, cx);
                let Some((page, target)) = open else {
                    return;
                };
                let command = match (target, event) {
                    (Target::File(target), MenuEvent::Chosen(index)) => {
                        self.run_file_menu_item(&target, index, window, cx);
                        None
                    }
                    (Target::Branch { branch, hidden }, MenuEvent::Chosen(index)) => {
                        menu_command(index, &branch, hidden)
                    }
                    (Target::Row(commands), event) => commands.command(event),
                    _ => None,
                };
                if let (Some(command), Some(graph)) =
                    (command, self.page(page).and_then(|page| page.graph.clone()))
                {
                    // The menu may have stayed open while a refresh changed the branches.
                    if branch_visibility::still_listed(&command, graph.read(cx).refs()) {
                        branch_visibility::apply(&graph, &command, cx);
                    }
                }
            }
        }
    }

    fn run_file_menu_item(
        &mut self,
        target: &FileMenuTarget,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(&action) = ACTIONS.get(index) else {
            return;
        };
        match action {
            FileMenuAction::History => {
                if let Some(place) = target.place(action) {
                    self.open_file_history(&place.path, place.start, ViewKind::Diff, window, cx);
                }
            }
            FileMenuAction::Blame => {
                if let Some(place) = target.place(action) {
                    // A file of the work tree that differs from HEAD opens on the "Uncommitted
                    // changes" row; a file of a commit on that commit.
                    if target.is_work_tree_file() {
                        self.open_file_blame_uncommitted(&place.path, place.start, window, cx);
                    } else {
                        self.open_file_blame(&place.path, place.start, window, cx);
                    }
                }
            }
            FileMenuAction::CopyPath => {
                if let Some(text) = target.copy_text() {
                    cx.write_clipboard(
                        ClipboardKind::Standard,
                        ClipboardItem::new_string(text.to_owned()),
                    );
                }
            }
        }
    }

    /// Shows the row of `mark` as the menu's target in the panel that lists it.
    fn set_row_mark(&self, id: PageId, mark: &RowMark, cx: &mut Context<Self>) {
        if let Some(panels) = self.panels(id) {
            mark_row(&panels, mark, true, cx);
        }
    }

    /// Takes the target look off the row of `mark`.
    fn clear_row_mark(&self, id: PageId, mark: &RowMark, cx: &mut Context<Self>) {
        if let Some(panels) = self.panels(id) {
            mark_row(&panels, mark, false, cx);
        }
    }
}

fn mark_row(panels: &PagePanels, mark: &RowMark, on: bool, cx: &mut Context<MainView>) {
    match mark {
        RowMark::Commit(index) => {
            let index = on.then_some(*index);
            panels
                .details
                .update(cx, |panel, cx| panel.set_menu_mark(index, cx));
        }
        RowMark::Working(list, path) => {
            let mark = on.then(|| (*list, path.clone()));
            panels
                .uncommitted
                .update(cx, |panel, cx| panel.set_menu_mark(mark, cx));
        }
        RowMark::Stash(entry) => {
            let entry = on.then_some(*entry);
            panels
                .stash
                .update(cx, |panel, cx| panel.set_menu_mark(entry, cx));
        }
    }
}

/// Connects the panels of page `id` that list files: a right-click on a row asks the window for
/// the menu.
pub(crate) fn connect_file_menus(
    id: PageId,
    panels: &PagePanels,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    subscriptions.push(cx.subscribe_in(
        &panels.uncommitted,
        window,
        move |main, _, request: &FileMenuRequested, window, cx| {
            main.open_file_menu(id, request.clone(), window, cx)
        },
    ));
    subscriptions.push(cx.subscribe_in(
        &panels.stash,
        window,
        move |main, _, request: &FileMenuRequested, window, cx| {
            main.open_file_menu(id, request.clone(), window, cx)
        },
    ));
    subscriptions.push(cx.subscribe_in(
        &panels.details,
        window,
        move |main, _, request: &FileMenuRequested, window, cx| {
            main.open_file_menu(id, request.clone(), window, cx)
        },
    ));
}
