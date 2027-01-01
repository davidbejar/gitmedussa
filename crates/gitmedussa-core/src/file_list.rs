//! The changed files of a commit as the details panel lists them, in two shapes.
//!
//! [`ChangedFiles`] holds the files in Git's order (by path). The panel shows them either as a
//! **path** list (one row per file: directory and name) or as a **tree** (a row for every
//! directory, then the files of that directory, as the mockup's staging list does). The path
//! list needs no index: row `n` is file `n`. The tree list needs one, because Git's order does
//! not keep the files of a directory together (`src/a.rs`, `src/sub/x.rs`, `src/z.rs`).
//! [`TreeIndex`] is that index, built once per list, off the UI thread, and read by row in
//! constant time while scrolling. [`FileListing`] pairs a list with its index.
//!
//! The tree is one level deep, as in the mockup: a directory row names the whole directory
//! (`src/sync`), its files follow with their own names, and nothing collapses. Directories
//! come in byte order, files with no directory first and without a row of their own; within a
//! directory the files keep Git's order.

use std::sync::Arc;

use crate::changes::ChangedFiles;

/// A row of the tree list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeRow {
    /// A directory row. `first_file` is the index of its first file: the directory is that
    /// file's path up to its last `/` (see [`folder_of`]).
    Folder {
        /// The index in the [`ChangedFiles`] list of the first file of this directory.
        first_file: usize,
    },
    /// A file row: the index in the [`ChangedFiles`] list.
    File(usize),
}

/// The flattened rows of the tree list: 4 bytes per row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeIndex {
    rows: Vec<u32>,
}

const FOLDER: u32 = 1 << 31;

impl TreeIndex {
    /// Builds the index for files with these `paths`, in list order.
    pub fn from_paths<'a>(paths: impl ExactSizeIterator<Item = &'a [u8]>) -> TreeIndex {
        let paths: Vec<&[u8]> = paths.collect();
        // A stable sort by directory gathers the files of a directory and keeps Git's order
        // inside it. The root (the empty directory) sorts first.
        let mut order: Vec<u32> = (0..paths.len() as u32).collect();
        order.sort_by_key(|&file| folder_of(paths[file as usize]));
        let mut rows = Vec::with_capacity(order.len() + order.len() / 4);
        let mut previous: Option<&[u8]> = None;
        for file in order {
            let folder = folder_of(paths[file as usize]);
            if !folder.is_empty() && previous != Some(folder) {
                rows.push(FOLDER | file);
            }
            previous = Some(folder);
            rows.push(file);
        }
        rows.shrink_to_fit();
        TreeIndex { rows }
    }

    /// The number of rows: the files plus one row for every directory that has files.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// True when there are no rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The row at `row`.
    pub fn get(&self, row: usize) -> Option<TreeRow> {
        let value = *self.rows.get(row)?;
        Some(if value & FOLDER != 0 {
            TreeRow::Folder {
                first_file: (value & !FOLDER) as usize,
            }
        } else {
            TreeRow::File(value as usize)
        })
    }

    /// The bytes of heap memory the index holds.
    pub fn heap_bytes(&self) -> usize {
        self.rows.capacity() * std::mem::size_of::<u32>()
    }
}

/// Splits a path into its directory, with the trailing `/` (empty for a file in the root), and
/// its name.
pub fn split_path(path: &[u8]) -> (&[u8], &[u8]) {
    match path.iter().rposition(|&b| b == b'/') {
        Some(slash) => path.split_at(slash + 1),
        None => (&[], path),
    }
}

/// The directory of a path without the trailing `/`; empty for a file in the root.
pub fn folder_of(path: &[u8]) -> &[u8] {
    let (dir, _) = split_path(path);
    dir.strip_suffix(b"/").unwrap_or(dir)
}

/// A changed-file list with the index of its tree view.
#[derive(Clone, Debug, Default)]
pub struct FileListing {
    files: ChangedFiles,
    tree: Arc<TreeIndex>,
}

impl FileListing {
    /// Pairs `files` with a tree index built from them.
    pub fn new(files: ChangedFiles) -> FileListing {
        let tree = TreeIndex::from_paths(files.iter().map(|f| f.path()));
        FileListing {
            files,
            tree: Arc::new(tree),
        }
    }

    /// The same listing with the final value of the run (line counts known) in place of the
    /// list of phase one. The index is kept: both have the same files in the same order.
    pub fn with_files(&self, files: ChangedFiles) -> FileListing {
        FileListing {
            files,
            tree: Arc::clone(&self.tree),
        }
    }

    /// The files, in Git's order.
    pub fn files(&self) -> &ChangedFiles {
        &self.files
    }

    /// The tree view's index.
    pub fn tree(&self) -> &TreeIndex {
        &self.tree
    }

    /// True when both listings share one tree index (a phase-one listing and its final value).
    pub fn shares_tree_with(&self, other: &FileListing) -> bool {
        Arc::ptr_eq(&self.tree, &other.tree)
    }

    /// The bytes of heap memory held: paths, records, counts and the index.
    pub fn heap_bytes(&self) -> usize {
        self.files.retained_bytes() + self.tree.heap_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(paths: &[&str]) -> TreeIndex {
        TreeIndex::from_paths(paths.iter().map(|p| p.as_bytes()))
    }

    /// The rows as text: `dir/` for a folder row, the path for a file row.
    fn shown(paths: &[&str]) -> Vec<String> {
        let tree = index(paths);
        (0..tree.len())
            .map(|row| match tree.get(row).unwrap() {
                TreeRow::Folder { first_file } => {
                    format!(
                        "[{}]",
                        String::from_utf8_lossy(folder_of(paths[first_file].as_bytes()))
                    )
                }
                TreeRow::File(i) => paths[i].to_string(),
            })
            .collect()
    }

    #[test]
    fn a_path_is_split_into_its_directory_and_name() {
        assert_eq!(split_path(b"a/b/c.txt"), (&b"a/b/"[..], &b"c.txt"[..]));
        assert_eq!(split_path(b"c.txt"), (&b""[..], &b"c.txt"[..]));
        assert_eq!(split_path(b"dir/c"), (&b"dir/"[..], &b"c"[..]));
        assert_eq!(split_path(b""), (&b""[..], &b""[..]));
        assert_eq!(folder_of(b"a/b/c.txt"), b"a/b");
        assert_eq!(folder_of(b"c.txt"), b"");
    }

    #[test]
    fn files_in_the_root_come_first_without_a_folder_row() {
        assert_eq!(
            shown(&["README.md", "src/a.rs", "src/b.rs"]),
            ["README.md", "[src]", "src/a.rs", "src/b.rs"]
        );
    }

    #[test]
    fn root_files_that_git_lists_after_a_directory_still_come_first() {
        // Git sorts `src/x` before `zlib.c`: the tree view still starts with the root files.
        assert_eq!(shown(&["src/x", "zlib.c"]), ["zlib.c", "[src]", "src/x"]);
    }

    #[test]
    fn the_files_of_a_directory_are_gathered_even_when_git_separates_them() {
        assert_eq!(
            shown(&["src/a.rs", "src/sub/x.rs", "src/z.rs"]),
            ["[src]", "src/a.rs", "src/z.rs", "[src/sub]", "src/sub/x.rs"]
        );
    }

    #[test]
    fn directories_come_in_byte_order_and_files_keep_their_order() {
        assert_eq!(
            shown(&["a-x/f", "a/b/g", "a/f", "b/f"]),
            [
                "[a]", "a/f", "[a-x]", "a-x/f", "[a/b]", "a/b/g", "[b]", "b/f"
            ]
        );
    }

    #[test]
    fn non_utf_8_paths_are_indexed_like_any_other() {
        let paths: [&[u8]; 3] = [b"d\xff/a", b"d\xff/b", b"z"];
        let tree = TreeIndex::from_paths(paths.iter().copied());
        assert_eq!(tree.len(), 4);
        assert_eq!(tree.get(0), Some(TreeRow::File(2)));
        assert_eq!(tree.get(1), Some(TreeRow::Folder { first_file: 0 }));
        assert_eq!(tree.get(3), Some(TreeRow::File(1)));
        assert_eq!(tree.get(4), None);
    }

    #[test]
    fn no_files_make_no_rows() {
        assert!(index(&[]).is_empty());
        assert_eq!(index(&[]).get(0), None);
    }

    #[test]
    fn the_index_has_one_row_per_file_and_per_directory_and_four_bytes_each() {
        let paths: Vec<String> = (0..2000).map(|i| format!("d{}/f{i}", i % 50)).collect();
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let tree = index(&refs);
        assert_eq!(tree.len(), 2000 + 50);
        assert!(tree.heap_bytes() >= tree.len() * 4);
        assert!(tree.heap_bytes() < tree.len() * 8);
        // Every file appears exactly once.
        let mut seen = vec![false; 2000];
        for row in 0..tree.len() {
            if let Some(TreeRow::File(i)) = tree.get(row) {
                assert!(!seen[i]);
                seen[i] = true;
            }
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn a_listing_keeps_its_index_when_the_final_files_replace_the_first() {
        let first = FileListing::default();
        let second = first.with_files(ChangedFiles::default());
        assert!(first.shares_tree_with(&second));
        assert!(!first.shares_tree_with(&FileListing::default()));
    }
}
