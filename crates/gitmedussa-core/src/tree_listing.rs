//! One folder of a commit's tree, listed on demand: its direct entries and nothing below them.
//!
//! "View all files" opens the whole tree of a commit or a stash folder by folder. [`list_folder`]
//! lists a folder by its tree id, which every [`TreeEntry`] of kind [`TreeEntryKind::Folder`]
//! holds; [`list_folder_at`] finds it from a commit and a path. Both read raw tree objects through
//! the caller's [`ObjectReader`], on its long-lived `git cat-file --batch`. No run of `git` is
//! started for a folder, and no name or path is ever given to `git`: names are only compared with
//! the names in the trees.
//!
//! # Cost
//!
//! - [`list_folder`] is **one** read. [`list_folder_at`] is one read for the commit, one for its
//!   root folder and one for each part of the path. Nothing beside or below is read.
//! - A [`FolderListing`] keeps the tree object as Git stores it and 12 bytes per entry that point
//!   into it: no allocation per entry. Reading it is linear, ordering it `n log n`.
//! - Of a commit only the first line is kept in memory. One of a mebibyte or more
//!   ([`DRAIN_LIMIT`](crate::DRAIN_LIMIT)) restarts the reader's process, once per call.
//! - A folder over [`MAX_TREE_READ`] is refused before any of it is read.
//!
//! # Order
//!
//! As the Tree shape of the changed-file list has it ([`TreeIndex`](crate::TreeIndex)): the files
//! of a folder come before the folders in it, and both are in byte order of their names, without
//! regard to language or case. Links and submodules count as files, as they do there. This is not
//! the order of the tree object, where a folder sorts as its name with a `/` and among the files.
//!
//! # Names
//!
//! Names come from the repository and are not to be trusted. They are bytes, not necessarily
//! UTF-8, and can hold anything but a NUL: a line feed, a leading `-`, and in a tree made by hand
//! also a `/`, or be `..` or `.git`. They are listed as they are, so that nothing in a commit is
//! hidden; **whoever makes a path on disk from one must check it first**.
//!
//! # Threads and cancelling
//!
//! Each call blocks until `git` has answered, so it belongs on the thread that owns the reader.
//! Cancelling is the reader's: with a ticket set ([`ObjectReader::set_ticket`]) a cancel stops the
//! read in flight and refuses those still to come, which covers the several reads of
//! [`list_folder_at`].
//!
//! # Limit: SHA-1 only
//!
//! An id is 20 bytes here as everywhere in the core (see [`oid`](crate::oid)). A repository of
//! the SHA-256 format is refused when it is opened, so none of its trees gets here.

use std::fmt;
use std::io::{self, Read};

use crate::error::Error;
use crate::git::{ObjectKind, ObjectRead, ObjectReader};
use crate::oid::{OBJECT_ID_HEX_LEN, OBJECT_ID_LEN, ObjectId};

/// The most bytes of one folder's listing that are read, as when blame looks a path up: about a
/// million entries with ordinary names.
pub const MAX_TREE_READ: u64 = 64 * 1024 * 1024;

/// What an entry of a folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEntryKind {
    /// A file.
    File,
    /// A file with the executable bit.
    Executable,
    /// A symbolic link: its blob is the path it points to.
    Symlink,
    /// A submodule: its id is a commit of *another* repository, never an object of this one.
    Submodule,
    /// A folder: its id is what [`list_folder`] takes.
    Folder,
}

/// Why a folder could not be listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeListingError {
    /// The request to `git` failed or was cancelled.
    Git(Error),
    /// The repository does not have this object (a partial or damaged clone, or a wrong id).
    Missing(ObjectId),
    /// The object is neither a commit nor a folder ([`list_folder`] takes folders only).
    WrongKind {
        /// The object asked for.
        id: ObjectId,
        /// What it is.
        kind: ObjectKind,
    },
    /// The path names nothing in the commit.
    NotFound,
    /// The path, or a part of it, is there and is not a folder: a file, a link (which is never
    /// followed) or a submodule.
    NotAFolder(TreeEntryKind),
    /// The listing of this folder is over [`MAX_TREE_READ`]; none of it was read.
    TooLarge {
        /// The object.
        id: ObjectId,
        /// Its size in bytes.
        size: u64,
    },
    /// The bytes of this object are not a folder listing, or not a commit.
    Malformed {
        /// The object.
        id: ObjectId,
        /// What is wrong with it.
        detail: &'static str,
    },
}

impl fmt::Display for TreeListingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreeListingError::Git(error) => error.fmt(f),
            TreeListingError::Missing(id) => {
                write!(f, "The repository has no object {}.", id.short_hex(7))
            }
            TreeListingError::WrongKind { id, kind } => {
                write!(f, "Object {} is a {kind}, not a folder.", id.short_hex(7))
            }
            TreeListingError::NotFound => f.write_str("The commit has no folder with this path."),
            TreeListingError::NotAFolder(kind) => {
                let kind = match kind {
                    TreeEntryKind::File | TreeEntryKind::Executable => "file",
                    TreeEntryKind::Symlink => "symbolic link",
                    TreeEntryKind::Submodule => "submodule",
                    TreeEntryKind::Folder => "folder",
                };
                write!(f, "This path is a {kind}, not a folder.")
            }
            TreeListingError::TooLarge { id, size } => write!(
                f,
                "Object {} is too large to list ({size} bytes).",
                id.short_hex(7)
            ),
            TreeListingError::Malformed { id, detail } => write!(
                f,
                "gitMedussa could not read object {}: {detail}.",
                id.short_hex(7)
            ),
        }
    }
}

impl std::error::Error for TreeListingError {}

impl From<Error> for TreeListingError {
    fn from(error: Error) -> TreeListingError {
        TreeListingError::Git(error)
    }
}

/// The direct entries of one folder: its files first, then its folders, each in byte order of
/// their names. See the [module documentation](self) for the rule and the storage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderListing {
    /// The tree object as Git stores it: the names and ids are read from it in place.
    data: Vec<u8>,
    /// Where each entry is in `data`, in the order of the listing.
    entries: Vec<Record>,
}

/// One entry, borrowed from its [`FolderListing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeEntry<'a> {
    /// The name, as Git stores it: bytes, not necessarily UTF-8, and not checked to be a safe
    /// name on disk (see the [module documentation](self)).
    pub name: &'a [u8],
    /// What it is.
    pub kind: TreeEntryKind,
    /// The blob, the tree of a folder, or the commit of a submodule.
    pub id: ObjectId,
}

/// Where an entry is in the bytes of its tree: the name, a NUL, then the id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Record {
    name_start: u32,
    name_len: u32,
    kind: TreeEntryKind,
}

impl Record {
    fn name(self, data: &[u8]) -> &[u8] {
        let start = self.name_start as usize;
        &data[start..start + self.name_len as usize]
    }

    fn id(self, data: &[u8]) -> ObjectId {
        let start = self.name_start as usize + self.name_len as usize + 1;
        let mut id = [0; OBJECT_ID_LEN];
        id.copy_from_slice(&data[start..start + OBJECT_ID_LEN]);
        ObjectId::from_bytes(id)
    }
}

/// Reads the entries of a tree object one after the other, in Git's order:
/// `<mode in octal> <name>\0<20 bytes of id>`, repeated. Ends after the first error.
struct Records<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Records<'a> {
    fn new(data: &'a [u8]) -> Records<'a> {
        Records { data, position: 0 }
    }

    fn read(&mut self) -> Result<Record, &'static str> {
        let rest = &self.data[self.position..];
        let space = rest
            .iter()
            .position(|&b| b == b' ')
            .ok_or("an entry has no mode")?;
        let kind = kind_of(&rest[..space]).ok_or("a mode is not a number")?;
        let name = &rest[space + 1..];
        let name_len = name
            .iter()
            .position(|&b| b == 0)
            .ok_or("a name has no end")?;
        if name_len == 0 {
            return Err("an entry has no name");
        }
        if name.len() - name_len - 1 < OBJECT_ID_LEN {
            return Err("an id is cut short");
        }
        let start = self.position + space + 1;
        self.position = start + name_len + 1 + OBJECT_ID_LEN;
        Ok(Record {
            name_start: u32::try_from(start).map_err(|_| "it is too large")?,
            name_len: u32::try_from(name_len).map_err(|_| "it is too large")?,
            kind,
        })
    }
}

impl Iterator for Records<'_> {
    type Item = Result<Record, &'static str>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.position >= self.data.len() {
            return None;
        }
        let record = self.read();
        if record.is_err() {
            self.position = self.data.len();
        }
        Some(record)
    }
}

/// The kind a mode stands for, as Git's `canon_mode` reads it: by the type bits, a file being
/// executable when its owner may run it, and every type that is no file, link or folder being a
/// submodule. `None` when it is not an octal number of 32 bits.
fn kind_of(mode: &[u8]) -> Option<TreeEntryKind> {
    if mode.is_empty() {
        return None;
    }
    let mut value: u32 = 0;
    for &digit in mode {
        if !(b'0'..=b'7').contains(&digit) {
            return None;
        }
        value = value.checked_mul(8)? | u32::from(digit - b'0');
    }
    Some(match value & 0o170000 {
        0o100000 if value & 0o100 != 0 => TreeEntryKind::Executable,
        0o100000 => TreeEntryKind::File,
        0o120000 => TreeEntryKind::Symlink,
        0o040000 => TreeEntryKind::Folder,
        _ => TreeEntryKind::Submodule,
    })
}

impl FolderListing {
    /// Reads the bytes of a tree object.
    fn parse(data: Vec<u8>) -> Result<FolderListing, &'static str> {
        let mut entries = Records::new(&data).collect::<Result<Vec<Record>, _>>()?;
        entries.shrink_to_fit();
        // The position breaks the tie of a name that is there twice, which only a broken tree has.
        entries.sort_unstable_by(|a, b| {
            let is_folder = |r: &Record| r.kind == TreeEntryKind::Folder;
            is_folder(a)
                .cmp(&is_folder(b))
                .then_with(|| a.name(&data).cmp(b.name(&data)))
                .then(a.name_start.cmp(&b.name_start))
        });
        Ok(FolderListing { data, entries })
    }

    fn entry(&self, record: Record) -> TreeEntry<'_> {
        TreeEntry {
            name: record.name(&self.data),
            kind: record.kind,
            id: record.id(&self.data),
        }
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the folder has no entries (the empty tree).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entry at `index`, in constant time.
    pub fn get(&self, index: usize) -> Option<TreeEntry<'_>> {
        Some(self.entry(*self.entries.get(index)?))
    }

    /// All entries, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = TreeEntry<'_>> + '_ {
        self.entries.iter().map(|&record| self.entry(record))
    }

    /// The bytes of heap memory held: the tree object and 12 bytes per entry.
    pub fn heap_bytes(&self) -> usize {
        self.data.capacity() + self.entries.capacity() * std::mem::size_of::<Record>()
    }
}

/// Lists the folder whose tree is `folder`, with one read. This is the call for a click on a
/// folder that is already listed: its entry holds the id.
pub fn list_folder(
    reader: &mut ObjectReader,
    folder: ObjectId,
) -> Result<FolderListing, TreeListingError> {
    let data = read_tree(reader, folder)?;
    parse(folder, data)
}

/// Lists the folder at `path` in `root`, a commit (a stash is one) or a tree. The path has its
/// parts between single `/`s, without one at either end; the empty path is the root folder.
/// Parts are compared byte for byte (`..` is a name like any other, and links are not followed).
pub fn list_folder_at(
    reader: &mut ObjectReader,
    root: ObjectId,
    path: &[u8],
) -> Result<FolderListing, TreeListingError> {
    let (mut folder, mut data) = read_root(reader, root, MAX_TREE_READ)?;
    if !path.is_empty() {
        for part in path.split(|&b| b == b'/') {
            let (kind, id) = find(&data, part)
                .map_err(|detail| TreeListingError::Malformed { id: folder, detail })?
                .ok_or(TreeListingError::NotFound)?;
            if kind != TreeEntryKind::Folder {
                return Err(TreeListingError::NotAFolder(kind));
            }
            folder = id;
            data = read_tree(reader, folder)?;
        }
    }
    parse(folder, data)
}

fn parse(id: ObjectId, data: Vec<u8>) -> Result<FolderListing, TreeListingError> {
    FolderListing::parse(data).map_err(|detail| TreeListingError::Malformed { id, detail })
}

/// The entry called `name`: the first one, as for Git.
fn find(data: &[u8], name: &[u8]) -> Result<Option<(TreeEntryKind, ObjectId)>, &'static str> {
    for record in Records::new(data) {
        let record = record?;
        if record.name(data) == name {
            return Ok(Some((record.kind, record.id(data))));
        }
    }
    Ok(None)
}

/// The bytes of a tree object.
fn read_tree(reader: &mut ObjectReader, id: ObjectId) -> Result<Vec<u8>, TreeListingError> {
    match read(reader, id, MAX_TREE_READ)? {
        (ObjectKind::Tree, data) => Ok(data),
        (kind, _) => Err(TreeListingError::WrongKind { id, kind }),
    }
}

/// The root folder of `root`, a commit or a tree: its tree and the bytes of it. Of a commit only
/// the first line is read, however long its message is.
fn read_root(
    reader: &mut ObjectReader,
    root: ObjectId,
    cap: u64,
) -> Result<(ObjectId, Vec<u8>), TreeListingError> {
    let Some(mut stream) = reader.open(root)? else {
        return Err(TreeListingError::Missing(root));
    };
    let (kind, size) = (stream.kind(), stream.size());
    let wanted = match kind {
        ObjectKind::Tree if size > cap => {
            return Err(TreeListingError::TooLarge { id: root, size });
        }
        ObjectKind::Tree => size,
        ObjectKind::Commit => size.min(TREE_LINE_LEN as u64),
        kind => return Err(TreeListingError::WrongKind { id: root, kind }),
    };
    let mut data = Vec::with_capacity(wanted as usize);
    (&mut stream)
        .take(wanted)
        .read_to_end(&mut data)
        .map_err(stream_error)?;
    drop(stream);
    if kind == ObjectKind::Tree {
        return Ok((root, data));
    }
    let tree = tree_of_commit(&data).ok_or(TreeListingError::Malformed {
        id: root,
        detail: "the commit names no folder",
    })?;
    match read(reader, tree, cap)? {
        (ObjectKind::Tree, data) => Ok((tree, data)),
        (kind, _) => Err(TreeListingError::WrongKind { id: tree, kind }),
    }
}

/// The engine's error inside an I/O error of an [`ObjectStream`](crate::ObjectStream).
fn stream_error(error: io::Error) -> Error {
    match error.get_ref().and_then(|e| e.downcast_ref::<Error>()) {
        Some(error) => error.clone(),
        None => Error::git_io("git cat-file --batch", &error),
    }
}

/// The length of the first line of a commit: `tree `, the id and a line feed.
const TREE_LINE_LEN: usize = 5 + OBJECT_ID_HEX_LEN + 1;

/// The tree a commit object names: its first line is always `tree <40 hex digits>`.
fn tree_of_commit(commit: &[u8]) -> Option<ObjectId> {
    let (id, rest) = commit
        .strip_prefix(b"tree ")?
        .split_at_checked(OBJECT_ID_HEX_LEN)?;
    if rest.first() != Some(&b'\n') {
        return None;
    }
    ObjectId::from_hex_bytes(id).ok()
}

fn read(
    reader: &mut ObjectReader,
    id: ObjectId,
    cap: u64,
) -> Result<(ObjectKind, Vec<u8>), TreeListingError> {
    match reader.read(id, cap)? {
        ObjectRead::Found { kind, data } => Ok((kind, data)),
        ObjectRead::TooLarge(info) => Err(TreeListingError::TooLarge {
            id,
            size: info.size,
        }),
        ObjectRead::Missing => Err(TreeListingError::Missing(id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, git, make_repo};

    /// One raw entry with an id of twenty `id` bytes.
    fn raw(mode: &str, name: &[u8], id: u8) -> Vec<u8> {
        let mut out = mode.as_bytes().to_vec();
        out.push(b' ');
        out.extend_from_slice(name);
        out.push(0);
        out.extend_from_slice(&[id; 20]);
        out
    }

    fn parse(entries: &[Vec<u8>]) -> FolderListing {
        FolderListing::parse(entries.concat()).expect("a valid listing")
    }

    fn names(listing: &FolderListing) -> Vec<&[u8]> {
        listing.iter().map(|e| e.name).collect()
    }

    #[test]
    fn no_bytes_are_an_empty_folder() {
        let listing = FolderListing::parse(Vec::new()).unwrap();
        assert!(listing.is_empty());
        assert_eq!(listing.len(), 0);
        assert_eq!(listing.get(0), None);
        assert_eq!(listing.iter().count(), 0);
    }

    #[test]
    fn every_mode_git_writes_has_its_kind() {
        for (mode, kind) in [
            ("100644", TreeEntryKind::File),
            ("100755", TreeEntryKind::Executable),
            ("120000", TreeEntryKind::Symlink),
            ("160000", TreeEntryKind::Submodule),
            ("40000", TreeEntryKind::Folder),
        ] {
            let listing = parse(&[raw(mode, b"x", 7)]);
            let expected = TreeEntry {
                name: b"x",
                kind,
                id: ObjectId::from_bytes([7; 20]),
            };
            assert_eq!(listing.get(0), Some(expected), "{mode}");
            assert_eq!(listing.iter().collect::<Vec<_>>(), [expected], "{mode}");
        }
    }

    #[test]
    fn modes_of_old_or_odd_trees_are_read_as_git_reads_them() {
        for (mode, kind) in [
            ("040000", TreeEntryKind::Folder),
            ("100664", TreeEntryKind::File),
            ("100600", TreeEntryKind::File),
            ("100700", TreeEntryKind::Executable),
            ("100611", TreeEntryKind::File),
            // Git's `canon_mode` takes every other type for a submodule.
            ("0", TreeEntryKind::Submodule),
            ("20000", TreeEntryKind::Submodule),
        ] {
            let listing = parse(&[raw(mode, b"x", 7)]);
            assert_eq!(listing.get(0).unwrap().kind, kind, "{mode}");
        }
    }

    #[test]
    fn the_bytes_of_an_id_are_never_taken_for_a_separator() {
        // Ids made of NULs, spaces, line feeds and digits, between ordinary entries.
        let listing = parse(&[
            raw("100644", b"a", 0),
            raw("100644", b"b", b' '),
            raw("100644", b"c", b'\n'),
            raw("100644", b"d", b'1'),
            raw("100644", b"e", 0xff),
        ]);
        let got: Vec<_> = listing
            .iter()
            .map(|e| (e.name, e.id.as_bytes()[19]))
            .collect();
        let expected: [(&[u8], u8); 5] = [
            (b"a", 0),
            (b"b", b' '),
            (b"c", b'\n'),
            (b"d", b'1'),
            (b"e", 0xff),
        ];
        assert_eq!(got, expected);
    }

    #[test]
    fn names_are_kept_byte_for_byte() {
        let odd: [&[u8]; 7] = [
            b" leading and trailing ",
            b"--output=x",
            b"-rf",
            b"back\\slash",
            b"line\nfeed",
            b"tab\there",
            b"\xff\xfe not utf-8",
        ];
        let listing = parse(&odd.map(|name| raw("100644", name, 1)));
        assert_eq!(names(&listing), odd);
    }

    #[test]
    fn names_git_itself_would_refuse_are_listed_as_they_are() {
        let odd: [&[u8]; 4] = [b".", b"..", b".git", b"a/b"];
        let listing = parse(&odd.map(|name| raw("100644", name, 1)));
        assert_eq!(names(&listing), odd);
    }

    #[test]
    fn files_come_first_then_folders_each_in_byte_order() {
        // Git's own order: a folder sorts as its name with a `/`, so `a-b` is before `a`.
        let listing = parse(&[
            raw("100644", b"Z", 1),
            raw("40000", b"a-b", 1),
            raw("100644", b"a.txt", 1),
            raw("40000", b"a", 1),
            raw("160000", b"module", 1),
            raw("120000", b"z-link", 1),
        ]);
        let expected: [&[u8]; 6] = [b"Z", b"a.txt", b"module", b"z-link", b"a", b"a-b"];
        assert_eq!(names(&listing), expected);
    }

    #[test]
    fn a_tree_out_of_order_or_with_a_name_twice_is_sorted_and_loses_nothing() {
        let listing = parse(&[
            raw("100644", b"b", 1),
            raw("40000", b"a", 2),
            raw("100644", b"b", 3),
            raw("100644", b"a", 4),
        ]);
        let got: Vec<_> = listing
            .iter()
            .map(|e| (e.name, e.id.as_bytes()[0]))
            .collect();
        let expected: [(&[u8], u8); 4] = [(b"a", 4), (b"b", 1), (b"b", 3), (b"a", 2)];
        assert_eq!(got, expected);
    }

    #[test]
    fn bytes_that_are_no_listing_are_an_error_wherever_they_stop() {
        let whole = [raw("100644", b"a", 1), raw("40000", b"b", 2)].concat();
        let first = raw("100644", b"a", 1).len();
        for end in 1..whole.len() {
            let result = FolderListing::parse(whole[..end].to_vec());
            assert_eq!(result.is_ok(), end == first, "cut at {end}");
        }
        for bad in [
            raw("", b"a", 1),
            raw("10064x", b"a", 1),
            raw("100648", b"a", 1),
            raw("-100644", b"a", 1),
            raw("+100644", b"a", 1),
            raw("777777777777777777", b"a", 1),
            raw("100644", b"", 1),
        ] {
            assert!(FolderListing::parse(bad.clone()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_folder_of_many_entries_costs_its_bytes_and_twelve_more_per_entry() {
        const ENTRIES: usize = 50_000;
        // In reverse, so the sort has work to do.
        let mut data = Vec::new();
        for n in (0..ENTRIES).rev() {
            data.extend(raw("100644", format!("file-{n:06}.txt").as_bytes(), 1));
        }
        data.shrink_to_fit();
        let bytes = data.len();
        let listing = FolderListing::parse(data).unwrap();
        assert_eq!(listing.len(), ENTRIES);
        assert_eq!(listing.get(0).unwrap().name, b"file-000000.txt");
        assert_eq!(listing.get(ENTRIES - 1).unwrap().name, b"file-049999.txt");
        assert_eq!(listing.heap_bytes(), bytes + 12 * ENTRIES);
    }

    #[test]
    fn a_name_twice_keeps_the_order_of_the_tree_however_many_there_are() {
        // Enough entries that an unstable sort does not happen to keep them in order.
        const ENTRIES: u8 = 200;
        let tree: Vec<_> = (0..ENTRIES)
            .map(|n| raw("100644", if n % 3 == 0 { b"b" } else { b"a" }, n))
            .collect();
        let got: Vec<u8> = parse(&tree).iter().map(|e| e.id.as_bytes()[0]).collect();
        let mut expected: Vec<u8> = (0..ENTRIES).filter(|n| n % 3 != 0).collect();
        expected.extend((0..ENTRIES).filter(|n| n % 3 == 0));
        assert_eq!(got, expected);
    }

    /// A small generator with a fixed seed (xorshift), so that a failure repeats.
    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % limit as u64) as usize
        }

        /// A byte that is often one the parser looks for.
        fn byte(&mut self) -> u8 {
            match self.below(2) {
                0 => b" \x0001234567/89"[self.below(13)],
                _ => self.below(256) as u8,
            }
        }

        fn tree(&mut self) -> Vec<u8> {
            let modes = ["100644", "100755", "120000", "160000", "40000", "0"];
            let mut data = Vec::new();
            for _ in 0..self.below(8) {
                let name: Vec<u8> = (0..1 + self.below(5))
                    .map(|_| 1 + self.below(255) as u8)
                    .collect();
                let mode = modes[self.below(modes.len())];
                data.extend(raw(mode, &name, self.byte()));
            }
            data
        }

        fn damage(&mut self, data: &mut Vec<u8>) {
            let at = self.below(data.len() + 1);
            let end = at + self.below(data.len() - at + 1);
            match self.below(5) {
                0 if at < data.len() => data[at] = self.byte(),
                1 => data.truncate(at),
                2 => {
                    data.drain(at..end);
                }
                3 => {
                    let copy = data[at..end].to_vec();
                    data.splice(at..at, copy);
                }
                _ => {
                    let new: Vec<u8> = (0..1 + self.below(30)).map(|_| self.byte()).collect();
                    data.splice(at..at, new);
                }
            }
        }
    }

    #[test]
    fn damaged_trees_never_panic_and_what_is_read_of_them_holds_together() {
        let (mut good, mut bad) = (0, 0);
        for seed in [1, 0x9e37_79b9_7f4a_7c15, 0x0123_4567_89ab_cdef] {
            let mut random = Random(seed);
            for _ in 0..10_000 {
                let mut data = random.tree();
                for _ in 0..random.below(4) {
                    random.damage(&mut data);
                }
                // The search stops at its entry, so it may answer where the listing does not.
                let _ = find(&data, b"a");
                let Ok(listing) = FolderListing::parse(data.clone()) else {
                    bad += 1;
                    continue;
                };
                good += 1;
                let entries: Vec<_> = listing.iter().collect();
                assert_eq!(entries.len(), listing.len());
                assert_eq!(listing.get(listing.len()), None);
                for (index, entry) in entries.iter().enumerate() {
                    assert_eq!(listing.get(index), Some(*entry));
                    assert!(!entry.name.is_empty() && !entry.name.contains(&0));
                    let (kind, _) = find(&data, entry.name).unwrap().expect("listed");
                    // Of a name there twice the first is found, whatever its kind.
                    if entries.iter().filter(|e| e.name == entry.name).count() == 1 {
                        assert_eq!(kind, entry.kind);
                    }
                }
                let order = |e: &TreeEntry| (e.kind == TreeEntryKind::Folder, e.name.to_vec());
                assert!(entries.is_sorted_by_key(order));
            }
        }
        // Both ways are taken, or the test says nothing.
        assert!(good > 1_000 && bad > 1_000, "{good} good, {bad} bad");
    }

    #[test]
    fn an_error_of_the_stream_keeps_the_engines_error() {
        let cancelled = Error::cancelled("git cat-file --batch");
        assert_eq!(stream_error(io::Error::other(cancelled.clone())), cancelled);
        let plain = stream_error(io::ErrorKind::BrokenPipe.into());
        assert!(matches!(plain, Error::GitIo { .. }), "{plain:?}");
    }

    #[test]
    fn the_tree_of_a_commit_is_its_first_line() {
        let hex = "00ff".repeat(10);
        let id = ObjectId::from_hex(&hex).unwrap();
        let commit = format!("tree {hex}\nparent {hex}\n\ntree of life\n");
        assert_eq!(tree_of_commit(commit.as_bytes()), Some(id));
        for bad in [
            String::new(),
            "tree ".to_string(),
            format!("tree {hex}"),
            format!("tree {hex}00\n"),
            format!("tree {}zz\n", &hex[2..]),
            format!("parent {hex}\ntree {hex}\n"),
        ] {
            assert_eq!(tree_of_commit(bad.as_bytes()), None, "{bad:?}");
        }
    }

    #[test]
    fn the_first_of_two_entries_with_one_name_is_found() {
        let data = [raw("100644", b"a", 1), raw("40000", b"a", 2)].concat();
        let id = ObjectId::from_bytes([1; 20]);
        assert_eq!(find(&data, b"a"), Ok(Some((TreeEntryKind::File, id))));
        assert_eq!(find(&data, b"b"), Ok(None));
        assert_eq!(find(&data, b""), Ok(None));
        assert!(find(&data[..data.len() - 1], b"b").is_err());
    }

    #[test]
    fn an_object_over_the_cap_is_refused_with_its_size() {
        let dir = TempDir::new("tree-cap");
        let root = make_repo(&dir.path().join("repo"), 1);
        std::fs::write(root.join("a"), "").unwrap();
        git(&root, ["add", "a"]);
        let id = ObjectId::from_hex(&git(&root, ["write-tree"])).unwrap();
        let repo = crate::Git::start(None).unwrap().open(&root).unwrap();
        let mut reader = ObjectReader::new(&repo);
        let size = raw("100644", b"a", 0).len() as u64;
        assert_eq!(
            read(&mut reader, id, size - 1),
            Err(TreeListingError::TooLarge { id, size })
        );
        assert!(read(&mut reader, id, size).is_ok());
    }

    #[test]
    fn only_the_start_of_a_commit_is_read_to_find_its_root_folder() {
        let dir = TempDir::new("tree-root-cap");
        let root = make_repo(&dir.path().join("repo"), 0);
        std::fs::write(root.join("a"), "a line of text\n".repeat(100)).unwrap();
        git(&root, ["add", "a"]);
        git(&root, ["commit", "-q", "-F", "a"]);
        let id = |spec| ObjectId::from_hex(&git(&root, ["rev-parse", spec])).unwrap();
        let (commit, tree, blob) = (id("HEAD"), id("HEAD^{tree}"), id("HEAD:a"));
        let repo = crate::Git::start(None).unwrap().open(&root).unwrap();
        let mut reader = ObjectReader::new(&repo);
        // The cap is the size of the root folder: the commit and the file are far over it.
        let data = read_tree(&mut reader, tree).unwrap();
        let size = data.len() as u64;
        let expected = Ok((tree, data));
        assert_eq!(read_root(&mut reader, commit, size), expected);
        assert_eq!(read_root(&mut reader, tree, size), expected);
        for root in [commit, tree] {
            assert_eq!(
                read_root(&mut reader, root, size - 1),
                Err(TreeListingError::TooLarge { id: tree, size })
            );
        }
        assert_eq!(
            read_root(&mut reader, blob, size),
            Err(TreeListingError::WrongKind {
                id: blob,
                kind: ObjectKind::Blob
            })
        );
    }
}
