//! What the two side panels share when they collapse: the thin strip with the panel's name written
//! down it, and the small control in the open panel's header that collapses it. Both carry our
//! own drawing of the "window with a side bar" glyph (see
//! [`Icon::SidebarLeft`](super::left_panel::icons::Icon)): the bar is near the edge the panel is
//! on. The pixels of the glyph are not observable on the test platform (the standing exception
//! for painting); where the elements sit is.

use super::commit_details::tooltip::text_tip;
use super::left_panel::icons::{icon, Icon};
use super::panels::STRIP_W;
use crate::theme;
use gpui::{
    div, px, App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
};

/// The side of the window a panel is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The left panel.
    Left,
    /// The right panel.
    Right,
}

/// The size of the box of a header control, and of its glyph.
pub const CONTROL_BOX: f32 = 20.;
const CONTROL_GLYPH: f32 = 16.;
const STRIP_GLYPH: f32 = 16.;

/// The names of the elements of one strip, for the tests.
struct Names {
    strip: &'static str,
    glyph: &'static str,
    letter: &'static str,
}

impl Edge {
    fn names(self) -> Names {
        match self {
            Edge::Left => Names {
                strip: "left-panel-strip",
                glyph: "left-panel-strip-glyph",
                letter: "left-panel-strip-letter-",
            },
            Edge::Right => Names {
                strip: "right-panel-strip",
                glyph: "right-panel-strip-glyph",
                letter: "right-panel-strip-letter-",
            },
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Edge::Left => Icon::SidebarLeft,
            Edge::Right => Icon::SidebarRight,
        }
    }
}

/// What a click runs.
type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The strip a panel collapses to: [`STRIP_W`] wide, the whole of it a button that opens the panel
/// (`on_open`), with the panel's glyph at the top and `label` written down it, one letter under
/// the other, and `tip` as its tooltip. GPUI paints text glyphs unrotated (its glyph sprites carry
/// the unit transformation), so the letters are stacked.
pub fn strip(
    edge: Edge,
    label: &'static str,
    tip: SharedString,
    on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_open: OnClick = Box::new(on_open);
    let names = edge.names();
    let letter_name = names.letter;
    let letters = label.char_indices().enumerate().map(move |(n, (at, ch))| {
        div()
            .debug_selector(move || format!("{letter_name}{n}"))
            .flex_none()
            .h(px(13.))
            .line_height(px(13.))
            .child(SharedString::new_static(&label[at..at + ch.len_utf8()]))
    });
    let glyph = names.glyph;
    let strip: Stateful<Div> = div()
        .id(names.strip)
        .debug_selector(move || names.strip.into())
        .flex()
        .flex_col()
        .items_center()
        .flex_none()
        .min_h_0()
        .w(px(STRIP_W))
        .pt(px(12.))
        .gap(px(10.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .tooltip(text_tip(tip))
        .on_click(on_open);
    let strip = match edge {
        Edge::Left => strip
            .bg(theme::left_panel())
            .border_r_1()
            .border_color(theme::border()),
        Edge::Right => strip
            .bg(theme::right_panel())
            .border_l_1()
            .border_color(theme::border()),
    };
    strip
        .child(
            div()
                .debug_selector(move || glyph.into())
                .flex_none()
                .child(icon(edge.glyph(), STRIP_GLYPH, 1.8, theme::muted())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .flex_none()
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .children(letters),
        )
}

/// The control in an open panel's header that collapses it: a [`CONTROL_BOX`] square with the
/// panel's glyph, `tip` as its tooltip. `name` is its element id and test selector. The caller
/// places it (absolutely, in the panel's frame).
pub fn control(
    name: &'static str,
    edge: Edge,
    tip: SharedString,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_click: OnClick = Box::new(on_click);
    div()
        .id(name)
        .debug_selector(move || name.into())
        .absolute()
        .size(px(CONTROL_BOX))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .tooltip(text_tip(tip))
        .on_click(on_click)
        .child(icon(edge.glyph(), CONTROL_GLYPH, 1.8, theme::muted()))
}
