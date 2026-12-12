//! The left panel of the Main mockup: the filter box and the four reference sections (Local,
//! Remote, Stashes, Tags) with branch folders, remote groups, the tick on the checked-out branch
//! and ahead and behind counts.
//!
//! [`PanelView`] is the live panel, an entity of its own with its own state. [`left_panel`] is
//! the frame around it (its width, colour and border), and [`placeholder`] is what the frame holds
//! when there is no repository or the open one failed to load.

mod backend;
mod draw;
pub(crate) mod icons;
mod link;
mod view;

pub use super::text_input::{bind_filter_keys, TextInput as FilterInput};
pub use backend::{PanelBackend, RealBackend, TrackingSink};
pub(crate) use link::{connect_panel, jump_to_commit};
pub(crate) use view::SharedFolds;
pub use view::{PanelEvent, PanelView, TrackingOutcome};

use super::panel_strip::{self, Edge, CONTROL_BOX};
use super::panels::tooltip_with_key;
use super::{dimmed, section_count_chip};
use crate::main_window::TOGGLE_BRANCHES_KEY;
use crate::theme;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, Styled, Window,
};
use std::sync::OnceLock;

/// The tooltip of the strip the left panel collapses to.
pub const SHOW_BRANCHES: &str = "Show branches";
/// The tooltip of the control in the open panel's header that collapses it.
pub const HIDE_BRANCHES: &str = "Hide branches";
/// The label of the strip, written vertically.
pub const STRIP_LABEL: &str = "Branches";

/// How far the collapse control is from the panel's right edge, and the room the filter row
/// keeps clear at its right end for it (the box, the gap each side).
const CONTROL_RIGHT: f32 = 10.;
/// The right padding of the row with the filter box.
pub const FILTER_END: f32 = CONTROL_RIGHT + CONTROL_BOX + 6.;

fn tip(cell: &'static OnceLock<SharedString>, text: &str) -> SharedString {
    cell.get_or_init(|| tooltip_with_key(text, TOGGLE_BRANCHES_KEY, cfg!(target_os = "macos")))
        .clone()
}

/// The tooltip of the collapse control: "Hide branches" and its shortcut.
fn hide_tip() -> SharedString {
    static TIP: OnceLock<SharedString> = OnceLock::new();
    tip(&TIP, HIDE_BRANCHES)
}

/// The tooltip of the strip: "Show branches" and its shortcut.
fn show_tip() -> SharedString {
    static TIP: OnceLock<SharedString> = OnceLock::new();
    tip(&TIP, SHOW_BRANCHES)
}

/// What a click runs.
type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The strip the left panel collapses to (see [`panel_strip::strip`]); `on_open` opens the panel.
pub fn strip(on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    panel_strip::strip(Edge::Left, STRIP_LABEL, show_tip(), on_open)
}

/// The mockup's section titles, in order.
const SECTIONS: [&str; 4] = ["LOCAL", "REMOTE", "STASHES", "TAGS"];

fn section(title: &'static str) -> impl IntoElement {
    dimmed(
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .flex_none()
            .h(px(32.))
            .pl(px(8.))
            .pr(px(10.))
            .border_t_1()
            .border_color(theme::separator())
            .child(
                div()
                    .w(px(12.))
                    .flex_none()
                    .text_color(theme::muted())
                    .child("\u{203a}"),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(section_count_chip("0")),
    )
}

/// The left panel, `width` wide, with `body` inside: the panel view, or [`placeholder`]. The
/// control at the right end of the filter row collapses it (`on_close`); the row keeps
/// [`FILTER_END`] clear for it.
pub fn left_panel(
    width: Pixels,
    body: impl IntoElement,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_close: OnClick = Box::new(on_close);
    div()
        .debug_selector(|| "left-panel".into())
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .min_h_0()
        .w(width)
        .bg(theme::left_panel())
        .border_r_1()
        .border_color(theme::border())
        .child(body)
        .child(
            panel_strip::control("left-panel-close", Edge::Left, hide_tip(), on_close)
                .top(px(10. + (30. - CONTROL_BOX) / 2.))
                .right(px(CONTROL_RIGHT)),
        )
}

/// What the panel shows with no repository open and on the error screens: the filter box and the
/// four sections with no content, dimmed, with nothing to click.
pub fn placeholder() -> impl IntoElement {
    div()
        .size_full()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .pl(px(10.))
                .pr(px(FILTER_END))
                .pt(px(10.))
                .pb(px(8.))
                .child(dimmed(
                    div()
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(theme::border())
                        .bg(theme::background())
                        .text_size(px(12.5))
                        .text_color(theme::muted())
                        .child("Filter"),
                )),
        )
        .children(SECTIONS.map(section))
}
