//! Which sections, remote groups and folders are open. In memory only.

use std::collections::{HashMap, HashSet};

use super::model::{NodeKind, PanelModel, Section, Tree};

/// What can be folded: a section, a remote group or a branch folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FoldKey {
    /// A section row.
    Section(Section),
    /// A remote group, by remote name.
    Remote(String),
    /// A branch folder: `remote` is `None` for a local folder, `path` is the folder path from
    /// the top of its tree (`feature/ui`).
    Folder {
        /// The remote the folder is in, or `None` for the Local section.
        remote: Option<String>,
        /// The path of the folder, for example `feature/ui`.
        path: String,
    },
}

impl FoldKey {
    /// Whether the thing is open before the user has touched it.
    ///
    /// Local is open with all its folders open; Remote, Stashes and Tags are folded. When the
    /// Remote section is opened its groups are open and the folders inside them are closed
    /// (a decision the roadmap leaves open).
    pub fn default_open(&self) -> bool {
        match self {
            FoldKey::Section(section) => *section == Section::Local,
            FoldKey::Remote(_) => true,
            FoldKey::Folder { remote, .. } => remote.is_none(),
        }
    }
}

/// The open and closed state of the panel. It stores only what differs from the default, so a
/// refresh of the model needs no special care: a folder that still exists keeps its state.
///
/// While a filter is on, containers that hold a match are open by themselves and the user's
/// folds do not apply; the choices made during the filter are kept apart and forgotten by
/// [`FoldState::clear_filter`] when the filter text changes.
#[derive(Clone, Debug, Default)]
pub struct FoldState {
    normal: HashMap<FoldKey, bool>,
    filtered: HashMap<FoldKey, bool>,
}

impl FoldState {
    /// The start state.
    pub fn new() -> FoldState {
        FoldState::default()
    }

    /// Whether `key` is open (no filter on).
    pub fn is_open(&self, key: &FoldKey) -> bool {
        self.normal
            .get(key)
            .copied()
            .unwrap_or_else(|| key.default_open())
    }

    /// The choice the user made while a filter was on, if any.
    pub fn filter_choice(&self, key: &FoldKey) -> Option<bool> {
        self.filtered.get(key).copied()
    }

    /// Opens or closes `key`. With `filtering` the choice is kept apart, until
    /// [`FoldState::clear_filter`].
    pub fn set_open(&mut self, key: FoldKey, open: bool, filtering: bool) {
        if filtering {
            self.filtered.insert(key, open);
        } else if open == key.default_open() {
            self.normal.remove(&key);
        } else {
            self.normal.insert(key, open);
        }
    }

    /// Flips `key`, given whether it is open now (the row says so, in
    /// [`PanelRow::open`](super::PanelRow::open)).
    pub fn toggle(&mut self, key: FoldKey, open_now: bool, filtering: bool) {
        self.set_open(key, !open_now, filtering);
    }

    /// Forgets the choices made while a filter was on. Call it when the filter text changes.
    pub fn clear_filter(&mut self) {
        self.filtered.clear();
    }

    /// Drops the choices for folders and groups that no longer exist in `model`.
    pub fn retain_existing(&mut self, model: &PanelModel) {
        let mut existing: HashSet<FoldKey> =
            Section::ALL.into_iter().map(FoldKey::Section).collect();
        let mut keys = Vec::new();
        folder_keys(None, &model.local, &mut keys);
        for group in &model.remotes {
            existing.insert(FoldKey::Remote(group.name.clone()));
            folder_keys(Some(&group.name), &group.tree, &mut keys);
        }
        existing.extend(keys);
        self.normal.retain(|key, _| existing.contains(key));
        self.filtered.retain(|key, _| existing.contains(key));
    }

    /// The choices that differ from the default, as `(what, open)`: what the settings file keeps.
    /// The choices made while a filter was on are not part of it.
    pub fn choices(&self) -> Vec<(FoldKey, bool)> {
        self.normal
            .iter()
            .map(|(key, open)| (key.clone(), *open))
            .collect()
    }

    /// A state with these choices (see [`FoldState::choices`]); a choice equal to the default is
    /// dropped, and of a key given twice the last one counts.
    pub fn from_choices(choices: impl IntoIterator<Item = (FoldKey, bool)>) -> FoldState {
        let mut state = FoldState::new();
        for (key, open) in choices {
            state.set_open(key, open, false);
        }
        state
    }

    /// How many choices are stored (the ones that differ from the default).
    pub fn len(&self) -> usize {
        self.normal.len()
    }

    /// True when nothing differs from the default.
    pub fn is_empty(&self) -> bool {
        self.normal.is_empty()
    }
}

/// Every key a tree has: its folders.
fn folder_keys(remote: Option<&str>, tree: &Tree, out: &mut Vec<FoldKey>) {
    for node in tree.nodes() {
        if let NodeKind::Folder(f) = &node.kind {
            out.push(FoldKey::Folder {
                remote: remote.map(str::to_string),
                path: f.path.clone(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oid::ObjectId;
    use crate::refs::{GitRef, RefKind};

    fn local(name: &str) -> GitRef {
        GitRef {
            kind: RefKind::LocalBranch,
            name: name.to_string(),
            target: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
            is_checked_out: false,
        }
    }

    fn remote_ref(name: &str) -> GitRef {
        GitRef {
            kind: RefKind::RemoteBranch,
            ..local(name)
        }
    }

    fn folder(remote: Option<&str>, path: &str) -> FoldKey {
        FoldKey::Folder {
            remote: remote.map(str::to_string),
            path: path.to_string(),
        }
    }

    #[test]
    fn the_start_state_opens_local_and_its_folders_only() {
        let fold = FoldState::new();
        assert!(fold.is_open(&FoldKey::Section(Section::Local)));
        assert!(!fold.is_open(&FoldKey::Section(Section::Remote)));
        assert!(!fold.is_open(&FoldKey::Section(Section::Stashes)));
        assert!(!fold.is_open(&FoldKey::Section(Section::Tags)));
        assert!(fold.is_open(&folder(None, "feature")));
        assert!(fold.is_open(&folder(None, "feature/ui")));
        assert!(fold.is_open(&FoldKey::Remote("origin".into())));
        assert!(!fold.is_open(&folder(Some("origin"), "feature")));
        assert!(fold.is_empty());
    }

    #[test]
    fn toggling_flips_and_a_second_toggle_returns_to_the_default() {
        let mut fold = FoldState::new();
        let tags = FoldKey::Section(Section::Tags);
        fold.toggle(tags.clone(), fold.is_open(&tags), false);
        assert!(fold.is_open(&tags));
        assert_eq!(fold.len(), 1);
        fold.toggle(tags.clone(), fold.is_open(&tags), false);
        assert!(!fold.is_open(&tags));
        assert_eq!(fold.len(), 0, "only deviations from the default are stored");
        let f = folder(None, "feature");
        fold.set_open(f.clone(), false, false);
        assert!(!fold.is_open(&f));
        fold.set_open(f.clone(), true, false);
        assert!(fold.is_open(&f));
    }

    #[test]
    fn choices_survive_a_rebuilt_model_for_what_still_exists() {
        let mut fold = FoldState::new();
        fold.set_open(folder(None, "feature"), false, false);
        fold.set_open(folder(None, "gone"), false, false);
        fold.set_open(folder(Some("origin"), "release"), true, false);
        fold.set_open(FoldKey::Remote("old".into()), false, false);
        fold.set_open(FoldKey::Section(Section::Tags), true, false);
        let refs = [
            local("feature/a"),
            remote_ref("origin/release/x"),
            remote_ref("origin/main"),
        ];
        let model = PanelModel::build(&refs, &["origin".to_string()]);
        // Without pruning nothing is lost; with it, only the vanished ones go.
        assert_eq!(fold.len(), 5);
        fold.retain_existing(&model);
        assert_eq!(fold.len(), 3);
        assert!(!fold.is_open(&folder(None, "feature")));
        assert!(fold.is_open(&folder(Some("origin"), "release")));
        assert!(fold.is_open(&FoldKey::Section(Section::Tags)));
        assert!(fold.is_open(&folder(None, "gone")), "back to the default");
        assert!(fold.is_open(&FoldKey::Remote("old".into())));
    }

    #[test]
    fn the_choices_can_be_read_out_and_rebuilt() {
        let mut fold = FoldState::new();
        fold.set_open(folder(None, "feature"), false, false);
        fold.set_open(FoldKey::Section(Section::Tags), true, false);
        fold.set_open(folder(None, "kept"), false, true);
        let mut choices = fold.choices();
        choices.sort_by_key(|(key, _)| format!("{key:?}"));
        assert_eq!(
            choices,
            [
                (folder(None, "feature"), false),
                (FoldKey::Section(Section::Tags), true),
            ]
        );
        let rebuilt = FoldState::from_choices(choices);
        assert_eq!(rebuilt.len(), 2);
        assert!(!rebuilt.is_open(&folder(None, "feature")));
        assert!(rebuilt.is_open(&FoldKey::Section(Section::Tags)));
        assert_eq!(rebuilt.filter_choice(&folder(None, "kept")), None);
    }

    #[test]
    fn rebuilding_drops_what_is_the_default_and_keeps_the_last_of_a_repeated_key() {
        let tags = FoldKey::Section(Section::Tags);
        let rebuilt = FoldState::from_choices([
            (FoldKey::Section(Section::Local), true),
            (tags.clone(), true),
            (tags.clone(), false),
        ]);
        assert!(rebuilt.is_empty(), "{:?}", rebuilt.choices());
        let rebuilt = FoldState::from_choices([(tags.clone(), false), (tags.clone(), true)]);
        assert_eq!(rebuilt.choices(), [(tags, true)]);
    }

    #[test]
    fn choices_made_while_filtering_are_kept_apart_and_cleared() {
        let mut fold = FoldState::new();
        let f = folder(None, "feature");
        assert_eq!(fold.filter_choice(&f), None);
        fold.set_open(f.clone(), false, true);
        assert_eq!(fold.filter_choice(&f), Some(false));
        assert!(fold.is_open(&f), "the normal state is untouched");
        assert!(fold.is_empty());
        fold.toggle(f.clone(), false, true);
        assert_eq!(fold.filter_choice(&f), Some(true));
        fold.clear_filter();
        assert_eq!(fold.filter_choice(&f), None);
    }
}
