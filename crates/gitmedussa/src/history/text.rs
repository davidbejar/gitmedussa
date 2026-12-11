//! The words of the list and of the strip, as pure functions.

use super::chunk::Row;
use gitmedussa_core::FileLogStatus;
use std::borrow::Cow;

/// "Nov 30, 2026": the author's day, in the author's own zone (the mockup's list shows the day
/// and the author).
pub fn short_date(time: i64, utc_offset_minutes: i16) -> String {
    // "Monday, Nov 30, 2026 at 09:12": the part between the weekday and the time.
    let long = crate::shell::commit_details::format::long_date(time, utc_offset_minutes);
    let day = long
        .split_once(", ")
        .map_or(long.as_str(), |(_, rest)| rest);
    day.split_once(" at ")
        .map_or(day, |(day, _)| day)
        .to_string()
}

/// The word for what the commit did to the file.
pub fn status_word(status: FileLogStatus) -> &'static str {
    match status {
        FileLogStatus::Added => "Added",
        FileLogStatus::Modified => "Modified",
        FileLogStatus::Deleted => "Deleted",
        FileLogStatus::Renamed => "Renamed",
        FileLogStatus::Copied => "Copied",
        FileLogStatus::TypeChanged => "Type changed",
    }
}

/// The path as text; bytes that are not UTF-8 are shown as the replacement character.
pub fn lossy(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// The second line of a row: the day and the author, then what the commit did when it is more
/// than a change (it renamed or copied the file, or the file has another name at this commit
/// than `current`, the name at the commit the screen started from).
pub fn row_meta(row: &Row<'_>, current: &[u8]) -> String {
    let mut meta = short_date(row.time(), row.utc_offset_minutes());
    let author = lossy(row.author());
    if !author.trim().is_empty() {
        meta.push_str(" \u{b7} ");
        meta.push_str(&author);
    }
    match (row.status(), row.old_path()) {
        (FileLogStatus::Renamed | FileLogStatus::Copied, Some(old)) => {
            meta.push_str(" \u{b7} ");
            meta.push_str(status_word(row.status()));
            meta.push_str(" from ");
            meta.push_str(&lossy(old));
        }
        (FileLogStatus::Modified, _) if row.path() == current => {}
        (FileLogStatus::Modified, _) => {
            meta.push_str(" \u{b7} as ");
            meta.push_str(&lossy(row.path()));
        }
        (status, _) => {
            meta.push_str(" \u{b7} ");
            meta.push_str(status_word(status));
        }
    }
    meta
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::chunk::{Chunk, NewRow};
    use gitmedussa_core::ObjectId;

    fn one(status: FileLogStatus, path: &[u8], old: &[u8], author: &[u8]) -> Chunk {
        let mut chunk = Chunk::default();
        chunk.push(&NewRow {
            id: ObjectId::from_bytes([1; 20]),
            parent: None,
            time: 1_700_000_000,
            utc_offset_minutes: 0,
            author,
            subject: b"s",
            status,
            path,
            old_path: old,
        });
        chunk
    }

    #[test]
    fn the_short_date_is_month_day_year_in_the_authors_zone() {
        // 2023-11-14 22:13:20 UTC.
        assert_eq!(short_date(1_700_000_000, 0), "Nov 14, 2023");
        assert_eq!(short_date(1_700_000_000, 120), "Nov 15, 2023");
        assert_eq!(short_date(0, 0), "Jan 1, 1970");
    }

    #[test]
    fn each_status_has_a_word() {
        assert_eq!(status_word(FileLogStatus::Added), "Added");
        assert_eq!(status_word(FileLogStatus::Modified), "Modified");
        assert_eq!(status_word(FileLogStatus::Deleted), "Deleted");
        assert_eq!(status_word(FileLogStatus::Renamed), "Renamed");
        assert_eq!(status_word(FileLogStatus::Copied), "Copied");
        assert_eq!(status_word(FileLogStatus::TypeChanged), "Type changed");
    }

    #[test]
    fn the_meta_line_is_the_day_and_the_author() {
        let chunk = one(FileLogStatus::Modified, b"a/b.rs", b"", b"Ada Lovelace");
        let row = chunk.get(0).unwrap();
        assert_eq!(
            row_meta(&row, b"a/b.rs"),
            "Nov 14, 2023 \u{b7} Ada Lovelace"
        );
    }

    #[test]
    fn a_row_that_renamed_or_copied_the_file_says_from_where() {
        let chunk = one(FileLogStatus::Renamed, b"a/b.rs", b"a/old.rs", b"Ada");
        assert_eq!(
            row_meta(&chunk.get(0).unwrap(), b"a/b.rs"),
            "Nov 14, 2023 \u{b7} Ada \u{b7} Renamed from a/old.rs"
        );
        let chunk = one(FileLogStatus::Copied, b"a/b.rs", b"a/src.rs", b"Ada");
        assert!(row_meta(&chunk.get(0).unwrap(), b"a/b.rs").ends_with("Copied from a/src.rs"));
    }

    #[test]
    fn a_row_where_the_file_had_another_name_says_which_and_other_changes_are_named() {
        let chunk = one(FileLogStatus::Modified, b"old/name.rs", b"", b"Ada");
        assert_eq!(
            row_meta(&chunk.get(0).unwrap(), b"a/b.rs"),
            "Nov 14, 2023 \u{b7} Ada \u{b7} as old/name.rs"
        );
        let chunk = one(FileLogStatus::Deleted, b"a/b.rs", b"", b"Ada");
        assert!(row_meta(&chunk.get(0).unwrap(), b"a/b.rs").ends_with("Deleted"));
        let chunk = one(FileLogStatus::Added, b"a/b.rs", b"", b"Ada");
        assert!(row_meta(&chunk.get(0).unwrap(), b"a/b.rs").ends_with("Added"));
    }

    #[test]
    fn an_author_with_no_name_shows_nothing_after_the_day() {
        let chunk = one(FileLogStatus::Modified, b"a", b"", b"");
        assert_eq!(row_meta(&chunk.get(0).unwrap(), b"a"), "Nov 14, 2023");
    }
}
