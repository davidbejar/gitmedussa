//! The words of the diff view's state panels (binary, too large, submodule, unchanged, empty), as
//! pure functions of the document so that they can be tested without a window.

use super::format::{group_digits, size_with_bytes};
use super::model::{BinaryDiff, Side, SubmoduleDiff, TextDiff, TooLargeDiff, UnchangedReason};
use gitmedussa_core::diff::Exceeded;

/// The headline of a binary file's panel: `"Binary file added"`, `"Binary file deleted"`, or
/// `"Binary file changed"`.
pub fn binary_title(binary: &BinaryDiff) -> &'static str {
    match (&binary.old, &binary.new) {
        (None, Some(_)) => "Binary file added",
        (Some(_), None) => "Binary file deleted",
        _ => "Binary file changed",
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Old => "Old",
        Side::New => "New",
    }
}

/// What is known of one side of a binary file: `"Old: 4.2 MB (4,404,019 bytes)"`, or
/// `"Old: does not exist"`.
pub fn binary_side_line(binary: &BinaryDiff, side: Side) -> String {
    match binary.side(side) {
        Some(found) => format!("{}: {}", side_name(side), size_with_bytes(found.size)),
        None => format!("{}: does not exist", side_name(side)),
    }
}

/// The headline of the too-large panel.
pub const TOO_LARGE_TITLE: &str = "This file is too large to compare unasked";

/// The headline of the too-large panel for `large`: [`TOO_LARGE_TITLE`] when "Load anyway" can
/// help, another when nothing can.
pub fn too_large_title(large: &TooLargeDiff) -> &'static str {
    if large.forcible {
        TOO_LARGE_TITLE
    } else {
        "This file is too large to show"
    }
}

/// What the panel says when a file's contents are not in the repository.
pub const MISSING_LINE: &str =
    "The contents of this file are not in this repository (a shallow or partial clone).";

/// What the panel says when a working file uses a filter (Git LFS, for example): gitMedussa never
/// runs a program the repository names, so it cannot compare the file.
pub const USES_FILTER_LINE: &str = "This diff is not available because the file uses a filter.";

/// What the panel says when a working file asks Git to convert it from another encoding.
pub const USES_ENCODING_LINE: &str =
    "This diff is not available because the file uses a custom encoding.";

/// What the panel says when the repository has no working folder gitMedussa reads.
pub const NO_WORK_TREE_LINE: &str =
    "This diff is not available because the repository has no working folder gitMedussa can read.";

/// What the panel says when a working file is gone, or is not a regular file, any more.
pub const NOT_ON_DISK_LINE: &str =
    "This diff is not available because the file is no longer in the working folder.";

/// The sizes and the limit, in one sentence per fact.
pub fn too_large_lines(large: &TooLargeDiff) -> Vec<String> {
    let side = |side: Side, size: Option<u64>, lines: Option<u64>| {
        let name = side_name(side);
        match (size, lines) {
            (None, None) => format!("{name}: does not exist"),
            (Some(size), None) => format!("{name}: {}", size_with_bytes(size)),
            (None, Some(lines)) => format!("{name}: {} lines", group_digits(lines)),
            (Some(size), Some(lines)) => format!(
                "{name}: {}, {} lines",
                size_with_bytes(size),
                group_digits(lines)
            ),
        }
    };
    let mut lines = vec![
        side(Side::Old, large.old_size, large.old_lines),
        side(Side::New, large.new_size, large.new_lines),
    ];
    if !large.forcible {
        if let Some(total) = large.lines {
            lines.push(format!("Together they have {} lines.", group_digits(total)));
        }
        lines.push("That is beyond what gitMedussa can compare, even when asked.".to_string());
        return lines;
    }
    let limit = match large.exceeded {
        Exceeded::Bytes => size_with_bytes(large.limit.max_bytes),
        Exceeded::Lines => format!("{} lines", group_digits(large.limit.max_lines)),
    };
    lines.push(match large.lines {
        Some(total) => format!(
            "Together they have {} lines, past the limit of {limit} for both sides.",
            group_digits(total)
        ),
        None => format!("Together they pass the limit of {limit} for both sides."),
    });
    lines
}

/// The one-line statement for a submodule, as the mockup writes a change: `"Submodule a1b2c3d
/// \u{2192} 9f8e7d6"`.
pub fn submodule_line(submodule: &SubmoduleDiff) -> String {
    match (&submodule.old, &submodule.new) {
        (Some(old), Some(new)) => format!(
            "Submodule {} \u{2192} {}",
            old.short_hex(7).as_str(),
            new.short_hex(7).as_str()
        ),
        (None, Some(new)) => format!("Submodule added at {}", new.short_hex(7).as_str()),
        (Some(old), None) => format!("Submodule removed (was at {})", old.short_hex(7).as_str()),
        (None, None) => "Submodule".to_string(),
    }
}

/// The statement for a change that has no content to show.
pub fn unchanged_line(reason: &UnchangedReason) -> String {
    match reason {
        UnchangedReason::ModeChanged { old, new } => {
            format!("The file mode changed from {old} to {new}. The content is the same.")
        }
        UnchangedReason::Renamed => "The file was renamed. The content is the same.".to_string(),
        UnchangedReason::Same => "The content is the same on both sides.".to_string(),
        UnchangedReason::Whitespace { mode: None } => {
            "The only differences are in whitespace, which is ignored.".to_string()
        }
        UnchangedReason::Whitespace {
            mode: Some((old, new)),
        } => format!(
            "The only differences are in whitespace, which is ignored. The file mode also \
             changed from {old} to {new}."
        ),
    }
}

/// What to say when a text diff has no rows.
pub fn no_rows_line(text: &TextDiff) -> &'static str {
    if text.old().is_empty() && text.new_bytes().is_empty() {
        "The file is empty."
    } else if text.options().ignore_whitespace {
        "No differences when whitespace is ignored."
    } else {
        "No differences."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::model::{BinarySide, Md5State};
    use gitmedussa_core::diff::{Context, DiffOptions, FileDiff, SizeLimit};
    use gitmedussa_core::ObjectId;
    use std::sync::Arc;

    fn side(size: u64) -> Option<BinarySide> {
        Some(BinarySide {
            size,
            blob: None,
            md5: Md5State::NotComputed,
        })
    }

    #[test]
    fn a_binary_file_is_added_deleted_or_changed() {
        let added = BinaryDiff {
            old: None,
            new: side(5),
        };
        let deleted = BinaryDiff {
            old: side(5),
            new: None,
        };
        let changed = BinaryDiff {
            old: side(5),
            new: side(6),
        };
        assert_eq!(binary_title(&added), "Binary file added");
        assert_eq!(binary_title(&deleted), "Binary file deleted");
        assert_eq!(binary_title(&changed), "Binary file changed");
    }

    #[test]
    fn each_side_has_its_size_in_words_and_in_exact_bytes() {
        let binary = BinaryDiff {
            old: side(4_404_019),
            new: side(12),
        };
        assert_eq!(
            binary_side_line(&binary, Side::Old),
            "Old: 4.2 MB (4,404,019 bytes)"
        );
        assert_eq!(binary_side_line(&binary, Side::New), "New: 12 bytes");
        let added = BinaryDiff {
            old: None,
            new: side(12),
        };
        assert_eq!(binary_side_line(&added, Side::Old), "Old: does not exist");
    }

    #[test]
    fn the_too_large_panel_names_sizes_lines_and_the_limit() {
        let large = TooLargeDiff {
            old_size: Some(3 * 1024 * 1024),
            new_size: Some(4 * 1024 * 1024),
            old_lines: None,
            new_lines: Some(120_000),
            limit: SizeLimit::default(),
            exceeded: Exceeded::Bytes,
            lines: None,
            forcible: true,
        };
        let lines = too_large_lines(&large);
        assert_eq!(
            lines,
            [
                "Old: 3.0 MB (3,145,728 bytes)",
                "New: 4.0 MB (4,194,304 bytes), 120,000 lines",
                "Together they pass the limit of 5.0 MB (5,242,880 bytes) for both sides.",
            ]
        );
        let by_lines = TooLargeDiff {
            exceeded: Exceeded::Lines,
            ..large
        };
        assert_eq!(
            too_large_lines(&by_lines).last().unwrap(),
            "Together they pass the limit of 20,000 lines for both sides."
        );
    }

    #[test]
    fn a_missing_side_in_the_too_large_panel_is_said_so() {
        let large = TooLargeDiff {
            old_size: None,
            new_size: Some(6 * 1024 * 1024),
            old_lines: None,
            new_lines: None,
            limit: SizeLimit::default(),
            exceeded: Exceeded::Bytes,
            lines: None,
            forcible: true,
        };
        assert_eq!(too_large_lines(&large)[0], "Old: does not exist");
    }

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    #[test]
    fn a_submodule_change_is_one_arrow() {
        let line = submodule_line(&SubmoduleDiff {
            old: Some(id(0xa1)),
            new: Some(id(0x9f)),
        });
        assert_eq!(line, "Submodule a1a1a1a \u{2192} 9f9f9f9");
        assert_eq!(
            submodule_line(&SubmoduleDiff {
                old: None,
                new: Some(id(0x9f))
            }),
            "Submodule added at 9f9f9f9"
        );
        assert_eq!(
            submodule_line(&SubmoduleDiff {
                old: Some(id(0xa1)),
                new: None
            }),
            "Submodule removed (was at a1a1a1a)"
        );
    }

    #[test]
    fn unchanged_content_says_what_did_change() {
        assert_eq!(
            unchanged_line(&UnchangedReason::ModeChanged {
                old: "100644".into(),
                new: "100755".into(),
            }),
            "The file mode changed from 100644 to 100755. The content is the same."
        );
        assert_eq!(
            unchanged_line(&UnchangedReason::Renamed),
            "The file was renamed. The content is the same."
        );
    }

    fn large(lines: Option<u64>, exceeded: Exceeded, forcible: bool) -> TooLargeDiff {
        TooLargeDiff {
            old_size: Some(3 * 1024 * 1024),
            new_size: Some(4 * 1024 * 1024),
            old_lines: None,
            new_lines: None,
            limit: SizeLimit::default(),
            exceeded,
            lines,
            forcible,
        }
    }

    #[test]
    fn the_lines_of_both_sides_together_are_said_with_the_limit() {
        let lines = too_large_lines(&large(Some(31_204), Exceeded::Lines, true));
        assert_eq!(
            lines.last().unwrap(),
            "Together they have 31,204 lines, past the limit of 20,000 lines for both sides."
        );
        assert_eq!(lines[0], "Old: 3.0 MB (3,145,728 bytes)");
        assert_eq!(
            too_large_title(&large(Some(31_204), Exceeded::Lines, true)),
            TOO_LARGE_TITLE
        );
    }

    #[test]
    fn a_file_that_cannot_be_loaded_even_when_asked_says_so_and_not_the_limit() {
        let beyond = large(Some(612_000), Exceeded::Lines, false);
        assert_eq!(too_large_title(&beyond), "This file is too large to show");
        let lines = too_large_lines(&beyond);
        assert_eq!(
            lines,
            [
                "Old: 3.0 MB (3,145,728 bytes)",
                "New: 4.0 MB (4,194,304 bytes)",
                "Together they have 612,000 lines.",
                "That is beyond what gitMedussa can compare, even when asked.",
            ]
        );
        let by_bytes = large(None, Exceeded::Bytes, false);
        assert_eq!(
            too_large_lines(&by_bytes).last().unwrap(),
            "That is beyond what gitMedussa can compare, even when asked."
        );
        assert_eq!(too_large_lines(&by_bytes).len(), 3);
    }

    #[test]
    fn whitespace_only_changes_say_so_and_mention_a_mode_change() {
        let plain = UnchangedReason::Whitespace { mode: None };
        assert_eq!(
            unchanged_line(&plain),
            "The only differences are in whitespace, which is ignored."
        );
        let with_mode = UnchangedReason::Whitespace {
            mode: Some(("100644".into(), "100755".into())),
        };
        assert_eq!(
            unchanged_line(&with_mode),
            "The only differences are in whitespace, which is ignored. The file mode also \
             changed from 100644 to 100755."
        );
        assert!(plain.is_whitespace() && with_mode.is_whitespace());
        assert!(!UnchangedReason::Renamed.is_whitespace());
        assert!(!UnchangedReason::Same.is_whitespace());
    }

    #[test]
    fn the_same_content_with_nothing_else_changed_says_so() {
        assert_eq!(
            unchanged_line(&UnchangedReason::Same),
            "The content is the same on both sides."
        );
    }

    #[test]
    fn a_missing_file_is_said_quietly() {
        assert_eq!(
            MISSING_LINE,
            "The contents of this file are not in this repository (a shallow or partial clone)."
        );
    }

    fn text(old: &str, new: &str, ignore_whitespace: bool) -> TextDiff {
        let options = DiffOptions {
            context: Context::Lines(3),
            ignore_whitespace,
        };
        let diff = FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), options).unwrap();
        TextDiff::new(
            Arc::new(old.as_bytes().to_vec()),
            Arc::new(new.as_bytes().to_vec()),
            Arc::new(diff),
            options,
        )
    }

    #[test]
    fn a_text_diff_without_rows_says_why() {
        assert_eq!(no_rows_line(&text("", "", false)), "The file is empty.");
        assert_eq!(
            no_rows_line(&text("a b\n", "ab\n", true)),
            "No differences when whitespace is ignored."
        );
        assert_eq!(no_rows_line(&text("a\n", "a\n", false)), "No differences.");
        let _ = group_digits(1);
        let _ = size_with_bytes(1);
    }
}
