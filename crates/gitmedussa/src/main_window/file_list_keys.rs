//! The window's side of the file lists' keys (DES-0141): where the keyboard goes when a list
//! hands it over, and the list the diff's Left key goes back to. The keys and the lists are in
//! [`crate::shell::file_list`].

use super::MainView;
use crate::diff::Scroll;
use crate::page::PageId;
use crate::shell::file_list::{FileList, FileListUsed, To};
use gpui::{Context, Entity, Focusable, Window};

impl MainView {
    /// Sends the keyboard where a key of a list or of the diff says.
    pub(super) fn hand_over(&mut self, to: To, window: &mut Window, cx: &mut Context<Self>) {
        match to {
            To::Diff => self.file_list_to_diff(window, cx),
            To::Graph => self.file_list_to_graph(window, cx),
            To::GraphClosingDiff => self.file_list_escape(window, cx),
            To::List => self.focus_file_list(window, cx),
            To::ScrollDiff(key) => self.file_list_scrolls_diff(key, cx),
        }
    }

    /// Page Up, Page Down, Home or End in a list: the open diff scrolls as it does when it has
    /// the keys, and the list keeps them. Nothing without a diff.
    fn file_list_scrolls_diff(&mut self, key: Scroll, cx: &mut Context<Self>) {
        let Some(view) = self
            .shown()
            .and_then(|page| page.diff.as_ref())
            .map(|d| d.0.clone())
        else {
            return;
        };
        view.update(cx, |view, cx| view.scroll_key(key, cx));
    }

    /// Right or Tab in a list: the open diff gets the keys. Nothing without a diff.
    pub(super) fn file_list_to_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.shown().and_then(|page| page.diff.as_ref()) else {
            return;
        };
        let focus = view.0.focus_handle(cx);
        window.focus(&focus, cx);
    }

    /// Left in a list: the graph gets the keys; the diff stays open.
    pub(super) fn file_list_to_graph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(graph) = self.shown().and_then(|page| page.graph.as_ref()) else {
            return;
        };
        let focus = graph.focus_handle(cx);
        window.focus(&focus, cx);
    }

    /// Escape in a list: the open diff closes, and the graph gets the keys (its own Escape then
    /// clears the selection).
    pub(super) fn file_list_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_page() else {
            return;
        };
        self.clear_page_diff(id, window, cx);
        self.file_list_to_graph(window, cx);
    }

    /// Left in the diff: the list that opened it gets the keys back.
    pub(super) fn focus_file_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown().filter(|page| page.history.is_none()) else {
            return;
        };
        if page.diff.is_none() {
            return;
        }
        if let Some(list) = page.file_list.as_ref().and_then(|weak| weak.upgrade()) {
            window.focus(&list, cx);
        }
    }

    /// The keyboard goes back to the page's diff or graph when a file list has it and the right
    /// panel that draws the list is collapsed.
    pub(super) fn leave_hidden_file_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.right_panel_open() {
            return;
        }
        let held = self
            .shown()
            .and_then(|page| page.file_list.as_ref())
            .and_then(|weak| weak.upgrade())
            .is_some_and(|list| list.is_focused(window));
        if held {
            let focus = self.page_focus(cx);
            window.focus(&focus, cx);
        }
    }

    /// Remembers `focus` as the list of page `id` the diff's Left key goes back to.
    pub(crate) fn remember_file_list(&mut self, id: PageId, focus: &gpui::FocusHandle) {
        if let Some(page) = self.page_mut(id) {
            page.file_list = Some(focus.downgrade());
        }
    }
}

/// A list was used: `marked` says the mark moved, and with a diff open the file it marks opens.
pub(crate) fn used<P: FileList>(
    main: &mut MainView,
    id: PageId,
    panel: &Entity<P>,
    event: &FileListUsed,
    cx: &mut Context<MainView>,
) {
    let focus = panel.read(cx).files_focus().clone();
    main.remember_file_list(id, &focus);
    if event.marked && main.page(id).is_some_and(|page| page.diff.is_some()) {
        panel.update(cx, |panel, cx| panel.open_marked(cx));
    }
}
