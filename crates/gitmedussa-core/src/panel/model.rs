//! The panel model: sections, remote groups and branch folders, built from the loaded refs.

use std::cmp::Ordering;
use std::collections::HashMap;

use super::collate::cmp_names;
use super::version::sort_tags_by_name;
use crate::oid::ObjectId;
use crate::refs::{GitRef, RefKind};

/// One of the four sections of the panel, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    /// Local branches.
    Local,
    /// Remote-tracking branches, grouped by remote.
    Remote,
    /// Stashes.
    Stashes,
    /// Tags.
    Tags,
}

impl Section {
    /// The four sections in display order.
    pub const ALL: [Section; 4] = [
        Section::Local,
        Section::Remote,
        Section::Stashes,
        Section::Tags,
    ];

    /// The title on the section row, as in the mockup.
    pub fn title(self) -> &'static str {
        match self {
            Section::Local => "LOCAL",
            Section::Remote => "REMOTE",
            Section::Stashes => "STASHES",
            Section::Tags => "TAGS",
        }
    }
}

/// One branch, tag, stash or detached HEAD in the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelEntry {
    /// What kind of ref it is.
    pub kind: RefKind,
    /// The full name used for matching and for telling entries apart: `feature/offline-sync`,
    /// `origin/main`, `v1.4.0`, `stash@{0}`, `HEAD`.
    pub full_name: String,
    /// The name drawn on the row: the last part of a branch name (`offline-sync`), the whole
    /// tag name, the stash message, or `HEAD (detached at <7 characters>)`.
    pub display: String,
    /// The commit it points to (a tag is peeled to its commit).
    pub target: ObjectId,
    /// True for the checked-out local branch and for the detached HEAD entry.
    pub is_checked_out: bool,
    /// The lower-cased full name, kept only when it differs from `full_name`.
    lower: Option<Box<str>>,
}

impl PanelEntry {
    fn new(
        kind: RefKind,
        full_name: String,
        display: String,
        target: ObjectId,
        is_checked_out: bool,
    ) -> PanelEntry {
        let lower = full_name.to_lowercase();
        let lower = (lower != full_name).then(|| lower.into_boxed_str());
        PanelEntry {
            kind,
            full_name,
            display,
            target,
            is_checked_out,
            lower,
        }
    }

    /// A stash entry, for [`PanelModel::set_stashes`]: `full_name` is `stash@{0}` and the like,
    /// `message` is what the row shows, `target` is the stash's own commit (its row in the graph).
    pub fn stash(full_name: String, message: String, target: ObjectId) -> PanelEntry {
        PanelEntry::new(RefKind::Stash, full_name, message, target, false)
    }

    /// The full name in lower case, for a case-insensitive match.
    pub fn lower_name(&self) -> &str {
        self.lower.as_deref().unwrap_or(&self.full_name)
    }
}

/// A folder in a branch tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The folder's own name: `ui` for `feature/ui`.
    pub label: String,
    /// The path from the top of its tree: `feature/ui`. It is the key of the folder's fold state.
    pub path: String,
    /// How many branches the folder holds, at any depth.
    pub refs: usize,
}

/// What a tree node is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// A folder.
    Folder(Folder),
    /// A branch.
    Ref(PanelEntry),
}

/// One node of a [`Tree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// How deep it is inside its tree: 0 for the top level.
    pub depth: u16,
    /// A folder or a branch.
    pub kind: NodeKind,
    /// The index of the enclosing folder, `u32::MAX` at the top level.
    pub(crate) parent: u32,
    /// The index one past the last node inside this one (its own index plus one for a branch).
    pub(crate) end: u32,
}

/// No parent: a node at the top of its tree.
pub(crate) const NO_PARENT: u32 = u32::MAX;

impl Node {
    /// The index one past the last node inside this one.
    pub fn end(&self) -> usize {
        self.end as usize
    }
}

/// Branches in folders: a flat list in display order (a folder, then what is inside it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
    branches: usize,
}

impl Tree {
    /// The nodes in display order; a folder's contents follow it, up to [`Node::end`].
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// How many branches the tree holds, folders not counted.
    pub fn branch_count(&self) -> usize {
        self.branches
    }
}

/// The branches of one remote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteGroup {
    /// The remote's name: `origin`, or `my/fork`.
    pub name: String,
    /// Its branches, named without the remote (`feature/x`).
    pub tree: Tree,
}

/// The totals of the four sections. The detached HEAD is not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelCounts {
    /// Local branches.
    pub local: usize,
    /// Remote-tracking branches, of all remotes.
    pub remote: usize,
    /// Stashes.
    pub stashes: usize,
    /// Tags.
    pub tags: usize,
}

/// Everything the panel shows, sorted and grouped. Rebuilt on every refresh.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelModel {
    /// The detached HEAD, shown at the top of Local and not counted.
    pub detached: Option<PanelEntry>,
    /// Local branches in folders.
    pub local: Tree,
    /// One group per remote, by name.
    pub remotes: Vec<RemoteGroup>,
    /// Tags, highest version first.
    pub tags: Vec<PanelEntry>,
    /// Stashes, in the order given to [`PanelModel::set_stashes`] (newest first).
    pub stashes: Vec<PanelEntry>,
}

impl PanelModel {
    /// Builds the model from the loaded refs and the configured remote names.
    ///
    /// - Local branches go into folders by `/` in the name, folders before branches, every
    ///   level sorted by [`cmp_names`].
    /// - A remote-tracking branch belongs to the longest configured remote name that is followed
    ///   by `/` (so `my/fork/dev` belongs to `my/fork` when both `my` and `my/fork` exist). A ref
    ///   of a remote that is not configured (a stale one) is grouped by the part before its first
    ///   `/`, or by its whole name when it has none. Every configured remote has a group, even
    ///   without branches. A remote's own `HEAD` pointer is left out.
    /// - Tags are sorted by version, see [`tag_order`](super::tag_order).
    /// - A detached HEAD becomes [`PanelModel::detached`]; stashes in `refs` are ignored (see
    ///   [`PanelModel::set_stashes`]).
    pub fn build(refs: &[GitRef], remotes: &[String]) -> PanelModel {
        let mut model = PanelModel::default();
        let mut locals: Vec<(String, PanelEntry)> = Vec::new();
        let mut groups: Vec<(String, Vec<(String, PanelEntry)>)> =
            remotes.iter().map(|r| (r.clone(), Vec::new())).collect();
        let mut group_of: HashMap<String, usize> = groups
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), i))
            .collect();
        for r in refs {
            let entry = |name: &str| {
                PanelEntry::new(
                    r.kind,
                    r.name.clone(),
                    last_part(name).to_string(),
                    r.target,
                    r.is_checked_out,
                )
            };
            match r.kind {
                RefKind::Head => {
                    let short = r.target.short_hex(7);
                    model.detached = Some(PanelEntry::new(
                        RefKind::Head,
                        "HEAD".to_string(),
                        format!("HEAD (detached at {})", short.as_str()),
                        r.target,
                        true,
                    ));
                }
                RefKind::LocalBranch => locals.push((r.name.clone(), entry(&r.name))),
                RefKind::RemoteBranch => {
                    let (remote, rel) = split_remote(&r.name, remotes);
                    if rel == "HEAD" {
                        continue;
                    }
                    let index = *group_of.entry(remote.to_string()).or_insert_with(|| {
                        groups.push((remote.to_string(), Vec::new()));
                        groups.len() - 1
                    });
                    groups[index].1.push((rel.to_string(), entry(rel)));
                }
                RefKind::Tag => model.tags.push(PanelEntry::new(
                    RefKind::Tag,
                    r.name.clone(),
                    r.name.clone(),
                    r.target,
                    false,
                )),
                RefKind::Stash => {}
            }
        }
        model.local = build_tree(locals);
        groups.sort_by(|a, b| cmp_names(&a.0, &b.0));
        model.remotes = groups
            .into_iter()
            .map(|(name, items)| RemoteGroup {
                name,
                tree: build_tree(items),
            })
            .collect();
        sort_tags_by_name(&mut model.tags, |e| e.full_name.as_str());
        model
    }

    /// Sets the stashes (package 2 lists them); keep their order, newest first.
    pub fn set_stashes(&mut self, stashes: Vec<PanelEntry>) {
        self.stashes = stashes;
    }

    /// The totals of the four sections.
    pub fn counts(&self) -> PanelCounts {
        PanelCounts {
            local: self.local.branch_count(),
            remote: self.remotes.iter().map(|g| g.tree.branch_count()).sum(),
            stashes: self.stashes.len(),
            tags: self.tags.len(),
        }
    }

    /// The total of one section.
    pub fn count(&self, section: Section) -> usize {
        let counts = self.counts();
        match section {
            Section::Local => counts.local,
            Section::Remote => counts.remote,
            Section::Stashes => counts.stashes,
            Section::Tags => counts.tags,
        }
    }
}

/// The part of a name after its last `/`.
fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Splits `origin/feature/x` into the remote and the branch. See [`PanelModel::build`].
fn split_remote<'a>(name: &'a str, remotes: &[String]) -> (&'a str, &'a str) {
    let mut best: Option<usize> = None;
    for remote in remotes {
        let len = remote.len();
        let fits = name.len() > len + 1
            && name.as_bytes()[len] == b'/'
            && name.starts_with(remote.as_str())
            && best.is_none_or(|b| len > b);
        if fits {
            best = Some(len);
        }
    }
    match best {
        Some(len) => (&name[..len], &name[len + 1..]),
        None => match name.split_once('/') {
            Some((remote, rel)) => (remote, rel),
            None => (name, name),
        },
    }
}

/// The order of two branch paths: at the first part that differs, a folder comes before a
/// branch, and two of a kind are ordered by [`cmp_names`].
fn cmp_paths(a: &str, b: &str) -> Ordering {
    let mut a = a.split('/').peekable();
    let mut b = b.split('/').peekable();
    loop {
        let (Some(x), Some(y)) = (a.next(), b.next()) else {
            return Ordering::Equal;
        };
        let a_folder = a.peek().is_some();
        let b_folder = b.peek().is_some();
        if x == y {
            match (a_folder, b_folder) {
                (true, false) => return Ordering::Less,
                (false, true) => return Ordering::Greater,
                (false, false) => return Ordering::Equal,
                (true, true) => continue,
            }
        }
        if a_folder != b_folder {
            return if a_folder {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        return cmp_names(x, y);
    }
}

/// Builds the tree of `(path inside the tree, entry)` pairs.
fn build_tree(mut items: Vec<(String, PanelEntry)>) -> Tree {
    items.sort_by(|a, b| cmp_paths(&a.0, &b.0));
    let mut nodes: Vec<Node> = Vec::with_capacity(items.len() + items.len() / 4);
    let mut open: Vec<usize> = Vec::new();
    let mut branches = 0;
    let depth_of = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    for (path, entry) in items {
        let parts: Vec<&str> = path.split('/').collect();
        let folders = parts.len() - 1;
        let mut common = 0;
        while common < open.len() && common < folders {
            let NodeKind::Folder(f) = &nodes[open[common]].kind else {
                break;
            };
            if f.label != parts[common] {
                break;
            }
            common += 1;
        }
        while open.len() > common {
            let at = open.pop().unwrap_or_default();
            nodes[at].end = nodes.len() as u32;
        }
        for (depth, part) in parts.iter().enumerate().take(folders).skip(common) {
            nodes.push(Node {
                depth: depth_of(depth),
                kind: NodeKind::Folder(Folder {
                    label: (*part).to_string(),
                    path: parts[..=depth].join("/"),
                    refs: 0,
                }),
                parent: open.last().map_or(NO_PARENT, |&i| i as u32),
                end: 0,
            });
            open.push(nodes.len() - 1);
        }
        for &at in &open {
            if let NodeKind::Folder(f) = &mut nodes[at].kind {
                f.refs += 1;
            }
        }
        nodes.push(Node {
            depth: depth_of(folders),
            kind: NodeKind::Ref(entry),
            parent: open.last().map_or(NO_PARENT, |&i| i as u32),
            end: nodes.len() as u32 + 1,
        });
        branches += 1;
    }
    for at in open.into_iter().rev() {
        nodes[at].end = nodes.len() as u32;
    }
    Tree { nodes, branches }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(c: char) -> ObjectId {
        ObjectId::from_hex(&c.to_string().repeat(40)).unwrap()
    }

    fn git_ref(kind: RefKind, name: &str, c: char, checked_out: bool) -> GitRef {
        GitRef {
            kind,
            name: name.to_string(),
            target: oid(c),
            is_checked_out: checked_out,
        }
    }

    fn local(name: &str) -> GitRef {
        git_ref(RefKind::LocalBranch, name, 'a', false)
    }

    fn remote(name: &str) -> GitRef {
        git_ref(RefKind::RemoteBranch, name, 'b', false)
    }

    fn tag(name: &str) -> GitRef {
        git_ref(RefKind::Tag, name, 'c', false)
    }

    /// A tree as `(depth, label)` lines, folders with a trailing slash.
    fn shape(tree: &Tree) -> Vec<(u16, String)> {
        tree.nodes()
            .iter()
            .map(|n| match &n.kind {
                NodeKind::Folder(f) => (n.depth, format!("{}/", f.label)),
                NodeKind::Ref(e) => (n.depth, e.display.clone()),
            })
            .collect()
    }

    fn lines(items: &[(u16, &str)]) -> Vec<(u16, String)> {
        items.iter().map(|(d, s)| (*d, s.to_string())).collect()
    }

    fn names(entries: &[PanelEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.full_name.as_str()).collect()
    }

    #[test]
    fn local_branches_nest_by_slash_folders_first_each_level_sorted() {
        let refs = [
            local("main"),
            local("feature/b"),
            local("zeta"),
            local("feature/ui/y"),
            local("Alpha"),
            local("feature/a"),
            local("feature/ui/x"),
            local("bugfix/z"),
        ];
        let model = PanelModel::build(&refs, &[]);
        assert_eq!(
            shape(&model.local),
            lines(&[
                (0, "bugfix/"),
                (1, "z"),
                (0, "feature/"),
                (1, "ui/"),
                (2, "x"),
                (2, "y"),
                (1, "a"),
                (1, "b"),
                (0, "Alpha"),
                (0, "main"),
                (0, "zeta"),
            ])
        );
    }

    #[test]
    fn the_order_does_not_depend_on_the_input_order() {
        let mut refs = vec![
            local("b/x"),
            local("B/y"),
            local("a"),
            local("A"),
            local("b"),
            local("a/z"),
        ];
        let first = PanelModel::build(&refs, &[]);
        assert_eq!(first.local.branch_count(), 6);
        refs.reverse();
        assert_eq!(PanelModel::build(&refs, &[]), first);
    }

    #[test]
    fn every_entry_carries_its_full_name_display_name_and_commit() {
        let refs = [git_ref(
            RefKind::LocalBranch,
            "feature/offline-sync",
            'd',
            false,
        )];
        let model = PanelModel::build(&refs, &[]);
        let NodeKind::Ref(e) = &model.local.nodes()[1].kind else {
            panic!("a branch")
        };
        assert_eq!(e.full_name, "feature/offline-sync");
        assert_eq!(e.display, "offline-sync");
        assert_eq!(e.target, oid('d'));
        assert_eq!(e.kind, RefKind::LocalBranch);
        assert_eq!(e.lower_name(), "feature/offline-sync");
    }

    #[test]
    fn folders_know_their_branch_count_parent_and_end() {
        let refs = [local("a/b/c"), local("a/b/d"), local("a/e"), local("f")];
        let model = PanelModel::build(&refs, &[]);
        let nodes = model.local.nodes();
        // a/ (4 nodes inside: b/, c, d, e), b/ (2 inside), c, d, e, f
        let folder = |i: usize| match &nodes[i].kind {
            NodeKind::Folder(f) => f.clone(),
            NodeKind::Ref(_) => panic!("folder expected"),
        };
        assert_eq!(folder(0).refs, 3);
        assert_eq!(folder(0).path, "a");
        assert_eq!(nodes[0].end(), 5);
        assert_eq!(folder(1).refs, 2);
        assert_eq!(folder(1).path, "a/b");
        assert_eq!(nodes[1].end(), 4);
        assert_eq!(nodes[2].parent, 1);
        assert_eq!(nodes[1].parent, 0);
        assert_eq!(nodes[0].parent, NO_PARENT);
        assert_eq!(nodes[4].parent, 0);
        assert_eq!(nodes[5].parent, NO_PARENT);
        assert_eq!(nodes[5].end(), 6);
        assert_eq!(model.local.branch_count(), 4);
    }

    #[test]
    fn the_checked_out_branch_is_flagged_and_keeps_its_alphabetical_place() {
        let refs = [
            local("main"),
            git_ref(RefKind::LocalBranch, "dev", 'a', true),
            local("zeta"),
        ];
        let model = PanelModel::build(&refs, &[]);
        let flags: Vec<_> = model
            .local
            .nodes()
            .iter()
            .map(|n| match &n.kind {
                NodeKind::Ref(e) => (e.display.as_str(), e.is_checked_out),
                NodeKind::Folder(_) => panic!("no folder"),
            })
            .collect();
        assert_eq!(flags, [("dev", true), ("main", false), ("zeta", false)]);
    }

    #[test]
    fn a_detached_head_is_its_own_entry_and_is_not_counted() {
        let refs = [local("main"), git_ref(RefKind::Head, "HEAD", 'e', false)];
        let model = PanelModel::build(&refs, &[]);
        let head = model.detached.as_ref().expect("a detached entry");
        assert_eq!(head.display, "HEAD (detached at eeeeeee)");
        assert_eq!(head.full_name, "HEAD");
        assert_eq!(head.target, oid('e'));
        assert!(head.is_checked_out);
        assert_eq!(model.counts().local, 1);
        assert_eq!(model.local.branch_count(), 1);
        assert!(PanelModel::build(&[local("main")], &[]).detached.is_none());
    }

    #[test]
    fn remote_branches_group_by_remote_and_nest_inside() {
        let refs = [
            remote("origin/main"),
            remote("upstream/main"),
            remote("origin/feature/x"),
            remote("origin/feature/a"),
        ];
        let model = PanelModel::build(&refs, &["upstream".into(), "origin".into()]);
        let groups: Vec<_> = model.remotes.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(groups, ["origin", "upstream"]);
        assert_eq!(
            shape(&model.remotes[0].tree),
            lines(&[(0, "feature/"), (1, "a"), (1, "x"), (0, "main")])
        );
        let NodeKind::Ref(e) = &model.remotes[0].tree.nodes()[2].kind else {
            panic!("a branch")
        };
        assert_eq!(e.full_name, "origin/feature/x");
        assert_eq!(e.display, "x");
        assert_eq!(e.kind, RefKind::RemoteBranch);
        assert_eq!(model.counts().remote, 4);
    }

    #[test]
    fn a_remote_name_with_a_slash_splits_at_the_longest_configured_name() {
        let refs = [
            remote("my/fork/dev"),
            remote("my/fork/feature/x"),
            remote("my/other"),
            remote("my/fork2/main"),
        ];
        let model = PanelModel::build(&refs, &["my/fork".into(), "my".into(), "my/fork2".into()]);
        let got: Vec<_> = model
            .remotes
            .iter()
            .map(|g| (g.name.as_str(), g.tree.branch_count()))
            .collect();
        assert_eq!(got, [("my", 1), ("my/fork", 2), ("my/fork2", 1)]);
    }

    #[test]
    fn the_remote_head_pointer_is_not_listed_and_not_counted() {
        let refs = [
            remote("origin/HEAD"),
            remote("origin/main"),
            remote("my/fork/HEAD"),
            remote("origin/sub/HEAD"),
        ];
        let model = PanelModel::build(&refs, &["origin".into(), "my/fork".into()]);
        assert_eq!(model.counts().remote, 2);
        let origin = model.remotes.iter().find(|g| g.name == "origin").unwrap();
        assert_eq!(
            shape(&origin.tree),
            lines(&[(0, "sub/"), (1, "HEAD"), (0, "main")])
        );
        let fork = model.remotes.iter().find(|g| g.name == "my/fork").unwrap();
        assert!(fork.tree.nodes().is_empty());
    }

    #[test]
    fn a_ref_of_an_unknown_remote_is_grouped_by_its_first_part() {
        let refs = [remote("gone/main"), remote("gone/x/y"), remote("trunk")];
        let model = PanelModel::build(&refs, &["origin".into()]);
        let got: Vec<_> = model
            .remotes
            .iter()
            .map(|g| (g.name.as_str(), g.tree.branch_count()))
            .collect();
        assert_eq!(got, [("gone", 2), ("origin", 0), ("trunk", 1)]);
    }

    #[test]
    fn a_configured_remote_without_branches_still_has_its_group() {
        let model = PanelModel::build(&[], &["origin".into()]);
        assert_eq!(model.remotes.len(), 1);
        assert_eq!(model.remotes[0].name, "origin");
        assert_eq!(model.counts().remote, 0);
    }

    #[test]
    fn tags_sort_by_version_highest_first() {
        let refs = [
            tag("v1.3.0"),
            tag("latest"),
            tag("v1.4.0-rc.1"),
            tag("v10"),
            tag("v1.4.0"),
            tag("v9"),
        ];
        let model = PanelModel::build(&refs, &[]);
        assert_eq!(
            names(&model.tags),
            ["v10", "v9", "v1.4.0", "v1.4.0-rc.1", "v1.3.0", "latest"]
        );
        assert_eq!(model.tags[0].display, "v10");
        assert_eq!(model.tags[0].target, oid('c'));
        assert_eq!(model.counts().tags, 6);
    }

    #[test]
    fn stashes_are_filled_in_by_another_package_counted_and_kept_in_the_order_given() {
        let mut model = PanelModel::build(&[local("main")], &[]);
        assert_eq!(model.counts().stashes, 0);
        // Newest first, and deliberately not alphabetical by name or by message.
        model.set_stashes(vec![
            PanelEntry::stash("stash@{0}".into(), "zeta".into(), oid('f')),
            PanelEntry::stash("stash@{1}".into(), "alpha".into(), oid('e')),
            PanelEntry::stash("stash@{2}".into(), "mid".into(), oid('d')),
        ]);
        assert_eq!(
            names(&model.stashes),
            ["stash@{0}", "stash@{1}", "stash@{2}"]
        );
        let messages: Vec<_> = model.stashes.iter().map(|e| e.display.as_str()).collect();
        assert_eq!(messages, ["zeta", "alpha", "mid"]);
        assert_eq!(model.stashes[0].kind, RefKind::Stash);
        assert_eq!(model.stashes[1].target, oid('e'));
        assert_eq!(model.count(Section::Stashes), 3);
    }

    #[test]
    fn counts_are_the_totals_of_each_section() {
        let refs = [
            local("a"),
            local("b/c"),
            remote("origin/a"),
            tag("v1"),
            git_ref(RefKind::Stash, "stash@{0}", 'f', false),
        ];
        let model = PanelModel::build(&refs, &["origin".into()]);
        assert_eq!(
            model.counts(),
            PanelCounts {
                local: 2,
                remote: 1,
                stashes: 0,
                tags: 1
            }
        );
        assert_eq!(model.count(Section::Local), 2);
        assert_eq!(model.count(Section::Remote), 1);
        assert_eq!(model.count(Section::Tags), 1);
    }

    #[test]
    fn lower_case_names_are_kept_only_when_they_differ() {
        let model = PanelModel::build(&[tag("v1"), tag("Release")], &[]);
        let release = model
            .tags
            .iter()
            .find(|e| e.full_name == "Release")
            .unwrap();
        assert_eq!(release.lower_name(), "release");
        let v1 = model.tags.iter().find(|e| e.full_name == "v1").unwrap();
        assert_eq!(v1.lower_name(), "v1");
    }
}
