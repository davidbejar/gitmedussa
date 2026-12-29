//! The entries of the real finder source, built from plain data, and the ids that name them.
//!
//! Every function here is pure: the window hands over what it already holds in memory (the
//! tabs, the refs the graph loaded, the files the right panel lists) and gets entries back. No
//! Git run, no file system read.

use super::commands::Command;
use super::home::{shorten_home, PathStyle};
use super::source::{Entry, EntryIcon, Group};
use crate::main_window::TabInfo;
use crate::page::PageId;
use crate::shell::left_panel::icons::Icon;
use crate::theme;
use gitmedussa_core::fuzzy::MatchKind;
use gitmedussa_core::panel::cmp_names;
use gitmedussa_core::{ChangeStatus, GitRef, ObjectId, RefKind, Stash};
use gpui::SharedString;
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

impl FileList {
    /// The word in the entry id.
    fn key(self) -> &'static str {
        match self {
            FileList::Commit => "commit",
            FileList::Stash => "stash",
            FileList::Staged => "staged",
            FileList::Unstaged => "unstaged",
            FileList::Untracked => "untracked",
        }
    }

    fn from_key(key: &str) -> Option<FileList> {
        Some(match key {
            "commit" => FileList::Commit,
            "stash" => FileList::Stash,
            "staged" => FileList::Staged,
            "unstaged" => FileList::Unstaged,
            "untracked" => FileList::Untracked,
            _ => return None,
        })
    }

    /// What a row of this list says under its path: the status for a commit or a stash, the
    /// list for the work in progress.
    fn description(self, status: ChangeStatus) -> &'static str {
        match self {
            FileList::Staged => "Staged",
            FileList::Unstaged => "Unstaged",
            FileList::Untracked => "Untracked",
            FileList::Commit | FileList::Stash => match status {
                ChangeStatus::Added => "Added",
                ChangeStatus::Modified => "Modified",
                ChangeStatus::Deleted => "Deleted",
                ChangeStatus::Renamed => "Renamed",
                ChangeStatus::TypeChanged => "Type changed",
            },
        }
    }
}

/// The entries of the open tabs and the recent repositories. A recent repository that is open
/// (its folder is a tab's folder or the top of its work tree) is left out: the tab stands for it.
/// A path that is not valid text is left out too: its id could not name it.
pub(crate) fn repository_entries(
    tabs: &[TabInfo],
    recents: &[PathBuf],
    home: Option<&str>,
) -> Vec<Entry> {
    let shown = |path: &str| shorten_home(path, home, PathStyle::native());
    let mut entries = Vec::with_capacity(tabs.len() + recents.len());
    for (n, tab) in tabs.iter().enumerate() {
        let mut entry = Entry::new(
            format!("repo:{}", tab.id.0),
            tab.title.clone(),
            Group::REPOSITORIES,
        )
        .kind(MatchKind::Path)
        .description(format!(
            "Open tab \u{b7} {}",
            shown(&tab.identity.display().to_string())
        ))
        .icon(EntryIcon::plain(Icon::Repo))
        .order(n as u32);
        if tab.active {
            entry = entry.current();
        }
        entries.push(entry);
    }
    let open = |path: &Path| {
        tabs.iter()
            .any(|tab| tab.path == path || tab.identity == path)
    };
    for (n, recent) in recents.iter().enumerate() {
        let Some(text) = recent.to_str() else {
            continue;
        };
        if open(recent) {
            continue;
        }
        let name = recent
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(text);
        entries.push(
            Entry::new(
                format!("recent:{text}"),
                name.to_string(),
                Group::REPOSITORIES,
            )
            .kind(MatchKind::Path)
            .description(format!("Recent \u{b7} {}", shown(text)))
            .icon(EntryIcon::plain(Icon::Repo))
            .order((tabs.len() + n) as u32),
        );
    }
    entries
}

/// The entries of the refs and the stashes of a repository: the detached HEAD, local branches,
/// remote branches and tags, each kind by name, then the stashes newest first. A remote's own
/// `HEAD` pointer and the stash entries of `refs` are left out (the stashes come from `stashes`).
pub(crate) fn ref_entries(refs: &[GitRef], stashes: &[Stash]) -> Vec<Entry> {
    let mut sorted: Vec<&GitRef> = refs
        .iter()
        .filter(|r| match r.kind {
            RefKind::Stash => false,
            RefKind::RemoteBranch => !r.name.ends_with("/HEAD"),
            _ => true,
        })
        .collect();
    sorted.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| cmp_names(&a.name, &b.name))
    });
    let mut entries = Vec::with_capacity(sorted.len() + stashes.len());
    for r in sorted {
        let order = entries.len() as u32;
        let entry = match r.kind {
            RefKind::Head => Entry::new(
                "ref:HEAD",
                format!("HEAD (detached at {})", r.target.short_hex(7).as_str()),
                Group::BRANCHES,
            )
            .description("Detached HEAD")
            .icon(EntryIcon::new(Icon::Branch, theme::accent()))
            .current(),
            RefKind::LocalBranch => {
                let entry = Entry::new(
                    format!("ref:refs/heads/{}", r.name),
                    r.name.clone(),
                    Group::BRANCHES,
                );
                if r.is_checked_out {
                    entry
                        .description("Checked-out branch")
                        .icon(EntryIcon::new(Icon::Branch, theme::accent()))
                        .current()
                } else {
                    entry
                        .description("Local branch")
                        .icon(EntryIcon::new(Icon::Branch, theme::lane_color(1)))
                }
            }
            RefKind::RemoteBranch => Entry::new(
                format!("ref:refs/remotes/{}", r.name),
                r.name.clone(),
                Group::BRANCHES,
            )
            .description("Remote branch")
            .icon(EntryIcon::new(Icon::Cloud, theme::lane_color(2))),
            RefKind::Tag => Entry::new(
                format!("ref:refs/tags/{}", r.name),
                r.name.clone(),
                Group::BRANCHES,
            )
            .description("Tag")
            .icon(EntryIcon::new(Icon::Tag, theme::lane_color(6))),
            RefKind::Stash => continue,
        };
        entries.push(entry.kind(MatchKind::Name).order(order));
    }
    for stash in stashes {
        let order = entries.len() as u32;
        entries.push(
            Entry::new(
                format!("ref:refs/stash/{}", stash.id.to_hex().as_str()),
                format!(
                    "stash@{{{}}}: {}",
                    stash.index,
                    String::from_utf8_lossy(&stash.message)
                ),
                Group::STASHES,
            )
            .kind(MatchKind::Name)
            .description("Stash")
            .icon(EntryIcon::new(Icon::Stash, theme::lane_color(5)))
            .order(order),
        );
    }
    entries
}

/// The entries of changed files, in the order given.
pub(crate) fn file_entries<'a>(facts: impl IntoIterator<Item = FileFact<'a>>) -> Vec<Entry> {
    facts
        .into_iter()
        .enumerate()
        .map(|(order, fact)| {
            let text = String::from_utf8_lossy(fact.path);
            Entry::new(
                format!("file:{}:{}:{}", fact.list.key(), fact.index, text),
                text.into_owned(),
                Group::FILES,
            )
            .kind(MatchKind::Path)
            .description(SharedString::new_static(fact.list.description(fact.status)))
            .icon(EntryIcon::plain(Icon::Diff))
            .order(order as u32)
        })
        .collect()
}

/// What `id` names, or `None` for any text that names nothing.
pub(crate) fn parse(id: &str) -> Option<Target<'_>> {
    let (kind, rest) = id.split_once(':')?;
    match kind {
        "repo" => rest
            .parse::<u64>()
            .ok()
            .map(|page| Target::Repository(PageId(page))),
        "recent" => (!rest.is_empty()).then(|| Target::Recent(Path::new(rest))),
        "ref" => parse_ref(rest).map(Target::Ref),
        "file" => {
            let (list, rest) = rest.split_once(':')?;
            let (index, path) = rest.split_once(':')?;
            Some(Target::File {
                list: FileList::from_key(list)?,
                index: index.parse().ok()?,
                path: Some(path).filter(|path| !path.is_empty())?,
            })
        }
        "cmd" => Command::from_name(rest).map(Target::Command),
        _ => None,
    }
}

fn parse_ref(rest: &str) -> Option<RefTarget<'_>> {
    let named = |prefix: &str| rest.strip_prefix(prefix).filter(|name| !name.is_empty());
    if rest == "HEAD" {
        Some(RefTarget::Head)
    } else if let Some(name) = named("refs/heads/") {
        Some(RefTarget::Local(name))
    } else if let Some(name) = named("refs/remotes/") {
        Some(RefTarget::Remote(name))
    } else if let Some(name) = named("refs/tags/") {
        Some(RefTarget::Tag(name))
    } else {
        let hex = named("refs/stash/")?;
        ObjectId::from_hex(hex).ok().map(RefTarget::Stash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let entries = repository_entries(&tabs, &[], None);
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
    fn repository_paths_inside_the_home_folder_show_a_tilde() {
        let home = if cfg!(windows) {
            "C:\\h\\anna"
        } else {
            "/h/anna"
        };
        let (open, recent) = if cfg!(windows) {
            ("C:\\h\\anna\\one", "C:\\h\\anna\\two")
        } else {
            ("/h/anna/one", "/h/anna/two")
        };
        let sep = if cfg!(windows) { '\\' } else { '/' };
        let tabs = [tab(1, "one", open, true)];
        let recents = [PathBuf::from(recent)];
        let entries = repository_entries(&tabs, &recents, Some(home));
        assert_eq!(
            entries[0].description.as_deref(),
            Some(format!("Open tab \u{b7} ~{sep}one").as_str())
        );
        assert_eq!(
            entries[1].description.as_deref(),
            Some(format!("Recent \u{b7} ~{sep}two").as_str())
        );
        // The id keeps the full path: it opens the repository.
        assert_eq!(entries[1].id.as_str(), format!("recent:{recent}"));
        // Only the shown line changes: the label that is matched is the folder name.
        assert_eq!(entries[1].label, "two");
    }

    #[test]
    fn a_recent_repository_shows_its_folder_name_and_its_path() {
        let tabs = [tab(1, "one", "~/code/example/one", true)];
        let recents = [PathBuf::from("~/code/example/older")];
        let entries = repository_entries(&tabs, &recents, None);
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
        let entries = repository_entries(&[open], &recents, None);
        assert_eq!(ids(&entries), ["repo:1", "recent:~/code/example/other"]);
    }

    #[test]
    fn recents_keep_their_order() {
        let recents = [
            PathBuf::from("a/x"),
            PathBuf::from("b/y"),
            PathBuf::from("c/z"),
        ];
        let entries = repository_entries(&[], &recents, None);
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
        assert_eq!(
            entries[0].group,
            Group::BRANCHES,
            "a tag stays with the branches"
        );
        assert_eq!(entries[1].group, Group::STASHES);
        assert_eq!(entries[2].group, Group::STASHES);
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
        let repositories = repository_entries(&tabs, &recents, None);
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
    fn a_colon_in_a_path_round_trips_through_the_id() {
        let recents = [
            PathBuf::from("C:\\code\\proj"),
            PathBuf::from("~/code/odd:name"),
        ];
        let entries = repository_entries(&[], &recents, None);
        for (entry, recent) in entries.iter().zip(&recents) {
            assert_eq!(
                parse(entry.id.as_str()),
                Some(Target::Recent(recent.as_path())),
                "{:?}",
                entry.id
            );
        }
        let files = file_entries([
            FileFact {
                list: FileList::Commit,
                index: 3,
                path: b"a:b.txt",
                status: ChangeStatus::Added,
            },
            FileFact {
                list: FileList::Staged,
                index: 0,
                path: b":::",
                status: ChangeStatus::Added,
            },
        ]);
        assert_eq!(
            parse(files[0].id.as_str()),
            Some(Target::File {
                list: FileList::Commit,
                index: 3,
                path: "a:b.txt"
            })
        );
        assert_eq!(
            parse(files[1].id.as_str()),
            Some(Target::File {
                list: FileList::Staged,
                index: 0,
                path: ":::"
            })
        );
        let refs = [git_ref(RefKind::Tag, "v:1", 3, false)];
        let entries = ref_entries(&refs, &[]);
        assert_eq!(
            parse(entries[0].id.as_str()),
            Some(Target::Ref(RefTarget::Tag("v:1")))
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

    /// Building every entry of a large state: 40 tabs and 100 recents, 600 refs and 50 stashes,
    /// 5,000 changed files. Built in the finder's open, so it must be a few milliseconds. Run in
    /// release for the figure; in a debug build it is printed and nothing is asserted.
    #[test]
    fn the_entries_of_a_large_state_are_built_in_a_few_milliseconds() {
        let tabs: Vec<TabInfo> = (0..40)
            .map(|n| tab(n, &format!("repo-{n}"), &format!("code/repo-{n}"), n == 3))
            .collect();
        let recents: Vec<PathBuf> = (0..100)
            .map(|n| format!("old/project-{n}").into())
            .collect();
        let mut refs: Vec<GitRef> = (0..600)
            .map(|n| {
                let kind = match n % 3 {
                    0 => RefKind::LocalBranch,
                    1 => RefKind::RemoteBranch,
                    _ => RefKind::Tag,
                };
                git_ref(kind, &format!("feature/topic-{n}-offline-sync"), 1, n == 0)
            })
            .collect();
        refs.sort_by(|a, b| a.name.cmp(&b.name));
        let stashes: Vec<Stash> = (0..50).map(|n| stash(n as u8, n, "WIP on main")).collect();
        let paths: Vec<String> = (0..5000)
            .map(|n| format!("crates/module{}/src/component_{n}.rs", n / 40))
            .collect();
        let started = std::time::Instant::now();
        let facts = paths.iter().enumerate().map(|(index, path)| FileFact {
            list: FileList::Commit,
            index,
            path: path.as_bytes(),
            status: ChangeStatus::Modified,
        });
        let total = repository_entries(&tabs, &recents, None).len()
            + ref_entries(&refs, &stashes).len()
            + file_entries(facts).len();
        let took = started.elapsed();
        println!("finder entries, {total} of them: {took:?}");
        assert!(total > 5_700);
        if !cfg!(debug_assertions) {
            assert!(took < std::time::Duration::from_millis(15), "took {took:?}");
        }
    }
}
