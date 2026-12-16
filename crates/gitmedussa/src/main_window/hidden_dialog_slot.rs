//! The window's side of the hidden-commit dialog: a jump to a commit that only hidden branches
//! reach asks "Show all" or "Keep hidden". The slot holds what exists while the dialog is open and
//! nothing while it is closed, as the About dialog's does.
//!
//! The pixels of the card are not observable on the test platform (the standing exception for
//! painting); where its parts sit and what a click on them does are.

use super::MainView;
use crate::finder::panel_shadows;
use crate::overlay::{keep_focus, Layer, Restore};
use crate::page::PageId;
use crate::theme;
use gitmedussa_core::ObjectId;
use gpui::{
    div, prelude::FluentBuilder as _, px, Context, FocusHandle, FontWeight, InteractiveElement,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};

/// What the window keeps for the dialog.
#[derive(Default)]
pub(super) struct HiddenDialogSlot {
    open: Option<Open>,
}

/// The dialog while it is open.
struct Open {
    /// The tab whose graph it is about.
    page: PageId,
    /// The commit the jump was after.
    commit: ObjectId,
    /// What the card tracks: it holds the keyboard while the dialog is open.
    focus: FocusHandle,
    restore: Restore,
}

/// The card's width.
const CARD_W: f32 = 360.;

/// The words of the dialog.
pub const HIDDEN_TITLE: &str = "This commit is hidden";
/// See [`HIDDEN_TITLE`].
pub const HIDDEN_TEXT: &str =
    "Only branches you have hidden lead to it. Show all branches to go to it.";

impl MainView {
    /// The commit the hidden-commit dialog is about, while it is open.
    pub fn hidden_dialog(&self) -> Option<ObjectId> {
        self.hidden_dialog.open.as_ref().map(|open| open.commit)
    }

    /// Selects `commit` in the graph of page `id` as a click on its row would. A commit that
    /// hidden branches keep out of the graph opens the dialog instead; one that is not loaded
    /// changes nothing. True when the commit was selected.
    pub(crate) fn show_commit_in_graph(
        &mut self,
        id: PageId,
        commit: &ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(graph) = self.page(id).and_then(|page| page.graph.clone()) else {
            return false;
        };
        if graph.update(cx, |graph, cx| graph.select_commit_id(commit, window, cx)) {
            return true;
        }
        if graph.read(cx).is_commit_hidden(commit) {
            self.open_hidden_dialog(id, *commit, window, cx);
        }
        false
    }

    /// Opens the dialog for `commit` of page `id`: closes the finder and the menu, takes the
    /// keyboard and remembers who had it. A second request while it is open changes nothing.
    pub(crate) fn open_hidden_dialog(
        &mut self,
        id: PageId,
        commit: ObjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hidden_dialog.open.is_some() {
            return;
        }
        self.close_finder(window, cx);
        self.close_file_menu(window, cx);
        let restore = Restore::capture(window, cx, &self.focus);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.hidden_dialog.open = Some(Open {
            page: id,
            commit,
            focus,
            restore,
        });
        cx.notify();
    }

    /// Closes the dialog and gives the keyboard back; returns what it was about.
    pub(super) fn close_hidden_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(PageId, ObjectId)> {
        let open = self.hidden_dialog.open.take()?;
        open.restore.give_back(window, cx);
        cx.notify();
        Some((open.page, open.commit))
    }

    /// Drops the dialog without giving the keyboard back: a tab was shown or closed, and the page
    /// that is shown now takes the keyboard (as with the file menu).
    pub(super) fn drop_hidden_dialog(&mut self, cx: &mut Context<Self>) {
        if self.hidden_dialog.open.take().is_some() {
            cx.notify();
        }
    }

    /// [`MainView::drop_hidden_dialog`] when the dialog is about page `id`.
    pub(super) fn drop_hidden_dialog_of(&mut self, id: PageId, cx: &mut Context<Self>) {
        if self
            .hidden_dialog
            .open
            .as_ref()
            .is_some_and(|open| open.page == id)
        {
            self.drop_hidden_dialog(cx);
        }
    }

    /// "Show all": every branch is shown and the jump is made.
    fn hidden_dialog_show_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, commit)) = self.close_hidden_dialog(window, cx) else {
            return;
        };
        let Some(graph) = self.page(page).and_then(|page| page.graph.clone()) else {
            return;
        };
        graph.update(cx, |graph, cx| {
            graph.show_all(cx);
            graph.select_commit_id(&commit, window, cx);
        });
    }

    /// The layer to draw over the window, if the dialog is open.
    pub(super) fn hidden_dialog_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Layer> {
        let open = self.hidden_dialog.open.as_mut()?;
        let keep = cx.listener(|this, _: &(), window, cx| {
            this.close_hidden_dialog(window, cx);
        });
        let keep_click = cx.listener(|this, _: &(), window, cx| {
            this.close_hidden_dialog(window, cx);
        });
        let show_all =
            cx.listener(|this, _: &(), window, cx| this.hidden_dialog_show_all(window, cx));
        if let Some(displaced) = keep_focus(&open.focus, window, cx) {
            open.restore.hand_over(&displaced);
        }
        let button = |id: &'static str, text: &'static str, primary: bool| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .items_center()
                .justify_center()
                .h(px(30.))
                .px(px(14.))
                .rounded(px(6.))
                .border_1()
                .border_color(if primary {
                    theme::accent()
                } else {
                    theme::input_border()
                })
                .when(primary, |button| {
                    button.bg(theme::with_alpha(theme::accent(), 0.18))
                })
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|style| style.bg(theme::chip()))
                .child(text)
        };
        let card = div()
            .id("hidden-dialog")
            .debug_selector(|| "hidden-dialog".into())
            .track_focus(&open.focus)
            .occlude()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w(px(CARD_W))
            .p(px(20.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::right_panel())
            .shadow(panel_shadows())
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(HIDDEN_TITLE),
            )
            .child(
                div()
                    .debug_selector(|| "hidden-dialog-text".into())
                    .text_size(px(13.))
                    .text_color(theme::muted())
                    .child(HIDDEN_TEXT),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(6.))
                    .child(
                        button("hidden-dialog-keep", "Keep hidden", false)
                            .on_click(move |_, window, cx| keep_click(&(), window, cx)),
                    )
                    .child(
                        button("hidden-dialog-show-all", "Show all", true)
                            .on_click(move |_, window, cx| show_all(&(), window, cx)),
                    ),
            );
        Some(
            Layer::new(card)
                .dim()
                .centred()
                .on_dismiss(move |window, cx| keep(&(), window, cx)),
        )
    }
}
