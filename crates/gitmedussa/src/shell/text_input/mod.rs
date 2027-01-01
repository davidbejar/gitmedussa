//! The shared single-line text input (the filter box, the commit search, the finder's query).
//! GPUI has none, so this one is built here from the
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

mod caret;
mod edit;
mod steppers;

pub use steppers::{STEPPER_W, StepperLook, stepper_look};

use crate::shell::left_panel::icons::{Icon, icon};
use crate::theme;
use edit::LineEdit;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Bounds, ClipboardItem, ClipboardKind, ContentMask, Context, ElementInputHandler,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyBinding, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, ShapedLine,
    SharedString, Styled, TextAlign, TextRun, UTF16Selection, Window, actions, canvas, div, fill,
    point, px, size,
};
use std::ops::Range;

actions!(
    text_input,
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
        ClearOrLeave,
        /// Enter: submit.
        Submit,
        /// Shift+Enter: submit backwards.
        SubmitBack,
        /// Up arrow, for the owner.
        Up,
        /// Down arrow, for the owner.
        Down
    ]
);

/// The key context every input carries. Bindings are looked up from the focused element upward,
/// so one shared context serves any number of inputs: only the focused one gets a key.
const KEY_CONTEXT: &str = "TextInput";
const FONT_SIZE: f32 = 12.5;
const HEIGHT: f32 = 30.;

/// Binds the keys of every text input: Cmd on macOS and Ctrl elsewhere for select all, copy, cut
/// and paste. Call once at start-up (and in tests).
pub fn bind_text_input_keys(cx: &mut App) {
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
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new("shift-enter", SubmitBack, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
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

impl EventEmitter<TextInputEvent> for TextInput {}

/// The input.
pub struct TextInput {
    edit: LineEdit,
    focus: FocusHandle,
    /// The line as the last frame shaped it, and the box it was painted in (for the mouse and
    /// for the platform's questions about where text is).
    layout: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    /// How far the text is scrolled to the left.
    scroll_x: Pixels,
    placeholder: SharedString,
    icon: Option<Icon>,
    debug_name: SharedString,
    submit_keys: bool,
    vertical_keys: bool,
    select_all_on_focus: bool,
    /// No border, background or rounded corners: the owner draws the field around the box.
    bare: bool,
    /// The box's height.
    height: f32,
    /// The size of the type.
    font_size: f32,
    /// Whether the last draw found the box focused.
    was_focused: bool,
    /// The pair of arrows at the right end, when the owner shows it: `true` when the owner
    /// cannot step now (frozen).
    steppers: Option<bool>,
    /// How the pair looked in the last draw.
    drawn_look: Option<StepperLook>,
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    /// An empty box.
    pub fn new(cx: &mut Context<Self>) -> TextInput {
        TextInput {
            edit: LineEdit::new(),
            focus: cx.focus_handle(),
            layout: None,
            bounds: None,
            scroll_x: px(0.),
            placeholder: SharedString::default(),
            icon: None,
            debug_name: SharedString::new_static("text-input"),
            submit_keys: false,
            vertical_keys: false,
            select_all_on_focus: false,
            bare: false,
            height: HEIGHT,
            font_size: FONT_SIZE,
            was_focused: false,
            steppers: None,
            drawn_look: None,
        }
    }

    /// Shows the pair of arrows at the right end (`Some`, with `true` while the owner cannot
    /// step) or hides it (`None`). A click on an arrow says [`TextInputEvent::Submitted`] as
    /// Enter (down) and Shift+Enter (up) do. Notifies only when this changes anything.
    pub fn set_steppers(&mut self, frozen: Option<bool>, cx: &mut Context<Self>) {
        if self.steppers != frozen {
            self.steppers = frozen;
            cx.notify();
        }
    }

    /// How the arrows looked in the last draw; `None` when they were not drawn.
    pub fn steppers_look(&self) -> Option<StepperLook> {
        self.drawn_look
    }

    /// Where the text is drawn, as the last draw laid it out (the room the arrows leave it).
    pub fn text_bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds
    }

    /// Sets the placeholder shown while the box is empty (default: none).
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// The placeholder.
    pub fn placeholder_text(&self) -> SharedString {
        self.placeholder.clone()
    }

    /// Shows a leading icon (default: none).
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether a leading icon is shown.
    pub fn has_icon(&self) -> bool {
        self.icon.is_some()
    }

    /// Asks for Enter and Shift+Enter as [`TextInputEvent::Submitted`]. Without this the keys
    /// pass on to whatever is above the box.
    pub fn submit_keys(mut self, on: bool) -> Self {
        self.submit_keys = on;
        self
    }

    /// Asks for Up and Down as [`TextInputEvent::Up`] and [`TextInputEvent::Down`] (the caret
    /// stays). Without this the keys pass on to whatever is above the box.
    pub fn vertical_keys(mut self, on: bool) -> Self {
        self.vertical_keys = on;
        self
    }

    /// Selects all the text when the box gets the keyboard (a click then does not move the caret).
    pub fn select_all_on_focus(mut self, on: bool) -> Self {
        self.select_all_on_focus = on;
        self
    }

    /// Draws the box without border, background or rounded corners, `height` high with type
    /// `font_size` big: for a field the owner draws around it (the finder's query).
    pub fn bare(mut self, height: f32, font_size: f32) -> Self {
        self.bare = true;
        self.height = height;
        self.font_size = font_size;
        self
    }

    /// Names the box for `debug_bounds` in tests (default `text-input`).
    pub fn debug_name(mut self, name: &'static str) -> Self {
        self.debug_name = SharedString::new_static(name);
        self
    }

    /// Sets the text from the owner and puts the caret at its end. This emits nothing: the owner
    /// knows what it set. (Typing, [`TextInput::clear`] and Escape do emit.)
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.edit.clear();
        self.edit.insert(text);
        cx.notify();
    }

    /// The selected text.
    pub fn selected_text(&self) -> &str {
        self.edit.selected_text()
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
            cx.emit(TextInputEvent::Changed(SharedString::from(
                self.edit.text().to_string(),
            )));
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
        if let Some(text) = cx
            .read_clipboard(ClipboardKind::Standard)
            .and_then(|item| item.text())
        {
            let changed = self.edit.insert(&text);
            self.edited(changed, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.edit.selection().is_empty() {
            cx.write_clipboard(
                ClipboardKind::Standard,
                ClipboardItem::new_string(self.edit.selected_text().to_string()),
            );
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if !self.edit.selection().is_empty() {
            cx.write_clipboard(
                ClipboardKind::Standard,
                ClipboardItem::new_string(self.edit.selected_text().to_string()),
            );
            let changed = self.edit.backspace();
            self.edited(changed, cx);
        }
    }

    fn clear_or_leave(&mut self, _: &ClearOrLeave, _: &mut Window, cx: &mut Context<Self>) {
        if self.edit.clear() {
            self.edited(true, cx);
        } else {
            cx.emit(TextInputEvent::Released);
        }
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        self.submitted(false, cx);
    }

    fn submit_back(&mut self, _: &SubmitBack, _: &mut Window, cx: &mut Context<Self>) {
        self.submitted(true, cx);
    }

    fn submitted(&mut self, back: bool, cx: &mut Context<Self>) {
        if self.edit.marked().is_some() {
            // Enter belongs to the input method: it confirms the composition, nothing more.
            // (The platforms hand the key to the method first; this guards a platform that
            // does not.)
            self.edit.unmark();
            cx.notify();
        } else if self.submit_keys {
            cx.emit(TextInputEvent::Submitted { back });
        } else {
            cx.propagate();
        }
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(TextInputEvent::Up, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(TextInputEvent::Down, cx);
    }

    fn vertical(&mut self, event: TextInputEvent, cx: &mut Context<Self>) {
        if self.vertical_keys {
            cx.emit(event);
        } else {
            cx.propagate();
        }
    }

    /// A press in the box takes the keyboard and puts the caret where it landed.
    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let was_focused = self.focus.is_focused(window);
        window.focus(&self.focus, cx);
        if self.select_all_on_focus && !was_focused {
            // Taking the keyboard selects everything; the caret stays out of it.
            self.edit.select_all();
        } else if let (Some(line), Some(bounds)) = (&self.layout, self.bounds) {
            let x = event.position.x - bounds.left() - px(caret::TEXT_INSET) + self.scroll_x;
            self.edit.set_cursor(line.closest_index_for_x(x));
        }
        cx.notify();
    }
}

impl EntityInputHandler for TextInput {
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
        let left = element_bounds.left() + px(caret::TEXT_INSET) - self.scroll_x;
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
        let index =
            line.index_for_x(at.x - bounds.left() - px(caret::TEXT_INSET) + self.scroll_x)?;
        Some(self.edit.utf16_of_byte(index))
    }
}

/// What the canvas shapes before it paints.
struct Shaped {
    line: ShapedLine,
    line_height: Pixels,
    placeholder: bool,
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Seen at the draw: the keyboard arrived since the last one.
        let focused = self.focus.is_focused(window);
        if focused && !self.was_focused && self.select_all_on_focus {
            self.edit.select_all();
        }
        self.was_focused = focused;
        let look = self.steppers.map(|frozen| stepper_look(focused, frozen));
        self.drawn_look = look;
        let debug_name = self.debug_name.clone();
        let icon_at = self.icon;
        let (bare, height, font_size) = (self.bare, self.height, self.font_size);
        let stepper_row = look.map(|look| steppers::row(&self.debug_name, height, look, cx));
        let input = cx.entity();
        let shaping = input.clone();
        let painting = input;
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(height))
            .child(
                div()
                    .debug_selector(move || debug_name.to_string())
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
                    .on_action(cx.listener(Self::submit))
                    .on_action(cx.listener(Self::submit_back))
                    .on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .cursor_text()
                    .size_full()
                    .pl(px(caret::padding_left(if icon_at.is_some() {
                        30.
                    } else if bare {
                        0.
                    } else {
                        10.
                    })))
                    .pr(px(if look.is_some() {
                        // The arrows take the right end, and the text stops short of them.
                        2. * STEPPER_W + 2.
                    } else if bare {
                        0.
                    } else {
                        10.
                    }))
                    .when(!bare, |field| {
                        field
                            .rounded(px(7.))
                            .border_1()
                            .border_color(theme::border())
                            .bg(theme::background())
                    })
                    .child(
                        canvas(
                            move |_, window, cx| {
                                let this = shaping.read(cx);
                                let style = window.text_style();
                                let placeholder = this.edit.is_empty();
                                let (text, color) = if placeholder {
                                    (this.placeholder.as_ref(), theme::muted())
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
                                    px(font_size),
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
            .children(stepper_row)
            .children(icon_at.map(|which| {
                div().absolute().left(px(9.)).top(px(8.)).child(icon(
                    which,
                    14.,
                    2.,
                    theme::muted(),
                ))
            }))
    }
}

/// Paints the line, the selection and the caret, and hands the platform the input handler.
fn paint_line(
    input: &gpui::Entity<TextInput>,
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
    let width = bounds.size.width - px(caret::TEXT_INSET);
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
    let left = bounds.left() + px(caret::text_start(f32::from(scroll)));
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
                Bounds::new(
                    point(
                        bounds.left()
                            + px(caret::caret_x(
                                shaped.placeholder,
                                f32::from(caret),
                                f32::from(scroll),
                            )),
                        top,
                    ),
                    size(px(caret::CARET_W), shaped.line_height),
                ),
                theme::text(),
            ));
        }
    });
}

/// The old name of [`bind_text_input_keys`], kept for the left panel's callers.
pub fn bind_filter_keys(cx: &mut App) {
    bind_text_input_keys(cx);
}
