//! The filter box: what a filter text leaves visible.

use super::model::{NodeKind, PanelModel, Section, Tree, NO_PARENT};

/// What a filter leaves visible, as flags beside the model (nothing is copied).
///
/// The flags are indexed like the model: `local_visible(i)` is for `model.local.nodes()[i]`,
/// `remote_visible(g, i)` for node `i` of `model.remotes[g].tree`, `tag_visible(i)` for
/// `model.tags[i]`, and so on. A folder is visible when it holds a match, and then it is to be
/// shown open. With no filter ([`FilterResult::inactive`]) everything is visible. The counts
/// of the sections are the model's totals; [`FilterResult::match_count`] is the matches.
#[derive(Clone, Debug, Default)]
pub struct FilterResult {
    active: bool,
    detached: bool,
    local: Vec<bool>,
    remotes: Vec<Vec<bool>>,
    tags: Vec<bool>,
    stashes: Vec<bool>,
    matches: [usize; 4],
}

impl FilterResult {
    /// No filter: everything is visible.
    pub fn inactive() -> FilterResult {
        FilterResult::default()
    }

    /// True when a filter text is in force.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// True when a filter is on and nothing in `section` matches ("No matches").
    pub fn section_is_empty(&self, section: Section) -> bool {
        self.active && self.match_count(section) == 0
    }

    /// How many entries of `section` match (the detached HEAD counts for Local here).
    pub fn match_count(&self, section: Section) -> usize {
        self.matches[section as usize]
    }

    /// Whether node `index` of the local tree is visible.
    pub fn local_visible(&self, index: usize) -> bool {
        !self.active || self.local[index]
    }

    /// Whether remote group `group` has anything visible.
    pub fn remote_group_visible(&self, group: usize) -> bool {
        !self.active || self.remotes[group].contains(&true)
    }

    /// Whether node `index` of remote group `group`'s tree is visible.
    pub fn remote_visible(&self, group: usize, index: usize) -> bool {
        !self.active || self.remotes[group][index]
    }

    /// Whether tag `index` is visible.
    pub fn tag_visible(&self, index: usize) -> bool {
        !self.active || self.tags[index]
    }

    /// Whether stash `index` is visible.
    pub fn stash_visible(&self, index: usize) -> bool {
        !self.active || self.stashes[index]
    }

    /// Whether the detached HEAD entry is visible.
    pub fn detached_visible(&self) -> bool {
        self.detached || !self.active
    }
}

/// Applies `text` to the model: a case-insensitive "contains" on the full name of every branch,
/// tag and stash (`feature/offline-sync`, `origin/main`, `v1.4.0`), across all sections. A stash
/// also matches on its message. Spaces around the text are ignored; an empty text is no filter.
///
/// The cost is one pass over the refs, with a few allocations that do not depend on how many
/// refs there are: the flags of each tree and list.
pub fn filter_model(model: &PanelModel, text: &str) -> FilterResult {
    let text = text.trim();
    if text.is_empty() {
        return FilterResult::inactive();
    }
    let needle = text.to_lowercase();
    let mut result = FilterResult {
        active: true,
        ..FilterResult::default()
    };
    let (local, local_matches) = mark_tree(&model.local, &needle);
    result.local = local;
    result.detached = model
        .detached
        .as_ref()
        .is_some_and(|e| e.lower_name().contains(&needle));
    result.matches[Section::Local as usize] = local_matches + usize::from(result.detached);
    result.remotes = Vec::with_capacity(model.remotes.len());
    let mut remote_matches = 0;
    for group in &model.remotes {
        let (visible, matches) = mark_tree(&group.tree, &needle);
        result.remotes.push(visible);
        remote_matches += matches;
    }
    result.matches[Section::Remote as usize] = remote_matches;
    result.tags = model
        .tags
        .iter()
        .map(|e| e.lower_name().contains(&needle))
        .collect();
    result.matches[Section::Tags as usize] = result.tags.iter().filter(|&&m| m).count();
    result.stashes = model
        .stashes
        .iter()
        .map(|e| e.lower_name().contains(&needle) || e.display.to_lowercase().contains(&needle))
        .collect();
    result.matches[Section::Stashes as usize] = result.stashes.iter().filter(|&&m| m).count();
    result
}

/// Marks the matching branches of a tree, and the folders that hold one.
fn mark_tree(tree: &Tree, needle: &str) -> (Vec<bool>, usize) {
    let nodes = tree.nodes();
    let mut visible = vec![false; nodes.len()];
    let mut matches = 0;
    for (i, node) in nodes.iter().enumerate() {
        let NodeKind::Ref(entry) = &node.kind else {
            continue;
        };
        if !entry.lower_name().contains(needle) {
            continue;
        }
        visible[i] = true;
        matches += 1;
        let mut parent = node.parent;
        while parent != NO_PARENT && !visible[parent as usize] {
            visible[parent as usize] = true;
            parent = nodes[parent as usize].parent;
        }
    }
    (visible, matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oid::ObjectId;
    use crate::panel::PanelEntry;
    use crate::refs::{GitRef, RefKind};

    fn r(kind: RefKind, name: &str) -> GitRef {
        GitRef {
            kind,
            name: name.to_string(),
            target: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
            is_checked_out: false,
        }
    }

    fn model() -> PanelModel {
        let refs = [
            r(RefKind::LocalBranch, "main"),
            r(RefKind::LocalBranch, "feature/offline-sync"),
            r(RefKind::LocalBranch, "feature/ui/Dark-Mode"),
            r(RefKind::LocalBranch, "bugfix/typo"),
            r(RefKind::RemoteBranch, "origin/main"),
            r(RefKind::RemoteBranch, "origin/feature/offline-sync"),
            r(RefKind::RemoteBranch, "upstream/dev"),
            r(RefKind::Tag, "v1.4.0"),
            r(RefKind::Tag, "v1.3.0"),
        ];
        let mut model = PanelModel::build(&refs, &["origin".into(), "upstream".into()]);
        model.set_stashes(vec![PanelEntry::stash(
            "stash@{0}".into(),
            "WIP on main: Fix caret".into(),
            ObjectId::from_hex(&"b".repeat(40)).unwrap(),
        )]);
        model
    }

    /// The labels of the visible nodes of the local tree.
    fn local_labels(model: &PanelModel, f: &FilterResult) -> Vec<String> {
        model
            .local
            .nodes()
            .iter()
            .enumerate()
            .filter(|(i, _)| f.local_visible(*i))
            .map(|(_, n)| match &n.kind {
                NodeKind::Folder(x) => format!("{}/", x.label),
                NodeKind::Ref(e) => e.display.clone(),
            })
            .collect()
    }

    #[test]
    fn an_empty_or_blank_text_is_no_filter() {
        let model = model();
        for text in ["", "   ", "\t"] {
            let f = filter_model(&model, text);
            assert!(!f.is_active(), "{text:?}");
            assert!(f.local_visible(0));
            assert!(f.tag_visible(1));
            assert!(!f.section_is_empty(Section::Tags));
        }
        assert!(!FilterResult::inactive().is_active());
    }

    #[test]
    fn it_matches_the_full_name_ignoring_case_across_sections() {
        let model = model();
        let f = filter_model(&model, "OFFLINE");
        assert!(f.is_active());
        assert_eq!(local_labels(&model, &f), ["feature/", "offline-sync"]);
        assert_eq!(f.match_count(Section::Local), 1);
        assert_eq!(f.match_count(Section::Remote), 1);
        assert_eq!(f.match_count(Section::Tags), 0);
        assert!(f.section_is_empty(Section::Tags));
        assert!(f.section_is_empty(Section::Stashes));
        assert!(!f.section_is_empty(Section::Local));
        assert!(!f.section_is_empty(Section::Remote));
    }

    #[test]
    fn the_remote_name_is_part_of_the_full_name() {
        let model = model();
        let f = filter_model(&model, "origin/main");
        assert_eq!(f.match_count(Section::Remote), 1);
        assert_eq!(f.match_count(Section::Local), 0);
        // Group `origin` shows, group `upstream` does not.
        let groups: Vec<_> = model.remotes.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(groups, ["origin", "upstream"]);
        assert!(f.remote_group_visible(0));
        assert!(!f.remote_group_visible(1));
        let visible: Vec<_> = (0..model.remotes[0].tree.nodes().len())
            .filter(|&i| f.remote_visible(0, i))
            .collect();
        assert_eq!(visible.len(), 1);
    }

    #[test]
    fn folders_that_hold_a_match_are_visible_so_they_open_and_others_are_not() {
        let model = model();
        let f = filter_model(&model, "dark");
        assert_eq!(local_labels(&model, &f), ["feature/", "ui/", "Dark-Mode"]);
        let f = filter_model(&model, "typo");
        assert_eq!(local_labels(&model, &f), ["bugfix/", "typo"]);
    }

    #[test]
    fn tags_and_stashes_match_too() {
        let model = model();
        let f = filter_model(&model, "v1.4");
        assert_eq!(f.match_count(Section::Tags), 1);
        assert!(f.tag_visible(0), "v1.4.0 sorts first");
        assert!(!f.tag_visible(1));
        let f = filter_model(&model, "caret");
        assert_eq!(f.match_count(Section::Stashes), 1);
        assert!(f.stash_visible(0));
        let f = filter_model(&model, "stash@{");
        assert!(f.stash_visible(0));
    }

    #[test]
    fn the_detached_head_matches_on_head() {
        let mut refs = vec![r(RefKind::LocalBranch, "main")];
        refs.push(r(RefKind::Head, "HEAD"));
        let model = PanelModel::build(&refs, &[]);
        assert!(filter_model(&model, "head").detached_visible());
        assert!(!filter_model(&model, "main").detached_visible());
        assert_eq!(filter_model(&model, "head").match_count(Section::Local), 1);
        assert!(!filter_model(&model, "head").section_is_empty(Section::Local));
    }

    #[test]
    fn nothing_matching_flags_every_section_empty() {
        let model = model();
        let f = filter_model(&model, "zzz");
        for section in Section::ALL {
            assert!(f.section_is_empty(section), "{section:?}");
        }
        assert!(local_labels(&model, &f).is_empty());
    }

    #[test]
    fn non_ascii_names_match_ignoring_case() {
        let model = PanelModel::build(&[r(RefKind::LocalBranch, "Ärger/ÉCOLE")], &[]);
        assert_eq!(filter_model(&model, "école").match_count(Section::Local), 1);
        assert_eq!(filter_model(&model, "ÄRGER").match_count(Section::Local), 1);
    }

    #[test]
    fn spaces_around_the_text_are_ignored() {
        let model = model();
        assert_eq!(
            filter_model(&model, "  typo ").match_count(Section::Local),
            1
        );
    }
}
