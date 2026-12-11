//! The finder's view: the panel with the query box, the grouped results and the key legend.
//!
//! The panel is built as in docs/design/mockup/Finder.dc.html. Only the lines in view are built
//! (see [`Model::visible_lines`]): the results scroll inside a box whose content is two spacers
//! and the lines between them, so thousands of entries cost no more than a screenful.

use super::draw;
use super::model::{Emptiness, Line, Model, LIST_PAD, ROW_H};
use super::source::{platform_keys, Entry, EntryId, FinderMode};
use crate::shell::left_panel::icons::{icon, Icon};
use crate::shell::text_input::{ClearOrLeave, TextInput, TextInputEvent};
use crate::theme;
use gpui::{
    actions, div, point, px, App, AppContext as _, BoxShadow, Context, Entity, EventEmitter,
    FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyBinding, ParentElement,
    Render, ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window,
};
use std::ops::Range;

actions!(
    finder,
    [
        /// Cmd/Ctrl+P: open the finder with everything in one box, or close it.
        OpenFinder,
        /// Cmd/Ctrl+Shift+P: open the finder with commands only, or close it.
        OpenFinderCommands,
        /// Page Up in the finder's list.
        PageUp,
        /// Page Down in the finder's list.
        PageDown
    ]
);

const KEY_CONTEXT: &str = "Finder";
const OPEN_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};
const OPEN_COMMANDS_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-p"
} else {
    "ctrl-shift-p"
};

/// Binds the keys that open the finder (Cmd+P and Cmd+Shift+P on macOS, Ctrl elsewhere) and the
/// list's page keys. Call once at start-up (and in tests).
pub fn bind_finder_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(OPEN_KEY, OpenFinder, None),
        KeyBinding::new(OPEN_COMMANDS_KEY, OpenFinderCommands, None),
        KeyBinding::new("pageup", PageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(KEY_CONTEXT)),
    ]);
}

/// The panel's widest, from the mockup.
const PANEL_MAX_W: f32 = 640.;
/// The space kept at both sides of the panel in a narrow window.
const PANEL_MARGIN: f32 = 32.;
/// The results' highest, from the mockup.
const LIST_MAX_H: f32 = 470.;
/// What the panel needs besides the results (and its distance from the top): the mockup's
/// `100vh - 250px`.
const LIST_CHROME: f32 = 250.;
/// How far from the top of the window the panel sits.
pub const PANEL_TOP: f32 = 64.;
/// More of the list built above and below what is in view, so that a wheel turn between two
/// frames does not show a gap.
const OVERSCAN: f32 = 2. * ROW_H;

/// The panel's width in a window `viewport` wide: the mockup's `min(640px, 100% - 32px)`.
pub fn panel_width(viewport: f32) -> f32 {
    PANEL_MAX_W.min(viewport - PANEL_MARGIN).max(0.)
}

/// The results' highest in a window `viewport` high: 470, or what the window leaves (the mockup's
/// `min(470px, 100vh - 250px)`), and never less than two rows so that a small window still
/// shows something.
pub fn list_max_height(viewport: f32) -> f32 {
    LIST_MAX_H.min(viewport - LIST_CHROME).max(2. * ROW_H)
}

/// What the finder tells its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinderEvent {
    /// The entry with this id was run (by Enter or a click). The finder is done: the owner closes
    /// it and acts.
    Run(EntryId),
    /// The user closed the finder without running anything (Escape).
    Closed,
}

impl EventEmitter<FinderEvent> for FinderView {}

/// The finder's panel.
pub struct FinderView {
    model: Model,
    mode: FinderMode,
    input: Entity<TextInput>,
    scroll: ScrollHandle,
    /// The highest the results may be, as of the last frame (the window's size decides).
    list_height: f32,
    _subscription: Subscription,
}

impl Focusable for FinderView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl FinderView {
    /// A finder over `entries`, for the empty query. The query box is not focused yet: see
    /// [`FinderView::focus`].
    pub fn new(entries: Vec<Entry>, mode: FinderMode, cx: &mut Context<Self>) -> Self {
        let placeholder = match mode {
            FinderMode::Everything => "Branch, command, file or repository",
            FinderMode::Commands => "Command",
        };
        let input = cx.new(|cx| {
            TextInput::new(cx)
                .placeholder(placeholder)
                .submit_keys(true)
                .vertical_keys(true)
                .bare(36., 15.)
                .debug_name("finder-query")
        });
        let subscription = cx.subscribe(&input, |this, _, event: &TextInputEvent, cx| {
            this.on_input(event, cx)
        });
        FinderView {
            model: Model::new(entries),
            mode,
            input,
            scroll: ScrollHandle::new(),
            list_height: LIST_MAX_H,
            _subscription: subscription,
        }
    }

    /// The mode it was opened in.
    pub fn mode(&self) -> FinderMode {
        self.mode
    }

    /// Gives the keyboard to the query box.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = self.focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// The query as typed.
    pub fn query(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    /// The labels of the rows, top to bottom.
    pub fn row_labels(&self) -> Vec<String> {
        (0..self.model.rows().len())
            .map(|row| self.model.entry(row).label.to_string())
            .collect()
    }

    /// The titles of the groups with their counts.
    pub fn group_counts(&self) -> Vec<(String, usize)> {
        self.model
            .groups()
            .iter()
            .map(|group| (group.title.to_string(), group.total))
            .collect()
    }

    /// The selected row's label.
    pub fn selected_label(&self) -> Option<String> {
        self.model
            .selected_entry()
            .map(|entry| entry.label.to_string())
    }

    /// The matched byte ranges of a row's label.
    pub fn emphasis(&self, row: usize) -> Vec<Range<usize>> {
        self.model
            .rows()
            .get(row)
            .map(|row| row.ranges.clone())
            .unwrap_or_default()
    }

    /// How far the list is scrolled down, in pixels.
    pub fn scroll_offset(&self) -> f32 {
        let max = (self.model.content_height() - self.visible_height()).max(0.);
        (-f32::from(self.scroll.offset().y)).clamp(0., max)
    }

    /// What the list says when it has no rows: a title and a hint.
    pub fn empty_message(&self, cx: &App) -> Option<(String, String)> {
        self.empty_state(cx)
            .map(|(title, hint)| (title, hint.to_string()))
    }

    fn empty_state(&self, cx: &App) -> Option<(String, &'static str)> {
        match self.model.emptiness() {
            Emptiness::Rows => None,
            Emptiness::NoMatch => Some((
                format!("Nothing matches \u{201c}{}\u{201d}", self.query(cx)),
                NO_MATCH_HINT,
            )),
            Emptiness::NoEntries => Some((NO_ENTRIES.to_string(), NO_ENTRIES_HINT)),
        }
    }

    /// The footer's status text.
    pub fn status(&self) -> String {
        self.model.status()
    }

    /// The height the results are drawn at: all the content, or as much as the window leaves.
    fn visible_height(&self) -> f32 {
        self.model.content_height().min(self.list_height)
    }

    fn set_offset(&mut self, offset: f32) {
        self.scroll.set_offset(point(px(0.), px(-offset)));
    }

    fn on_input(&mut self, event: &TextInputEvent, cx: &mut Context<Self>) {
        match event {
            TextInputEvent::Changed(text) => {
                self.model.set_query(text);
                self.set_offset(0.);
                cx.notify();
            }
            TextInputEvent::Up => self.step(-1, cx),
            TextInputEvent::Down => self.step(1, cx),
            TextInputEvent::Submitted { .. } => self.run_selected(cx),
            TextInputEvent::Released => cx.emit(FinderEvent::Closed),
        }
    }

    /// Moves the selection one row, wrapping, and scrolls it into view.
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.model.step(delta);
        self.reveal_selection(cx);
    }

    /// Moves the selection a page, stopping at the ends, and scrolls it into view.
    fn page(&mut self, direction: isize, cx: &mut Context<Self>) {
        let rows = ((self.visible_height() / ROW_H).floor() as isize).max(1);
        self.model.page(direction * rows);
        self.reveal_selection(cx);
    }

    fn reveal_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.model.selected() {
            let offset = self
                .model
                .scroll_to_row(row, self.scroll_offset(), self.visible_height());
            self.set_offset(offset);
        }
        cx.notify();
    }

    /// Runs the selected entry, unless it is greyed out.
    fn run_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.model.selected_entry().filter(|entry| entry.enabled) {
            cx.emit(FinderEvent::Run(entry.id.clone()));
        }
    }

    fn run_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.model.select(row);
        self.run_selected(cx);
    }
}

const NO_MATCH_HINT: &str = "Try part of a branch name, a command such as Stash, or a file path.";
const NO_ENTRIES: &str = "Nothing to show yet";
const NO_ENTRIES_HINT: &str = "Open a repository to see its branches, files and commands.";

pub(crate) fn panel_shadows() -> Vec<BoxShadow> {
    let black = |alpha: f32| Hsla::from(theme::with_alpha(gpui::rgb(0x000000), alpha));
    vec![
        BoxShadow {
            color: black(0.45),
            offset: point(px(0.), px(24.)),
            blur_radius: px(60.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: black(0.28),
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

impl Render for FinderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = panel_width(f32::from(viewport.width));
        self.list_height = list_max_height(f32::from(viewport.height));
        let content_height = self.model.content_height();
        let visible_height = self.visible_height();
        let offset = self.scroll_offset();
        let range = self.model.visible_lines(offset, visible_height, OVERSCAN);

        let open_keys = match self.mode {
            FinderMode::Everything => platform_keys(&["\u{2318}", "P"], &["Ctrl", "P"]),
            FinderMode::Commands => {
                platform_keys(&["\u{2318}", "\u{21e7}", "P"], &["Ctrl", "Shift", "P"])
            }
        };
        let field = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            // The query box starts its text 3 px in, for the caret of an empty box; the gap gives
            // those 3 px back, so the text stays where it was.
            .gap(px(7.))
            .h(px(54.))
            .pl(px(16.))
            .pr(px(14.))
            .border_b_1()
            .border_color(theme::border())
            .child(icon(Icon::Search, 18., 2., theme::body()))
            .child(div().flex_1().min_w_0().child(self.input.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .gap(px(3.))
                    .children(open_keys.into_iter().map(draw::kbd)),
            )
            // The field is focused whenever the finder is open: the mockup's accent line.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(2.))
                    .bg(theme::accent()),
            );

        let body = if let Some((title, hint)) = self.empty_state(cx) {
            draw::empty(title, hint).into_any_element()
        } else {
            self.lines(range.clone(), content_height, cx)
                .into_any_element()
        };
        let results = div()
            .id("finder-results")
            .debug_selector(|| "finder-results".into())
            .max_h(px(self.list_height))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(LIST_PAD))
            .child(body);

        let footer = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .min_h(px(36.))
            .px(px(14.))
            .py(px(6.))
            .bg(theme::form())
            .border_t_1()
            .border_color(theme::border())
            .text_color(theme::muted())
            .text_size(px(11.5))
            .child(legend())
            .child(div().flex_1())
            .child(div().min_w_0().truncate().child(self.model.status()));

        div()
            .id("finder")
            .debug_selector(|| "finder-panel".into())
            .key_context(KEY_CONTEXT)
            // Escape closes at once. The query box would first empty itself (its own Escape);
            // a capture handler on the panel runs before it and stops the action there.
            .capture_action(cx.listener(|_, _: &ClearOrLeave, _, cx| {
                cx.stop_propagation();
                cx.emit(FinderEvent::Closed);
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.page(-1, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.page(1, cx)))
            .occlude()
            .flex()
            .flex_col()
            .w(px(width))
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(theme::input_border())
            .bg(theme::right_panel())
            .shadow(panel_shadows())
            .child(field)
            .child(results)
            .child(footer)
    }
}

impl FinderView {
    /// The lines `range` of the list between two spacers that stand in for the lines not built.
    fn lines(
        &self,
        range: Range<usize>,
        content_height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let above = self
            .model
            .line_top(range.start.min(self.model.lines().len()));
        let below = content_height - self.model.line_top(range.end);
        let selected = self.model.selected();
        let mut column = div()
            .flex()
            .flex_col()
            .child(div().flex_none().h(px(above)));
        for line in &self.model.lines()[range] {
            match *line {
                Line::Header(group) => {
                    let group = &self.model.groups()[group];
                    column = column.child(draw::header(group.title, group.total));
                }
                Line::Row { row, last } => {
                    let entry = self.model.entry(row);
                    let on_click = entry
                        .enabled
                        .then(|| cx.listener(move |this, _, _, cx| this.run_row(row, cx)));
                    column = column.child(draw::row(
                        row,
                        entry,
                        &self.model.rows()[row].ranges,
                        selected == Some(row),
                        last,
                        on_click,
                    ));
                }
            }
        }
        column.child(div().flex_none().h(px(below)))
    }
}

/// The footer's key legend.
fn legend() -> impl IntoElement {
    let part = |keys: Vec<&'static str>, text: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .children(keys.into_iter().map(draw::kbd))
            .child(text)
    };
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(part(vec!["\u{2191}", "\u{2193}"], "navigate"))
        .child(part(vec!["Enter"], "run"))
        .child(part(vec!["Esc"], "close"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_640_wide_or_the_window_less_the_margins() {
        assert_eq!(panel_width(1280.), 640.);
        assert_eq!(panel_width(672.), 640.);
        assert_eq!(panel_width(500.), 468.);
        assert_eq!(panel_width(10.), 0.);
    }

    #[test]
    fn the_results_are_470_high_or_what_the_window_leaves() {
        assert_eq!(list_max_height(900.), 470.);
        assert_eq!(list_max_height(720.), 470.);
        assert_eq!(list_max_height(600.), 350.);
    }

    #[test]
    fn a_very_small_window_still_shows_two_rows() {
        assert_eq!(list_max_height(100.), 2. * ROW_H);
    }

    #[test]
    fn the_open_keys_are_bound_to_the_platform_modifier() {
        assert!(OPEN_KEY.ends_with("-p"));
        assert!(OPEN_COMMANDS_KEY.ends_with("-shift-p"));
    }
}
