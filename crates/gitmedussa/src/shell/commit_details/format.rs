//! The text of the commit details panel, as pure functions: no GPUI, no clock.

use gitmedussa_core::{ChangeStatus, ChangedFile, LineCounts};
use std::borrow::Cow;

/// The kind label above the short id: "Stash" for a stash entry, "Merge commit" for two or more
/// parents, otherwise "Commit".
pub fn kind_label(parent_count: usize, is_stash: bool) -> &'static str {
    if is_stash {
        "Stash"
    } else if parent_count >= 2 {
        "Merge commit"
    } else {
        "Commit"
    }
}

/// "Monday, Nov 30, 2026 at 09:12": the date as the mockup's Date row shows it, in the author's
/// own time zone (`utc_offset_minutes`, east positive), because that is the zone the commit
/// records and the standard library knows no local zone.
pub fn long_date(time: i64, utc_offset_minutes: i16) -> String {
    const WEEKDAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let local = time.saturating_add(i64::from(utc_offset_minutes) * 60);
    let days = local.div_euclid(86_400);
    let seconds = local.rem_euclid(86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{}, {} {}, {} at {:02}:{:02}",
        WEEKDAYS[days.rem_euclid(7) as usize],
        MONTHS[(month - 1) as usize],
        day,
        year,
        seconds / 3600,
        seconds % 3600 / 60
    )
}

/// A path's bytes as text; invalid UTF-8 shows as U+FFFD, never an error.
pub fn lossy(path: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(path)
}

/// What the end of a file row says about its line counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    /// Not known yet: drawn as an ellipsis, never as zero.
    Pending,
    /// Lines added and removed.
    Lines {
        /// Lines added.
        added: u32,
        /// Lines removed.
        removed: u32,
    },
    /// A binary file.
    Binary,
    /// A submodule entry.
    Submodule,
}

/// The badge of a file, from its line counts.
pub fn badge(counts: LineCounts) -> Badge {
    match counts {
        LineCounts::Pending => Badge::Pending,
        LineCounts::Text { added, removed } => Badge::Lines { added, removed },
        LineCounts::Binary => Badge::Binary,
        LineCounts::Submodule => Badge::Submodule,
    }
}

/// A short note for files that are not plain content changes: "symlink", "submodule", "mode"
/// (only the mode changed), "type" (the kind of entry changed). `None` for an ordinary file.
pub fn file_note(file: &ChangedFile<'_>) -> Option<&'static str> {
    if file.is_submodule() {
        Some("submodule")
    } else if file.status() == ChangeStatus::TypeChanged {
        Some("type")
    } else if file.is_symlink() {
        Some("symlink")
    } else if file.is_mode_only_change() {
        Some("mode")
    } else {
        None
    }
}

/// The tooltip of a file row: the path, and for a rename "old to new".
pub fn file_title(file: &ChangedFile<'_>) -> String {
    let path = lossy(file.path());
    match file.old_path() {
        Some(old) => format!("{} to {path}", lossy(old)),
        None => path.into_owned(),
    }
}

/// The label of a status for the glyph.
pub fn status_label(status: ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => "Added",
        ChangeStatus::Modified => "Modified",
        ChangeStatus::Deleted => "Deleted",
        ChangeStatus::Renamed => "Renamed",
        ChangeStatus::TypeChanged => "Type changed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::changed_files_from_output;

    #[test]
    fn the_kind_is_stash_merge_or_commit() {
        assert_eq!(kind_label(1, false), "Commit");
        assert_eq!(kind_label(0, false), "Commit");
        assert_eq!(kind_label(2, false), "Merge commit");
        assert_eq!(kind_label(5, false), "Merge commit");
        assert_eq!(
            kind_label(2, true),
            "Stash",
            "a stash is a merge in Git, but it says stash"
        );
        assert_eq!(kind_label(1, true), "Stash");
    }

    #[test]
    fn the_long_date_is_weekday_month_day_year_at_time() {
        // 2026-11-30 09:12 UTC was a Monday.
        assert_eq!(long_date(1_796_029_920, 0), "Monday, Nov 30, 2026 at 09:12");
    }

    #[test]
    fn the_long_date_is_in_the_authors_zone() {
        // 2023-11-14 22:13:20 UTC, a Tuesday.
        assert_eq!(
            long_date(1_700_000_000, 0),
            "Tuesday, Nov 14, 2023 at 22:13"
        );
        assert_eq!(
            long_date(1_700_000_000, 330),
            "Wednesday, Nov 15, 2023 at 03:43"
        );
        assert_eq!(
            long_date(1_700_000_000, -480),
            "Tuesday, Nov 14, 2023 at 14:13"
        );
    }

    #[test]
    fn the_long_date_pads_minutes_and_hours_and_handles_leap_days_and_the_epoch() {
        assert_eq!(long_date(0, 0), "Thursday, Jan 1, 1970 at 00:00");
        assert_eq!(
            long_date(951_782_400 + 3600 * 5 + 60 * 7, 0),
            "Tuesday, Feb 29, 2000 at 05:07"
        );
        assert_eq!(long_date(-86_400, 0), "Wednesday, Dec 31, 1969 at 00:00");
    }

    #[test]
    fn a_path_with_invalid_utf_8_shows_replacement_characters() {
        assert_eq!(lossy(b"dir/\xff.txt"), "dir/\u{fffd}.txt");
        assert_eq!(lossy(b"plain"), "plain");
    }

    #[test]
    fn a_badge_is_pending_until_the_counts_are_known() {
        assert_eq!(badge(LineCounts::Pending), Badge::Pending);
        assert_eq!(
            badge(LineCounts::Text {
                added: 0,
                removed: 0
            }),
            Badge::Lines {
                added: 0,
                removed: 0
            },
            "a real zero is shown as a zero, and differs from pending"
        );
        assert_eq!(
            badge(LineCounts::Text {
                added: 4,
                removed: 2
            }),
            Badge::Lines {
                added: 4,
                removed: 2
            }
        );
        assert_eq!(badge(LineCounts::Binary), Badge::Binary);
        assert_eq!(badge(LineCounts::Submodule), Badge::Submodule);
    }

    fn record(
        old: &str,
        new: &str,
        status: &str,
        old_id: char,
        new_id: char,
        paths: &[&str],
    ) -> Vec<u8> {
        let mut out = format!(
            ":{old} {new} {} {} {status}\0",
            old_id.to_string().repeat(40),
            new_id.to_string().repeat(40)
        )
        .into_bytes();
        for p in paths {
            out.extend_from_slice(p.as_bytes());
            out.push(0);
        }
        out
    }

    #[test]
    fn notes_and_titles_of_special_files() {
        let mut raw = Vec::new();
        raw.extend(record("100644", "100644", "M", '1', '2', &["plain.txt"]));
        raw.extend(record("100644", "100755", "M", '3', '3', &["run.sh"]));
        raw.extend(record("000000", "120000", "A", '0', '4', &["link"]));
        raw.extend(record("160000", "160000", "M", '5', '6', &["sub"]));
        raw.extend(record(
            "100644",
            "100644",
            "R087",
            '7',
            '8',
            &["old/name.txt", "new/name.txt"],
        ));
        raw.extend(record(
            "100644",
            "120000",
            "T",
            '9',
            'a',
            &["became-a-link"],
        ));
        let files = changed_files_from_output(&raw, None).unwrap();
        let get = |i| files.get(i).unwrap();
        assert_eq!(file_note(&get(0)), None);
        assert_eq!(file_note(&get(1)), Some("mode"));
        assert_eq!(file_note(&get(2)), Some("symlink"));
        assert_eq!(file_note(&get(3)), Some("submodule"));
        assert_eq!(file_note(&get(4)), None);
        assert_eq!(file_note(&get(5)), Some("type"));
        assert_eq!(file_title(&get(0)), "plain.txt");
        assert_eq!(file_title(&get(4)), "old/name.txt to new/name.txt");
    }

    #[test]
    fn every_status_has_a_label() {
        for (status, label) in [
            (ChangeStatus::Added, "Added"),
            (ChangeStatus::Modified, "Modified"),
            (ChangeStatus::Deleted, "Deleted"),
            (ChangeStatus::Renamed, "Renamed"),
            (ChangeStatus::TypeChanged, "Type changed"),
        ] {
            assert_eq!(status_label(status), label);
        }
    }
}
