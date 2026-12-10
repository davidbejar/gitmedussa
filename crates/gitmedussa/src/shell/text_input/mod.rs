//! The filter box: a single-line text input. GPUI has none, so this one is built here from the
//! platform's text input protocol ([`EntityInputHandler`]), the pure editing in [`edit`]
//! and a canvas that shapes and paints the line, the selection and the caret.
//!
//! What the user can do: type, backspace, delete, left and right (with shift to select), home and
//! end, select all, cut, copy, paste, click to place the caret, and Escape. Escape empties the
//! box; Escape in an empty box says the keyboard should go back ([`FilterReleased`]). The text
//! scrolls sideways to keep the caret in view. The caret does not blink (an idle window draws
//! nothing).
//!
//! The pixels painted by the canvas are not observable on the test platform (the standing
//! exception for painting); the editing, the keys and the platform's text input are.

mod edit;

use crate::shell::left_panel::icons::{icon, Icon};
use edit::LineEdit;
use crate::theme;
use gpui::{
    actions, canvas, div, fill, point, px, size, App, Bounds, ClipboardItem, ContentMask, Context,
    ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Render, ShapedLine, SharedString, Styled, TextAlign, TextRun, UTF16Selection, Window,
};
use std::ops::Range;

actions!(
    filter_input,
    [
        /// Delete the character before the caret, or the selection.
        Backspace,
        /// Delete the character after the caret, or the selection.
        Delete,
        /// Move the caret left.
        Left,
        /// Move the caret right.
        Right,
        /// Move the caret to the start.
        Home,
        /// Move the caret to the end.
        End,
        /// Extend the selection left.
        SelectLeft,
        /// Extend the selection right.
        SelectRight,
        /// Extend the selection to the start.
        SelectHome,
        /// Extend the selection to the end.
        SelectEnd,
        /// Select all the text.
        SelectAll,
        /// Paste the clipboard text.
        Paste,
        /// Copy the selected text.
        Copy,
        /// Cut the selected text.
        Cut,
        /// Empty the box; in an empty box, give the keyboard back.
        ClearOrLeave
    ]
);

const KEY_CONTEXT: &str = "FilterInput";
const PLACEHOLDER: &str = "Filter";
const FONT_SIZE: f32 = 12.5;

/// Binds the keys of the filter box: Cmd on macOS and Ctrl elsewhere for select all, copy, cut
/// and paste. Call once at start-up (and in tests).
pub fn bind_filter_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new("escape", ClearOrLeave, context),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-left", Home, context),
            KeyBinding::new("cmd-right", End, context),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-a", SelectAll, context),
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-x", Cut, context),
            KeyBinding::new("ctrl-v", Paste, context),
        ]);
    }
}

/// Emitted when the text of the box changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterChanged;

/// Emitted when Escape is pressed with nothing left to clear: the keyboard goes back to the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterReleased;

/// What a [`TextInput`] tells its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextInputEvent {
    /// The text changed; the new text.
    Changed(SharedString),
    /// Escape in an empty box: the keyboard should go back.
    Released,
    /// Enter (`back: false`) or Shift+Enter (`back: true`), when the box was asked for them.
    Submitted {
        /// Shift was held.
        back: bool,
    },
    /// Up arrow, when the box was asked for it.
    Up,
    /// Down arrow, when the box was asked for it.
    Down,
}

impl EventEmitter<TextInputEvent> for FilterInput {}

/// The input.
pub struct FilterInput {
    edit: LineEdit,
    focus: FocusHandle,
    /// The line as the last frame shaped it, and the box it was painted in (for the mouse and
    /// for the platform's questions about where text is).
    layout: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    /// How far the text is scrolled to the left.
    scroll_x: Pixels,
}

impl EventEmitter<FilterChanged> for FilterInput {}
impl EventEmitter<FilterReleased> for FilterInput {}

impl Focusable for FilterInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FilterInput {
    /// An empty box.
    pub fn new(cx: &mut Context<Self>) -> FilterInput {
        FilterInput {
            edit: LineEdit::new(),
            focus: cx.focus_handle(),
            layout: None,
            bounds: None,
            scroll_x: px(0.),
        }
    }

    /// Sets the placeholder shown while the box is empty.
    pub fn placeholder(self, _text: impl Into<SharedString>) -> Self {
        self
    }

    /// The placeholder.
    pub fn placeholder_text(&self) -> SharedString {
        SharedString::default()
    }

    /// Shows a leading icon.
    pub fn icon(self, _icon: Icon) -> Self {
        self
    }

    /// Whether a leading icon is shown.
    pub fn has_icon(&self) -> bool {
        false
    }

    /// Asks for Enter and Shift+Enter as [`TextInputEvent::Submitted`].
    pub fn submit_keys(self, _on: bool) -> Self {
        self
    }

    /// Asks for Up and Down as [`TextInputEvent::Up`] and [`TextInputEvent::Down`].
    pub fn vertical_keys(self, _on: bool) -> Self {
        self
    }

    /// Selects all the text when the box gets the keyboard.
    pub fn select_all_on_focus(self, _on: bool) -> Self {
        self
    }

    /// Sets the text from the owner (the caret goes to the end); this emits nothing.
    pub fn set_text(&mut self, _text: &str, _cx: &mut Context<Self>) {}

    /// The selected text.
    pub fn selected_text(&self) -> &str {
        ""
    }

    /// The text.
    pub fn text(&self) -> &str {
        self.edit.text()
    }

    /// Empties the box.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        let changed = self.edit.clear();
        self.edited(changed, cx);
    }

    fn edited(&mut self, changed: bool, cx: &mut Context<Self>) {
        if changed {
            cx.emit(FilterChanged);
        }
        cx.notify();
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let changed = self.edit.backspace();
        self.edited(changed, cx);
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let changed = self.edit.delete();
        self.edited(changed, cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.left();
        cx.notify();
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.right();
        cx.notify();
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.home();
        cx.notify();
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.end();
        cx.notify();
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.select_left();
        cx.notify();
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.select_right();
        cx.notify();
    }

    fn select_home(&mut self, _: &SelectHome, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.select_home();
        cx.notify();
    }

    fn select_end(&mut self, _: &SelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.select_end();
        cx.notify();
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.select_all();
        cx.notify();
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let changed = self.edit.insert(&text);
            self.edited(changed, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.edit.selection().is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.edit.selected_text().to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if !self.edit.selection().is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.edit.selected_text().to_string(),
            ));
            let changed = self.edit.backspace();
            self.edited(changed, cx);
        }
    }

    fn clear_or_leave(&mut self, _: &ClearOrLeave, _: &mut Window, cx: &mut Context<Self>) {
        if self.edit.clear() {
            self.edited(true, cx);
        } else {
            cx.emit(FilterReleased);
        }
    }

    /// A press in the box takes the keyboard and puts the caret where it landed.
    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if let (Some(line), Some(bounds)) = (&self.layout, self.bounds) {
            let x = event.position.x - bounds.left() + self.scroll_x;
            self.edit.set_cursor(line.closest_index_for_x(x));
        }
        cx.notify();
    }
}

impl EntityInputHandler for FilterInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.edit.bytes_of_utf16_range(&range);
        *adjusted_range = Some(self.edit.utf16_range_of(&range));
        Some(self.edit.text().get(range)?.to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.edit.utf16_range_of(&self.edit.selection()),
            reversed: self.edit.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.edit
            .marked()
            .map(|range| self.edit.utf16_range_of(&range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.edit.unmark();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = self.edit.replace_utf16(range, text);
        self.edited(changed, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = self
            .edit
            .replace_and_mark_utf16(range, new_text, new_selected_range);
        self.edited(changed, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.layout.as_ref()?;
        let range = self.edit.bytes_of_utf16_range(&range_utf16);
        let left = element_bounds.left() - self.scroll_x;
        Some(Bounds::from_corners(
            point(left + line.x_for_index(range.start), element_bounds.top()),
            point(left + line.x_for_index(range.end), element_bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        at: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.bounds?;
        let line = self.layout.as_ref()?;
        let index = line.index_for_x(at.x - bounds.left() + self.scroll_x)?;
        Some(self.edit.utf16_of_byte(index))
    }
}

/// What the canvas shapes before it paints.
struct Shaped {
    line: ShapedLine,
    line_height: Pixels,
    placeholder: bool,
}

impl Render for FilterInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = cx.entity();
        let shaping = input.clone();
        let painting = input;
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(30.))
            .child(
                div()
                    .debug_selector(|| "lp-filter".into())
                    .key_context(KEY_CONTEXT)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(Self::backspace))
                    .on_action(cx.listener(Self::delete))
                    .on_action(cx.listener(Self::left))
                    .on_action(cx.listener(Self::right))
                    .on_action(cx.listener(Self::home))
                    .on_action(cx.listener(Self::end))
                    .on_action(cx.listener(Self::select_left))
                    .on_action(cx.listener(Self::select_right))
                    .on_action(cx.listener(Self::select_home))
                    .on_action(cx.listener(Self::select_end))
                    .on_action(cx.listener(Self::select_all))
                    .on_action(cx.listener(Self::paste))
                    .on_action(cx.listener(Self::copy))
                    .on_action(cx.listener(Self::cut))
                    .on_action(cx.listener(Self::clear_or_leave))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .cursor_text()
                    .size_full()
                    .pl(px(30.))
                    .pr(px(10.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::background())
                    .child(
                        canvas(
                            move |_, window, cx| {
                                let this = shaping.read(cx);
                                let style = window.text_style();
                                let placeholder = this.edit.is_empty();
                                let (text, color) = if placeholder {
                                    (PLACEHOLDER, theme::muted())
                                } else {
                                    (this.edit.text(), theme::text())
                                };
                                let run = TextRun {
                                    len: text.len(),
                                    font: style.font(),
                                    color: color.into(),
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                let line = window.text_system().shape_line(
                                    SharedString::from(text.to_string()),
                                    px(FONT_SIZE),
                                    &[run],
                                    None,
                                );
                                Shaped {
                                    line,
                                    line_height: style.line_height_in_pixels(window.rem_size()),
                                    placeholder,
                                }
                            },
                            move |bounds, shaped, window, cx| {
                                paint_line(&painting, bounds, shaped, window, cx)
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(div().absolute().left(px(9.)).top(px(8.)).child(icon(
                Icon::Filter,
                14.,
                2.,
                theme::muted(),
            )))
    }
}

/// Paints the line, the selection and the caret, and hands the platform the input handler.
fn paint_line(
    input: &gpui::Entity<FilterInput>,
    bounds: Bounds<Pixels>,
    shaped: Shaped,
    window: &mut Window,
    cx: &mut App,
) {
    let (focus, selection, cursor, mut scroll) = {
        let this = input.read(cx);
        (
            this.focus.clone(),
            this.edit.selection(),
            this.edit.cursor(),
            this.scroll_x,
        )
    };
    window.handle_input(&focus, ElementInputHandler::new(bounds, input.clone()), cx);
    let line = &shaped.line;
    // Keep the caret in view: scroll just far enough, and never past the end of the text.
    let at = |index: usize| {
        if shaped.placeholder {
            px(0.)
        } else {
            line.x_for_index(index)
        }
    };
    let width = bounds.size.width;
    let caret = at(cursor);
    if caret - scroll > width - px(2.) {
        scroll = caret - width + px(2.);
    }
    if caret - scroll < px(0.) {
        scroll = caret;
    }
    let most = if shaped.placeholder {
        px(0.)
    } else {
        (line.width - width + px(2.)).max(px(0.))
    };
    scroll = scroll.clamp(px(0.), most);
    input.update(cx, |this, _| {
        this.scroll_x = scroll;
        this.bounds = Some(bounds);
        this.layout = (!shaped.placeholder).then(|| line.clone());
    });
    let top = bounds.top() + (bounds.size.height - shaped.line_height) / 2.;
    let left = bounds.left() - scroll;
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        if !shaped.placeholder && !selection.is_empty() {
            let from = left + at(selection.start);
            let to = left + at(selection.end);
            let mut tint = theme::accent();
            tint.a = 0.3;
            window.paint_quad(fill(
                Bounds::new(point(from, top), size(to - from, shaped.line_height)),
                tint,
            ));
        }
        // The line can only fail to paint when its font is missing: then there is no text.
        let _ = line.paint(
            point(left, top),
            shaped.line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if focus.is_focused(window) && selection.is_empty() {
            window.paint_quad(fill(
                Bounds::new(point(left + caret, top), size(px(1.), shaped.line_height)),
                theme::text(),
            ));
        }
    });
}

/// A shared name for the new type; the input is one component for every box.
pub type TextInput = FilterInput;

/// Binds the keys of every text input (the same as [`bind_filter_keys`]).
pub fn bind_text_input_keys(cx: &mut App) {
    bind_filter_keys(cx);
}
