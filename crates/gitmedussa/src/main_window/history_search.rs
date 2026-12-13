//! The toolbar's search box and the file history screen: while a history is open the graph is
//! hidden, so a search would run behind the screen where nothing shows its result. Giving the
//! box the keyboard (a click in it, or the search shortcut) closes the history first, as Escape
//! does, and the search then works as usual on the graph that comes back.
//!
//! The click is caught the way the other focus changes are (the text input's note on focus
//! listeners): each frame compares whether the box has the keyboard with the last frame. Only the
//! change from "not" to "has" closes a history, so a history that is opened while the box has the
//! keyboard (it takes the keyboard on open) is left open.

use super::MainView;
use gpui::{Context, Focusable, Window};

impl MainView {
    /// Puts the caret in the search box, closing the open file history of the page shown first.
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_history_for_search(window, cx);
        self.search.focus(window, cx);
    }

    /// Called every frame: when the search box got the keyboard since the last frame by a way
    /// that does not go through [`MainView::focus_search`] (a click), the history closes.
    pub(super) fn close_history_when_search_gets_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Changing state in `render` is deliberate: focus gained by a click is only seen from a
        // draw (rule I5 of the gpui-rules skill). It cannot loop: `search_focused` is stored
        // here, so `gained` is false in the next frame, and closing the history leaves nothing
        // more to close.
        let focused = self.search.input().focus_handle(cx).is_focused(window);
        let gained = focused && !self.search_focused;
        self.search_focused = focused;
        if gained {
            self.close_history_for_search(window, cx);
        }
    }

    /// Closes the history of the page shown, if one is open: its runs are stopped. The keyboard
    /// stays where it is (the search box has it or is about to).
    fn close_history_for_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_history() {
            self.close_file_history(window, cx);
        }
    }
}
