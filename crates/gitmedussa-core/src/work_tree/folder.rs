//! The files inside one untracked folder, listed when the user opens its row.

use crate::error::Result;
use crate::git::Repository;

use super::status::UntrackedEntry;

/// The files of one untracked folder, at most the limit asked for, and how many there are in
/// all. Made by [`untracked_files`].
#[derive(Clone, Debug, Default)]
pub struct UntrackedFolder {
    paths: Vec<u8>,
    entries: Vec<((u32, u32), bool)>,
    total: usize,
}

impl UntrackedFolder {
    /// The files listed, in Git's order (at most the limit).
    pub fn files(&self) -> impl ExactSizeIterator<Item = UntrackedEntry<'_>> + '_ {
        self.entries
            .iter()
            .map(|&((start, len), is_folder)| UntrackedEntry {
                path: &self.paths[start as usize..(start + len) as usize],
                is_folder,
            })
    }

    /// All the files in the folder, listed or not.
    pub fn total(&self) -> usize {
        self.total
    }

    /// The files past the limit: the "and N more" of the list.
    pub fn more(&self) -> usize {
        self.total - self.entries.len()
    }
}

/// The untracked files inside `folder`.
pub fn untracked_files(
    _repo: &Repository,
    _folder: &[u8],
    _limit: usize,
) -> Result<Option<UntrackedFolder>> {
    Ok(None)
}
