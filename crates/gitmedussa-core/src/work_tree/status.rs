//! The status of the work tree: one `git status --porcelain=v2 -z` run, parsed as it arrives.

use crate::error::Result;
use crate::git::Repository;
use crate::oid::ObjectId;

use super::operation::Operation;

/// How one entry of a status list changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusChange {
    /// New in the index (staged), or added with `git add -N` (unstaged).
    Added,
    /// The content or the mode changed.
    Modified,
    /// Gone from the index (staged) or from the disk (unstaged).
    Deleted,
    /// Moved, with or without edits ([`StatusEntry::old_path`], [`StatusEntry::similarity`]).
    Renamed,
    /// Copied from another path (only when the config asks Git to find copies).
    Copied,
    /// The kind of entry changed: a file became a symlink or a submodule, or the other way round.
    TypeChanged,
    /// Not merged yet: see [`StatusEntry::conflict`].
    Conflicted,
}

/// Which sides of a merge touched a conflicted path, as `git status` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// `DD`: both deleted.
    BothDeleted,
    /// `AU`: added by us.
    AddedByUs,
    /// `UD`: deleted by them.
    DeletedByThem,
    /// `UA`: added by them.
    AddedByThem,
    /// `DU`: deleted by us.
    DeletedByUs,
    /// `AA`: both added.
    BothAdded,
    /// `UU`: both modified.
    BothModified,
}

/// The counts the work-in-progress row shows. Exact, whatever the lists are cut to on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusCounts {
    /// Entries in the staged list.
    pub staged: usize,
    /// Entries in the unstaged list, conflicted ones included.
    pub unstaged: usize,
    /// Entries in the untracked list; an untracked folder counts as one.
    pub untracked: usize,
    /// Conflicted entries (all of them are in the unstaged list too).
    pub conflicted: usize,
}

/// One entry, kept compact: its paths live in the status's shared buffer.
#[derive(Clone, Debug)]
struct Record {
    path: (u32, u32),
    old_path: Option<(u32, u32)>,
    change: StatusChange,
    conflict: Option<Conflict>,
    old_mode: u32,
    new_mode: u32,
    old_id: Option<ObjectId>,
    new_id: Option<ObjectId>,
    similarity: u8,
    submodule: bool,
}

/// The uncommitted state of a work tree. Made by [`read_status`].
///
/// - **Staged**: the index against `HEAD` (everything is "added" before the first commit).
/// - **Unstaged**: the files on disk against the index, conflicted paths included.
/// - **Untracked**: files Git does not track and does not ignore. A folder holding only
///   untracked files is one entry ([`UntrackedEntry::is_folder`]), as plain `git status`
///   shows it; [`untracked_files`](crate::untracked_files) lists its files. Ignored files never
///   appear.
///
/// A path changed in the index and again on disk is in both lists. Paths are bytes, relative to
/// the top of the work tree, `/`-separated, not necessarily UTF-8, in Git's order.
#[derive(Clone, Debug, Default)]
pub struct WorkTreeStatus {
    paths: Vec<u8>,
    staged: Vec<Record>,
    unstaged: Vec<Record>,
    untracked: Vec<((u32, u32), bool)>,
    operation: Option<Operation>,
    head: Option<ObjectId>,
    filtered_unknown: usize,
}

impl WorkTreeStatus {
    /// The staged entries.
    pub fn staged(&self) -> impl ExactSizeIterator<Item = StatusEntry<'_>> + '_ {
        self.staged.iter().map(|record| StatusEntry {
            paths: &self.paths,
            record,
        })
    }

    /// The unstaged entries, conflicted ones included.
    pub fn unstaged(&self) -> impl ExactSizeIterator<Item = StatusEntry<'_>> + '_ {
        self.unstaged.iter().map(|record| StatusEntry {
            paths: &self.paths,
            record,
        })
    }

    /// The untracked entries.
    pub fn untracked(&self) -> impl ExactSizeIterator<Item = UntrackedEntry<'_>> + '_ {
        self.untracked
            .iter()
            .map(|&((start, len), is_folder)| UntrackedEntry {
                path: slice(&self.paths, (start, len)),
                is_folder,
            })
    }

    /// The exact counts per list.
    pub fn counts(&self) -> StatusCounts {
        StatusCounts {
            staged: self.staged.len(),
            unstaged: self.unstaged.len(),
            untracked: self.untracked.len(),
            conflicted: self
                .unstaged
                .iter()
                .filter(|r| r.conflict.is_some())
                .count(),
        }
    }

    /// True when all three lists are empty: no work-in-progress row.
    pub fn is_clean(&self) -> bool {
        self.staged.is_empty() && self.unstaged.is_empty() && self.untracked.is_empty()
    }

    /// The merge, rebase, cherry-pick or revert in progress, if any.
    pub fn operation(&self) -> Option<Operation> {
        self.operation
    }

    /// The commit `HEAD` pointed at when the status was read; `None` before the first commit.
    pub fn head(&self) -> Option<ObjectId> {
        self.head
    }

    /// Files left out of the unstaged list because their filter would be needed to tell whether
    /// they changed: they use a filter, their size is what the index recorded, and only their
    /// times differ. See the module documentation of [`crate::work_tree`].
    pub fn filtered_unknown(&self) -> usize {
        self.filtered_unknown
    }

    /// The bytes of heap memory this value holds.
    pub fn retained_bytes(&self) -> usize {
        self.paths.capacity()
            + (self.staged.capacity() + self.unstaged.capacity()) * std::mem::size_of::<Record>()
            + self.untracked.capacity() * std::mem::size_of::<((u32, u32), bool)>()
    }
}

fn slice(paths: &[u8], (start, len): (u32, u32)) -> &[u8] {
    &paths[start as usize..(start + len) as usize]
}

/// One staged or unstaged entry, borrowed from its [`WorkTreeStatus`].
#[derive(Clone, Copy, Debug)]
pub struct StatusEntry<'a> {
    paths: &'a [u8],
    record: &'a Record,
}

impl<'a> StatusEntry<'a> {
    /// The path (for a rename, the new one).
    pub fn path(&self) -> &'a [u8] {
        slice(self.paths, self.record.path)
    }

    /// For a rename or copy, the path it came from.
    pub fn old_path(&self) -> Option<&'a [u8]> {
        self.record.old_path.map(|p| slice(self.paths, p))
    }

    /// How it changed.
    pub fn change(&self) -> StatusChange {
        self.record.change
    }

    /// For a conflicted path, which sides touched it.
    pub fn conflict(&self) -> Option<Conflict> {
        self.record.conflict
    }

    /// For a rename or copy, how similar the two files are, in percent.
    pub fn similarity(&self) -> Option<u8> {
        self.record.old_path.map(|_| self.record.similarity)
    }

    /// The mode on the old side (`HEAD` for a staged entry; the index, or for a conflict "ours",
    /// for an unstaged one); 0 when there is none.
    pub fn old_mode(&self) -> u32 {
        self.record.old_mode
    }

    /// The mode on the new side (the index for a staged entry, the file on disk for an unstaged
    /// one); 0 when there is none.
    pub fn new_mode(&self) -> u32 {
        self.record.new_mode
    }

    /// The blob on the old side; `None` when there is no old side. For a submodule, a commit of
    /// the submodule.
    pub fn old_blob(&self) -> Option<ObjectId> {
        self.record.old_id
    }

    /// The blob on the new side of a staged entry; always `None` for an unstaged one, whose new
    /// side is the file on disk.
    pub fn new_blob(&self) -> Option<ObjectId> {
        self.record.new_id
    }

    /// True for a submodule. Only a change of its commit is reported, never changes inside it.
    pub fn is_submodule(&self) -> bool {
        self.record.submodule
    }
}

/// One untracked entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UntrackedEntry<'a> {
    /// The path, without a trailing `/` for a folder.
    pub path: &'a [u8],
    /// A folder whose files are all untracked: one entry for all of them.
    pub is_folder: bool,
}

/// Reads the uncommitted state of `repo`'s work tree.
///
/// `None` when there is no work tree to read: a bare repository, a folder inside `.git` was
/// opened, or the work tree the config names (`core.worktree`) is not the opened folder or a
/// folder above it.
pub fn read_status(_repo: &Repository) -> Result<Option<WorkTreeStatus>> {
    Ok(None)
}

/// Parses `git status --porcelain=v2 -z --branch` output fed in pieces of any size.
#[derive(Debug, Default)]
pub(crate) struct StatusParser {
    status: WorkTreeStatus,
}

impl StatusParser {
    pub(crate) fn feed(&mut self, _chunk: &[u8]) -> Result<()> {
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<WorkTreeStatus> {
        Ok(self.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H1: &str = "1111111111111111111111111111111111111111";
    const H2: &str = "2222222222222222222222222222222222222222";
    const H3: &str = "3333333333333333333333333333333333333333";
    const Z: &str = "0000000000000000000000000000000000000000";

    fn output() -> Vec<u8> {
        let mut out = Vec::new();
        for record in [
            format!("# branch.oid {H1}"),
            "# branch.head main".to_string(),
            "# stash 3".to_string(),
            format!("1 A. N... 000000 100644 100644 {Z} {H2} added.txt"),
            format!("1 .M N... 100644 100644 100755 {H1} {H1} both ways.txt"),
            format!("1 MD N... 100644 100644 000000 {H1} {H2} staged-then-gone.txt"),
            format!("2 R. N... 100644 100644 100644 {H1} {H1} R87 new name.txt"),
            "old name.txt".to_string(),
            format!("1 .M SC.. 160000 160000 160000 {H1} {H1} sub"),
            format!("u UU N... 100644 100644 100644 100644 {H1} {H2} {H3} clash.txt"),
            format!("u DU N... 100644 000000 100644 100644 {H1} {Z} {H3} theirs-only.txt"),
            "? folder/".to_string(),
            "? loose.txt".to_string(),
            "! ignored.txt".to_string(),
        ] {
            out.extend_from_slice(record.as_bytes());
            out.push(0);
        }
        out
    }

    fn parse_in_pieces(out: &[u8], piece: usize) -> WorkTreeStatus {
        let mut parser = StatusParser::default();
        for chunk in out.chunks(piece) {
            parser.feed(chunk).unwrap();
        }
        parser.finish().unwrap()
    }

    fn id(text: &str) -> ObjectId {
        ObjectId::from_hex(text).unwrap()
    }

    fn paths<'a>(entries: impl Iterator<Item = StatusEntry<'a>>) -> Vec<String> {
        entries
            .map(|e| String::from_utf8_lossy(e.path()).into_owned())
            .collect()
    }

    #[test]
    fn every_record_kind_is_read_whatever_the_pieces() {
        let out = output();
        for piece in [1, 2, 7, 64, out.len()] {
            let s = parse_in_pieces(&out, piece);
            assert_eq!(s.head(), Some(id(H1)), "piece {piece}");
            assert_eq!(
                paths(s.staged()),
                ["added.txt", "staged-then-gone.txt", "new name.txt"],
                "piece {piece}"
            );
            assert_eq!(
                paths(s.unstaged()),
                [
                    "both ways.txt",
                    "staged-then-gone.txt",
                    "sub",
                    "clash.txt",
                    "theirs-only.txt"
                ],
                "piece {piece}"
            );
            let untracked: Vec<_> = s.untracked().map(|u| (u.path, u.is_folder)).collect();
            assert_eq!(
                untracked,
                [(&b"folder"[..], true), (&b"loose.txt"[..], false)]
            );
            assert_eq!(
                s.counts(),
                StatusCounts {
                    staged: 3,
                    unstaged: 5,
                    untracked: 2,
                    conflicted: 2
                }
            );
        }
    }

    #[test]
    fn sides_modes_and_ids_follow_the_list() {
        let s = parse_in_pieces(&output(), 5);
        let staged: Vec<_> = s.staged().collect();
        assert_eq!(staged[0].change(), StatusChange::Added);
        assert_eq!(
            (staged[0].old_blob(), staged[0].new_blob()),
            (None, Some(id(H2)))
        );
        assert_eq!((staged[0].old_mode(), staged[0].new_mode()), (0, 0o100644));
        assert_eq!(staged[1].change(), StatusChange::Modified);
        assert_eq!(
            (staged[1].old_blob(), staged[1].new_blob()),
            (Some(id(H1)), Some(id(H2)))
        );
        assert_eq!(staged[2].change(), StatusChange::Renamed);
        assert_eq!(staged[2].old_path(), Some(&b"old name.txt"[..]));
        assert_eq!(staged[2].similarity(), Some(87));

        let unstaged: Vec<_> = s.unstaged().collect();
        assert_eq!(unstaged[0].change(), StatusChange::Modified);
        assert_eq!(
            (unstaged[0].old_mode(), unstaged[0].new_mode()),
            (0o100644, 0o100755)
        );
        assert_eq!(
            (unstaged[0].old_blob(), unstaged[0].new_blob()),
            (Some(id(H1)), None)
        );
        assert_eq!(unstaged[1].change(), StatusChange::Deleted);
        assert_eq!(
            (unstaged[1].old_blob(), unstaged[1].new_mode()),
            (Some(id(H2)), 0)
        );
        assert!(unstaged[2].is_submodule());
        assert_eq!(unstaged[3].change(), StatusChange::Conflicted);
        assert_eq!(unstaged[3].conflict(), Some(Conflict::BothModified));
        assert_eq!(unstaged[3].old_blob(), Some(id(H2)), "ours is stage 2");
        assert_eq!(unstaged[4].conflict(), Some(Conflict::DeletedByUs));
        assert_eq!((unstaged[4].old_blob(), unstaged[4].old_mode()), (None, 0));
        assert_eq!(unstaged[4].new_mode(), 0o100644);
    }

    #[test]
    fn an_unborn_head_has_no_id() {
        let s = parse_in_pieces(b"# branch.oid (initial)\0# branch.head main\0", 3);
        assert_eq!(s.head(), None);
        assert!(s.is_clean());
    }

    #[test]
    fn malformed_records_are_errors() {
        for bad in [
            &b"1 .M N... 100644\0"[..],
            b"x what\0",
            b"1 .M N... 100644 100644 100644 nothex nothex a.txt\0",
            b"2 R. N... 100644 100644 100644 1111111111111111111111111111111111111111 \
              1111111111111111111111111111111111111111 R50 new.txt\0",
            b"u ZZ N... 100644 100644 100644 100644 1111111111111111111111111111111111111111 \
              1111111111111111111111111111111111111111 1111111111111111111111111111111111111111 \
              a.txt\0",
            b"? unterminated",
        ] {
            let mut parser = StatusParser::default();
            let result = parser.feed(bad).and_then(|_| parser.finish());
            assert!(result.is_err(), "{:?}", String::from_utf8_lossy(bad));
        }
    }
}
