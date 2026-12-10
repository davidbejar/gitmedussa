//! The entries of the real finder source, built from plain data, and the ids that name them.
//!
//! Every function here is pure: the window hands over what it already holds in memory (the
//! tabs, the refs the graph loaded, the files the right panel lists) and gets entries back. No
//! Git run, no file system read.

use super::commands::Command;
use super::source::Entry;
use crate::main_window::TabInfo;
use crate::page::PageId;
use gitmedussa_core::{ChangeStatus, GitRef, ObjectId, Stash};
use std::path::{Path, PathBuf};

/// Which list of the right panel a file entry came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileList {
    /// The files of the selected commit.
    Commit,
    /// The files of the selected stash.
    Stash,
    /// The staged files of the work in progress.
    Staged,
    /// The unstaged files of the work in progress.
    Unstaged,
    /// The untracked files of the work in progress.
    Untracked,
}

/// One changed file, as the right panel lists it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FileFact<'a> {
    pub(crate) list: FileList,
    /// The place in the panel's own list.
    pub(crate) index: usize,
    pub(crate) path: &'a [u8],
    pub(crate) status: ChangeStatus,
}

/// What an entry id names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target<'a> {
    /// An open tab.
    Repository(PageId),
    /// A recent repository, by its folder.
    Recent(&'a Path),
    /// A branch, tag, stash or the detached HEAD.
    Ref(RefTarget<'a>),
    /// A changed file: its list, its place there and its path as text.
    File {
        list: FileList,
        index: usize,
        path: &'a str,
    },
    /// A command.
    Command(Command),
}

/// A ref an entry id names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RefTarget<'a> {
    Head,
    Local(&'a str),
    Remote(&'a str),
    Tag(&'a str),
    Stash(ObjectId),
}

/// The entries of the open tabs and the recent repositories.
pub(crate) fn repository_entries(_tabs: &[TabInfo], _recents: &[PathBuf]) -> Vec<Entry> {
    Vec::new()
}

/// The entries of the refs and the stashes of a repository.
pub(crate) fn ref_entries(_refs: &[GitRef], _stashes: &[Stash]) -> Vec<Entry> {
    Vec::new()
}

/// The entries of changed files.
pub(crate) fn file_entries<'a>(_facts: impl IntoIterator<Item = FileFact<'a>>) -> Vec<Entry> {
    Vec::new()
}

/// What `id` names, or `None` for any text that names nothing.
pub(crate) fn parse(_id: &str) -> Option<Target<'_>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finder::source::Group;
    use gitmedussa_core::fuzzy::MatchKind;
    use gitmedussa_core::RefKind;

    fn oid(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn tab(n: u64, title: &str, path: &str, active: bool) -> TabInfo {
        TabInfo {
            id: PageId(n),
            path: PathBuf::from(path),
            identity: PathBuf::from(path),
            title: title.to_string().into(),
            active,
            started: true,
        }
    }

    fn git_ref(kind: RefKind, name: &str, target: u8, checked_out: bool) -> GitRef {
        GitRef {
            kind,
            name: name.to_string(),
            target: oid(target),
            is_checked_out: checked_out,
        }
    }

    fn stash(n: u8, index: usize, message: &str) -> Stash {
        Stash {
            id: oid(n),
            index,
            message: message.as_bytes().into(),
            time: 0,
            branch: None,
            base: oid(1),
            index_commit: oid(2),
            untracked_commit: None,
        }
    }

    fn ids(entries: &[Entry]) -> Vec<String> {
        entries.iter().map(|e| e.id.as_str().to_string()).collect()
    }

    fn labels(entries: &[Entry]) -> Vec<String> {
        entries.iter().map(|e| e.label.to_string()).collect()
    }

    // ---- repositories ---------------------------------------------------------------------

    #[test]
    fn open_tabs_come_first_in_tab_order_with_the_active_one_current() {
        let tabs = [
            tab(4, "one", "~/code/example/one", false),
            tab(9, "two", "~/code/example/two", true),
        ];
        let entries = repository_entries(&tabs, &[]);
        assert_eq!(ids(&entries), ["repo:4", "repo:9"]);
        assert_eq!(labels(&entries), ["one", "two"]);
        assert_eq!(
            entries.iter().map(|e| e.current).collect::<Vec<_>>(),
            [false, true]
        );
        for entry in &entries {
            assert_eq!(entry.group, Group::REPOSITORIES);
            assert_eq!(entry.kind, MatchKind::Path);
            assert!(entry.enabled);
        }
        assert_eq!(
            entries[0].description.as_deref(),
            Some("Open tab \u{b7} ~/code/example/one")
        );
    }

    #[test]
    fn a_recent_repository_shows_its_folder_name_and_its_path() {
        let tabs = [tab(1, "one", "~/code/example/one", true)];
        let recents = [PathBuf::from("~/code/example/older")];
        let entries = repository_entries(&tabs, &recents);
        assert_eq!(ids(&entries), ["repo:1", "recent:~/code/example/older"]);
        assert_eq!(entries[1].label, "older");
        assert_eq!(
            entries[1].description.as_deref(),
            Some("Recent \u{b7} ~/code/example/older")
        );
        assert!(!entries[1].current);
        assert!(
            entries[0].order < entries[1].order,
            "tabs rank before recents"
        );
    }

    #[test]
    fn a_recent_repository_that_is_open_is_listed_once_as_open() {
        let mut open = tab(1, "one", "~/code/example/one/sub", true);
        open.identity = PathBuf::from("~/code/example/one");
        let recents = [
            PathBuf::from("~/code/example/one"),
            PathBuf::from("~/code/example/one/sub"),
            PathBuf::from("~/code/example/other"),
        ];
        let entries = repository_entries(&[open], &recents);
        assert_eq!(ids(&entries), ["repo:1", "recent:~/code/example/other"]);
    }

    #[test]
    fn recents_keep_their_order() {
        let recents = [
            PathBuf::from("a/x"),
            PathBuf::from("b/y"),
            PathBuf::from("c/z"),
        ];
        let entries = repository_entries(&[], &recents);
        assert_eq!(labels(&entries), ["x", "y", "z"]);
        let orders: Vec<u32> = entries.iter().map(|e| e.order).collect();
        assert!(orders.windows(2).all(|w| w[0] < w[1]), "{orders:?}");
    }

    // ---- refs -----------------------------------------------------------------------------

    #[test]
    fn refs_are_listed_by_kind_then_name_with_the_checked_out_branch_current() {
        let refs = [
            git_ref(RefKind::Tag, "v1.0", 3, false),
            git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
            git_ref(RefKind::RemoteBranch, "origin/HEAD", 2, false),
            git_ref(RefKind::LocalBranch, "main", 2, true),
            git_ref(RefKind::LocalBranch, "develop", 4, false),
            git_ref(RefKind::Stash, "stash@{0}", 5, false),
        ];
        let entries = ref_entries(&refs, &[]);
        assert_eq!(
            ids(&entries),
            [
                "ref:refs/heads/develop",
                "ref:refs/heads/main",
                "ref:refs/remotes/origin/main",
                "ref:refs/tags/v1.0",
            ],
            "a remote's HEAD pointer and the stash ref of the refs are left out"
        );
        assert_eq!(labels(&entries), ["develop", "main", "origin/main", "v1.0"]);
        assert_eq!(
            entries.iter().map(|e| e.current).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        for entry in &entries {
            assert_eq!(entry.group, Group::BRANCHES);
            assert_eq!(entry.kind, MatchKind::Name);
        }
        let orders: Vec<u32> = entries.iter().map(|e| e.order).collect();
        assert!(orders.windows(2).all(|w| w[0] < w[1]), "{orders:?}");
    }

    #[test]
    fn a_tag_and_a_branch_of_one_name_have_two_ids() {
        let refs = [
            git_ref(RefKind::Tag, "v1", 3, false),
            git_ref(RefKind::LocalBranch, "v1", 4, false),
        ];
        let entries = ref_entries(&refs, &[]);
        assert_eq!(ids(&entries), ["ref:refs/heads/v1", "ref:refs/tags/v1"]);
    }

    #[test]
    fn stashes_are_named_by_their_commit_and_listed_after_the_tags() {
        let refs = [git_ref(RefKind::Tag, "v1", 3, false)];
        let stashes = [
            stash(7, 0, "WIP on main: backoff"),
            stash(8, 1, "On main: idea"),
        ];
        let entries = ref_entries(&refs, &stashes);
        let hex = oid(7).to_hex();
        assert_eq!(
            entries[1].id.as_str(),
            format!("ref:refs/stash/{}", hex.as_str())
        );
        assert_eq!(
            labels(&entries),
            [
                "v1",
                "stash@{0}: WIP on main: backoff",
                "stash@{1}: On main: idea"
            ]
        );
        assert_eq!(entries[1].kind, MatchKind::Name);
    }

    #[test]
    fn a_detached_head_is_listed_first() {
        let refs = [
            git_ref(RefKind::LocalBranch, "main", 2, false),
            git_ref(RefKind::Head, "HEAD", 9, false),
        ];
        let entries = ref_entries(&refs, &[]);
        assert_eq!(ids(&entries), ["ref:HEAD", "ref:refs/heads/main"]);
        assert!(
            entries[0].current,
            "the detached HEAD is where the repository is"
        );
        assert!(entries[0].label.starts_with("HEAD (detached at "));
    }

    // ---- files ----------------------------------------------------------------------------

    #[test]
    fn files_are_named_by_their_list_their_place_and_their_path() {
        let facts = [
            FileFact {
                list: FileList::Commit,
                index: 0,
                path: b"src/lib.rs",
                status: ChangeStatus::Modified,
            },
            FileFact {
                list: FileList::Commit,
                index: 1,
                path: b"src/new: file.rs",
                status: ChangeStatus::Added,
            },
        ];
        let entries = file_entries(facts);
        assert_eq!(
            ids(&entries),
            ["file:commit:0:src/lib.rs", "file:commit:1:src/new: file.rs"]
        );
        assert_eq!(labels(&entries), ["src/lib.rs", "src/new: file.rs"]);
        assert_eq!(entries[0].description.as_deref(), Some("Modified"));
        assert_eq!(entries[1].description.as_deref(), Some("Added"));
        for entry in &entries {
            assert_eq!(entry.group, Group::FILES);
            assert_eq!(entry.kind, MatchKind::Path);
        }
        assert!(entries[0].order < entries[1].order);
    }

    #[test]
    fn work_in_progress_files_say_which_list_they_are_in() {
        let facts = [
            FileFact {
                list: FileList::Staged,
                index: 0,
                path: b"a.rs",
                status: ChangeStatus::Modified,
            },
            FileFact {
                list: FileList::Unstaged,
                index: 0,
                path: b"a.rs",
                status: ChangeStatus::Modified,
            },
            FileFact {
                list: FileList::Untracked,
                index: 2,
                path: b"b.rs",
                status: ChangeStatus::Added,
            },
        ];
        let entries = file_entries(facts);
        assert_eq!(
            ids(&entries),
            [
                "file:staged:0:a.rs",
                "file:unstaged:0:a.rs",
                "file:untracked:2:b.rs"
            ]
        );
        assert_eq!(entries[0].description.as_deref(), Some("Staged"));
        assert_eq!(entries[1].description.as_deref(), Some("Unstaged"));
        assert_eq!(entries[2].description.as_deref(), Some("Untracked"));
    }

    #[test]
    fn a_path_that_is_not_utf8_shows_with_replacement_characters() {
        let facts = [FileFact {
            list: FileList::Stash,
            index: 3,
            path: b"caf\xe9.txt",
            status: ChangeStatus::Deleted,
        }];
        let entries = file_entries(facts);
        assert_eq!(entries[0].label, "caf\u{fffd}.txt");
        assert_eq!(entries[0].id.as_str(), "file:stash:3:caf\u{fffd}.txt");
        assert_eq!(entries[0].description.as_deref(), Some("Deleted"));
    }

    // ---- ids ------------------------------------------------------------------------------

    #[test]
    fn every_id_the_builders_make_reads_back() {
        let tabs = [tab(4, "one", "~/code/example/one", true)];
        let recents = [PathBuf::from("~/code/example/older")];
        let repositories = repository_entries(&tabs, &recents);
        assert_eq!(
            parse(repositories[0].id.as_str()),
            Some(Target::Repository(PageId(4)))
        );
        assert_eq!(
            parse(repositories[1].id.as_str()),
            Some(Target::Recent(Path::new("~/code/example/older")))
        );
        let refs = [
            git_ref(RefKind::LocalBranch, "feature/x", 2, false),
            git_ref(RefKind::RemoteBranch, "origin/feature/x", 2, false),
            git_ref(RefKind::Tag, "v1", 3, false),
            git_ref(RefKind::Head, "HEAD", 9, false),
        ];
        let entries = ref_entries(&refs, &[stash(7, 0, "WIP on main: x")]);
        let targets: Vec<_> = entries
            .iter()
            .map(|e| parse(e.id.as_str()).expect("parses"))
            .collect();
        assert_eq!(
            targets,
            [
                Target::Ref(RefTarget::Head),
                Target::Ref(RefTarget::Local("feature/x")),
                Target::Ref(RefTarget::Remote("origin/feature/x")),
                Target::Ref(RefTarget::Tag("v1")),
                Target::Ref(RefTarget::Stash(oid(7))),
            ]
        );
        let files = file_entries([FileFact {
            list: FileList::Unstaged,
            index: 12,
            path: b"a:b/c d.rs",
            status: ChangeStatus::Modified,
        }]);
        assert_eq!(
            parse(files[0].id.as_str()),
            Some(Target::File {
                list: FileList::Unstaged,
                index: 12,
                path: "a:b/c d.rs"
            })
        );
        assert_eq!(
            parse("cmd:refresh"),
            Some(Target::Command(Command::Refresh))
        );
    }

    #[test]
    fn text_that_names_nothing_parses_to_nothing() {
        for id in [
            "",
            ":",
            "repo",
            "repo:",
            "repo:x",
            "repo:-1",
            "repo:99999999999999999999999",
            "recent:",
            "ref:",
            "ref:refs/heads/",
            "ref:refs/stash/nothex",
            "ref:refs/stash/",
            "ref:refs/nothing/x",
            "file:",
            "file:commit",
            "file:commit:x:path",
            "file:commit:1",
            "file:nowhere:1:path",
            "file:commit:1:",
            "cmd:",
            "cmd:nope",
            "branch:main",
            "\u{0}",
        ] {
            assert_eq!(parse(id), None, "{id:?}");
        }
        let long = format!("ref:refs/heads/{}", "x".repeat(100_000));
        assert!(parse(&long).is_some(), "a long name is still a name");
    }

    #[test]
    fn every_command_name_reads_back_and_no_two_are_alike() {
        for command in Command::ALL {
            assert_eq!(Command::from_name(command.name()), Some(command));
        }
        let mut names: Vec<_> = Command::ALL.iter().map(|c| c.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Command::ALL.len());
    }
}
