//! A developer's way to see the diff view: synthetic documents, no repository needed for the
//! content. See the module docs of [`super::view`] for how to ask for one.

use super::model::{
    BinaryDiff, BinarySide, ChangeStatus, DiffBody, DiffDocument, DiffHeader, Md5State,
    SubmoduleDiff, TextDiff, TooLargeDiff, UnchangedReason,
};
use gitmedussa_core::diff::{Context, DiffOptions, Exceeded, SizeLimit};
use gitmedussa_core::ObjectId;

/// The environment variable that opens the diff view on a synthetic document.
pub const DEMO_VARIABLE: &str = "GITMEDUSSA_DIFF_DEMO";

/// The names of the documents.
pub const DEMOS: [&str; 8] = [
    "text",
    "huge",
    "binary",
    "large",
    "submodule",
    "unchanged",
    "loading",
    "error",
];

/// The name asked for by the value of the variable: empty or `1` mean `text`.
pub fn demo_name(value: &str) -> &str {
    match value.trim() {
        "" | "1" => "text",
        other => other,
    }
}

/// The synthetic document called `name`, if there is one.
pub fn demo_document(name: &str) -> Option<DiffDocument> {
    let path = |status| DiffHeader::new("src/sync/socket.ts", status).uncommitted();
    Some(match name {
        "text" => text_document(),
        "huge" => huge_document(),
        "binary" => DiffDocument::new(
            DiffHeader::new("assets/logo.png", ChangeStatus::Modified),
            DiffBody::Binary(BinaryDiff {
                old: Some(BinarySide {
                    size: 4_404_019,
                    blob: Some(ObjectId::from_bytes([0xab; 20])),
                    md5: Md5State::NotComputed,
                }),
                new: Some(BinarySide {
                    size: 4_411_302,
                    blob: Some(ObjectId::from_bytes([0xcd; 20])),
                    md5: Md5State::NotComputed,
                }),
            }),
        ),
        "large" => DiffDocument::new(
            DiffHeader::new("data/export.sql", ChangeStatus::Modified),
            DiffBody::TooLarge(TooLargeDiff {
                old_size: Some(31 * 1024 * 1024),
                new_size: Some(32 * 1024 * 1024),
                old_lines: None,
                new_lines: None,
                limit: SizeLimit::default(),
                exceeded: Exceeded::Bytes,
                lines: None,
                forcible: true,
            }),
        ),
        "submodule" => DiffDocument::new(
            DiffHeader::new("vendor/lumen", ChangeStatus::Modified),
            DiffBody::Submodule(SubmoduleDiff {
                old: Some(ObjectId::from_bytes([0xa1; 20])),
                new: Some(ObjectId::from_bytes([0x9f; 20])),
            }),
        ),
        "unchanged" => DiffDocument::new(
            DiffHeader::new("scripts/build.sh", ChangeStatus::Modified),
            DiffBody::Unchanged(UnchangedReason::ModeChanged {
                old: "100644".into(),
                new: "100755".into(),
            }),
        ),
        "loading" => DiffDocument::loading(path(ChangeStatus::Modified)),
        "error" => DiffDocument::new(
            path(ChangeStatus::Modified),
            DiffBody::Error("git cat-file: the object is not in the repository".into()),
        ),
        _ => return None,
    })
}

fn options() -> DiffOptions {
    DiffOptions {
        context: Context::Lines(3),
        ignore_whitespace: false,
    }
}

/// Two hunks, a very long line, tabs, a CRLF line and a missing final newline.
fn text_document() -> DiffDocument {
    let mut old = String::new();
    let mut new = String::new();
    for i in 1..=60 {
        let line =
            format!("export function step{i}(input: number): number {{ return input + {i}; }}\n");
        old.push_str(&line);
        match i {
            6 => {
                new.push_str("export function step6(input: number): number { return input * 6; }\n")
            }
            7 => {}
            40 => {
                new.push_str(&line);
                new.push_str("\tconst tabbed = 'indented with a tab';\r\n");
            }
            41 => {
                new.push_str(&line);
                new.push_str(&format!("// {}\n", "a very long comment ".repeat(40)));
            }
            _ => new.push_str(&line),
        }
    }
    old.push_str("export default step1");
    new.push_str("export default step60\n");
    DiffDocument::text(
        DiffHeader::new("src/sync/socket.ts", ChangeStatus::Modified),
        TextDiff::compute(Some(old.into_bytes()), Some(new.into_bytes()), options())
            .expect("the demo diff can be computed"),
    )
}

/// A hundred thousand lines in one diff, one of every fifty changed, shown whole.
fn huge_document() -> DiffDocument {
    let old: String = (1..=100_000)
        .map(|i| format!("line number {i}\n"))
        .collect();
    let new: String = (1..=100_000)
        .map(|i| {
            if i % 50 == 0 {
                format!("line number {i} changed\n")
            } else {
                format!("line number {i}\n")
            }
        })
        .collect();
    DiffDocument::text(
        DiffHeader::new("data/huge.txt", ChangeStatus::Modified),
        TextDiff::compute(
            Some(old.into_bytes()),
            Some(new.into_bytes()),
            DiffOptions {
                context: Context::WholeFile,
                ignore_whitespace: false,
            },
        )
        .expect("the demo diff can be computed"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::model::DiffBody;

    #[test]
    fn the_variable_value_names_a_document() {
        assert_eq!(demo_name(""), "text");
        assert_eq!(demo_name("1"), "text");
        assert_eq!(demo_name(" binary "), "binary");
    }

    #[test]
    fn every_name_has_a_document_of_its_kind() {
        let kind = |name: &str| match demo_document(name).unwrap_or_else(|| panic!("{name}")).body {
            DiffBody::Text(_) => "text",
            DiffBody::Loading => "loading",
            DiffBody::Binary(_) => "binary",
            DiffBody::TooLarge(_) => "large",
            DiffBody::Submodule(_) => "submodule",
            DiffBody::Unchanged(_) => "unchanged",
            DiffBody::Error(_) => "error",
            DiffBody::Missing => "missing",
            DiffBody::Unavailable(_) => "unavailable",
        };
        for name in DEMOS {
            let expected = if name == "huge" { "text" } else { name };
            assert_eq!(kind(name), expected, "{name}");
        }
        assert!(demo_document("nonsense").is_none());
    }

    #[test]
    fn the_text_document_has_hunks_a_missing_newline_and_a_long_line() {
        let document = demo_document("text").unwrap();
        let DiffBody::Text(text) = document.body else {
            panic!()
        };
        assert!(text.diff().hunks().len() >= 2);
        let mut scan = crate::diff::width::WidthScan::default();
        scan.advance(text.diff(), text.old(), text.new_bytes(), u32::MAX);
        assert!(scan.widest() > 300);
        assert!(document.header.stats.is_some());
    }

    #[test]
    fn the_huge_document_has_a_hundred_thousand_lines() {
        let DiffBody::Text(text) = demo_document("huge").unwrap().body else {
            panic!()
        };
        assert!(text.diff().unified_row_count() > 100_000);
    }
}
