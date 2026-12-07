//! What the stash details panel holds: the header texts, a capped list of the files the stash
//! holds (the tracked ones, then the untracked ones it saved), and the rows of that list in the
//! Path and Tree layouts. Plain data and pure functions, no GPUI.
//!
//! The list keeps at most [`LIST_LIMIT`] entries, each with the request for its own diff, and
//! nothing else of the files: a stash of 50,000 files, or one that saved a whole ignored folder,
//! costs the view 1,000 small entries. The exact total is kept for the "and N more" row.

use crate::shell::commit_details::format::{long_date, lossy};
use crate::shell::commit_details::FileLayout;
use gitmedussa_core::{ChangeStatus, FileRequest, ObjectId, Stash, StashFiles, TreeIndex, TreeRow};
use gpui::SharedString;

/// The most files the list shows.
pub const LIST_LIMIT: usize = 1000;

/// Which of the two lists of the stash a file is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The tracked files, against the commit the stash was made on.
    Tracked,
    /// The untracked files the stash saved, all added.
    Untracked,
}

/// One file of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its list.
    pub part: Part,
    /// Its place in that list.
    pub index: usize,
    /// How it changed.
    pub status: ChangeStatus,
    /// The path, bytes as Git has them.
    pub path: Box<[u8]>,
    /// For a rename, the path before.
    pub old_path: Option<Box<[u8]>>,
}

/// The files of a stash: the capped entries and the totals. The files themselves are not kept:
/// each entry holds the request for its own diff, so a stash that saved a whole ignored folder
/// costs the view 1,000 small entries, whatever it holds.
#[derive(Clone, Debug)]
pub struct Listing {
    entries: Vec<Entry>,
    /// The request for the diff of each entry, in the entries' order; `None` where there is
    /// nothing to ask (a saved untracked file of a stash that has no untracked commit).
    requests: Vec<Option<(ObjectId, FileRequest)>>,
    total: usize,
}

impl Listing {
    /// The first [`LIST_LIMIT`] files of `files`, tracked ones first. A tracked file is asked of
    /// the stash commit against the commit the stash was made on (the stash commit holds the
    /// work tree), and a saved untracked one of the stash's commit of untracked files, where it
    /// is a whole added file.
    pub fn new(stash: &Stash, files: StashFiles) -> Listing {
        // The core read keeps a capped list and counts the rest: the total is what the stash holds.
        let tracked = files.tracked.total();
        let untracked = files.untracked.as_ref().map_or(0, |u| u.total());
        let mut listing = Listing {
            entries: Vec::with_capacity((tracked + untracked).min(LIST_LIMIT)),
            requests: Vec::with_capacity((tracked + untracked).min(LIST_LIMIT)),
            total: tracked + untracked,
        };
        let mut add = |part, commit: Option<ObjectId>, list: &gitmedussa_core::ChangedFiles| {
            let room = LIST_LIMIT.saturating_sub(listing.entries.len());
            for (index, file) in list.iter().enumerate().take(room) {
                listing.entries.push(Entry {
                    part,
                    index,
                    status: file.status(),
                    path: file.path().into(),
                    old_path: file.old_path().map(Box::from),
                });
                listing
                    .requests
                    .push(commit.map(|commit| (commit, FileRequest::new(commit, &file))));
            }
        };
        add(Part::Tracked, Some(stash.id), &files.tracked);
        if let Some(saved) = &files.untracked {
            add(Part::Untracked, stash.untracked_commit, saved);
        }
        listing
    }

    /// The kept entries.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The exact number of files the stash holds.
    pub fn total(&self) -> usize {
        self.total
    }

    /// About how many bytes the listing holds on to.
    pub fn retained_bytes(&self) -> usize {
        let entries: usize = self
            .entries
            .iter()
            .map(|e| {
                std::mem::size_of::<Entry>()
                    + e.path.len()
                    + e.old_path.as_ref().map_or(0, |p| p.len())
            })
            .sum();
        let requests: usize = self
            .requests
            .iter()
            .flatten()
            .map(|(_, r)| std::mem::size_of::<FileRequest>() + r.path.len())
            .sum();
        entries + requests
    }

    /// How many files are not kept: the "and N more" of the list.
    pub fn more(&self) -> usize {
        self.total.saturating_sub(self.entries.len())
    }

    /// The request for the diff of entry `entry` of the list: the commit it is asked of and the
    /// request itself.
    pub fn request(&self, entry: usize) -> Option<(ObjectId, FileRequest)> {
        self.requests.get(entry)?.clone()
    }
}

/// A row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A directory row of the Tree layout: the directory of entry `first`.
    Folder {
        /// The entry whose directory it is.
        first: u32,
    },
    /// An entry.
    Entry(u32),
    /// "and N more".
    More,
}

/// The rows of `listing` in `layout`.
pub fn build_rows(listing: &Listing, layout: FileLayout) -> Vec<Row> {
    let mut rows = Vec::with_capacity(listing.entries.len() + listing.entries.len() / 4 + 1);
    match layout {
        FileLayout::Path => rows.extend((0..listing.entries.len()).map(|i| Row::Entry(i as u32))),
        FileLayout::Tree => {
            let tree = TreeIndex::from_paths(listing.entries.iter().map(|e| &*e.path));
            for row in 0..tree.len() {
                match tree.get(row) {
                    Some(TreeRow::Folder { first_file }) => rows.push(Row::Folder {
                        first: first_file as u32,
                    }),
                    Some(TreeRow::File(i)) => rows.push(Row::Entry(i as u32)),
                    None => {}
                }
            }
        }
    }
    if listing.more() > 0 {
        rows.push(Row::More);
    }
    rows
}

/// The words at the top of the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The message as Git shows it, for example "WIP on main: 1a2b3c4 subject".
    pub message: SharedString,
    /// "Monday, Nov 30, 2026 at 09:12".
    pub date: SharedString,
    /// The branch the stash was made on; a stash made on a detached `HEAD` says so.
    pub branch: SharedString,
}

/// The header of `stash`, with its date in the zone of the stash commit's author
/// (`utc_offset_minutes`, east positive).
pub fn header(stash: &Stash, utc_offset_minutes: i16) -> Header {
    Header {
        message: lossy(&stash.message).into_owned().into(),
        date: long_date(stash.time, utc_offset_minutes).into(),
        branch: match &stash.branch {
            Some(branch) => lossy(branch).into_owned().into(),
            None => "No branch (detached HEAD)".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::changed_files_from_output;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn files(paths: &[&str], status: char) -> gitmedussa_core::ChangedFiles {
        let zero = "0".repeat(40);
        let blob = "3".repeat(40);
        let raw: String = paths
            .iter()
            .map(|p| match status {
                'A' => format!(":000000 100644 {zero} {blob} A\0{p}\0"),
                _ => format!(":100644 100644 {blob} {blob} M\0{p}\0"),
            })
            .collect();
        changed_files_from_output(raw.as_bytes(), None).unwrap()
    }

    fn stash(untracked: bool) -> Stash {
        Stash {
            id: id(1),
            index: 0,
            message: b"WIP on main: 1234567 subject"[..].into(),
            time: 1_700_000_000,
            branch: Some(b"main"[..].into()),
            base: id(2),
            index_commit: id(3),
            untracked_commit: untracked.then(|| id(4)),
        }
    }

    fn held(tracked: &[&str], untracked: Option<&[&str]>) -> Listing {
        Listing::new(
            &stash(untracked.is_some()),
            StashFiles {
                tracked: files(tracked, 'M'),
                untracked: untracked.map(|u| files(u, 'A')),
            },
        )
    }

    /// A stash made with `-a` that saved a huge ignored folder: the listing keeps the capped
    /// entries and the totals, not the files.
    #[test]
    fn a_listing_of_a_huge_stash_keeps_only_the_capped_entries_and_the_totals() {
        let names: Vec<String> = (0..50_000)
            .map(|i| format!("ignored/deep/folder/file-{i:06}.o"))
            .collect();
        let paths: Vec<&str> = names.iter().map(String::as_str).collect();
        let listing = held(&["a.txt"], Some(&paths));
        assert_eq!(listing.entries().len(), LIST_LIMIT);
        assert_eq!(listing.total(), 50_001);
        assert_eq!(listing.more(), 50_001 - LIST_LIMIT);
        let capped = LIST_LIMIT * (std::mem::size_of::<Entry>() + 200);
        assert!(
            listing.retained_bytes() < capped,
            "holds {} bytes, more than the {capped} of the capped entries",
            listing.retained_bytes()
        );
        // Entries beyond the cap have no request, and the kept ones still have theirs.
        assert!(listing.request(LIST_LIMIT).is_none());
        let (commit, request) = listing.request(5).unwrap();
        assert_eq!(commit, id(4));
        assert_eq!(&*request.path, b"ignored/deep/folder/file-000004.o");
    }

    #[test]
    fn the_tracked_files_come_first_then_the_untracked_ones() {
        let listing = held(&["a.txt", "src/b.rs"], Some(&["loose.txt"]));
        let seen: Vec<(Part, usize, &[u8])> = listing
            .entries()
            .iter()
            .map(|e| (e.part, e.index, &*e.path))
            .collect();
        assert_eq!(
            seen,
            [
                (Part::Tracked, 0, &b"a.txt"[..]),
                (Part::Tracked, 1, b"src/b.rs"),
                (Part::Untracked, 0, b"loose.txt"),
            ]
        );
        assert_eq!(listing.entries()[2].status, ChangeStatus::Added);
        assert_eq!((listing.total(), listing.more()), (3, 0));
    }

    #[test]
    fn a_path_in_both_parts_is_two_entries() {
        let listing = held(&["same.txt"], Some(&["same.txt"]));
        assert_eq!(listing.entries().len(), 2);
        assert_eq!(listing.entries()[0].part, Part::Tracked);
        assert_eq!(listing.entries()[1].part, Part::Untracked);
    }

    #[test]
    fn a_stash_with_only_untracked_files_lists_them() {
        let listing = held(&[], Some(&["only.txt"]));
        assert_eq!(listing.entries().len(), 1);
        assert_eq!(listing.entries()[0].part, Part::Untracked);
    }

    /// The list the panel keeps and the read the core keeps are cut at the same place.
    #[test]
    fn the_limit_of_the_list_is_the_cap_of_the_core_read() {
        assert_eq!(LIST_LIMIT, gitmedussa_core::STASH_FILES_CAP);
    }

    #[test]
    fn the_list_is_cut_at_the_limit_and_says_how_many_more() {
        let names: Vec<String> = (0..LIST_LIMIT - 2).map(|i| format!("d/f{i}.txt")).collect();
        let tracked: Vec<&str> = names.iter().map(String::as_str).collect();
        let saved: Vec<String> = (0..7).map(|i| format!("u{i}.txt")).collect();
        let saved: Vec<&str> = saved.iter().map(String::as_str).collect();
        let listing = held(&tracked, Some(&saved));
        assert_eq!(listing.entries().len(), LIST_LIMIT);
        assert_eq!(listing.total(), LIST_LIMIT + 5);
        assert_eq!(listing.more(), 5);
        // The two kept untracked entries are the first two.
        let last = listing.entries().last().unwrap();
        assert_eq!((last.part, last.index), (Part::Untracked, 1));
        let rows = build_rows(&listing, FileLayout::Path);
        assert_eq!(rows.len(), LIST_LIMIT + 1);
        assert_eq!(rows.last(), Some(&Row::More));
    }

    #[test]
    fn the_path_layout_has_a_row_per_entry_and_the_tree_layout_adds_directories() {
        let listing = held(&["a.txt", "src/b.rs", "src/sub/c.rs"], Some(&["loose.txt"]));
        let path = build_rows(&listing, FileLayout::Path);
        assert_eq!(
            path,
            [Row::Entry(0), Row::Entry(1), Row::Entry(2), Row::Entry(3)]
        );
        let tree = build_rows(&listing, FileLayout::Tree);
        let folders = tree
            .iter()
            .filter(|r| matches!(r, Row::Folder { .. }))
            .count();
        assert_eq!(folders, 2, "{tree:?}");
        assert_eq!(tree.len(), 6);
    }

    #[test]
    fn a_tracked_file_is_asked_of_the_stash_and_an_untracked_one_of_its_own_commit() {
        let listing = held(&["a.txt"], Some(&["loose.txt"]));
        let stash = stash(true);
        let (commit, request) = listing.request(0).unwrap();
        assert_eq!((commit, &*request.path), (stash.id, &b"a.txt"[..]));
        let (commit, request) = listing.request(1).unwrap();
        assert_eq!((commit, &*request.path), (id(4), &b"loose.txt"[..]));
        assert_eq!(request.status, ChangeStatus::Added);
        assert_eq!(request.old_blob, None);
        assert!(listing.request(2).is_none());
        // An untracked entry of a stash that has no untracked commit has no request.
        let without = Listing::new(
            &self::stash(false),
            StashFiles {
                tracked: files(&["a.txt"], 'M'),
                untracked: Some(files(&["loose.txt"], 'A')),
            },
        );
        assert!(without.request(1).is_none());
    }

    #[test]
    fn the_header_has_the_message_the_date_and_the_branch() {
        let h = header(&stash(false), 0);
        assert_eq!(&*h.message, "WIP on main: 1234567 subject");
        assert_eq!(&*h.date, "Tuesday, Nov 14, 2023 at 22:13");
        assert_eq!(&*h.branch, "main");
        let mut detached = stash(false);
        detached.branch = None;
        assert_eq!(&*header(&detached, 60).branch, "No branch (detached HEAD)");
        assert_eq!(
            &*header(&detached, 60).date,
            "Tuesday, Nov 14, 2023 at 23:13"
        );
    }
}
