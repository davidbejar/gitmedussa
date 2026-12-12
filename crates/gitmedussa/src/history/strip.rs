//! The strip above the right side: the selected commit, with "Show in graph", and the line that
//! says when the commit renamed or copied the file (docs/design/mockup/History.dc.html).

use super::chunk::Row;
use super::text::{lossy, short_date};
use super::view::HistoryView;
use crate::shell::left_panel::icons::{icon, Icon};
use crate::theme;
use gitmedussa_core::{FileLogStatus, ObjectId};
use gpui::{div, prelude::*, px, ClickEvent, Context, FontWeight, SharedString};

/// What the strip says about the selected commit; built when the selection moves, not per frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strip {
    /// The commit.
    pub id: ObjectId,
    /// The first seven hexadecimal digits of the id.
    pub short: SharedString,
    /// The first line of the message.
    pub subject: SharedString,
    /// The author and the day.
    pub who: SharedString,
    /// What the commit did with the name of the file, when it renamed or copied it.
    pub banner: Option<Banner>,
}

/// "This commit renamed A to B".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    /// "renamed" or "copied".
    pub verb: &'static str,
    /// The name before.
    pub from: SharedString,
    /// The name at the commit.
    pub to: SharedString,
}

impl Strip {
    /// The strip of `row`.
    pub fn of(row: &Row<'_>) -> Strip {
        let author = lossy(row.author());
        let day = short_date(row.time(), row.utc_offset_minutes());
        let who = if author.trim().is_empty() {
            day
        } else {
            format!("{author} \u{b7} {day}")
        };
        let banner = match (row.status(), row.old_path()) {
            (FileLogStatus::Renamed | FileLogStatus::Copied, Some(old)) => Some(Banner {
                verb: if row.status() == FileLogStatus::Renamed {
                    "renamed"
                } else {
                    "copied"
                },
                from: lossy(old).into_owned().into(),
                to: lossy(row.path()).into_owned().into(),
            }),
            _ => None,
        };
        Strip {
            id: row.id(),
            short: row.id().short_hex(7).to_string().into(),
            subject: lossy(row.subject()).into_owned().into(),
            who: who.into(),
            banner,
        }
    }
}

/// The strip: the short id, the subject, who and when, and "Show in graph".
pub fn strip(strip: &Strip, cx: &mut Context<HistoryView>) -> gpui::Div {
    div()
        .debug_selector(|| "history-strip".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .min_h(px(38.))
        .px(px(14.))
        .py(px(4.))
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.5))
        .child(
            div()
                .flex_none()
                .px(px(7.))
                .py(px(2.))
                .rounded(px(5.))
                .bg(theme::left_panel())
                .border_1()
                .border_color(theme::border())
                .font_family(theme::MONO)
                .text_size(px(12.))
                .child(strip.short.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(strip.subject.clone()),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(280.))
                .truncate()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(strip.who.clone()),
        )
        .child(show_in_graph_button(cx))
}

/// The "Show in graph" button of both strips.
fn show_in_graph_button(cx: &mut Context<HistoryView>) -> impl IntoElement {
    div()
        .id("history-show-in-graph")
        .debug_selector(|| "history-show-in-graph".into())
        .flex()
        .flex_none()
        .items_center()
        .h(px(26.))
        .px(px(9.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme::input_border())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(theme::chip()))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.show_in_graph(window, cx)))
        .child("Show in graph")
}

/// The strip of the extra row: its title, what it shows, and "Show in graph" (for the graph's
/// uncommitted-changes row).
pub fn extra_strip(
    title: SharedString,
    detail: SharedString,
    cx: &mut Context<HistoryView>,
) -> gpui::Div {
    div()
        .debug_selector(|| "history-extra-strip".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .min_h(px(38.))
        .px(px(14.))
        .py(px(4.))
        .border_b_1()
        .border_color(theme::border())
        .text_size(px(12.5))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .flex_none()
                .truncate()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(detail),
        )
        .child(show_in_graph_button(cx))
}

/// The line under the strip for a commit that renamed or copied the file.
pub fn banner(banner: &Banner) -> gpui::Div {
    let path = |text: &SharedString| {
        div()
            .font_family(theme::MONO)
            .text_size(px(12.))
            .child(text.clone())
    };
    div()
        .debug_selector(|| "history-banner".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px(px(14.))
        .py(px(7.))
        .bg(theme::rename_banner())
        .border_b_1()
        .border_color(theme::border())
        .text_color(theme::rename_banner_text())
        .text_size(px(12.5))
        .child(
            div()
                .debug_selector(|| "history-banner-icon".into())
                .flex_none()
                .child(icon(Icon::Rename, 14., 2.4, theme::renamed())),
        )
        .child(format!("This commit {}", banner.verb))
        .child(path(&banner.from))
        .child("to")
        .child(path(&banner.to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::chunk::{Chunk, NewRow};

    fn strip_of(status: FileLogStatus, old: &[u8], author: &[u8]) -> Strip {
        let mut chunk = Chunk::default();
        chunk.push(&NewRow {
            id: ObjectId::from_bytes([0xab; 20]),
            parent: None,
            time: 1_700_000_000,
            utc_offset_minutes: 0,
            author,
            subject: b"Move the socket",
            status,
            path: b"src/sync/socket.ts",
            old_path: old,
        });
        Strip::of(&chunk.get(0).unwrap())
    }

    #[test]
    fn the_strip_has_the_short_id_the_subject_and_who_and_when() {
        let strip = strip_of(FileLogStatus::Modified, b"", b"Ada Lovelace");
        assert_eq!(strip.short.as_ref(), "abababa");
        assert_eq!(strip.subject.as_ref(), "Move the socket");
        assert_eq!(strip.who.as_ref(), "Ada Lovelace \u{b7} Nov 14, 2023");
        assert_eq!(strip.banner, None);
        assert_eq!(
            strip_of(FileLogStatus::Modified, b"", b"").who.as_ref(),
            "Nov 14, 2023"
        );
    }

    #[test]
    fn a_rename_or_a_copy_has_a_banner_naming_both_paths() {
        let renamed = strip_of(FileLogStatus::Renamed, b"src/net/socket.ts", b"Ada");
        let banner = renamed.banner.unwrap();
        assert_eq!(banner.verb, "renamed");
        assert_eq!(banner.from.as_ref(), "src/net/socket.ts");
        assert_eq!(banner.to.as_ref(), "src/sync/socket.ts");
        let copied = strip_of(FileLogStatus::Copied, b"src/net/socket.ts", b"Ada");
        assert_eq!(copied.banner.unwrap().verb, "copied");
    }
}
