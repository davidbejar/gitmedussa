//! The folders Git ignores as a whole, for the file watcher's
//! [`Watcher::set_ignored_dirs`](crate::Watcher::set_ignored_dirs): a build writing into
//! `target/` or `node_modules/` then makes no signal, so no `git status` runs for it.
//!
//! # What is reported
//!
//! A folder is reported only when Git itself ignores it as a whole: an ignore rule matches the
//! folder (or a folder above it), and the index holds nothing below it. Git then never looks
//! inside it, and any file made there later is ignored too, so no change below it can show in
//! the status. Hiding changes there is exactly what the ignore rule asks for.
//!
//! - A folder that holds a tracked file, at any depth, is never reported, nor is any folder
//!   above that file. Git walks it and reports the ignored folders inside it instead.
//! - A folder whose files all happen to match a rule (`*.log`) is not reported: a new file of
//!   another kind there would be untracked.
//! - A submodule is in the index, so it and the folders above it are never reported.
//! - A nested repository that is not a submodule is reported when a rule ignores its folder.
//!   Nothing inside it can change this repository's status.
//! - Symlinks are never reported; only folders.
//! - `.gitignore` files, `info/exclude` and `core.excludesFile` are honoured, as Git reads them.
//!   An excludes file can make Git ignore any untracked folder, which is what it is for; it
//!   cannot make Git claim a folder that holds a tracked file.
//!
//! The source is one `git status --ignored=matching` run (the typed run `IgnoredFolders`), which
//! reports an ignored folder as one entry without walking it. Only its folder entries are kept,
//! never file entries, and never a path that is empty, absolute, or holds `.` or `..` (or, on
//! Windows, a `\` or `:` or bytes that are not UTF-8). Every check fails towards "not ignored",
//! which only costs an extra refresh.
//!
//! # Git that keeps case on a volume that ignores it
//!
//! When the work tree's folder ignores case in names (the default on macOS and Windows) but
//! Git does not (`core.ignoreCase` false, or not set, which Git reads as false), Git matches
//! rules and names by their exact case and the watcher's paths may carry another. The read
//! then reports no folder at all, before any status run: nothing is silenced, which only costs
//! extra refreshes. Whether the folder ignores case is found by looking up its `.git` again as
//! `.GIT`, which writes nothing. `core.ignoreCase` is looked at only when the folder ignores
//! case. It comes from the conversion config read that the status run needs anyway (it asks for
//! that key too), when its value is in a form every supported Git reads alike (a word, empty,
//! no value, a plain decimal number); any other form costs one more typed run (`IgnoreCase`),
//! which asks the installed Git, and Git's answer or Git's error is the one used.
//!
//! # The bound
//!
//! At most [`MAX_IGNORED_FOLDERS`] are kept, the shallowest first (then in byte order); the rest
//! are counted ([`IgnoredFolders::more`]). A folder left out only costs extra refreshes. The
//! watcher's cost per event does not grow with the list (it looks up each folder above the
//! changed path in a hash set, and the path itself in the set of folders above listed ones).
//! Replacing the list does grow: the watcher builds both sets from the list. It runs on the
//! main thread, and only when the list changed (the refresh hands over a list only then).
//! Measured on the maintainer's Mac in a release build (the median of 41 builds of the sets
//! from a ready list, load average about 3.4), for 1,000 folders: 0.10 ms for top-level names
//! (`dN`); 0.30 ms for `packages/pN/node_modules`; 0.65 ms for `a/b/c/d/e/f/g/hN`; 1.15 ms
//! for 1,000 separate chains 8 folders deep; 13.4 ms for 1,000 separate chains 30 folders deep
//! (an artificial worst case: the copies of the folders above grow with the square of the
//! depth). 10,000 top-level names took 0.92 ms. The set of folders above listed ones was
//! estimated at about 80 KB for `packages/pN/node_modules`, 520 KB for the 8-deep chains and
//! 5 MB for the 30-deep ones; nothing for top-level names.
//!
//! # When to read again
//!
//! An edit, creation, deletion or rename of a `.gitignore` in the work tree, of `info/exclude`
//! or of `info/sparse-checkout` arrives as
//! [`Changes::IGNORE_RULES`](crate::Changes::IGNORE_RULES), with
//! [`Changes::WORK_FILES`](crate::Changes::WORK_FILES). So does a creation or a rename that
//! the system reports at the path of a listed folder or of a folder that holds one: the
//! watcher hears only that path, never what moved with it (a folder renamed with the
//! `.gitignore` it holds, a listed folder made again or replaced by a file). macOS reports any
//! move inside the work tree as a rename. Windows is expected to report a move into another
//! folder as removed and added (not verified on a Windows machine), so `target` moved to
//! `old/target` raises nothing there. Read the folders, and pass them to `set_ignored_dirs`:
//!
//! 1. once after the repository is opened, before or right after the first status read;
//! 2. again on every signal that holds
//!    [`Changes::IGNORE_RULES`](crate::Changes::IGNORE_RULES),
//!    [`Changes::INDEX`](crate::Changes::INDEX) (a `git add --force` inside a listed folder)
//!    or [`Changes::RESCAN`](crate::Changes::RESCAN) (the config, and so `core.excludesFile`,
//!    may have changed). Work files, refs or the stash alone do not need it;
//! 3. again on the catch-up refresh when the window becomes active, and on a manual refresh:
//!    a global excludes file outside the repository is never watched.
//!
//! A listed folder, or a folder above one, that is only deleted is a work-file change without
//! the rules class: nothing is left there to change, whatever is made there later raises the
//! class, and the old entry keeps a rebuild after a clean silent. On macOS a folder deleted a
//! few seconds after it was made can still raise it (FSEvents repeats the creation flag).
//!
//! A folder moved to a new place that Git ignores as a whole is not listed until the next read
//! (cost only, never a hidden change): when the place it left held no listed folder, and on
//! Windows when it moved into another folder (see above).
//!
//! A known limit: an excludes file (`core.excludesFile`) inside the work tree is an ordinary
//! work file to the watcher, so editing it does not raise the rules class; the reads in 3 above
//! cover it.
//!
//! Read the status first and the folders after it, so the view is not later. If the new list
//! no longer holds a folder the old one held (a rule was removed), read the status once more:
//! a change in that folder between the two reads was dropped. A read that fails should leave
//! the watcher with no ignored folders (`set_ignored_dirs([])`), never with an old list.
//!
//! A build that only writes into listed folders makes no signal, so none of these reads run
//! during it.

use std::collections::BinaryHeap;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::git::{ConversionConfig, Repository, Run};

use super::disk::join;
use crate::watch::identity;

/// The most folders [`ignored_folders`] keeps (see the module documentation).
pub const MAX_IGNORED_FOLDERS: usize = 1_000;

/// The folders Git ignores as a whole, relative to the work tree, shallowest first. Made by
/// [`ignored_folders`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IgnoredFolders {
    folders: Vec<PathBuf>,
    more: usize,
}

impl IgnoredFolders {
    /// The folders kept, relative to the work tree, with this system's separators.
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// The folders past [`MAX_IGNORED_FOLDERS`], left out.
    pub fn more(&self) -> usize {
        self.more
    }

    /// The folders kept, for [`Watcher::set_ignored_dirs`](crate::Watcher::set_ignored_dirs).
    pub fn into_folders(self) -> Vec<PathBuf> {
        self.folders
    }
}

/// The folders of `repo`'s work tree that Git ignores as a whole (see the module
/// documentation for what is reported, the bound, and when to call it again).
///
/// `None` when there is no work tree to read, as for [`read_status`](crate::read_status).
///
/// The conversion config read (`git config`, which also gives `core.ignoreCase` for the guard,
/// except in the rare forms that need one more `git config` run), then one run through the
/// working-tree builder (every filter switched off, submodules not entered), read as it arrives;
/// file entries are dropped as they come:
///
/// ```text
/// git --literal-pathspecs status --ignore-submodules=dirty --porcelain=v2 -z
///     --untracked-files=normal --ignored=matching --no-renames
/// ```
///
/// It costs about as much as a status read (it compares the tracked files too). When the guard
/// fires (see "Git that keeps case" above), the `git config` run is the only one. Blocks the
/// calling thread until `git` is done; call it off the UI thread.
pub fn ignored_folders(repo: &Repository) -> Result<Option<IgnoredFolders>> {
    let Some(work_tree) = repo.readable_work_tree() else {
        return Ok(None);
    };
    let config = ConversionConfig::read(repo)?;
    if case_guard(volume_ignores_case(work_tree), || {
        git_ignores_case(repo, &config)
    })? {
        return Ok(Some(IgnoredFolders::default()));
    }
    let mut stream = repo.stream(Run::IgnoredFolders { config: &config })?;
    let label = stream.label().to_string();
    let mut collector = Collector::new(MAX_IGNORED_FOLDERS);
    let mut block = vec![0u8; 64 * 1024];
    loop {
        match stream.read(&mut block) {
            Ok(0) => break,
            Ok(n) => collector.feed(&block[..n])?,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Error::git_io(label, &e)),
        }
    }
    stream.finish()?;
    collector.finish().map(Some)
}

/// True when the read must report no folder: the volume ignores case and Git does not
/// (`core.ignoreCase` false or not set). Git then matches rules and names by their exact case
/// while the volume, and so the watcher's paths, may not, and a folder could be silenced under
/// the wrong name. `git_ignores_case` is only asked when the volume ignores case.
fn case_guard(
    volume_ignores_case: bool,
    git_ignores_case: impl FnOnce() -> Result<bool>,
) -> Result<bool> {
    Ok(volume_ignores_case && !git_ignores_case()?)
}

/// Whether the folder `work_tree` ignores case in names, found without writing anything: its
/// `.git` (a folder, or a file in a linked worktree; a readable work tree always has one) is
/// looked up again as `.GIT`. The same file means case is ignored; "not found" means it is
/// kept. This asks the folder itself, so it holds for a volume of either kind, for a Windows
/// folder made case-sensitive, and on any file system. Anything else (no `.git`, an error) is
/// not known and is taken as "ignores case": the guard may then report no folder, which only
/// costs extra refreshes.
fn volume_ignores_case(work_tree: &Path) -> bool {
    let upper = work_tree.join(".GIT");
    probe_says_ignores_case(
        identity(&work_tree.join(".git")),
        std::fs::metadata(&upper).map(|_| ()),
        || identity(&upper),
    )
}

/// The decision of [`volume_ignores_case`] from what the lookups found: the identity of `.git`,
/// whether `.GIT` was found, and (asked only when it was) the identity of `.GIT`.
fn probe_says_ignores_case(
    lower: Option<(u64, u64)>,
    upper_found: std::io::Result<()>,
    upper: impl FnOnce() -> Option<(u64, u64)>,
) -> bool {
    let Some(lower) = lower else {
        return true;
    };
    match upper_found {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => true,
        // A `.GIT` of its own is a volume that keeps case; one that cannot be identified is not
        // known.
        Ok(()) => upper().is_none_or(|upper| upper == lower),
    }
}

/// The effective `core.ignoreCase` of `repo`, as Git reads it from every scope; not set is
/// false, Git's own default. From `config` when every supported Git reads its value alike;
/// otherwise the installed Git is asked by the typed run `IgnoreCase`, and its answer, or its
/// error, is the one used.
fn git_ignores_case(repo: &Repository, config: &ConversionConfig) -> Result<bool> {
    if let Some(value) = config.ignore_case() {
        return Ok(value);
    }
    match repo.run(Run::IgnoreCase) {
        Ok(out) => Ok(out.trim_ascii() == b"true"),
        // Exit code 1: the key is not set.
        Err(Error::GitFailed {
            exit_code: Some(1), ..
        }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The words for errors of the read.
const COMMAND: &str = "git status";

/// Longest record accepted, a guard against an endless one.
const MAX_RECORD: usize = 1 << 20;

/// Collects the folders from `git status` output as it arrives.
struct Collector {
    limit: usize,
    /// The deepest (then last) kept folder on top, so it is the one that goes when the bound
    /// is passed.
    kept: BinaryHeap<(usize, Vec<u8>)>,
    more: usize,
    record: Vec<u8>,
}

impl Collector {
    fn new(limit: usize) -> Collector {
        Collector {
            limit,
            kept: BinaryHeap::new(),
            more: 0,
            record: Vec::new(),
        }
    }

    fn feed(&mut self, mut chunk: &[u8]) -> Result<()> {
        while let Some(end) = chunk.iter().position(|&b| b == 0) {
            if self.record.is_empty() {
                self.add(&chunk[..end]);
            } else {
                let mut record = std::mem::take(&mut self.record);
                record.extend_from_slice(&chunk[..end]);
                self.add(&record);
                record.clear();
                self.record = record;
            }
            chunk = &chunk[end + 1..];
        }
        if self.record.len() + chunk.len() > MAX_RECORD {
            return Err(Error::malformed_output(
                COMMAND,
                "a record longer than 1 MiB",
            ));
        }
        self.record.extend_from_slice(chunk);
        Ok(())
    }

    /// One record: kept only if it is an ignored folder with a path that stays inside the
    /// work tree.
    fn add(&mut self, record: &[u8]) {
        let Some(folder) = record
            .strip_prefix(b"! ")
            .and_then(|path| path.strip_suffix(b"/"))
        else {
            return;
        };
        if join(Path::new(""), folder).is_none() {
            return;
        }
        let depth = folder.iter().filter(|&&b| b == b'/').count();
        if self.kept.len() < self.limit {
            self.kept.push((depth, folder.to_vec()));
            return;
        }
        self.more += 1;
        let shallower = self
            .kept
            .peek()
            .is_some_and(|(d, path)| (depth, folder) < (*d, path.as_slice()));
        if shallower {
            self.kept.pop();
            self.kept.push((depth, folder.to_vec()));
        }
    }

    fn finish(self) -> Result<IgnoredFolders> {
        if !self.record.is_empty() {
            return Err(Error::malformed_output(
                COMMAND,
                "the output ends inside a record",
            ));
        }
        let folders = self
            .kept
            .into_sorted_vec()
            .into_iter()
            .filter_map(|(_, path)| join(Path::new(""), &path))
            .collect();
        Ok(IgnoredFolders {
            folders,
            more: self.more,
        })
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
    fn the_bound_is_a_thousand_folders() {
        assert_eq!(MAX_IGNORED_FOLDERS, 1_000);
    }

    #[test]
    fn as_many_folders_as_the_limit_are_all_kept_and_none_counted() {
        let list = collect(3, &[b"! c/\0! a/\0! b/\0"]).unwrap();
        assert_eq!(
            folders(&list),
            [PathBuf::from("a"), PathBuf::from("b"), PathBuf::from("c")]
        );
        assert_eq!(list.more(), 0);
        let list = collect(3, &[b"! c/\0! a/\0! b/\0! d/\0"]).unwrap();
        assert_eq!(folders(&list).len(), 3);
        assert_eq!(list.more(), 1);
    }

    #[test]
    fn among_folders_as_deep_the_first_in_byte_order_is_kept_whatever_the_arrival_order() {
        let list = collect(1, &[b"! a/x/\0! a/b/\0! a/y/\0"]).unwrap();
        assert_eq!(folders(&list), [Path::new("a").join("b")]);
        assert_eq!(list.more(), 2);
        let list = collect(1, &[b"! a/b/\0! a/x/\0"]).unwrap();
        assert_eq!(folders(&list), [Path::new("a").join("b")]);
    }

    #[test]
    fn a_record_of_exactly_the_longest_size_is_accepted() {
        let mut record = b"! ".to_vec();
        record.resize(MAX_RECORD - 1, b'a');
        record.push(b'/');
        assert_eq!(record.len(), MAX_RECORD);
        // Once as it arrives in pieces, once whole.
        let list = collect(10, &[&record[..1000], &record[1000..], b"\0"]).unwrap();
        assert_eq!(list.folders().len(), 1);
        let mut whole = record.clone();
        whole.push(0);
        let list = collect(10, &[&whole]).unwrap();
        assert_eq!(list.folders().len(), 1);
    }

    #[test]
    fn a_limit_of_zero_keeps_nothing_and_counts_all() {
        let list = collect(0, &[b"! a/\0! b/\0"]).unwrap();
        assert!(list.folders().is_empty());
        assert_eq!(list.more(), 2);
    }

    #[test]
    fn the_guard_reports_nothing_only_when_the_volume_ignores_case_and_git_does_not() {
        let config = |v: bool| move || -> Result<bool> { Ok(v) };
        assert!(case_guard(true, config(false)).unwrap());
        assert!(!case_guard(true, config(true)).unwrap());
        assert!(!case_guard(false, config(true)).unwrap());
        assert!(!case_guard(false, config(false)).unwrap());
    }

    #[test]
    fn the_config_is_not_read_on_a_volume_that_keeps_case() {
        let never = || -> Result<bool> { panic!("the config was read") };
        assert!(!case_guard(false, never).unwrap());
    }

    #[test]
    fn a_config_that_cannot_be_read_fails_the_read() {
        let failing = || -> Result<bool> { Err(Error::malformed_output("git config", "test")) };
        assert!(case_guard(true, failing).is_err());
    }

    /// The temporary folders of macOS and Windows sit on volumes that ignore case (APFS and
    /// NTFS as set up by default); a folder that keeps case is tested on Windows in
    /// `tests/ignored_folders.rs`.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_default_volume_ignores_case_and_an_unknown_one_is_taken_to() {
        let dir = crate::test_support::TempDir::new("case-volume");
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        assert!(volume_ignores_case(dir.path()));
        // A `.git` file, as in a linked worktree.
        let linked = crate::test_support::TempDir::new("case-volume-file");
        std::fs::write(linked.path().join(".git"), "gitdir: elsewhere\n").unwrap();
        assert!(volume_ignores_case(linked.path()));
        // No `.git` to look up: not known, taken to ignore case (the guard may then fire).
        let empty = crate::test_support::TempDir::new("case-volume-empty");
        assert!(volume_ignores_case(empty.path()));
    }

    #[test]
    fn the_probe_decides_from_what_the_lookups_found() {
        use std::io::{Error as IoError, ErrorKind};
        let id = Some((1, 2));
        let never = || -> Option<(u64, u64)> { panic!(".GIT was identified") };
        // No `.git` to look up: not known, taken to ignore case.
        assert!(probe_says_ignores_case(None, Ok(()), never));
        // `.GIT` not found: the folder keeps case.
        assert!(!probe_says_ignores_case(
            id,
            Err(IoError::from(ErrorKind::NotFound)),
            never
        ));
        // Another error looking up `.GIT`: not known, taken to ignore case.
        assert!(probe_says_ignores_case(
            id,
            Err(IoError::from(ErrorKind::PermissionDenied)),
            never
        ));
        // `.GIT` found: the same file ignores case, another file keeps it, an unknown one is
        // not known.
        assert!(probe_says_ignores_case(id, Ok(()), || id));
        assert!(!probe_says_ignores_case(id, Ok(()), || Some((1, 3))));
        assert!(probe_says_ignores_case(id, Ok(()), || None));
    }

    /// The whole answer against Git itself: each value is set in a real repository and the
    /// answer must be what the installed `git config --type=bool --get` gives, whether the
    /// conversion read gave it or Git was asked. The values are set after the open: Git refuses
    /// to open a repository with a value it refuses.
    #[test]
    fn the_answer_is_the_installed_gits_for_every_form() {
        use crate::git::Git;
        use crate::test_support::{git, git_lenient, TempDir};
        let dir = TempDir::new("ignore-case-against-git");
        let root = dir.path().join("r");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, ["init", "-q"]);
        let repo = Git::start(None).unwrap().open(&root).unwrap();
        let check = |what: &str| {
            let config = ConversionConfig::read(&repo).unwrap();
            let ours = git_ignores_case(&repo, &config);
            let (ok, out) = git_lenient(
                &root,
                [
                    "config",
                    "--includes",
                    "--type=bool",
                    "--get",
                    "core.ignorecase",
                ],
            );
            if ok {
                assert_eq!(ours, Ok(out.trim() == "true"), "{what}");
            } else {
                assert!(
                    matches!(&ours, Err(Error::GitFailed { command, exit_code: Some(128), .. })
                        if command == "git config"),
                    "{what}: {ours:?}"
                );
            }
        };
        let unset = || {
            let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
        };
        for value in [
            "true",
            "yes",
            "On",
            "false",
            "no",
            "OFF",
            "",
            "0",
            "-0",
            "+0",
            "1",
            "+1",
            "-1",
            "2147483647",
            "-2147483647",
            "k",
            "K",
            "m",
            "G",
            "-2147483648",
            "-2097152k",
            "-2048m",
            "-2g",
            "-0x80000000",
            "0x1",
            "0X10",
            "010",
            "00",
            "08",
            "0k",
            "1k",
            "1M",
            " 1",
            "\t0",
            "1 ",
            "2147483648",
            "-2147483649",
            "maybe",
            "1.0",
            "+",
            "-",
            " ",
        ] {
            unset();
            git(&root, ["config", "core.ignorecase", value]);
            check(&format!("{value:?}"));
        }
        // Several values: one left to Git leaves the whole answer to it.
        for (first, last) in [
            ("true", "0x0"),
            ("0x1", "false"),
            ("maybe", "true"),
            ("k", "1"),
        ] {
            unset();
            git(&root, ["config", "--add", "core.ignorecase", first]);
            git(&root, ["config", "--add", "core.ignorecase", last]);
            check(&format!("{first:?}, then {last:?}"));
        }
        unset();
        assert_eq!(
            git_ignores_case(&repo, &ConversionConfig::read(&repo).unwrap()),
            Ok(false)
        );
    }

    #[test]
    fn a_dropped_path_takes_no_place_and_is_not_counted() {
        let list = collect(1, &[b"! ../up/\0! /abs/\0! ok/\0"]).unwrap();
        assert_eq!(folders(&list), [PathBuf::from("ok")]);
        assert_eq!(list.more(), 0);
    }

    #[test]
    fn an_endless_record_is_refused_while_it_arrives_not_only_at_the_end() {
        let long = vec![b'a'; MAX_RECORD + 1];
        let mut c = Collector::new(10);
        assert!(c.feed(&long).is_err());
        let mut c = Collector::new(10);
        c.feed(&long[..MAX_RECORD]).unwrap();
        assert!(c.feed(b"a").is_err());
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
