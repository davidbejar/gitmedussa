//! The words of the File view and its blame gutter, as pure functions: no GPUI, no clock (the
//! caller passes "now").

use gitmedussa_core::blame::{BlameFile, BlameOptions, BlamedCommit};
use gitmedussa_core::ObjectId;

/// A panel of the File view that stands where the lines would be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// The name tests find the panel by.
    pub selector: &'static str,
    /// The headline.
    pub title: String,
    /// The sentences under it, one line each.
    pub lines: Vec<String>,
    /// Whether "Load anyway" is offered.
    pub load_anyway: bool,
}

/// How long ago `then` was, as the mockup's gutter writes it: "just now", "5m ago", "2h ago",
/// "3d ago", "4w ago", "6mo ago", "2y ago". A time after `now` reads as "just now".
pub fn ago(_now: i64, _then: i64) -> String {
    todo!()
}

/// The notice for a file that is not text within the limits; `None` for text. `on_disk` is true
/// for the file on disk (the "Uncommitted changes" row), false for a file at a commit.
pub fn notice_for(_file: &BlameFile, _on_disk: bool) -> Option<Notice> {
    todo!()
}

/// The notice for a commit that deleted the file.
pub fn deleted_notice() -> Notice {
    todo!()
}

/// The notice for an empty file.
pub fn empty_notice() -> Notice {
    todo!()
}

/// The notice for a symbolic link: its target is what the file holds.
pub fn link_notice(_target: &str) -> Notice {
    todo!()
}

/// What `git blame` is asked for, given the two switches as the user left them. `-C` includes
/// `-M` in Git, so with "copied" on the run asks for both and the "moved" switch changes nothing.
pub fn effective(_moved: bool, _copied: bool) -> BlameOptions {
    todo!()
}

/// What the tooltip of a gutter entry says: the first line of the message, the author and the
/// day, the short id, and, when the line comes from a file of another name, that name.
pub fn tip(_commit: &BlamedCommit<'_>, _origin: Option<&[u8]>) -> String {
    todo!()
}

/// The tooltip of a line that is not committed yet, and what its gutter entry says.
pub const NOT_COMMITTED: &str = "Not committed yet";

/// What a gutter entry shows for a commit, at the first line of its run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GutterText {
    /// The author's initials, for the 16 pixel avatar.
    pub initials: String,
    /// The avatar's colour, `0xRRGGBB`.
    pub avatar: u32,
    /// The author's name.
    pub author: String,
    /// "2h ago".
    pub ago: String,
    /// The first seven digits of the id.
    pub short: String,
}

/// The gutter entry of `commit`, as of `now`.
pub fn gutter_text(_commit: &BlamedCommit<'_>, _now: i64) -> GutterText {
    todo!()
}

/// The colour of the band at the edge of a commit's runs: a lane colour (`0xRRGGBB`) chosen by
/// the commit's id, so that a commit has the same colour in every file and on every open.
pub fn band_colour(_id: &ObjectId) -> u32 {
    todo!()
}

/// Which of the two backgrounds the lines of a commit's runs have, chosen by the commit's id.
/// The mockup alternates by the number of the run; the number of a run changes while results
/// arrive, so the choice is by commit, which does not.
pub fn odd_background(_id: &ObjectId) -> bool {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;

    fn since(seconds: i64) -> String {
        ago(NOW, NOW - seconds)
    }

    #[test]
    fn the_age_is_written_short_as_in_the_mockup() {
        assert_eq!(since(0), "just now");
        assert_eq!(since(59), "just now");
        assert_eq!(since(60), "1m ago");
        assert_eq!(since(59 * 60), "59m ago");
        assert_eq!(since(2 * 3600), "2h ago");
        assert_eq!(since(23 * 3600), "23h ago");
        assert_eq!(since(86_400), "1d ago");
        assert_eq!(since(6 * 86_400), "6d ago");
        assert_eq!(since(7 * 86_400), "1w ago");
        assert_eq!(since(29 * 86_400), "4w ago");
        assert_eq!(since(30 * 86_400), "1mo ago");
        assert_eq!(since(120 * 86_400), "4mo ago");
        assert_eq!(since(364 * 86_400), "11mo ago");
        assert_eq!(since(365 * 86_400), "1y ago");
        assert_eq!(since(3 * 365 * 86_400), "3y ago");
    }

    #[test]
    fn a_time_in_the_future_is_just_now() {
        assert_eq!(ago(NOW, NOW + 10_000), "just now");
    }

    #[test]
    fn copied_lines_include_moved_lines() {
        assert_eq!(
            effective(false, false),
            BlameOptions {
                moved: false,
                copied: false
            }
        );
        assert_eq!(
            effective(true, false),
            BlameOptions {
                moved: true,
                copied: false
            }
        );
        // `-C` includes `-M`: with copied on, the moved switch changes nothing.
        assert_eq!(effective(false, true), effective(true, true));
        assert_eq!(
            effective(false, true),
            BlameOptions {
                moved: true,
                copied: true
            }
        );
    }

    #[test]
    fn text_has_no_notice_and_every_other_state_has_one_with_its_own_panel() {
        let states = [
            BlameFile::Binary { size: 10 },
            BlameFile::TooLarge {
                size: 6_000_000,
                lines: None,
                forcible: true,
            },
            BlameFile::Absent,
            BlameFile::Directory,
            BlameFile::Submodule,
            BlameFile::Missing,
            BlameFile::NoWorkTree,
            BlameFile::UsesFilter,
            BlameFile::UsesEncoding,
            BlameFile::NotOnDisk,
            BlameFile::NotInHead,
        ];
        let mut selectors = Vec::new();
        for state in &states {
            for on_disk in [false, true] {
                let notice = notice_for(state, on_disk).expect("a notice");
                assert!(!notice.title.is_empty(), "{state:?}");
                assert!(!notice.title.contains("diff"), "{state:?}");
                assert!(!notice.title.contains("compare"), "{state:?}");
                for line in &notice.lines {
                    assert!(!line.contains("diff"), "{state:?}: {line}");
                    assert!(!line.contains("Old:") && !line.contains("New:"), "{line}");
                }
            }
            selectors.push(notice_for(state, false).unwrap().selector);
        }
        selectors.sort_unstable();
        selectors.dedup();
        assert_eq!(
            selectors.len(),
            states.len(),
            "each state has its own panel"
        );
        let text = BlameFile::Text(gitmedussa_core::blame::FileText {
            data: b"a\n".to_vec(),
            lines: 1,
            link: false,
        });
        assert_eq!(notice_for(&text, false), None);
    }

    #[test]
    fn a_large_file_says_its_size_and_the_limit_and_offers_load_anyway_when_it_can_help() {
        let forcible = notice_for(
            &BlameFile::TooLarge {
                size: 6_291_456,
                lines: Some(30_000),
                forcible: true,
            },
            false,
        )
        .unwrap();
        assert!(forcible.load_anyway);
        assert_eq!(forcible.title, "This file is too large to show unasked");
        let all = forcible.lines.join("\n");
        assert!(all.contains("6.0 MB (6,291,456 bytes)"), "{all}");
        assert!(all.contains("30,000 lines"), "{all}");
        assert!(all.contains("20,000 lines"), "the limit: {all}");
        let never = notice_for(
            &BlameFile::TooLarge {
                size: 2_000_000_000,
                lines: None,
                forcible: false,
            },
            false,
        )
        .unwrap();
        assert!(!never.load_anyway);
        assert_eq!(never.title, "This file is too large to show");
    }

    #[test]
    fn a_binary_file_is_refused_with_its_size() {
        let notice = notice_for(&BlameFile::Binary { size: 4_404_019 }, false).unwrap();
        assert_eq!(notice.title, "Binary file");
        assert!(!notice.load_anyway);
        let all = notice.lines.join("\n");
        assert!(
            all.contains("A binary file cannot be shown as lines."),
            "{all}"
        );
        assert!(all.contains("4.2 MB (4,404,019 bytes)"), "{all}");
    }

    #[test]
    fn the_file_on_disk_and_the_file_at_a_commit_say_where_it_is_missing() {
        let at = notice_for(&BlameFile::Absent, false).unwrap();
        assert!(at.lines.join(" ").contains("commit"), "{at:?}");
        let disk = notice_for(&BlameFile::NotInHead, true).unwrap();
        assert!(
            disk.lines.join(" ").contains("checked-out"),
            "the file on disk is not in the checked-out commit: {disk:?}"
        );
    }

    #[test]
    fn a_link_names_its_target_and_a_deleted_file_names_the_commit() {
        let link = link_notice("../shared/config.json");
        assert_eq!(link.title, "Symbolic link");
        assert!(link.lines.join("\n").contains("../shared/config.json"));
        assert_eq!(deleted_notice().title, "File deleted");
        assert_eq!(empty_notice().title, "Empty file");
    }

    fn commit() -> BlamedCommit<'static> {
        BlamedCommit {
            id: ObjectId::from_bytes([0xab; 20]),
            author: "Ada Lovelace",
            mail: "ada@example.org",
            time: 1_700_000_000,
            tz_minutes: 60,
            summary: "Queue writes while offline",
            boundary: false,
        }
    }

    #[test]
    fn the_tooltip_gives_the_message_the_author_the_day_and_the_short_id() {
        let text = tip(&commit(), None);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Queue writes while offline");
        assert!(lines[1].starts_with("Ada Lovelace, "), "{text}");
        assert!(lines[1].contains("2023"), "{text}");
        assert_eq!(lines[2], "abababa");
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn the_gutter_entry_has_the_initials_the_author_the_age_and_the_short_id() {
        let text = gutter_text(&commit(), 1_700_000_000 + 2 * 3600);
        assert_eq!(text.initials, "AL");
        assert_eq!(text.author, "Ada Lovelace");
        assert_eq!(text.ago, "2h ago");
        assert_eq!(text.short, "abababa");
        assert_eq!(
            text.avatar,
            crate::graph::text::avatar_color("Ada Lovelace")
        );
    }

    #[test]
    fn an_author_without_a_name_is_shown_by_the_start_of_the_mail() {
        let mut nameless = commit();
        nameless.author = "  ";
        let text = gutter_text(&nameless, 1_700_000_000);
        assert_eq!(text.author, "ada");
    }

    #[test]
    fn a_commit_keeps_its_colour_and_background_whatever_else_there_is() {
        let ids: Vec<ObjectId> = (0u8..=255).map(|n| ObjectId::from_bytes([n; 20])).collect();
        for id in &ids {
            assert_eq!(band_colour(id), band_colour(id));
            assert!(crate::theme::LANE_PALETTE.contains(&band_colour(id)));
            assert_eq!(odd_background(id), odd_background(id));
        }
        let colours: std::collections::HashSet<u32> = ids.iter().map(band_colour).collect();
        assert_eq!(
            colours.len(),
            crate::theme::LANE_PALETTE.len(),
            "every colour is used"
        );
        let odd = ids.iter().filter(|id| odd_background(id)).count();
        assert!((96..=160).contains(&odd), "about half are odd: {odd}");
    }

    #[test]
    fn the_tooltip_names_the_file_the_line_came_from_when_it_had_another_name() {
        let text = tip(&commit(), Some(b"src/old name.rs"));
        assert!(
            text.lines().last().unwrap().ends_with("src/old name.rs"),
            "{text}"
        );
        assert!(text.contains("From "), "{text}");
    }
}
