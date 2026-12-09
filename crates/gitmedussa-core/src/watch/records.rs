//! Walking the `FILE_NOTIFY_INFORMATION` records that `ReadDirectoryChangesW` writes, over a
//! plain byte slice, with every offset and length checked. Neither `NextEntryOffset` nor
//! `FileNameLength` is trusted, and no reference to the C struct is ever formed. Compiled
//! everywhere so the tests run on every platform.
//!
//! Layout (`winnt.h`): `NextEntryOffset: u32`, `Action: u32`, `FileNameLength: u32` (bytes), then
//! the name in UTF-16 without a terminating zero. Records start on 4-byte boundaries.

#![cfg_attr(not(any(windows, test)), allow(dead_code))]

use std::path::{Path, PathBuf};

use super::classify::{Classifier, IgnoredDirs};
use super::Changes;

/// `FILE_ACTION_ADDED`.
pub(crate) const ACTION_ADDED: u32 = 1;
/// `FILE_ACTION_REMOVED`.
#[cfg(test)]
pub(crate) const ACTION_REMOVED: u32 = 2;
/// `FILE_ACTION_MODIFIED`.
pub(crate) const ACTION_MODIFIED: u32 = 3;
/// `FILE_ACTION_RENAMED_OLD_NAME`.
pub(crate) const ACTION_RENAMED_OLD: u32 = 4;
/// `FILE_ACTION_RENAMED_NEW_NAME`.
pub(crate) const ACTION_RENAMED_NEW: u32 = 5;

/// The bytes before the name.
const HEADER: usize = 12;

/// The buffer did not hold a well-formed chain of records.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    let bytes = buf.get(at..at.checked_add(4)?)?;
    Some(u32::from_ne_bytes(bytes.try_into().ok()?))
}

/// Calls `each(action, name)` for every record in `buf`, in order. `name` is the file name in
/// UTF-16, native byte order, relative to the watched folder. Stops at the first bad record and
/// returns [`Malformed`]; the records before it were already passed to `each`.
pub(crate) fn walk(buf: &[u8], mut each: impl FnMut(u32, &[u8])) -> Result<(), Malformed> {
    let mut at = 0usize;
    loop {
        // Every offset is checked: release builds abort on a panic, so none may overflow.
        let field = |offset: usize| {
            at.checked_add(offset)
                .and_then(|i| u32_at(buf, i))
                .ok_or(Malformed)
        };
        let next = field(0)? as usize;
        let action = field(4)?;
        let name_len = field(8)? as usize;
        if !name_len.is_multiple_of(2) {
            return Err(Malformed);
        }
        let start = at.checked_add(HEADER).ok_or(Malformed)?;
        let end = start.checked_add(name_len).ok_or(Malformed)?;
        let name = buf.get(start..end).ok_or(Malformed)?;
        each(action, name);
        if next == 0 {
            return Ok(());
        }
        // The next record must start after this one's name, on a 4-byte boundary, with room for
        // its header (checked by the reads at the top of the loop).
        let after_name = HEADER.checked_add(name_len).ok_or(Malformed)?;
        if !next.is_multiple_of(4) || next < after_name {
            return Err(Malformed);
        }
        at = at.checked_add(next).ok_or(Malformed)?;
        if at >= buf.len() {
            return Err(Malformed);
        }
    }
}

/// The classes one record changes. A git folder reported as modified only means that an entry
/// inside it was added or removed (its last-write time moved), and that entry has a record of its
/// own: it is dropped. Without this every lock file Git creates in the git dir would make a
/// record naming the git dir itself, which is a rescan. The same holds for an ignored folder:
/// a build adding files to it would otherwise be heard through the folder's own record. A
/// record has no file type, so once a file has replaced a listed folder, its edits (modified
/// records on the listed path) are dropped too, until the owner sets the list again. Its
/// creation, deletion and renames are heard. An added or renamed record (old or new name) on a
/// listed path, or on a folder above a listed one, adds [`Changes::IGNORE_RULES`], so the
/// owner does set the list again (see [`Classifier::classify_made_or_moved`]); a removed
/// record alone does not. A rename within one folder comes as the renamed pair. A move into
/// another folder of the work tree is expected to come as removed and added instead (from the
/// documented records; not verified on a Windows machine), so moving `target` to
/// `old/target` adds no rules class: the new place is not listed until the list is next read,
/// which costs refreshes and hides nothing.
pub(crate) fn record_changes(
    action: u32,
    path: &Path,
    classifier: &Classifier,
    ignored: &IgnoredDirs,
) -> Changes {
    match action {
        ACTION_MODIFIED
            if classifier.is_git_folder(path) || classifier.is_ignored_dir(path, ignored) =>
        {
            Changes::NONE
        }
        ACTION_ADDED | ACTION_RENAMED_OLD | ACTION_RENAMED_NEW => {
            classifier.classify_made_or_moved(path, ignored)
        }
        _ => classifier.classify(path, ignored),
    }
}

/// The relative path a record names.
pub(crate) fn record_path(name: &[u8]) -> PathBuf {
    let (pairs, _) = name.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|c| u16::from_ne_bytes(*c)).collect();
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        PathBuf::from(std::ffi::OsString::from_wide(&units))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(String::from_utf16_lossy(&units))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One record: header, name in UTF-16, padded to a multiple of four bytes.
    pub(crate) fn record(next: u32, action: u32, name: &str) -> Vec<u8> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let mut out = Vec::new();
        out.extend_from_slice(&next.to_ne_bytes());
        out.extend_from_slice(&action.to_ne_bytes());
        out.extend_from_slice(&((units.len() * 2) as u32).to_ne_bytes());
        for u in units {
            out.extend_from_slice(&u.to_ne_bytes());
        }
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out
    }

    /// Records chained in order, each `NextEntryOffset` set to its padded length.
    pub(crate) fn chain(items: &[(u32, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, (action, name)) in items.iter().enumerate() {
            let len = record(0, *action, name).len() as u32;
            let next = if i + 1 == items.len() { 0 } else { len };
            out.extend(record(next, *action, name));
        }
        out
    }

    fn names(buf: &[u8]) -> (Vec<(u32, String)>, Result<(), Malformed>) {
        let mut seen = Vec::new();
        let result = walk(buf, |action, name| {
            seen.push((action, record_path(name).to_string_lossy().into_owned()))
        });
        (seen, result)
    }

    #[test]
    fn a_chain_of_records_is_walked_in_order() {
        let buf = chain(&[(1, "a.txt"), (3, "dir/b.txt"), (5, "c")]);
        let (seen, result) = names(&buf);
        assert_eq!(result, Ok(()));
        assert_eq!(
            seen,
            [
                (1, "a.txt".to_string()),
                (3, "dir/b.txt".to_string()),
                (5, "c".to_string())
            ]
        );
    }

    #[test]
    fn a_single_record_ends_at_a_zero_offset() {
        let (seen, result) = names(&record(0, 2, "gone"));
        assert_eq!(result, Ok(()));
        assert_eq!(seen, [(2, "gone".to_string())]);
    }

    #[test]
    fn a_buffer_shorter_than_a_header_is_malformed() {
        assert_eq!(names(&[]).1, Err(Malformed));
        assert_eq!(names(&[0u8; 8]).1, Err(Malformed));
        assert_eq!(names(&[0u8; 11]).1, Err(Malformed));
    }

    #[test]
    fn a_name_past_the_end_is_malformed() {
        let mut buf = record(0, 1, "abc");
        buf[8..12].copy_from_slice(&200u32.to_ne_bytes());
        let (seen, result) = names(&buf);
        assert_eq!(result, Err(Malformed));
        assert!(seen.is_empty());
        let mut huge = record(0, 1, "abc");
        huge[8..12].copy_from_slice(&u32::MAX.to_ne_bytes());
        assert_eq!(names(&huge).1, Err(Malformed));
    }

    #[test]
    fn an_odd_name_length_is_malformed() {
        let mut buf = record(0, 1, "abcd");
        buf[8..12].copy_from_slice(&3u32.to_ne_bytes());
        assert_eq!(names(&buf).1, Err(Malformed));
    }

    #[test]
    fn a_next_offset_past_the_end_is_malformed_after_the_good_records() {
        let mut buf = chain(&[(1, "a"), (1, "b")]);
        let first_len = record(0, 1, "a").len();
        buf[first_len..first_len + 4].copy_from_slice(&4096u32.to_ne_bytes());
        let (seen, result) = names(&buf);
        assert_eq!(result, Err(Malformed));
        assert_eq!(seen, [(1, "a".to_string()), (1, "b".to_string())]);
    }

    #[test]
    fn an_unaligned_next_offset_is_malformed() {
        let mut buf = chain(&[(1, "abc"), (1, "d")]);
        buf[0..4].copy_from_slice(&21u32.to_ne_bytes());
        assert_eq!(names(&buf).1, Err(Malformed));
    }

    #[test]
    fn a_next_offset_inside_the_record_is_malformed() {
        // The record is 12 + 8 bytes; an offset of 12 would read its own name as a header.
        let mut buf = chain(&[(1, "abcd"), (1, "e"), (1, "f")]);
        buf[0..4].copy_from_slice(&12u32.to_ne_bytes());
        assert_eq!(names(&buf).1, Err(Malformed));
    }

    #[test]
    fn an_overlapping_next_offset_is_malformed_even_when_the_overlap_reads_as_a_record() {
        // The name's last 12 bytes read as a header: next 0, action 1, an empty name. Only the
        // check that the next record starts after this name rejects it.
        let mut buf = record(0, 1, "ab\0\0\u{1}\0\0\0");
        assert_eq!(buf.len(), 28);
        buf[0..4].copy_from_slice(&16u32.to_ne_bytes());
        assert_eq!(names(&buf).1, Err(Malformed));
    }

    #[test]
    fn a_next_offset_leaving_no_room_for_a_header_is_malformed() {
        let mut buf = record(0, 1, "a");
        let len = buf.len() as u32;
        buf[0..4].copy_from_slice(&len.to_ne_bytes());
        buf.extend_from_slice(&[0u8; 8]);
        assert_eq!(names(&buf).1, Err(Malformed));
    }

    fn classifiers() -> [Classifier; 2] {
        let p = PathBuf::from;
        [
            Classifier::new(Some(p("/r")), p("/r/.git"), p("/r/.git")),
            Classifier::new(Some(p("/w")), p("/r/.git/worktrees/w"), p("/r/.git")),
        ]
    }

    fn changes(c: &Classifier, action: u32, path: &str) -> Changes {
        record_changes(action, Path::new(path), c, &IgnoredDirs::default())
    }

    #[test]
    fn a_git_folder_whose_entries_changed_is_not_a_rescan() {
        // Windows reports a folder as modified when an entry inside it is added or removed
        // (its last-write time changes); the entry has its own record.
        for c in classifiers() {
            for folder in [
                "/r/.git",
                "/r/.git/worktrees",
                "/r/.git/worktrees/w",
                "/r/.git/worktrees/other",
            ] {
                assert_eq!(
                    changes(&c, ACTION_MODIFIED, folder),
                    Changes::NONE,
                    "{folder}"
                );
            }
        }
    }

    #[test]
    fn other_actions_and_files_go_by_their_path() {
        for c in classifiers() {
            assert_eq!(changes(&c, ACTION_ADDED, "/r/.git"), Changes::RESCAN);
            assert_eq!(changes(&c, ACTION_REMOVED, "/r/.git"), Changes::RESCAN);
            assert_eq!(
                changes(&c, ACTION_REMOVED, "/r/.git/worktrees/other"),
                Changes::REFS
            );
            assert_eq!(
                changes(&c, ACTION_MODIFIED, "/r/.git/refs/heads/main"),
                Changes::REFS
            );
        }
        let [normal, linked] = classifiers();
        assert_eq!(
            changes(&normal, ACTION_MODIFIED, "/r/.git/index"),
            Changes::INDEX
        );
        assert_eq!(
            changes(&linked, ACTION_MODIFIED, "/r/.git/worktrees/w/index"),
            Changes::INDEX
        );
        assert_eq!(
            changes(&linked, ACTION_MODIFIED, "/w/src"),
            Changes::WORK_FILES
        );
    }

    #[test]
    fn an_ignore_rule_file_adds_its_class_for_every_action() {
        let both = Changes::WORK_FILES | Changes::IGNORE_RULES;
        let [normal, linked] = classifiers();
        for action in [
            ACTION_ADDED,
            ACTION_REMOVED,
            ACTION_MODIFIED,
            ACTION_RENAMED_OLD,
            ACTION_RENAMED_NEW,
        ] {
            for path in ["/r/.gitignore", "/r/a/b/.gitignore", "/r/.git/info/exclude"] {
                assert_eq!(changes(&normal, action, path), both, "{path} {action}");
            }
            assert_eq!(changes(&linked, action, "/w/.gitignore"), both);
            assert_eq!(changes(&linked, action, "/r/.git/info/exclude"), both);
            assert_eq!(
                changes(&linked, action, "/r/.git/worktrees/w/info/sparse-checkout"),
                both
            );
        }
    }

    /// Records walked from a buffer and joined to the watched folder, as the thread does: on
    /// Windows the names hold `\` between folders.
    #[test]
    fn walked_records_of_ignore_rule_files_add_their_class() {
        let sep = std::path::MAIN_SEPARATOR;
        let nested = format!("src{sep}.gitignore");
        let exclude = format!(".git{sep}info{sep}exclude");
        let buf = chain(&[(ACTION_MODIFIED, nested.as_str())]);
        let [normal, _] = classifiers();
        let root = PathBuf::from("/r");
        let mut seen = Vec::new();
        walk(&buf, |action, name| {
            seen.push(record_changes(
                action,
                &root.join(record_path(name)),
                &normal,
                &IgnoredDirs::default(),
            ))
        })
        .unwrap();
        let buf = chain(&[(ACTION_RENAMED_NEW, exclude.as_str())]);
        walk(&buf, |action, name| {
            seen.push(record_changes(
                action,
                &root.join(record_path(name)),
                &normal,
                &IgnoredDirs::default(),
            ))
        })
        .unwrap();
        let both = Changes::WORK_FILES | Changes::IGNORE_RULES;
        assert_eq!(seen, [both, both]);
    }

    /// Windows reports a folder as modified when an entry is added to or removed from it; for a
    /// listed folder that entry is inside it and dropped. Added, removed and renamed are the
    /// folder's own change and are heard.
    #[test]
    fn a_listed_folder_is_heard_except_when_only_its_entries_changed() {
        let [normal, _] = classifiers();
        let ignored = IgnoredDirs::new([PathBuf::from("target")]);
        let at = |action, path: &str| record_changes(action, Path::new(path), &normal, &ignored);
        assert_eq!(at(ACTION_MODIFIED, "/r/target"), Changes::NONE);
        for action in [
            ACTION_ADDED,
            ACTION_REMOVED,
            ACTION_RENAMED_OLD,
            ACTION_RENAMED_NEW,
        ] {
            assert!(
                at(action, "/r/target").contains(Changes::WORK_FILES),
                "{action}"
            );
            assert_eq!(at(action, "/r/target/x.o"), Changes::NONE, "{action}");
        }
        assert_eq!(at(ACTION_MODIFIED, "/r/src"), Changes::WORK_FILES);
    }

    /// An added or renamed record (either name) on the path of a listed folder or of a folder
    /// above one can change what Git ignores there: the rules class asks for the list again. A
    /// removed record alone cannot (nothing is left to change, and whatever is made there later
    /// is heard), and a folder reported as modified only had an entry change. Other folders keep
    /// their class.
    #[test]
    fn a_listed_folder_or_one_above_it_made_or_moved_raises_the_rules_class() {
        let [normal, linked] = classifiers();
        let ignored = IgnoredDirs::new([PathBuf::from("target"), PathBuf::from("web/deps/js")]);
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        for (c, root) in [(&normal, "/r"), (&linked, "/w")] {
            let at =
                |action, rel: &str| record_changes(action, &Path::new(root).join(rel), c, &ignored);
            for path in ["target", "web/deps/js", "web/deps", "web"] {
                for action in [ACTION_ADDED, ACTION_RENAMED_OLD, ACTION_RENAMED_NEW] {
                    assert_eq!(at(action, path), rules, "{root} {path} {action}");
                }
                assert_eq!(
                    at(ACTION_REMOVED, path),
                    Changes::WORK_FILES,
                    "{root} {path}"
                );
            }
            assert_eq!(at(ACTION_MODIFIED, "target"), Changes::NONE);
            assert_eq!(at(ACTION_MODIFIED, "web/deps/js"), Changes::NONE);
            assert_eq!(at(ACTION_MODIFIED, "web/deps"), Changes::WORK_FILES);
            assert_eq!(at(ACTION_MODIFIED, "web"), Changes::WORK_FILES);
            for path in ["src", "web/src", "webs", "web/deps/jsx", "targets"] {
                for action in [
                    ACTION_ADDED,
                    ACTION_REMOVED,
                    ACTION_MODIFIED,
                    ACTION_RENAMED_OLD,
                    ACTION_RENAMED_NEW,
                ] {
                    assert_eq!(
                        at(action, path),
                        Changes::WORK_FILES,
                        "{root} {path} {action}"
                    );
                }
            }
            for action in [ACTION_ADDED, ACTION_RENAMED_NEW] {
                assert_eq!(at(action, "target/x"), Changes::NONE);
                assert_eq!(at(action, "web/deps/js/x"), Changes::NONE);
            }
        }
        // The git dir and the work tree itself keep their own class.
        let at = |action, path: &str| record_changes(action, Path::new(path), &normal, &ignored);
        assert_eq!(at(ACTION_RENAMED_NEW, "/r"), Changes::RESCAN);
        assert_eq!(at(ACTION_ADDED, "/r/.git"), Changes::RESCAN);
        // With nothing listed, nothing is above a listed folder.
        let none = IgnoredDirs::default();
        assert_eq!(
            record_changes(ACTION_ADDED, Path::new("/r/web"), &normal, &none),
            Changes::WORK_FILES
        );
    }

    /// The same records as Windows hands them: a verbatim drive path, names joined with `\`.
    #[cfg(windows)]
    #[test]
    fn a_folder_above_a_listed_folder_in_windows_path_forms() {
        let root = PathBuf::from(r"\\?\C:\r");
        let c = Classifier::new(Some(root.clone()), root.join(".git"), root.join(".git"));
        let ignored = IgnoredDirs::new([PathBuf::from(r"web\node_modules")]);
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        let buf = chain(&[
            (ACTION_RENAMED_OLD, "web"),
            (ACTION_RENAMED_NEW, "app"),
            (ACTION_MODIFIED, r"web\node_modules"),
        ]);
        let mut seen = Vec::new();
        walk(&buf, |action, name| {
            seen.push(record_changes(
                action,
                &root.join(record_path(name)),
                &c,
                &ignored,
            ))
        })
        .unwrap();
        assert_eq!(seen, [rules, Changes::WORK_FILES, Changes::NONE]);
    }

    #[test]
    fn an_empty_name_is_allowed() {
        let (seen, result) = names(&record(0, 3, ""));
        assert_eq!(result, Ok(()));
        assert_eq!(seen, [(3, String::new())]);
    }
}
