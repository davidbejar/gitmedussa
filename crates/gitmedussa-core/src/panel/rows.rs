//! The flat list of rows the panel draws.

use super::filter::FilterResult;
use super::fold::{FoldKey, FoldState};
use super::model::{NodeKind, PanelEntry, PanelModel, Section, Tree};
use super::tracking::{AheadBehind, Tracking, UpstreamState};
use crate::oid::ObjectId;

/// What a row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A section header: LOCAL, REMOTE, STASHES or TAGS.
    Section(Section),
    /// The group row of one remote.
    RemoteGroup,
    /// A branch folder.
    Folder,
    /// A local branch.
    Branch,
    /// A remote-tracking branch.
    RemoteBranch,
    /// A tag.
    Tag,
    /// A stash.
    Stash,
    /// The detached HEAD, `HEAD (detached at <short hash>)`.
    DetachedHead,
    /// "No matches": a section that a filter left empty.
    NoMatches,
}

/// One row of the panel, with everything the view needs to draw it and to act on a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelRow {
    /// What the row is.
    pub kind: RowKind,
    /// How far it is indented: 0 for a section header, 1 for what is directly inside a section
    /// (a remote group, a branch, a tag), and one more for each level inside.
    pub depth: u16,
    /// The text: the section title, the remote or folder name, the branch name without its
    /// folders, the tag name, the stash message, `HEAD (detached at ...)`, or "No matches".
    pub label: String,
    /// The count shown on a section, remote group or folder: always the totals, never reduced
    /// by a filter. The detached HEAD is not in the Local total.
    pub count: Option<usize>,
    /// For a row that folds (section, remote group, folder): whether it is open now.
    pub open: Option<bool>,
    /// The tick: the checked-out branch, or the detached HEAD.
    pub is_checked_out: bool,
    /// Commits ahead of and behind the upstream, when they are known (a local branch).
    pub ahead_behind: Option<AheadBehind>,
    /// The branch names an upstream that no longer exists (and has no counts).
    pub upstream_gone: bool,
    /// The commit a click jumps to (branch, tag, stash, detached HEAD).
    pub target: Option<ObjectId>,
    /// The full name that identifies the entry (`feature/x`, `origin/main`, `v1.4.0`).
    pub full_name: Option<String>,
    /// What a click folds or opens (section, remote group, folder).
    pub fold: Option<FoldKey>,
}

/// Turns the model into the rows to draw, in order, and returns them. See [`flatten_into`].
pub fn flatten(
    model: &PanelModel,
    fold: &FoldState,
    filter: &FilterResult,
    tracking: &Tracking,
) -> Vec<PanelRow> {
    let mut rows = Vec::new();
    flatten_into(model, fold, filter, tracking, &mut rows);
    rows
}

/// Like [`flatten`], into a buffer that is cleared first, so a view can reuse it.
///
/// Only rows that are drawn are produced: what is inside a folded section, remote group or
/// folder is skipped without being visited, so the cost follows the rows shown. With a filter
/// on, sections and the containers that hold a match are open by themselves (unless the user
/// chose otherwise while filtering, see [`FoldState::filter_choice`]), refs that do not match
/// are left out, and a section with no match shows one [`RowKind::NoMatches`] row.
pub fn flatten_into(
    model: &PanelModel,
    fold: &FoldState,
    filter: &FilterResult,
    tracking: &Tracking,
    out: &mut Vec<PanelRow>,
) {
    out.clear();
    for section in Section::ALL {
        let key = FoldKey::Section(section);
        let open = is_open(fold, filter, &key);
        out.push(PanelRow {
            count: Some(model.count(section)),
            open: Some(open),
            fold: Some(key),
            ..row(RowKind::Section(section), 0, section.title())
        });
        if !open {
            continue;
        }
        if filter.section_is_empty(section) {
            out.push(row(RowKind::NoMatches, 1, "No matches"));
            continue;
        }
        match section {
            Section::Local => {
                if let Some(head) = model
                    .detached
                    .as_ref()
                    .filter(|_| filter.detached_visible())
                {
                    out.push(PanelRow {
                        is_checked_out: true,
                        target: Some(head.target),
                        full_name: Some(head.full_name.clone()),
                        ..row(RowKind::DetachedHead, 1, &head.display)
                    });
                }
                push_tree(
                    out,
                    &model.local,
                    Walk {
                        remote: None,
                        base: 1,
                        fold,
                        filter,
                        tracking: Some(tracking),
                    },
                    |i| filter.local_visible(i),
                );
            }
            Section::Remote => {
                for (g, group) in model.remotes.iter().enumerate() {
                    if !filter.remote_group_visible(g) {
                        continue;
                    }
                    let key = FoldKey::Remote(group.name.clone());
                    let open = is_open(fold, filter, &key);
                    out.push(PanelRow {
                        count: Some(group.tree.branch_count()),
                        open: Some(open),
                        fold: Some(key),
                        ..row(RowKind::RemoteGroup, 1, &group.name)
                    });
                    if open {
                        push_tree(
                            out,
                            &group.tree,
                            Walk {
                                remote: Some(&group.name),
                                base: 2,
                                fold,
                                filter,
                                tracking: None,
                            },
                            |i| filter.remote_visible(g, i),
                        );
                    }
                }
            }
            Section::Stashes => {
                for (i, e) in model.stashes.iter().enumerate() {
                    if filter.stash_visible(i) {
                        out.push(entry_row(RowKind::Stash, 1, e));
                    }
                }
            }
            Section::Tags => {
                for (i, e) in model.tags.iter().enumerate() {
                    if filter.tag_visible(i) {
                        out.push(entry_row(RowKind::Tag, 1, e));
                    }
                }
            }
        }
    }
}

/// A row with nothing but its kind, depth and label.
fn row(kind: RowKind, depth: u16, label: &str) -> PanelRow {
    PanelRow {
        kind,
        depth,
        label: label.to_string(),
        count: None,
        open: None,
        is_checked_out: false,
        ahead_behind: None,
        upstream_gone: false,
        target: None,
        full_name: None,
        fold: None,
    }
}

fn entry_row(kind: RowKind, depth: u16, entry: &PanelEntry) -> PanelRow {
    PanelRow {
        is_checked_out: entry.is_checked_out,
        target: Some(entry.target),
        full_name: Some(entry.full_name.clone()),
        ..row(kind, depth, &entry.display)
    }
}

/// Whether a section, group or folder is open: the user's fold state, or while filtering open
/// unless the user closed it during the filter.
fn is_open(fold: &FoldState, filter: &FilterResult, key: &FoldKey) -> bool {
    if filter.is_active() {
        fold.filter_choice(key).unwrap_or(true)
    } else {
        fold.is_open(key)
    }
}

/// What a tree walk needs besides the tree.
struct Walk<'a> {
    remote: Option<&'a str>,
    base: u16,
    fold: &'a FoldState,
    filter: &'a FilterResult,
    tracking: Option<&'a Tracking>,
}

/// Adds the rows of a tree: visible nodes only, and nothing from inside a closed folder.
fn push_tree(
    out: &mut Vec<PanelRow>,
    tree: &Tree,
    walk: Walk<'_>,
    visible: impl Fn(usize) -> bool,
) {
    let nodes = tree.nodes();
    let mut i = 0;
    while i < nodes.len() {
        let node = &nodes[i];
        if !visible(i) {
            i = node.end();
            continue;
        }
        let depth = walk.base + node.depth;
        match &node.kind {
            NodeKind::Folder(folder) => {
                let key = FoldKey::Folder {
                    remote: walk.remote.map(str::to_string),
                    path: folder.path.clone(),
                };
                let open = is_open(walk.fold, walk.filter, &key);
                out.push(PanelRow {
                    count: Some(folder.refs),
                    open: Some(open),
                    fold: Some(key),
                    ..row(RowKind::Folder, depth, &folder.label)
                });
                i = if open { i + 1 } else { node.end() };
            }
            NodeKind::Ref(entry) => {
                let kind = if walk.remote.is_some() {
                    RowKind::RemoteBranch
                } else {
                    RowKind::Branch
                };
                let mut r = entry_row(kind, depth, entry);
                match walk.tracking.and_then(|t| t.state(&entry.full_name)) {
                    Some(UpstreamState::Counts(counts)) => r.ahead_behind = Some(counts),
                    Some(UpstreamState::Gone) => r.upstream_gone = true,
                    Some(UpstreamState::NotCounted) | None => {}
                }
                out.push(r);
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{filter_model, UpstreamState};
    use crate::refs::{GitRef, RefKind};

    fn oid(c: char) -> ObjectId {
        ObjectId::from_hex(&c.to_string().repeat(40)).unwrap()
    }

    fn r(kind: RefKind, name: &str, c: char, checked_out: bool) -> GitRef {
        GitRef {
            kind,
            name: name.to_string(),
            target: oid(c),
            is_checked_out: checked_out,
        }
    }

    fn model() -> PanelModel {
        let refs = [
            r(RefKind::LocalBranch, "main", 'a', true),
            r(RefKind::LocalBranch, "feature/offline-sync", 'b', false),
            r(RefKind::LocalBranch, "feature/ui/dark", 'c', false),
            r(RefKind::LocalBranch, "zeta", 'd', false),
            r(RefKind::RemoteBranch, "origin/main", 'a', false),
            r(
                RefKind::RemoteBranch,
                "origin/feature/offline-sync",
                'b',
                false,
            ),
            r(RefKind::RemoteBranch, "origin/HEAD", 'a', false),
            r(RefKind::RemoteBranch, "upstream/dev", 'e', false),
            r(RefKind::Tag, "v1.3.0", 'a', false),
            r(RefKind::Tag, "v1.4.0", 'b', false),
        ];
        let mut model = PanelModel::build(&refs, &["origin".into(), "upstream".into()]);
        model.set_stashes(vec![crate::panel::PanelEntry::stash(
            "stash@{0}".into(),
            "WIP on main".into(),
            oid('f'),
        )]);
        model
    }

    /// `depth label` per row, with `/` after folders, `*` after a ticked row, and `(n)` counts.
    fn show(rows: &[PanelRow]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let mut s = format!("{}{}", "  ".repeat(row.depth as usize), row.label);
                if let Some(n) = row.count {
                    s += &format!(" ({n})");
                }
                match row.open {
                    Some(true) => s += " v",
                    Some(false) => s += " >",
                    None => {}
                }
                if row.is_checked_out {
                    s += " *";
                }
                s
            })
            .collect()
    }

    fn rows(model: &PanelModel, fold: &FoldState, filter: &str) -> Vec<PanelRow> {
        flatten(
            model,
            fold,
            &filter_model(model, filter),
            &Tracking::empty(),
        )
    }

    #[test]
    fn the_start_state_shows_local_open_with_its_folders_and_the_rest_folded() {
        let model = model();
        let got = show(&rows(&model, &FoldState::new(), ""));
        assert_eq!(
            got,
            [
                "LOCAL (4) v",
                "  feature (2) v",
                "    ui (1) v",
                "      dark",
                "    offline-sync",
                "  main *",
                "  zeta",
                "REMOTE (3) >",
                "STASHES (1) >",
                "TAGS (2) >",
            ]
        );
    }

    #[test]
    fn opening_remote_shows_its_groups_open_and_their_folders_closed() {
        let model = model();
        let mut fold = FoldState::new();
        fold.set_open(FoldKey::Section(Section::Remote), true, false);
        let got = show(&rows(&model, &fold, ""));
        let remote: Vec<_> = got
            .iter()
            .skip_while(|s| !s.starts_with("REMOTE"))
            .take_while(|s| !s.starts_with("STASHES"))
            .cloned()
            .collect();
        assert_eq!(
            remote,
            [
                "REMOTE (3) v",
                "  origin (2) v",
                "    feature (1) >",
                "    main",
                "  upstream (1) v",
                "    dev",
            ]
        );
    }

    #[test]
    fn a_folded_folder_hides_what_is_inside_and_a_folded_section_hides_its_rows() {
        let model = model();
        let mut fold = FoldState::new();
        fold.set_open(
            FoldKey::Folder {
                remote: None,
                path: "feature".into(),
            },
            false,
            false,
        );
        fold.set_open(FoldKey::Section(Section::Tags), true, false);
        fold.set_open(FoldKey::Section(Section::Stashes), true, false);
        let got = show(&rows(&model, &fold, ""));
        assert_eq!(
            got,
            [
                "LOCAL (4) v",
                "  feature (2) >",
                "  main *",
                "  zeta",
                "REMOTE (3) >",
                "STASHES (1) v",
                "  WIP on main",
                "TAGS (2) v",
                "  v1.4.0",
                "  v1.3.0",
            ]
        );
    }

    #[test]
    fn a_detached_head_is_the_first_row_of_local_ticked_and_not_counted() {
        let mut refs = vec![
            r(RefKind::LocalBranch, "main", 'a', false),
            r(RefKind::Head, "HEAD", 'e', false),
        ];
        refs.push(r(RefKind::LocalBranch, "dev", 'b', false));
        let model = PanelModel::build(&refs, &[]);
        let got = rows(&model, &FoldState::new(), "");
        assert_eq!(
            show(&got)[..4],
            [
                "LOCAL (2) v",
                "  HEAD (detached at eeeeeee) *",
                "  dev",
                "  main"
            ]
        );
        assert_eq!(got[1].kind, RowKind::DetachedHead);
        assert_eq!(got[1].target, Some(oid('e')));
        assert!(got[1].fold.is_none());
        assert!(!got[2].is_checked_out);
    }

    #[test]
    fn rows_carry_what_a_click_needs() {
        let model = model();
        let rows = rows(&model, &FoldState::new(), "");
        let by_label = |label: &str| rows.iter().find(|r| r.label == label).unwrap();
        let main = by_label("main");
        assert_eq!(main.kind, RowKind::Branch);
        assert_eq!(main.full_name.as_deref(), Some("main"));
        assert_eq!(main.target, Some(oid('a')));
        assert!(main.fold.is_none());
        let nested = by_label("offline-sync");
        assert_eq!(nested.full_name.as_deref(), Some("feature/offline-sync"));
        assert_eq!(nested.target, Some(oid('b')));
        let folder = by_label("ui");
        assert_eq!(folder.kind, RowKind::Folder);
        assert_eq!(
            folder.fold,
            Some(FoldKey::Folder {
                remote: None,
                path: "feature/ui".into()
            })
        );
        assert_eq!(folder.target, None);
        let section = &rows[0];
        assert_eq!(section.kind, RowKind::Section(Section::Local));
        assert_eq!(section.fold, Some(FoldKey::Section(Section::Local)));
        assert_eq!(section.depth, 0);
    }

    #[test]
    fn remote_branches_tags_and_stashes_have_their_own_kinds_and_full_names() {
        let model = model();
        let mut fold = FoldState::new();
        for s in [Section::Remote, Section::Stashes, Section::Tags] {
            fold.set_open(FoldKey::Section(s), true, false);
        }
        fold.set_open(
            FoldKey::Folder {
                remote: Some("origin".into()),
                path: "feature".into(),
            },
            true,
            false,
        );
        let rows = rows(&model, &fold, "");
        let find = |name: &str| rows.iter().find(|r| r.full_name.as_deref() == Some(name));
        let nested = find("origin/feature/offline-sync").unwrap();
        assert_eq!((nested.kind, nested.depth), (RowKind::RemoteBranch, 3));
        assert_eq!(nested.label, "offline-sync");
        let group = rows
            .iter()
            .find(|r| r.kind == RowKind::RemoteGroup)
            .unwrap();
        assert_eq!(group.fold, Some(FoldKey::Remote("origin".into())));
        assert_eq!(group.depth, 1);
        assert_eq!(find("v1.4.0").unwrap().kind, RowKind::Tag);
        let stash = find("stash@{0}").unwrap();
        assert_eq!(
            (stash.kind, stash.label.as_str()),
            (RowKind::Stash, "WIP on main")
        );
        assert_eq!(stash.target, Some(oid('f')));
        assert!(find("origin/HEAD").is_none());
    }

    #[test]
    fn ahead_behind_and_gone_come_from_the_tracking_result() {
        let model = model();
        let mut tracking = Tracking::empty();
        tracking.insert_for_test(
            "main",
            UpstreamState::Counts(AheadBehind {
                ahead: 1,
                behind: 2,
            }),
        );
        tracking.insert_for_test("zeta", UpstreamState::Gone);
        tracking.insert_for_test("feature/ui/dark", UpstreamState::NotCounted);
        let filter = filter_model(&model, "");
        let rows = flatten(&model, &FoldState::new(), &filter, &tracking);
        let by_label = |label: &str| rows.iter().find(|r| r.label == label).unwrap();
        assert_eq!(
            by_label("main").ahead_behind,
            Some(AheadBehind {
                ahead: 1,
                behind: 2
            })
        );
        assert!(!by_label("main").upstream_gone);
        assert_eq!(by_label("zeta").ahead_behind, None);
        assert!(by_label("zeta").upstream_gone);
        assert_eq!(by_label("dark").ahead_behind, None);
        assert!(!by_label("dark").upstream_gone);
        assert_eq!(by_label("offline-sync").ahead_behind, None);
    }

    #[test]
    fn a_filter_opens_what_holds_a_match_and_keeps_the_totals() {
        let model = model();
        let got = show(&rows(&model, &FoldState::new(), "offline"));
        assert_eq!(
            got,
            [
                "LOCAL (4) v",
                "  feature (2) v",
                "    offline-sync",
                "REMOTE (3) v",
                "  origin (2) v",
                "    feature (1) v",
                "      offline-sync",
                "STASHES (1) v",
                "  No matches",
                "TAGS (2) v",
                "  No matches",
            ]
        );
    }

    #[test]
    fn a_section_with_no_match_says_no_matches_even_when_folded() {
        let model = model();
        let got = rows(&model, &FoldState::new(), "v1.4");
        assert_eq!(
            show(&got),
            [
                "LOCAL (4) v",
                "  No matches",
                "REMOTE (3) v",
                "  No matches",
                "STASHES (1) v",
                "  No matches",
                "TAGS (2) v",
                "  v1.4.0",
            ]
        );
        assert_eq!(got[1].kind, RowKind::NoMatches);
        assert_eq!(got[1].depth, 1);
    }

    #[test]
    fn stash_rows_keep_the_order_given_with_and_without_a_filter() {
        let mut model = PanelModel::build(&[], &[]);
        model.set_stashes(vec![
            crate::panel::PanelEntry::stash("stash@{0}".into(), "zeta".into(), oid('f')),
            crate::panel::PanelEntry::stash("stash@{1}".into(), "alpha".into(), oid('e')),
            crate::panel::PanelEntry::stash("stash@{2}".into(), "mid".into(), oid('d')),
        ]);
        let mut fold = FoldState::new();
        fold.set_open(FoldKey::Section(Section::Stashes), true, false);
        let labels = |filter: &str| -> Vec<String> {
            rows(&model, &fold, filter)
                .into_iter()
                .filter(|r| r.kind == RowKind::Stash)
                .map(|r| r.label)
                .collect()
        };
        assert_eq!(labels(""), ["zeta", "alpha", "mid"]);
        // "a" matches the message of zeta and alpha, and nothing of mid.
        assert_eq!(labels("a"), ["zeta", "alpha"]);
        assert_eq!(labels("stash@{"), ["zeta", "alpha", "mid"]);
    }

    #[test]
    fn a_choice_made_while_filtering_closes_a_section_or_folder() {
        let model = model();
        let mut fold = FoldState::new();
        fold.set_open(FoldKey::Section(Section::Remote), false, true);
        fold.set_open(
            FoldKey::Folder {
                remote: None,
                path: "feature".into(),
            },
            false,
            true,
        );
        let got = show(&rows(&model, &fold, "offline"));
        assert_eq!(got[..3], ["LOCAL (4) v", "  feature (2) >", "REMOTE (3) >"]);
        // The ordinary fold state is untouched, and clearing the choices brings the match back.
        assert!(fold.is_open(&FoldKey::Section(Section::Local)));
        fold.clear_filter();
        let got = show(&rows(&model, &fold, "offline"));
        assert_eq!(
            got[..3],
            ["LOCAL (4) v", "  feature (2) v", "    offline-sync"]
        );
    }

    #[test]
    fn a_filter_does_not_change_the_fold_state() {
        let model = model();
        let fold = FoldState::new();
        let _ = rows(&model, &fold, "offline");
        assert!(fold.is_empty());
        assert!(!fold.is_open(&FoldKey::Section(Section::Remote)));
    }

    #[test]
    fn the_buffer_is_reused_and_cleared() {
        let model = model();
        let fold = FoldState::new();
        let filter = FilterResult::inactive();
        let mut buffer = Vec::new();
        flatten_into(&model, &fold, &filter, &Tracking::empty(), &mut buffer);
        let first = buffer.len();
        assert!(first > 0);
        flatten_into(&model, &fold, &filter, &Tracking::empty(), &mut buffer);
        assert_eq!(buffer.len(), first);
    }

    #[test]
    fn a_large_model_flattens_to_the_rows_that_are_open() {
        let refs: Vec<GitRef> = (0..3000)
            .map(|i| {
                let kind = if i % 3 == 0 {
                    RefKind::RemoteBranch
                } else {
                    RefKind::LocalBranch
                };
                let name = if i % 3 == 0 {
                    format!("origin/team{}/b{i}", i % 20)
                } else {
                    format!("team{}/b{i}", i % 20)
                };
                r(kind, &name, 'a', false)
            })
            .collect();
        let model = PanelModel::build(&refs, &["origin".into()]);
        let mut fold = FoldState::new();
        // 4 sections + 20 folders + 2000 local branches.
        assert_eq!(rows(&model, &fold, "").len(), 4 + 20 + 2000);
        fold.set_open(FoldKey::Section(Section::Remote), true, false);
        // + origin group + 20 closed folders.
        assert_eq!(rows(&model, &fold, "").len(), 4 + 20 + 2000 + 1 + 20);
        // A filter that matches one branch shows a few rows only.
        assert_eq!(
            rows(&model, &fold, "origin/team19/b999").len(),
            // LOCAL + none, REMOTE + origin + team19 + branch, STASHES + none, TAGS + none.
            2 + 4 + 2 + 2
        );
    }
}
