//! The strings of the panel, made when a commit is selected or its files arrive, never in
//! `render`.

use super::format;
use super::model::{Files, Part};
use crate::graph::text::{author_label, avatar_color, initials, relative_date};
use crate::graph::CommitSummary;
use gitmedussa_core::{CommitObject, MessageEncoding};
use gpui::SharedString;

/// The strings of the top of the panel, from what the store knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderText {
    /// "Commit", "Merge commit" or "Stash".
    pub kind: &'static str,
    /// The first seven digits of the id.
    pub short_id: SharedString,
    /// The whole id.
    pub full_id: SharedString,
    /// "2 hours ago", as of the moment the commit was selected.
    pub relative: SharedString,
    /// "Monday, Nov 30, 2026 at 09:12", in the author's time zone.
    pub long_date: SharedString,
    /// Up to two capital letters.
    pub initials: SharedString,
    /// The author's name, or the email's local part when the name is empty.
    pub author: SharedString,
    /// The avatar colour, `0xRRGGBB`.
    pub avatar: u32,
    /// "Parent" or "Parents".
    pub parent_label: &'static str,
    /// The first seven digits of each parent's id, in order.
    pub parent_ids: Vec<SharedString>,
}

impl HeaderText {
    /// The strings for `summary`, as they read at `now` (seconds since 1970).
    pub fn new(summary: &CommitSummary, now: i64) -> HeaderText {
        let identity = if summary.author_email.is_empty() {
            &summary.author_name
        } else {
            &summary.author_email
        };
        let author = author_label(&summary.author_name, &summary.author_email);
        HeaderText {
            kind: format::kind_label(summary.parents.len(), summary.is_stash),
            short_id: summary.id.short_hex(7).to_string().into(),
            full_id: summary.id.to_hex().to_string().into(),
            relative: relative_date(now, summary.author_time).into(),
            long_date: format::long_date(summary.author_time, summary.author_utc_offset_minutes)
                .into(),
            initials: initials(author).into(),
            author: author.to_string().into(),
            avatar: avatar_color(identity),
            parent_label: if summary.parents.len() > 1 {
                "Parents"
            } else {
                "Parent"
            },
            parent_ids: summary
                .parents
                .iter()
                .map(|parent| parent.id.short_hex(7).to_string().into())
                .collect(),
        }
    }
}

/// The strings that depend on what the worker has answered, made when an answer arrives so that
/// drawing a frame (every frame of a scroll of the file list) only clones them.
#[derive(Clone, Debug)]
pub struct Derived {
    /// The body of the message; `None` while it is not here and when there is none.
    pub body: Option<SharedString>,
    /// The note under the message, see [`message_note`].
    pub note: Option<SharedString>,
    /// The counts line.
    pub counts: CountsText,
    /// The heading of the file list.
    pub heading: SharedString,
}

impl Derived {
    /// The strings for what `shown` holds now.
    pub fn new(shown: &super::model::Shown) -> Derived {
        Derived {
            body: match &shown.commit {
                Part::Ready(object) if !object.body.is_empty() => Some(object.body.clone().into()),
                _ => None,
            },
            note: message_note(&shown.commit),
            counts: counts_text(&shown.files),
            heading: files_heading(&shown.files),
        }
    }
}

/// The counts line: "3 added", "1 modified", "0 deleted" and, only when there is one, "2 renamed".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountsText {
    /// "N added".
    pub added: SharedString,
    /// "N modified" (a change of kind counts as modified).
    pub modified: SharedString,
    /// "N deleted".
    pub deleted: SharedString,
    /// "N renamed"; `None` when no file was renamed, as in the mockup.
    pub renamed: Option<SharedString>,
}

/// The counts line for the files part. While the list is not here the numbers read as an
/// ellipsis, not as zeros.
pub fn counts_text(files: &Files) -> CountsText {
    let Files::Listed { listing, .. } = files else {
        let ellipsis = |what: &str| SharedString::from(format!("\u{2026} {what}"));
        return CountsText {
            added: ellipsis("added"),
            modified: ellipsis("modified"),
            deleted: ellipsis("deleted"),
            renamed: None,
        };
    };
    let summary = listing.files().summary();
    CountsText {
        added: format!("{} added", summary.added).into(),
        modified: format!("{} modified", summary.modified + summary.type_changed).into(),
        deleted: format!("{} deleted", summary.deleted).into(),
        renamed: (summary.renamed > 0).then(|| format!("{} renamed", summary.renamed).into()),
    }
}

/// How many files the file list heading names: "12 files", "1 file", "No files"; empty before
/// the list.
pub fn files_heading(files: &Files) -> SharedString {
    let Files::Listed { listing, .. } = files else {
        return SharedString::default();
    };
    match listing.files().len() {
        0 => "No files".into(),
        1 => "1 file".into(),
        n => format!("{n} files").into(),
    }
}

/// The small note under the message when it is not exactly what the commit holds: it could not
/// be read, it was cut, or some of it could not be decoded. `None` when the message is whole.
pub fn message_note(commit: &Part<Box<CommitObject>>) -> Option<SharedString> {
    match commit {
        Part::Loading => None,
        Part::Failed(_) => Some("The message could not be read.".into()),
        Part::Ready(object) => match &object.encoding {
            MessageEncoding::Other(name) if object.lossy => Some(
                format!(
                    "The message is in {name}, which is shown as UTF-8: some characters are wrong."
                )
                .into(),
            ),
            _ if object.truncated => {
                Some("The message is long: only the start is shown (cut).".into())
            }
            _ if object.lossy => {
                Some("Some characters of the message could not be decoded.".into())
            }
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::Counts;
    use super::*;
    use gitmedussa_core::{changed_files_from_output, FileListing, ObjectId};

    fn summary(parents: usize, is_stash: bool) -> CommitSummary {
        CommitSummary {
            row: 0,
            id: ObjectId::from_hex("0123456789abcdef0123456789abcdef01234567").unwrap(),
            parents: (0..parents)
                .map(|n| crate::graph::ParentLink {
                    id: ObjectId::from_bytes([n as u8; 20]),
                    row: None,
                    subject: None,
                })
                .collect(),
            author_name: "Maya Okafor".into(),
            author_email: "maya.okafor@example.org".into(),
            author_time: 1_700_000_000,
            author_utc_offset_minutes: 330,
            subject: "S".into(),
            is_stash,
            lane_color: 0,
            scanned_rows: 1,
        }
    }

    #[test]
    fn an_author_without_a_name_is_shown_by_the_email() {
        let mut s = summary(1, false);
        s.author_name = "".into();
        s.author_email = "pages-bot@example.invalid".into();
        let h = HeaderText::new(&s, 0);
        assert_eq!(h.author, "pages-bot");
        assert_eq!(h.initials, "PA");
        s.author_email = "".into();
        let h = HeaderText::new(&s, 0);
        assert_eq!(h.author, "");
        assert_eq!(h.initials, "?");
    }

    #[test]
    fn the_header_strings_of_a_commit() {
        let now = 1_700_000_000 + 2 * 3600 + 5;
        let h = HeaderText::new(&summary(1, false), now);
        assert_eq!(h.kind, "Commit");
        assert_eq!(h.short_id, "0123456");
        assert_eq!(h.full_id, "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(h.relative, "2 hours ago");
        assert_eq!(h.long_date, "Wednesday, Nov 15, 2023 at 03:43");
        assert_eq!(h.initials, "MO");
        assert_eq!(h.parent_label, "Parent");
        assert_eq!(
            h.avatar,
            crate::graph::text::avatar_color("maya.okafor@example.org")
        );
    }

    #[test]
    fn a_merge_and_a_stash_and_a_root_have_their_labels() {
        assert_eq!(HeaderText::new(&summary(2, false), 0).kind, "Merge commit");
        assert_eq!(
            HeaderText::new(&summary(2, false), 0).parent_label,
            "Parents"
        );
        assert_eq!(HeaderText::new(&summary(3, true), 0).kind, "Stash");
        assert_eq!(HeaderText::new(&summary(0, false), 0).kind, "Commit");
        assert_eq!(
            HeaderText::new(&summary(0, false), 0).parent_label,
            "Parent"
        );
    }

    fn record(old: &str, new: &str, status: &str, path: &str) -> Vec<u8> {
        format!(
            ":{old} {new} {} {} {status}\0{path}\0",
            "1".repeat(40),
            "2".repeat(40)
        )
        .into_bytes()
    }

    fn files(counts: Counts) -> Files {
        let mut raw = Vec::new();
        raw.extend(record("000000", "100644", "A", "a1"));
        raw.extend(record("000000", "100644", "A", "a2"));
        raw.extend(record("100644", "100644", "M", "m"));
        raw.extend(record("100644", "120000", "T", "t"));
        raw.extend(record("100644", "000000", "D", "d"));
        let listing = FileListing::new(changed_files_from_output(&raw, None).unwrap());
        Files::Listed { listing, counts }
    }

    #[test]
    fn the_counts_line_counts_each_status_and_hides_renames_when_there_are_none() {
        let c = counts_text(&files(Counts::Pending));
        assert_eq!(c.added, "2 added");
        assert_eq!(
            c.modified, "2 modified",
            "a change of kind is a modification"
        );
        assert_eq!(c.deleted, "1 deleted");
        assert_eq!(c.renamed, None);
    }

    #[test]
    fn renames_get_their_own_count() {
        let raw = format!(
            ":100644 100644 {} {} R090\0old\0new\0",
            "1".repeat(40),
            "2".repeat(40)
        )
        .into_bytes();
        let listing = FileListing::new(changed_files_from_output(&raw, None).unwrap());
        let c = counts_text(&Files::Listed {
            listing,
            counts: Counts::Pending,
        });
        assert_eq!(c.renamed.as_deref(), Some("1 renamed"));
    }

    #[test]
    fn before_the_list_arrives_the_numbers_are_ellipses_not_zeros() {
        for files in [Files::Loading, Files::Failed("x".into())] {
            let c = counts_text(&files);
            assert_eq!(c.added, "\u{2026} added");
            assert_eq!(c.modified, "\u{2026} modified");
            assert_eq!(c.deleted, "\u{2026} deleted");
            assert_eq!(c.renamed, None);
        }
    }

    #[test]
    fn the_files_heading_names_how_many() {
        assert_eq!(files_heading(&Files::Loading), "");
        assert_eq!(files_heading(&files(Counts::Pending)), "5 files");
        let one = changed_files_from_output(&record("000000", "100644", "A", "a"), None).unwrap();
        let listing = FileListing::new(one);
        assert_eq!(
            files_heading(&Files::Listed {
                listing,
                counts: Counts::Known
            }),
            "1 file"
        );
        let none = FileListing::new(changed_files_from_output(b"", None).unwrap());
        assert_eq!(
            files_heading(&Files::Listed {
                listing: none,
                counts: Counts::Known
            }),
            "No files"
        );
    }

    fn ready(object: CommitObject) -> Part<Box<CommitObject>> {
        Part::Ready(Box::new(object))
    }

    #[test]
    fn a_whole_message_has_no_note() {
        assert_eq!(message_note(&Part::Loading), None);
        assert_eq!(message_note(&ready(CommitObject::default())), None);
        let latin = CommitObject {
            encoding: gitmedussa_core::MessageEncoding::Latin1,
            ..CommitObject::default()
        };
        assert_eq!(
            message_note(&ready(latin)),
            None,
            "Latin-1 is decoded exactly"
        );
    }

    #[test]
    fn a_message_that_could_not_be_read_a_cut_one_and_a_lossy_one_say_so() {
        let failed = message_note(&Part::Failed("gone".into())).unwrap();
        assert!(failed.contains("could not be read"), "{failed}");
        let cut = message_note(&ready(CommitObject {
            truncated: true,
            ..CommitObject::default()
        }))
        .unwrap();
        assert!(cut.contains("cut"), "{cut}");
        let lossy = message_note(&ready(CommitObject {
            lossy: true,
            ..CommitObject::default()
        }))
        .unwrap();
        assert!(lossy.contains("decoded"), "{lossy}");
        let other = message_note(&ready(CommitObject {
            encoding: gitmedussa_core::MessageEncoding::Other("Shift_JIS".into()),
            lossy: true,
            ..CommitObject::default()
        }))
        .unwrap();
        assert!(other.contains("Shift_JIS"), "{other}");
    }

    #[test]
    fn the_short_ids_of_the_parents_are_made_with_the_header() {
        let h = HeaderText::new(&summary(2, false), 0);
        assert_eq!(h.parent_ids, ["0000000", "0101010"]);
    }

    #[test]
    fn the_derived_strings_follow_what_the_worker_answered() {
        use super::super::model::Shown;
        let mut shown = Shown::new(summary(1, false), 1);
        let loading = Derived::new(&shown);
        assert_eq!(loading.body, None);
        assert_eq!(loading.note, None);
        assert_eq!(loading.heading, "");
        assert_eq!(loading.counts.added, "\u{2026} added");
        shown.commit = Part::Ready(Box::new(CommitObject {
            body: "Body".into(),
            truncated: true,
            ..CommitObject::default()
        }));
        shown.files = files(Counts::Known);
        let ready = Derived::new(&shown);
        assert_eq!(ready.body.as_deref(), Some("Body"));
        assert!(ready.note.is_some());
        assert_eq!(ready.heading, "5 files");
        assert_eq!(ready.counts.added, "2 added");
        shown.commit = Part::Ready(Box::new(CommitObject::default()));
        assert_eq!(Derived::new(&shown).body, None, "an empty body is none");
    }
}
