//! Drawing the commit details: what the mockup's right panel shows for a selected commit.
//!
//! `render` here only builds elements from the strings and state the panel already holds. The
//! top of the panel (header, author, message, the grid) is a block of its own that scrolls when
//! the message is long, above the counts line and the file list, which takes the rest of the
//! panel and draws only the rows in view. (The mockup scrolls everything as one column; one
//! column cannot hold 20,000 file rows without drawing them all.)

use super::glyph::status_glyph;
use super::model::{Part, Shown};
use super::text::{counts_text, files_heading, message_note, HeaderText};
use super::tooltip::text_tip;
use super::{CommitDetailsPanel, ParentSelected};
use crate::shell::copy_button::copy_button;
use crate::theme;
use gitmedussa_core::ChangeStatus;
use gpui::{
    div, px, relative, AnyElement, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The top block never takes more than this share of the window's height: the files below it keep
/// room.
const TOP_SHARE: f32 = 0.5;

/// The file list keeps at least this much height: a long message shrinks the top block, not the
/// list.
const FILES_MIN_HEIGHT: f32 = 150.;

/// The left padding of the panel's rows.
const PAD: f32 = 16.;

impl CommitDetailsPanel {
    /// The panel with a commit selected.
    pub(super) fn details_view(
        &mut self,
        shown: &Shown,
        header: &HeaderText,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top_max = f32::from(window.viewport_size().height) * TOP_SHARE;
        div()
            .debug_selector(|| "commit-details".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header_bar(header))
            .child(
                div()
                    .id("details-top")
                    .debug_selector(|| "details-top".into())
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .max_h(px(top_max))
                    .overflow_y_scroll()
                    .child(author_row(shown, header))
                    .child(message_card(shown))
                    .child(self.grid(shown, header, cx)),
            )
            .child(counts_bar(shown))
            .child(self.files_area(shown, cx))
            .into_any_element()
    }

    /// The mockup's grid of labelled values: id, parents, author, date.
    fn grid(&self, shown: &Shown, header: &HeaderText, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .px(px(PAD))
            .py(px(14.))
            .text_size(px(12.))
            .child(grid_row(
                "Commit",
                div()
                    .debug_selector(|| "details-sha".into())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::MONO)
                            .text_size(px(11.))
                            .child(header.full_id.clone()),
                    )
                    .child(copy_button("details-copy-sha", header.full_id.clone())),
            ));
        let parents = &shown.summary.parents;
        let mut links = div().flex().flex_wrap().gap(px(6.)).min_w_0();
        if parents.is_empty() {
            links = links.child(
                div()
                    .debug_selector(|| "details-parent-none".into())
                    .text_color(theme::muted())
                    .child("none"),
            );
        }
        for (i, parent) in parents.iter().enumerate() {
            let short: SharedString = parent.id.short_hex(7).to_string().into();
            links = links.child(match parent.row {
                Some(row) => {
                    let id = parent.id;
                    let mut link = div()
                        .id(("details-parent", i))
                        .debug_selector(move || format!("details-parent-{i}"))
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(theme::border())
                        .text_color(theme::link())
                        .font_family(theme::MONO)
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme::chip()))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ParentSelected { id, row });
                        }))
                        .child(short);
                    if let Some(subject) = parent.subject.clone() {
                        link = link.tooltip(text_tip(subject));
                    }
                    link.into_any_element()
                }
                None => div()
                    .debug_selector(move || format!("details-parent-text-{i}"))
                    .py(px(1.))
                    .text_color(theme::muted())
                    .font_family(theme::MONO)
                    .text_size(px(11.5))
                    .child(short)
                    .into_any_element(),
            });
        }
        grid = grid
            .child(grid_row(header.parent_label, links))
            .child(grid_row(
                "Author",
                div()
                    .debug_selector(|| "details-author".into())
                    .truncate()
                    .child(shown.summary.author_name.clone()),
            ))
            .child(grid_row(
                "Date",
                div()
                    .debug_selector(|| "details-date".into())
                    .child(header.long_date.clone()),
            ));
        if let Some(text) = &self.committer_text {
            grid = grid.child(grid_row(
                "Committer",
                div()
                    .debug_selector(|| "details-committer".into())
                    .child(text.clone()),
            ));
        }
        grid
    }

    /// The heading of the file list, the list, or what stands in its place. The next steps of
    /// the panel fill this in.
    fn files_area(&self, shown: &Shown, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "details-files-area".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(FILES_MIN_HEIGHT))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .h(px(36.))
                    .px(px(PAD))
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .child(files_heading(&shown.files)),
            )
    }
}

/// The 44 pixel bar at the top: the kind and the short id at the left, the date at the right.
fn header_bar(header: &HeaderText) -> impl IntoElement {
    div()
        .debug_selector(|| "details-header".into())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .flex_none()
        .h(px(44.))
        .px(px(PAD))
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .debug_selector(|| "details-kind".into())
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(header.kind),
                )
                .child(
                    div()
                        .debug_selector(|| "details-short-sha".into())
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .bg(theme::left_panel())
                        .border_1()
                        .border_color(theme::border())
                        .font_family(theme::MONO)
                        .text_size(px(12.))
                        .text_color(theme::text())
                        .child(header.short_id.clone()),
                ),
        )
        .child(
            div()
                .debug_selector(|| "details-relative-date".into())
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(header.relative.clone()),
        )
}

/// The avatar with the lane colour's ring, the name and the email.
fn author_row(shown: &Shown, header: &HeaderText) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .flex_none()
        .gap(px(12.))
        .px(px(PAD))
        .pt(px(16.))
        .pb(px(12.))
        .child(
            div()
                .debug_selector(|| "details-avatar".into())
                .relative()
                .flex_none()
                .size(px(44.))
                .child(
                    // The mockup's `box-shadow: 0 0 0 2px <panel>, 0 0 0 4px <lane>`: a ring two
                    // pixels outside the avatar, which takes no room in the layout.
                    div()
                        .debug_selector(|| "details-avatar-ring".into())
                        .absolute()
                        .top(px(-4.))
                        .left(px(-4.))
                        .size(px(52.))
                        .rounded_full()
                        .border_2()
                        .border_color(theme::lane_color(shown.summary.lane_color)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.))
                        .rounded_full()
                        .bg(gpui::rgb(header.avatar))
                        .text_color(gpui::white())
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .child(header.initials.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .debug_selector(|| "details-author-name".into())
                        .truncate()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(shown.summary.author_name.clone()),
                )
                .child(
                    div()
                        .debug_selector(|| "details-author-email".into())
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(shown.summary.author_email.clone()),
                ),
        )
}

/// The summary and, once the commit object is read, the body, in the mockup's card.
fn message_card(shown: &Shown) -> impl IntoElement {
    let body = match &shown.commit {
        Part::Ready(object) if !object.body.is_empty() => Some(object.body.clone()),
        _ => None,
    };
    let note = message_note(&shown.commit);
    div()
        .debug_selector(|| "details-message".into())
        .flex()
        .flex_col()
        .flex_none()
        .mx(px(PAD))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(8.))
        .bg(theme::left_panel())
        .border_1()
        .border_color(theme::border())
        .child(
            div()
                .debug_selector(|| "details-summary".into())
                .text_size(px(14.))
                .line_height(relative(1.45))
                .font_weight(FontWeight::SEMIBOLD)
                .child(shown.summary.subject.clone()),
        )
        .children(body.map(|body| {
            div()
                .debug_selector(|| "details-body".into())
                .mt(px(8.))
                .text_size(px(12.5))
                .line_height(relative(1.55))
                .text_color(theme::body())
                .child(SharedString::from(body))
        }))
        .children(note.map(|note| {
            div()
                .debug_selector(|| "details-message-note".into())
                .mt(px(8.))
                .text_size(px(11.5))
                .text_color(theme::muted())
                .child(note)
        }))
}

/// One labelled row of the grid: the label right-aligned in 64 pixels, then the value.
fn grid_row(label: &'static str, value: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .w(px(64.))
                .text_right()
                .text_color(theme::muted())
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(value))
}

/// The line "N added / N modified / N deleted / N renamed" between the top and the files.
fn counts_bar(shown: &Shown) -> impl IntoElement {
    let counts = counts_text(&shown.files);
    let item = |selector: &'static str, status: ChangeStatus, text: SharedString| {
        div()
            .debug_selector(move || selector.into())
            .flex()
            .items_center()
            .gap(px(6.))
            .child(status_glyph(status))
            .child(text)
    };
    div()
        .debug_selector(|| "details-counts".into())
        .flex()
        .items_center()
        .flex_none()
        .gap(px(14.))
        .px(px(PAD))
        .py(px(10.))
        .border_t_1()
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.))
        .child(item(
            "details-count-added",
            ChangeStatus::Added,
            counts.added,
        ))
        .child(item(
            "details-count-modified",
            ChangeStatus::Modified,
            counts.modified,
        ))
        .child(item(
            "details-count-deleted",
            ChangeStatus::Deleted,
            counts.deleted,
        ))
        .children(
            counts
                .renamed
                .map(|text| item("details-count-renamed", ChangeStatus::Renamed, text)),
        )
}
