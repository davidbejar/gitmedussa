//! The pair of small arrows at the right end of a box: up and down, for a box whose owner steps
//! through results (the commit search: previous and next match).
//!
//! The pixels painted (the arrows, their colours) are not observable on the test platform (the
//! standing exception for painting); where the buttons sit, what a click does and which look is
//! chosen are.

use super::{TextInput, TextInputEvent};
use crate::shell::left_panel::icons::{icon, Icon};
use crate::theme;
use gpui::{
    div, px, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};

/// The width of one arrow button.
pub const STEPPER_W: f32 = 19.;

/// How the pair looks in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepperLook {
    /// The down arrow takes the accent colour: Enter in the box does the same as a click on it.
    pub down_accent: bool,
    /// Both arrows are dimmed and do nothing.
    pub dimmed: bool,
}

/// How the pair looks while the box is `focused`, and `frozen` when the owner cannot step.
pub fn stepper_look(focused: bool, frozen: bool) -> StepperLook {
    StepperLook {
        down_accent: focused && !frozen,
        dimmed: frozen,
    }
}

/// The size of an arrow's glyph.
const GLYPH: f32 = 12.;

/// The pair, laid over the right end of a box `box_height` high, inside its one-pixel border.
/// `name` is the box's debug name: the buttons are `<name>-up` and `<name>-down`.
pub(super) fn row(
    name: &SharedString,
    box_height: f32,
    look: StepperLook,
    cx: &mut Context<TextInput>,
) -> Div {
    let up = button(name, true, look, cx);
    let down = button(name, false, look, cx);
    let row = div()
        .absolute()
        .right(px(1.))
        .top(px(1.))
        .h(px(box_height - 2.))
        .flex()
        .child(up)
        .child(down);
    if look.dimmed {
        row.opacity(theme::DISABLED_OPACITY)
    } else {
        row
    }
}

fn button(
    name: &SharedString,
    back: bool,
    look: StepperLook,
    cx: &mut Context<TextInput>,
) -> impl IntoElement + use<> {
    let which = if back { "up" } else { "down" };
    let id = SharedString::from(format!("{name}-{which}"));
    let selector = id.clone();
    let (glyph, accent) = if back {
        (Icon::ArrowUp, false)
    } else {
        (Icon::ArrowDown, look.down_accent)
    };
    let colour = if accent {
        theme::accent()
    } else {
        theme::muted()
    };
    let button = div()
        .id(id)
        .debug_selector(move || selector.to_string())
        // The button hides everything under it from the mouse: a press on it is not a press in
        // the field (the caret stays and nothing is selected) nor in an element that would take
        // the keyboard (the window's root).
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .w(px(STEPPER_W))
        .h_full()
        .rounded(px(5.))
        .child(icon(glyph, GLYPH, 2.2, colour));
    if look.dimmed {
        button.into_any_element()
    } else {
        button
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TextInputEvent::Submitted { back })))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_down_arrow_takes_the_accent_while_the_box_has_the_keyboard() {
        assert!(stepper_look(true, false).down_accent);
        assert!(!stepper_look(false, false).down_accent);
    }

    #[test]
    fn frozen_arrows_are_dimmed_and_have_no_accent() {
        let look = stepper_look(true, true);
        assert!(look.dimmed);
        assert!(!look.down_accent);
        assert!(!stepper_look(true, false).dimmed);
    }
}
