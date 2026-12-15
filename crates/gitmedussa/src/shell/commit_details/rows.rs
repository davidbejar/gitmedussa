//! The rows of the file list: which rows the Path and the Tree views have, and the strings of
//! one row, made only for the rows in view.

use super::choices::FileLayout;
use super::format::{self, Badge};
use super::model::Counts;
use gitmedussa_core::{folder_of, split_path, ChangeStatus, FileListing, TreeRow};
use gpui::SharedString;

/// What the end of a row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadgeText {
    /// Counts not known yet.
    Ellipsis,
    /// Lines added ("+3") and removed ("\u{2212}1").
    Lines {
        /// "+N".
        added: SharedString,
        /// "\u{2212}N".
        removed: SharedString,
    },
    /// A word: "binary" or "submodule".
    Word(&'static str),
    /// Nothing: the counts will not come.
    None,
}

/// A file row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRowText {
    /// The index in the changed-file list.
    pub index: usize,
    /// How the file changed.
    pub status: ChangeStatus,
    /// The directory with its trailing slash, muted; empty in the Tree view and for a file in
    /// the root.
    pub dir: SharedString,
    /// The file name.
    pub name: SharedString,
    /// The tooltip: the whole path, or "old to new" for a rename.
    pub title: SharedString,
    /// "symlink", "submodule", "mode" or "type".
    pub note: Option<&'static str>,
    /// The line counts.
    pub badge: BadgeText,
}

/// A row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowText {
    /// A directory of the Tree view, with its whole path.
    Folder(SharedString),
    /// A file.
    File(FileRowText),
}

/// How many rows the list has in `layout`.
pub fn row_count(layout: FileLayout, listing: &FileListing) -> usize {
    match layout {
        FileLayout::Path => listing.files().len(),
        FileLayout::Tree => listing.tree().len(),
    }
}

/// The strings of row `row`; `counts` says whether the line counts are known (an unknown count
/// is an ellipsis, a count that will not come is nothing).
pub fn row_text(
    layout: FileLayout,
    listing: &FileListing,
    row: usize,
    counts: Counts,
) -> Option<RowText> {
    let files = listing.files();
    let (index, in_tree) = match layout {
        FileLayout::Path => (row, false),
        FileLayout::Tree => match listing.tree().get(row)? {
            TreeRow::Folder { first_file } => {
                let path = files.get(first_file)?.path();
                return Some(RowText::Folder(
                    format::lossy(folder_of(path)).into_owned().into(),
                ));
            }
            TreeRow::File(index) => (index, true),
        },
    };
    let file = files.get(index)?;
    let (dir, name) = split_path(file.path());
    Some(RowText::File(FileRowText {
        index,
        status: file.status(),
        dir: if in_tree {
            SharedString::default()
        } else {
            format::lossy(dir).into_owned().into()
        },
        name: format::lossy(name).into_owned().into(),
        title: format::file_title(&file).into(),
        note: format::file_note(&file),
        badge: match format::badge(file.line_counts()) {
            Badge::Pending => match counts {
                Counts::Unavailable => BadgeText::None,
                _ => BadgeText::Ellipsis,
            },
            Badge::Lines { added, removed } => BadgeText::Lines {
                added: format!("+{added}").into(),
                removed: format!("\u{2212}{removed}").into(),
            },
            Badge::Binary => BadgeText::Word("binary"),
            Badge::Submodule => BadgeText::Word("submodule"),
        },
    }))
}

/// The file that row `row` shows; `None` for a directory row or a row past the end.
pub fn file_of_row(layout: FileLayout, listing: &FileListing, row: usize) -> Option<usize> {
    match layout {
        FileLayout::Path => (row < listing.files().len()).then_some(row),
        FileLayout::Tree => match listing.tree().get(row)? {
            TreeRow::File(index) => Some(index),
            TreeRow::Folder { .. } => None,
        },
    }
}

/// The row that shows file `index`.
pub fn row_of_file(layout: FileLayout, listing: &FileListing, index: usize) -> Option<usize> {
    if index >= listing.files().len() {
        return None;
    }
    match layout {
        FileLayout::Path => Some(index),
        FileLayout::Tree => {
            let tree = listing.tree();
            (0..tree.len()).find(|&row| tree.get(row) == Some(TreeRow::File(index)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::commit_details::model::Counts;
    use gitmedussa_core::changed_files_from_output;

    fn record(old: &str, new: &str, status: &str, path: &str) -> Vec<u8> {
        format!(
            ":{old} {new} {} {} {status}\0{path}\0",
            "1".repeat(40),
            "2".repeat(40)
        )
        .into_bytes()
    }

    /// Git's order: sorted by path.
    fn listing(with_counts: bool) -> FileListing {
        let mut raw = Vec::new();
        raw.extend(record("000000", "100644", "A", "README.md"));
        raw.extend(record("100644", "100644", "M", "src/a.rs"));
        raw.extend(record("100644", "000000", "D", "src/sync/old.rs"));
        raw.extend(record("100644", "100644", "M", "src/z.rs"));
        let numstat = with_counts
            .then_some(&b"1\t0\tREADME.md\x002\t3\tsrc/a.rs\x000\t7\tsrc/sync/old.rs\x00-\t-\tsrc/z.rs\x00"[..]);
        FileListing::new(changed_files_from_output(&raw, numstat).unwrap())
    }

    fn file(text: Option<RowText>) -> FileRowText {
        match text {
            Some(RowText::File(f)) => f,
            other => panic!("a file row, got {other:?}"),
        }
    }

    #[test]
    fn the_path_view_has_one_row_per_file_with_the_directory_muted() {
        let l = listing(true);
        assert_eq!(row_count(FileLayout::Path, &l), 4);
        let f = file(row_text(FileLayout::Path, &l, 1, Counts::Known));
        assert_eq!(
            (f.index, f.dir.as_ref(), f.name.as_ref()),
            (1, "src/", "a.rs")
        );
        assert_eq!(f.status, ChangeStatus::Modified);
        assert_eq!(f.title, "src/a.rs");
        let root = file(row_text(FileLayout::Path, &l, 0, Counts::Known));
        assert_eq!((root.dir.as_ref(), root.name.as_ref()), ("", "README.md"));
        assert!(row_text(FileLayout::Path, &l, 4, Counts::Known).is_none());
    }

    #[test]
    fn the_tree_view_has_a_row_for_each_directory_and_files_by_name() {
        let l = listing(true);
        // README.md, [src] a.rs z.rs, [src/sync] old.rs: sorted by directory, root first.
        let rows: Vec<_> = (0..row_count(FileLayout::Tree, &l))
            .map(|r| row_text(FileLayout::Tree, &l, r, Counts::Known).unwrap())
            .collect();
        let shown: Vec<String> = rows
            .iter()
            .map(|r| match r {
                RowText::Folder(p) => format!("dir {p}"),
                RowText::File(f) => format!("file {}{}", f.dir, f.name),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "file README.md",
                "dir src",
                "file a.rs",
                "file z.rs",
                "dir src/sync",
                "file old.rs"
            ]
        );
        let RowText::File(old) = &rows[5] else {
            panic!()
        };
        assert_eq!(old.index, 2, "the index into the list, not the row");
        assert_eq!(
            old.title, "src/sync/old.rs",
            "the tooltip has the whole path"
        );
    }

    #[test]
    fn a_file_is_found_in_its_row() {
        let l = listing(true);
        assert_eq!(row_of_file(FileLayout::Path, &l, 2), Some(2));
        assert_eq!(row_of_file(FileLayout::Tree, &l, 2), Some(5));
        assert_eq!(row_of_file(FileLayout::Tree, &l, 9), None);
    }

    #[test]
    fn badges_say_pending_lines_binary_or_nothing() {
        let l = listing(true);
        let f = file(row_text(FileLayout::Path, &l, 1, Counts::Known));
        assert_eq!(
            f.badge,
            BadgeText::Lines {
                added: "+2".into(),
                removed: "\u{2212}3".into()
            }
        );
        let binary = file(row_text(FileLayout::Path, &l, 3, Counts::Known));
        assert_eq!(binary.badge, BadgeText::Word("binary"));
        let pending = listing(false);
        let p = file(row_text(FileLayout::Path, &pending, 1, Counts::Pending));
        assert_eq!(p.badge, BadgeText::Ellipsis, "pending is not zero");
        let gone = file(row_text(FileLayout::Path, &pending, 1, Counts::Unavailable));
        assert_eq!(gone.badge, BadgeText::None);
    }

    #[test]
    fn renames_submodules_symlinks_and_mode_changes_are_marked() {
        let raw = [
            format!(
                ":100644 100644 {} {} R090\0old/name.rs\0new/name.rs\0",
                "1".repeat(40),
                "2".repeat(40)
            ),
            format!(
                ":160000 160000 {} {} M\0vendor/lib\0",
                "1".repeat(40),
                "2".repeat(40)
            ),
            format!(
                ":120000 120000 {} {} M\0link\0",
                "1".repeat(40),
                "2".repeat(40)
            ),
            format!(
                ":100644 100755 {} {} M\0run.sh\0",
                "1".repeat(40),
                "1".repeat(40)
            ),
        ]
        .concat()
        .into_bytes();
        let l = FileListing::new(changed_files_from_output(&raw, None).unwrap());
        let get = |i| file(row_text(FileLayout::Path, &l, i, Counts::Pending));
        let rename = get(0);
        assert_eq!(rename.title, "old/name.rs to new/name.rs");
        assert_eq!(
            (rename.dir.as_ref(), rename.name.as_ref()),
            ("new/", "name.rs")
        );
        assert_eq!(rename.status, ChangeStatus::Renamed);
        let sub = get(1);
        assert_eq!(sub.note, Some("submodule"));
        assert_eq!(
            sub.badge,
            BadgeText::Word("submodule"),
            "a submodule has no pending counts"
        );
        assert_eq!(get(2).note, Some("symlink"));
        assert_eq!(get(3).note, Some("mode"));
    }

    #[test]
    fn a_path_that_is_not_utf8_shows_with_replacement_characters() {
        let mut raw =
            format!(":000000 100644 {} {} A\0", "1".repeat(40), "2".repeat(40)).into_bytes();
        raw.extend(b"d\xffir/f\xfe.txt\0");
        let l = FileListing::new(changed_files_from_output(&raw, None).unwrap());
        let f = file(row_text(FileLayout::Path, &l, 0, Counts::Pending));
        assert_eq!(
            (f.dir.as_ref(), f.name.as_ref()),
            ("d\u{fffd}ir/", "f\u{fffd}.txt")
        );
    }

    #[test]
    fn an_empty_list_has_no_rows() {
        let l = FileListing::new(changed_files_from_output(b"", None).unwrap());
        assert_eq!(row_count(FileLayout::Path, &l), 0);
        assert_eq!(row_count(FileLayout::Tree, &l), 0);
    }
}
