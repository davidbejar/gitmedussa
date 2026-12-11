//! The two sides of the diff of one history row: the file as it was at the commit's first parent
//! and as it is at the commit, found by walking the commit's trees.
//!
//! The diff view's worker needs the blob and the mode of each side ([`FileRequest`]). A row of the
//! history knows only the commit, its first parent, the status and the paths, so the blobs are
//! read from the trees: the commit's tree, then each folder of the path. This is exact for every
//! status, a copy included (the changed-file list of a commit does not detect copies and does not
//! list a file that did not change), and it needs no rename detection of its own: the row's old
//! path says where the file was.
//!
//! The reads are plain object reads (`cat-file`, a few tenths of a millisecond each), so one
//! reader is kept for the whole screen. The walk is pure over [`Objects`]; [`reader_objects`]
//! plugs the real reader in.

use gitmedussa_core::{
    ChangeStatus, Error, FileLogStatus, FileRequest, LineCounts, ObjectId, ObjectRead,
    ObjectReader, Result,
};

/// The mode of a folder entry in a tree.
const FOLDER_MODE: u32 = 0o040000;

/// One side of a diff: a blob and its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    /// The blob (or the commit, for a submodule).
    pub blob: ObjectId,
    /// The mode as Git writes it, for example `0o100644`.
    pub mode: u32,
}

/// The two sides of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sides {
    /// The side before the commit; `None` for an added file.
    pub old: Option<Side>,
    /// The side after the commit; `None` for a deleted file.
    pub new: Option<Side>,
}

/// Reads Git objects: commits, trees. `None` for an object the repository does not have.
pub trait Objects {
    /// The bytes of object `id`, as Git stores them.
    fn read(&mut self, id: ObjectId) -> Result<Option<Vec<u8>>>;
}

/// The tree a commit object names.
pub fn tree_of_commit(commit: &[u8]) -> Option<ObjectId> {
    let line = commit.strip_prefix(b"tree ")?;
    let end = line.iter().position(|&b| b == b'\n').unwrap_or(line.len());
    ObjectId::from_hex_bytes(&line[..end]).ok()
}

/// The entry called `name` in a tree object: its mode and its id. Whether it is a folder is in the
/// mode (`0o040000`).
pub fn find_in_tree(tree: &[u8], name: &[u8]) -> Option<Side> {
    let mut rest = tree;
    while !rest.is_empty() {
        let space = rest.iter().position(|&b| b == b' ')?;
        let nul = space + 1 + rest[space + 1..].iter().position(|&b| b == 0)?;
        let id_end = nul + 1 + 20;
        let id = rest.get(nul + 1..id_end)?;
        if &rest[space + 1..nul] == name {
            let mode = std::str::from_utf8(&rest[..space])
                .ok()
                .and_then(|text| u32::from_str_radix(text, 8).ok())?;
            let blob = ObjectId::from_bytes(id.try_into().ok()?);
            return Some(Side { blob, mode });
        }
        rest = &rest[id_end..];
    }
    None
}

/// The file at `path` in `commit`, or `None` when the commit has no such file (or it is a
/// folder).
pub fn resolve(objects: &mut dyn Objects, commit: ObjectId, path: &[u8]) -> Result<Option<Side>> {
    let Some(object) = objects.read(commit)? else {
        return Ok(None);
    };
    let Some(mut tree) = tree_of_commit(&object) else {
        return Ok(None);
    };
    let mut parts = path.split(|&b| b == b'/').peekable();
    while let Some(name) = parts.next() {
        let Some(bytes) = objects.read(tree)? else {
            return Ok(None);
        };
        let Some(entry) = find_in_tree(&bytes, name) else {
            return Ok(None);
        };
        let is_folder = entry.mode == FOLDER_MODE;
        if parts.peek().is_none() {
            return Ok((!is_folder).then_some(entry));
        }
        if !is_folder {
            return Ok(None);
        }
        tree = entry.blob;
    }
    Ok(None)
}

/// The sides of a row of status `status` at `commit` (with first parent `parent`, none for a root
/// commit) for the file at `path`, which came from `old_path` for a rename or a copy.
pub fn sides_of(
    objects: &mut dyn Objects,
    commit: ObjectId,
    parent: Option<ObjectId>,
    status: FileLogStatus,
    path: &[u8],
    old_path: Option<&[u8]>,
) -> Result<Sides> {
    let old = match (status, parent) {
        (FileLogStatus::Added, _) | (_, None) => None,
        (FileLogStatus::Renamed | FileLogStatus::Copied, Some(parent)) => {
            resolve(objects, parent, old_path.unwrap_or(path))?
        }
        (_, Some(parent)) => resolve(objects, parent, path)?,
    };
    let new = match status {
        FileLogStatus::Deleted => None,
        _ => resolve(objects, commit, path)?,
    };
    Ok(Sides { old, new })
}

/// The request the diff view's worker takes for a row: the sides found, no line counts yet, the
/// limits in force. A copy is asked as a modification of the file it came from.
pub fn request_for(
    commit: ObjectId,
    path: &[u8],
    status: FileLogStatus,
    sides: Sides,
    ignore_whitespace: bool,
) -> FileRequest {
    let status = match status {
        FileLogStatus::Added => ChangeStatus::Added,
        FileLogStatus::Deleted => ChangeStatus::Deleted,
        FileLogStatus::Renamed => ChangeStatus::Renamed,
        FileLogStatus::TypeChanged => ChangeStatus::TypeChanged,
        FileLogStatus::Modified | FileLogStatus::Copied => ChangeStatus::Modified,
    };
    FileRequest {
        commit,
        path: path.into(),
        status,
        old_blob: sides.old.map(|side| side.blob),
        new_blob: sides.new.map(|side| side.blob),
        old_mode: sides.old.map_or(0, |side| side.mode),
        new_mode: sides.new.map_or(0, |side| side.mode),
        counts: LineCounts::Pending,
        ignore_whitespace,
        force: false,
    }
}

/// The real objects: a `cat-file` reader. Objects larger than 64 MB are refused.
pub fn reader_objects(reader: &mut ObjectReader) -> impl Objects + '_ {
    struct Real<'a>(&'a mut ObjectReader);
    impl Objects for Real<'_> {
        fn read(&mut self, id: ObjectId) -> Result<Option<Vec<u8>>> {
            match self.0.read(id, 64 << 20)? {
                ObjectRead::Missing => Ok(None),
                ObjectRead::TooLarge(_) => Err(Error::malformed_output(
                    "git cat-file",
                    "an object is too large to read",
                )),
                ObjectRead::Found { data, .. } => Ok(Some(data)),
            }
        }
    }
    Real(reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn entry(mode: &str, name: &str, target: ObjectId) -> Vec<u8> {
        let mut out = format!("{mode} {name}\0").into_bytes();
        out.extend_from_slice(target.as_bytes());
        out
    }

    fn tree(entries: &[Vec<u8>]) -> Vec<u8> {
        entries.concat()
    }

    fn commit(tree: ObjectId) -> Vec<u8> {
        format!(
            "tree {}\nauthor A <a@b> 1 +0000\n\nmessage\n",
            tree.to_hex()
        )
        .into_bytes()
    }

    #[derive(Default)]
    struct Fake {
        objects: HashMap<ObjectId, Vec<u8>>,
        reads: usize,
    }

    impl Objects for Fake {
        fn read(&mut self, id: ObjectId) -> Result<Option<Vec<u8>>> {
            self.reads += 1;
            Ok(self.objects.get(&id).cloned())
        }
    }

    /// Two commits: `old` has src/a.rs (blob 11) and docs/x.md (blob 12); `new` has src/b.rs
    /// (blob 21, the rename of a.rs), src/a.rs gone, docs/x.md changed (blob 22) and a copy of
    /// it, docs/y.md (blob 22).
    fn repository() -> Fake {
        let mut f = Fake::default();
        let src_old = tree(&[entry("100644", "a.rs", id(11))]);
        let docs_old = tree(&[entry("100644", "x.md", id(12))]);
        let root_old = tree(&[
            entry("40000", "docs", id(31)),
            entry("40000", "src", id(32)),
        ]);
        let src_new = tree(&[entry("100755", "b.rs", id(21))]);
        let docs_new = tree(&[
            entry("100644", "x.md", id(22)),
            entry("100644", "y.md", id(22)),
        ]);
        let root_new = tree(&[
            entry("40000", "docs", id(41)),
            entry("40000", "src", id(42)),
        ]);
        f.objects.insert(id(31), docs_old);
        f.objects.insert(id(32), src_old);
        f.objects.insert(id(30), root_old);
        f.objects.insert(id(41), docs_new);
        f.objects.insert(id(42), src_new);
        f.objects.insert(id(40), root_new);
        f.objects.insert(id(1), commit(id(30)));
        f.objects.insert(id(2), commit(id(40)));
        f
    }

    #[test]
    fn the_tree_of_a_commit_is_on_its_first_line() {
        assert_eq!(tree_of_commit(&commit(id(7))), Some(id(7)));
        assert_eq!(tree_of_commit(b"parent abc\n"), None);
        assert_eq!(tree_of_commit(b"tree nothex\n"), None);
    }

    #[test]
    fn an_entry_of_a_tree_is_found_by_its_name_with_its_mode() {
        let t = tree(&[
            entry("100644", "a", id(1)),
            entry("100755", "ab", id(2)),
            entry("40000", "dir", id(3)),
            entry("160000", "sub", id(4)),
        ]);
        assert_eq!(
            find_in_tree(&t, b"ab"),
            Some(Side {
                blob: id(2),
                mode: 0o100755
            })
        );
        assert_eq!(
            find_in_tree(&t, b"dir"),
            Some(Side {
                blob: id(3),
                mode: 0o040000
            })
        );
        assert_eq!(
            find_in_tree(&t, b"sub"),
            Some(Side {
                blob: id(4),
                mode: 0o160000
            })
        );
        assert_eq!(find_in_tree(&t, b"b"), None);
        assert_eq!(
            find_in_tree(&t[..10], b"a"),
            None,
            "a cut tree is not read past its end"
        );
    }

    #[test]
    fn a_path_is_walked_folder_by_folder() {
        let mut f = repository();
        assert_eq!(
            resolve(&mut f, id(1), b"src/a.rs").unwrap(),
            Some(Side {
                blob: id(11),
                mode: 0o100644
            })
        );
        assert_eq!(resolve(&mut f, id(2), b"src/a.rs").unwrap(), None);
        assert_eq!(
            resolve(&mut f, id(2), b"src").unwrap(),
            None,
            "a folder is not a file"
        );
        assert_eq!(resolve(&mut f, id(2), b"nope/x").unwrap(), None);
        assert_eq!(
            resolve(&mut f, id(9), b"src/a.rs").unwrap(),
            None,
            "no such commit"
        );
    }

    #[test]
    fn a_modified_row_has_both_sides_under_its_path() {
        let mut f = repository();
        let sides = sides_of(
            &mut f,
            id(2),
            Some(id(1)),
            FileLogStatus::Modified,
            b"docs/x.md",
            None,
        )
        .unwrap();
        assert_eq!(sides.old.unwrap().blob, id(12));
        assert_eq!(sides.new.unwrap().blob, id(22));
    }

    #[test]
    fn an_added_row_has_no_old_side_and_a_deleted_row_no_new_side() {
        let mut f = repository();
        let added = sides_of(
            &mut f,
            id(2),
            Some(id(1)),
            FileLogStatus::Added,
            b"docs/y.md",
            None,
        )
        .unwrap();
        assert_eq!(added.old, None);
        assert_eq!(added.new.unwrap().blob, id(22));
        let deleted = sides_of(
            &mut f,
            id(2),
            Some(id(1)),
            FileLogStatus::Deleted,
            b"src/a.rs",
            None,
        )
        .unwrap();
        assert_eq!(deleted.old.unwrap().blob, id(11));
        assert_eq!(deleted.new, None);
    }

    #[test]
    fn a_renamed_row_reads_its_old_side_under_the_old_path() {
        let mut f = repository();
        let sides = sides_of(
            &mut f,
            id(2),
            Some(id(1)),
            FileLogStatus::Renamed,
            b"src/b.rs",
            Some(b"src/a.rs"),
        )
        .unwrap();
        assert_eq!(sides.old.unwrap().blob, id(11));
        let new = sides.new.unwrap();
        assert_eq!((new.blob, new.mode), (id(21), 0o100755));
    }

    #[test]
    fn a_copied_row_is_read_against_the_file_it_was_copied_from() {
        let mut f = repository();
        let sides = sides_of(
            &mut f,
            id(2),
            Some(id(1)),
            FileLogStatus::Copied,
            b"docs/y.md",
            Some(b"docs/x.md"),
        )
        .unwrap();
        assert_eq!(sides.old.unwrap().blob, id(12));
        assert_eq!(sides.new.unwrap().blob, id(22));
    }

    #[test]
    fn a_root_commit_has_no_old_side() {
        let mut f = repository();
        let sides = sides_of(&mut f, id(1), None, FileLogStatus::Added, b"src/a.rs", None).unwrap();
        assert_eq!(sides.old, None);
        assert_eq!(sides.new.unwrap().blob, id(11));
    }

    #[test]
    fn the_request_names_the_commit_the_path_and_both_sides() {
        let sides = Sides {
            old: Some(Side {
                blob: id(1),
                mode: 0o100644,
            }),
            new: Some(Side {
                blob: id(2),
                mode: 0o100755,
            }),
        };
        let request = request_for(id(9), b"a/b", FileLogStatus::Modified, sides, true);
        assert_eq!(request.commit, id(9));
        assert_eq!(request.path.as_ref(), b"a/b");
        assert_eq!(request.status, ChangeStatus::Modified);
        assert_eq!(
            (request.old_blob, request.old_mode),
            (Some(id(1)), 0o100644)
        );
        assert_eq!(
            (request.new_blob, request.new_mode),
            (Some(id(2)), 0o100755)
        );
        assert_eq!(request.counts, LineCounts::Pending);
        assert!(request.ignore_whitespace);
        assert!(!request.force);
    }

    #[test]
    fn the_request_status_follows_the_row_and_a_copy_is_asked_as_a_modification() {
        let none = Sides {
            old: None,
            new: None,
        };
        let status = |s| request_for(id(1), b"p", s, none, false).status;
        assert_eq!(status(FileLogStatus::Added), ChangeStatus::Added);
        assert_eq!(status(FileLogStatus::Deleted), ChangeStatus::Deleted);
        assert_eq!(status(FileLogStatus::Renamed), ChangeStatus::Renamed);
        assert_eq!(status(FileLogStatus::Copied), ChangeStatus::Modified);
        assert_eq!(
            status(FileLogStatus::TypeChanged),
            ChangeStatus::TypeChanged
        );
        let request = request_for(id(1), b"p", FileLogStatus::Added, none, false);
        assert_eq!((request.old_blob, request.old_mode), (None, 0));
        assert_eq!((request.new_blob, request.new_mode), (None, 0));
    }
}
