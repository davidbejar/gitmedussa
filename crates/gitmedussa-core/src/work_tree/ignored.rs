//! The folders Git ignores as a whole, for the file watcher (stub).

use std::path::PathBuf;

use crate::error::Result;
use crate::git::Repository;

/// The most folders [`ignored_folders`] keeps.
pub const MAX_IGNORED_FOLDERS: usize = 1_000;

/// The folders Git ignores as a whole. Made by [`ignored_folders`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IgnoredFolders {
    folders: Vec<PathBuf>,
    more: usize,
}

impl IgnoredFolders {
    /// The folders kept, relative to the work tree.
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// The folders past the limit, left out.
    pub fn more(&self) -> usize {
        self.more
    }

    /// The folders kept, for [`Watcher::set_ignored_dirs`](crate::Watcher::set_ignored_dirs).
    pub fn into_folders(self) -> Vec<PathBuf> {
        self.folders
    }
}

/// The folders of `repo`'s work tree that Git ignores as a whole.
pub fn ignored_folders(repo: &Repository) -> Result<Option<IgnoredFolders>> {
    read(repo, MAX_IGNORED_FOLDERS)
}

/// [`ignored_folders`] with another limit.
pub(crate) fn read(repo: &Repository, limit: usize) -> Result<Option<IgnoredFolders>> {
    let _ = (repo, limit);
    Ok(Some(IgnoredFolders::default()))
}

/// Longest record accepted, a guard against an endless one.
const MAX_RECORD: usize = 1 << 20;

/// Collects the folders from `git status` output as it arrives.
struct Collector {
    limit: usize,
}

impl Collector {
    fn new(limit: usize) -> Collector {
        Collector { limit }
    }

    fn feed(&mut self, chunk: &[u8]) -> Result<()> {
        let _ = (chunk, self.limit);
        Ok(())
    }

    fn finish(self) -> Result<IgnoredFolders> {
        Ok(IgnoredFolders::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn collect(limit: usize, chunks: &[&[u8]]) -> Result<IgnoredFolders> {
        let mut c = Collector::new(limit);
        for chunk in chunks {
            c.feed(chunk)?;
        }
        c.finish()
    }

    fn folders(list: &IgnoredFolders) -> Vec<PathBuf> {
        list.folders().to_vec()
    }

    #[test]
    fn only_ignored_folder_records_are_kept() {
        let out = b"1 .M N... 100644 100644 100644 aa aa src/a.rs\0? new/\0! build/\0\
                    ! x.log\0! web/node_modules/\0! linkdir\0? only-logs/1.log\0";
        let list = collect(10, &[out]).unwrap();
        assert_eq!(
            folders(&list),
            [
                PathBuf::from("build"),
                Path::new("web").join("node_modules")
            ]
        );
        assert_eq!(list.more(), 0);
    }

    #[test]
    fn a_record_split_across_reads_is_whole() {
        let list = collect(10, &[b"! bu", b"ild/\0! a", b"/b/c/", b"\0"]).unwrap();
        assert_eq!(
            folders(&list),
            [PathBuf::from("build"), Path::new("a").join("b").join("c")]
        );
    }

    #[test]
    fn a_path_that_could_leave_the_work_tree_is_dropped() {
        let out = b"! ../up/\0! a/../b/\0! a/./b/\0! /abs/\0! a//b/\0! /\0! \0!build/\0! ok/\0";
        let list = collect(10, &[out]).unwrap();
        assert_eq!(folders(&list), [PathBuf::from("ok")]);
    }

    #[cfg(windows)]
    #[test]
    fn a_name_windows_would_read_as_a_separator_or_a_drive_is_dropped() {
        let out = b"! a\\b/\0! c:/\0! x/d:y/\0! ok/\0! \xff/\0";
        let list = collect(10, &[out]).unwrap();
        assert_eq!(folders(&list), [PathBuf::from("ok")]);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_with_a_backslash_or_colon_is_a_plain_name_on_unix() {
        let out = b"! a\\b/\0! c:/\0";
        let list = collect(10, &[out]).unwrap();
        assert_eq!(folders(&list), [PathBuf::from("a\\b"), PathBuf::from("c:")]);
    }

    #[test]
    fn past_the_limit_the_shallowest_folders_are_kept_and_the_rest_counted() {
        let out = b"! a/b/c/\0! z/\0! a/b/\0! m/\0! a/x/\0";
        let list = collect(2, &[out]).unwrap();
        assert_eq!(folders(&list), [PathBuf::from("m"), PathBuf::from("z")]);
        assert_eq!(list.more(), 3);
        let list = collect(3, &[out]).unwrap();
        assert_eq!(
            folders(&list),
            [
                PathBuf::from("m"),
                PathBuf::from("z"),
                Path::new("a").join("b")
            ]
        );
        assert_eq!(list.more(), 2);
    }

    #[test]
    fn a_limit_of_zero_keeps_nothing_and_counts_all() {
        let list = collect(0, &[b"! a/\0! b/\0"]).unwrap();
        assert!(list.folders().is_empty());
        assert_eq!(list.more(), 2);
    }

    #[test]
    fn output_that_ends_inside_a_record_is_an_error() {
        assert!(collect(10, &[b"! build/\0! cut/"]).is_err());
    }

    #[test]
    fn a_record_longer_than_the_bound_is_an_error() {
        let long = vec![b'a'; MAX_RECORD + 1];
        assert!(collect(10, &[b"! ", &long]).is_err());
    }
}
