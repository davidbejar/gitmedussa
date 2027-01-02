//! One folder of a commit's tree, listed on demand: its direct entries and nothing below them.

use crate::error::Error;
use crate::oid::{OBJECT_ID_LEN, ObjectId};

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
    /// The bytes of this tree object are not a folder listing.
    Malformed {
        /// The tree.
        id: ObjectId,
        /// What is wrong with it.
        detail: &'static str,
    },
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
