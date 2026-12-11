//! The toolbar's "Search commits" box and what connects it to the graph of the page shown.
//!
//! The window owns one box. The graph view of each page owns that page's search (its query, its
//! results), so the box only shows the query of the page that is shown: each frame the text is
//! brought in line with it, which is also how a page's query comes back when its tab does, and
//! how the box empties when the repository closes. What the user does in the box goes to the graph
//! of the page shown: typing sets the query, Enter and Shift+Enter step through the matches, and
//! Escape in an empty box gives the keyboard back to the graph.
//!
//! The search runs here, one slice per frame, while the graph view says it is behind: see
//! [`SearchBox::frame`]. A frame with no query, or with the search caught up, does no work and
//! asks for no frame.

use super::text_input::{TextInput, TextInputEvent};
use super::toolbar::SearchView;
use crate::graph::GraphView;
use crate::main_window::MainView;
use crate::shell::left_panel::icons::Icon;
use gpui::{App, AppContext, Context, Entity, Focusable, SharedString, Subscription, Window};

/// The box and its subscription to what the user does in it.
pub(crate) struct SearchBox {
    input: Entity<TextInput>,
    /// Made in the first frame, which is the first time there is a window to focus through.
    subscription: Option<Subscription>,
    /// The count the last frame handed the toolbar.
    count_shown: Option<SharedString>,
}

impl SearchBox {
    /// An empty box. Cheap: it is on the start-up path.
    pub(crate) fn new(cx: &mut Context<MainView>) -> SearchBox {
        let input = cx.new(|cx| {
            TextInput::new(cx)
                .placeholder("Search commits")
                .icon(Icon::Search)
                .submit_keys(true)
                .select_all_on_focus(true)
                .debug_name("toolbar-search-input")
        });
        SearchBox {
            input,
            subscription: None,
            count_shown: None,
        }
    }

    /// The count the last frame showed.
    pub(crate) fn count_shown(&self) -> Option<SharedString> {
        self.count_shown.clone()
    }

    /// The box, for whoever wants its text or its focus.
    pub(crate) fn input(&self) -> Entity<TextInput> {
        self.input.clone()
    }

    /// Puts the caret in the box (the text is selected when the box had none).
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = self.input.focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// What one frame does for the search, and what the toolbar draws of it. `graph` is the graph
    /// view of the page shown, `None` when no repository is shown (the box is then dimmed and
    /// takes nothing).
    ///
    /// Runs one slice of the search while it is behind and asks for another frame; shows the
    /// graph's query in the box when the box says something else; reads the count last, so that it
    /// is the count of the rows this very frame draws. `short` asks for the short form of the
    /// count (a narrow window).
    pub(crate) fn frame(
        &mut self,
        graph: Option<&Entity<GraphView>>,
        short: bool,
        window: &mut Window,
        cx: &mut Context<MainView>,
    ) -> SearchView {
        if self.subscription.is_none() {
            self.subscription = Some(self.subscribe(window, cx));
        }
        let Some(graph) = graph else {
            self.input
                .update(cx, |input, cx| input.set_steppers(None, cx));
            if !self.input.read(cx).text().is_empty() {
                self.input.update(cx, |input, cx| input.set_text("", cx));
            }
            self.count_shown = None;
            return SearchView::Off;
        };
        if graph.update(cx, |graph, _| graph.drive_search()) {
            window.request_animation_frame();
        }
        if graph.read(cx).search_query() != self.input.read(cx).text() {
            let query = graph.read(cx).search_query().to_string();
            self.input
                .update(cx, |input, cx| input.set_text(&query, cx));
        }
        // The arrows are there while there is a match to step to; dimmed while the rows are the
        // frozen copy of a refresh, as Enter does nothing then.
        let steppers = {
            let graph = graph.read(cx);
            (graph.search_match_count() > 0).then(|| graph.is_frozen())
        };
        self.input
            .update(cx, |input, cx| input.set_steppers(steppers, cx));
        let count = graph.update(cx, |graph, _| graph.search_count_for(short));
        self.count_shown = count.clone();
        SearchView::On {
            input: self.input.clone(),
            count,
        }
    }

    fn subscribe(&self, window: &mut Window, cx: &mut Context<MainView>) -> Subscription {
        cx.subscribe_in(
            &self.input,
            window,
            |main: &mut MainView, _, event: &TextInputEvent, window, cx| {
                let graph = main.graph();
                match event {
                    TextInputEvent::Changed(text) => {
                        if let Some(graph) = graph {
                            graph.update(cx, |graph, cx| {
                                graph.set_search_query(text, cx);
                            });
                        }
                    }
                    TextInputEvent::Submitted { back } => {
                        if let Some(graph) = graph {
                            graph.update(cx, |graph, cx| {
                                graph.step_search(*back, cx);
                            });
                        }
                    }
                    TextInputEvent::Released => {
                        // The keys go where the page keeps them: its history when one is open
                        // (so Escape still closes it), else its diff or graph.
                        let handle = match (main.history_view(), &graph) {
                            (Some(history), _) => history.focus_handle(cx),
                            (None, Some(graph)) => graph.focus_handle(cx),
                            (None, None) => main.focus_handle(cx),
                        };
                        window.focus(&handle, cx);
                    }
                    TextInputEvent::Up | TextInputEvent::Down => {}
                }
            },
        )
    }
}
