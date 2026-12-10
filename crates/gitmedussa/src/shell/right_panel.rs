//! The right panel's frame, and what it shows when no commit is selected: the staging form of the
//! mockup, empty and dimmed. The commit details are in [`super::commit_details`].

use super::commit_details::tooltip::text_tip;
use super::left_panel::icons::{icon, Icon};
use super::panels::STRIP_W;
use super::{count_chip, dimmed};
use crate::theme;
use gpui::{
    div, px, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The tooltip of the strip the right panel collapses to (decided 2026-12-10).
pub const SHOW_DETAILS: &str = "Show details";
/// The tooltip of the arrow in the open panel's header that collapses it (a working choice).
pub const HIDE_DETAILS: &str = "Hide details";
/// The label of the strip, written vertically (decided 2026-12-10).
pub const STRIP_LABEL: &str = "Details";

/// The right padding a 44-point header of the panel keeps, so that nothing of it runs under the
/// arrow that collapses the panel: the arrow's box and the room each side of it.
pub const HEADER_END: f32 = CLOSE_RIGHT + CLOSE_BOX + 8.;
/// The arrow's box in the header, and how far it is from the panel's right edge.
const CLOSE_BOX: f32 = 20.;
const CLOSE_RIGHT: f32 = 8.;

/// What a click runs.
type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A section heading of the staging form: title, count, and the buttons at the right.
fn list_heading(title: &'static str, buttons: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .flex_none()
        .gap(px(8.))
        .h(px(40.))
        .pl(px(16.))
        .pr(px(12.))
        .child(
            // The title gives way first: the buttons are never cut.
            div()
                .flex_shrink(1.)
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(count_chip("0").debug_selector(|| "right-count".into()))
        .child(div().flex_1())
        .child(div().flex().flex_none().child(buttons))
}

fn outlined_button(label: &'static str, colour: gpui::Rgba) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .whitespace_nowrap()
        .items_center()
        .h(px(26.))
        .px(px(10.))
        .rounded(px(6.))
        .border_1()
        .border_color(colour)
        .text_color(colour)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

fn empty_note(text: &'static str) -> impl IntoElement {
    div()
        .px(px(16.))
        .py(px(6.))
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(text)
}

fn text_box(placeholder: &'static str, height: f32, size: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .h(px(height))
        .px(px(10.))
        .rounded(px(7.))
        .border_1()
        .border_color(theme::input_border())
        .bg(theme::input())
        .text_size(px(size))
        .text_color(theme::muted())
        .child(placeholder)
}

/// The staging form: counts, the two file lists, and the commit message form. Dimmed as a whole.
fn staging_form() -> impl IntoElement {
    dimmed(
        div()
            .debug_selector(|| "staging-form".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(44.))
                    .pl(px(16.))
                    .pr(px(12.))
                    .border_b_1()
                    .border_color(theme::border())
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme::muted())
                            .child("0 changes"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(2.))
                            .p(px(2.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(theme::border())
                            .bg(theme::left_panel())
                            .text_size(px(11.))
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(theme::chip())
                                    .child("Path"),
                            )
                            .child(div().px(px(8.)).py(px(3.)).rounded(px(5.)).child("Tree")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .border_b_1()
                    .border_color(theme::border())
                    .child(list_heading(
                        "Unstaged files",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .debug_selector(|| "discard-all".into())
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_size(px(12.))
                                    .text_color(theme::danger())
                                    .child("Discard all"),
                            )
                            .child(
                                outlined_button("Stage all", theme::accent())
                                    .debug_selector(|| "stage-all".into()),
                            ),
                    ))
                    .child(empty_note("No unstaged changes")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(list_heading(
                        "Staged files",
                        outlined_button("Unstage all", theme::border()),
                    ))
                    .child(empty_note("No staged changes")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(8.))
                    .px(px(16.))
                    .pt(px(12.))
                    .pb(px(16.))
                    .bg(theme::form())
                    .border_t_1()
                    .border_color(theme::border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Commit message"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12.))
                                    .child(
                                        div()
                                            .w(px(14.))
                                            .h(px(14.))
                                            .rounded(px(3.))
                                            .border_1()
                                            .border_color(theme::input_border()),
                                    )
                                    .child("Amend"),
                            ),
                    )
                    .child(text_box("Summary", 34., 13.))
                    .child(text_box("Description", 72., 12.5).items_start().pt(px(8.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(38.))
                            .rounded(px(8.))
                            .bg(theme::chip())
                            .text_color(theme::muted())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Commit"),
                    ),
            ),
    )
}

/// The right panel, `width` wide, with `content` inside: the commit details panel, which shows
/// [`idle_content`] itself while no commit is selected. The arrow at the right end of the header
/// collapses it (`on_close`); every header keeps [`HEADER_END`] clear for it.
pub fn right_panel(
    width: Pixels,
    content: impl IntoElement,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_close: OnClick = Box::new(on_close);
    div()
        .debug_selector(|| "right-panel".into())
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .min_h_0()
        .w(width)
        .bg(theme::right_panel())
        .border_l_1()
        .border_color(theme::border())
        .child(content)
        .child(
            div()
                .id("right-panel-close")
                .debug_selector(|| "right-panel-close".into())
                .absolute()
                .top(px((44. - CLOSE_BOX) / 2.))
                .right(px(CLOSE_RIGHT))
                .size(px(CLOSE_BOX))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .hover(|style| style.bg(theme::chip()))
                .tooltip(text_tip(SharedString::new_static(HIDE_DETAILS)))
                .on_click(on_close)
                .child(icon(Icon::ChevronRight, 14., 2., theme::muted())),
        )
}

/// The strip the right panel collapses to: [`STRIP_W`] wide, the whole of it a button that opens
/// the panel (`on_open`), with an arrow pointing left at the top and [`STRIP_LABEL`] written down
/// it, one letter under the other. GPUI paints text glyphs unrotated (its glyph sprites carry the
/// unit transformation, and its `svg` element, which can rotate, needs an asset source the
/// product does not have), so the letters are stacked.
pub fn strip(on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let on_open: OnClick = Box::new(on_open);
    let letters = STRIP_LABEL
        .char_indices()
        .enumerate()
        .map(|(n, (at, ch))| {
            div()
                .debug_selector(move || format!("right-panel-strip-letter-{n}"))
                .flex_none()
                .h(px(13.))
                .line_height(px(13.))
                .child(SharedString::new_static(&STRIP_LABEL[at..at + ch.len_utf8()]))
        });
    div()
        .id("right-panel-strip")
        .debug_selector(|| "right-panel-strip".into())
        .flex()
        .flex_col()
        .items_center()
        .flex_none()
        .min_h_0()
        .w(px(STRIP_W))
        .pt(px(12.))
        .gap(px(10.))
        .bg(theme::right_panel())
        .border_l_1()
        .border_color(theme::border())
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .tooltip(text_tip(SharedString::new_static(SHOW_DETAILS)))
        .on_click(on_open)
        .child(
            div()
                .debug_selector(|| "right-panel-strip-arrow".into())
                .flex_none()
                .child(icon(Icon::ChevronLeft, 14., 2., theme::muted())),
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

/// What the right panel shows with no commit selected, and while the work-tree row is selected:
/// the "select a commit" note and the staging form of the mockup, dimmed. (Staging comes in
/// iteration 3.)
pub fn idle_content() -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(44.))
                        .px(px(16.))
                        .border_b_1()
                        .border_color(theme::border())
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child("Commit details"),
                )
                .child(
                    div()
                        .px(px(16.))
                        .py(px(14.))
                        .text_size(px(12.5))
                        .text_color(theme::muted())
                        .child("Select a commit to see its details."),
                )
                .border_b_1()
                .border_color(theme::border()),
        )
        .child(staging_form())
}
