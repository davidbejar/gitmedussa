//! The settings as plain data: what the application maps to and from its own types.
//!
//! Nothing here knows about the window. Widths are `Option<f32>`: `None` means "the program's own
//! default", so a default is never written to the file and can change with a release.

use std::path::{Path, PathBuf};

use super::tabs::TabSet;
use super::text::fold_text;
use crate::panel::FoldKey;

/// The widest a saved width may be, in logical pixels. A width outside `(0, MAX_WIDTH]` (or not a
/// number) is read as "not set". The application cuts every width to its own limits as well.
pub const MAX_WIDTH: f32 = 4096.;

/// How many fold choices are kept for one repository.
pub const MAX_FOLDS_PER_REPO: usize = 200;

/// How a file's diff is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffModeSetting {
    /// One column.
    #[default]
    Unified,
    /// Old and new side by side.
    Split,
    /// Changes merged into one row.
    Inline,
}

/// How the changed files of a commit are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileLayoutSetting {
    /// One row per file.
    #[default]
    Path,
    /// Folders, then their files.
    Tree,
}

/// The diff view's choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffSettings {
    /// The layout.
    pub mode: DiffModeSetting,
    /// Whether changes inside a line are marked.
    pub word_diff: bool,
    /// Whether whitespace is ignored when comparing lines.
    pub ignore_whitespace: bool,
    /// Whether the whole file is shown instead of the changed hunks.
    pub whole_file: bool,
}

impl Default for DiffSettings {
    /// Unified, word marks on, the rest off: the application's own start.
    fn default() -> Self {
        DiffSettings {
            mode: DiffModeSetting::Unified,
            word_diff: true,
            ignore_whitespace: false,
            whole_file: false,
        }
    }
}

/// The column widths the user chose by dragging; `None` where the user has not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColumnWidths {
    /// The branch and tag column.
    pub labels: Option<f32>,
    /// The graph column.
    pub graph: Option<f32>,
    /// The author column.
    pub author: Option<f32>,
    /// The date column.
    pub date: Option<f32>,
    /// The SHA column.
    pub sha: Option<f32>,
    /// The date column of the compact layout.
    pub meta: Option<f32>,
    /// The one-column graph beside an open diff: its width, which shows the labels column when
    /// it is wider than the strip.
    pub narrow: Option<f32>,
}

/// The dividers whose size is saved, by name. The name is the key in the settings file
/// (see [`LayoutKey::key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutKey {
    /// The left panel (its width).
    LeftPanel,
    /// The right panel (its width).
    RightPanel,
    /// The file history screen: the list of commits (its width).
    HistoryList,
    /// The file view: the blame gutter (its width).
    BlameGutter,
}

impl LayoutKey {
    /// Every divider, in the order they are written.
    pub const ALL: [LayoutKey; 4] = [
        LayoutKey::LeftPanel,
        LayoutKey::RightPanel,
        LayoutKey::HistoryList,
        LayoutKey::BlameGutter,
    ];

    /// The key of this size in the settings file. A saved size has exactly one key: a divider that
    /// exists in 0.5.0 keeps its 0.5.0 key (the two panels: `panel.left`, `panel.right`; the
    /// graph's columns are `columns.*` and are not here), and only a new divider is
    /// `layout.<name>`.
    pub const fn key(self) -> &'static str {
        match self {
            LayoutKey::LeftPanel => "panel.left",
            LayoutKey::RightPanel => "panel.right",
            LayoutKey::HistoryList => "layout.history_list",
            LayoutKey::BlameGutter => "layout.blame_gutter",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// The sizes of the dividers and the collapsed side panels: one set for the whole application
/// (every tab). Sizes are in logical pixels; `None` is "the program's own default". The left and
/// right panel widths and the right panel's collapsed flag are the `panel.*` settings that
/// version 0.5.0 already wrote (`panel.details_collapsed` is the right panel's flag).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutSettings {
    sizes: [Option<f32>; 4],
    /// Whether the left panel is collapsed to its strip. Saved as `layout.left_collapsed`.
    pub left_collapsed: bool,
    /// Whether the right panel is collapsed to its strip: the one field of the one key
    /// `panel.details_collapsed`. Today the right panel's collapse follows the selection, and the
    /// window does not use this stored flag; the side-panels package decides its use.
    pub right_collapsed: bool,
}

impl LayoutSettings {
    /// The saved size of `key`; `None` for the default.
    pub fn size(&self, key: LayoutKey) -> Option<f32> {
        self.sizes[key.index()]
    }

    /// Keeps `size` for `key`. A size that is not a number, not over zero or over
    /// [`MAX_WIDTH`] is kept as `None`: the default.
    pub fn set_size(&mut self, key: LayoutKey, size: Option<f32>) {
        self.sizes[key.index()] =
            size.filter(|size| size.is_finite() && *size > 0. && *size <= MAX_WIDTH);
    }
}

/// Every view choice. They are saved once for the application, not per repository.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewSettings {
    /// The diff view.
    pub diff: DiffSettings,
    /// The changed-files layout of the details panel (the file key is `details.layout`).
    pub file_layout: FileLayoutSetting,
    /// The file layout of the uncommitted changes panel.
    pub uncommitted_layout: FileLayoutSetting,
    /// The file layout of the stash panel.
    pub stash_layout: FileLayoutSetting,
    /// The graph's column widths.
    pub columns: ColumnWidths,
    /// The sizes of the dividers and the collapsed side panels.
    pub layout: LayoutSettings,
}

/// The fold choices of the left panel for one repository: only what differs from the panel's
/// default, as `(what, open)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoFolds {
    /// The repository, as the tab or the recent names it.
    pub repo: PathBuf,
    /// The choices.
    pub folds: Vec<(FoldKey, bool)>,
}

/// Puts fold choices in the order they are written in (by what they are about), keeps the last
/// choice for a key that appears twice, and cuts the list to [`MAX_FOLDS_PER_REPO`].
pub(super) fn canonical_folds(folds: &mut Vec<(FoldKey, bool)>) {
    // Stable sort of the reversed list: of equal keys the last one comes first, and the
    // de-duplication keeps the first.
    folds.reverse();
    folds.sort_by_cached_key(|(key, _)| fold_text(key));
    folds.dedup_by(|later, earlier| later.0 == earlier.0);
    folds.truncate(MAX_FOLDS_PER_REPO);
}

/// Everything gitMedussa remembers between launches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// The open tabs, the active tab and the recent repositories.
    pub tabs: TabSet,
    /// The view choices.
    pub view: ViewSettings,
    folds: Vec<RepoFolds>,
}

impl Settings {
    /// The defaults: no tabs, no recents, no choices.
    pub fn new() -> Settings {
        Settings::default()
    }

    /// The fold choices kept for `repo`; empty if there are none.
    pub fn folds_for<K: PartialEq>(
        &self,
        repo: &Path,
        id: impl Fn(&Path) -> K,
    ) -> &[(FoldKey, bool)] {
        let key = id(repo);
        self.folds
            .iter()
            .find(|entry| id(&entry.repo) == key)
            .map_or(&[], |entry| entry.folds.as_slice())
    }

    /// Keeps `folds` as the choices of `repo` (cut to [`MAX_FOLDS_PER_REPO`], then put in the
    /// order they are written in); an empty list forgets the repository.
    pub fn set_folds<K: PartialEq>(
        &mut self,
        repo: &Path,
        folds: Vec<(FoldKey, bool)>,
        id: impl Fn(&Path) -> K,
    ) {
        let key = id(repo);
        let at = self.folds.iter().position(|entry| id(&entry.repo) == key);
        match (at, folds.is_empty()) {
            (Some(at), true) => {
                self.folds.remove(at);
            }
            (None, true) => {}
            (found, false) => {
                let mut folds = folds;
                canonical_folds(&mut folds);
                let entry = RepoFolds {
                    repo: repo.to_path_buf(),
                    folds,
                };
                match found {
                    Some(at) => self.folds[at] = entry,
                    None => self.folds.push(entry),
                }
            }
        }
    }

    /// Every repository that has fold choices, in the order they are written.
    pub fn fold_repos(&self) -> &[RepoFolds] {
        &self.folds
    }

    /// Forgets the fold choices of every repository that is neither a tab nor a recent. Call it
    /// after tabs and recents change, so the file stays bounded.
    pub fn prune_folds<K: PartialEq>(&mut self, id: impl Fn(&Path) -> K) {
        let mut old: Vec<(K, RepoFolds)> = std::mem::take(&mut self.folds)
            .into_iter()
            .map(|entry| (id(&entry.repo), entry))
            .collect();
        for path in self.tabs.tabs().iter().chain(self.tabs.recents()) {
            let key = id(path);
            if let Some(at) = old.iter().position(|(other, _)| *other == key) {
                self.folds.push(old.remove(at).1);
            }
        }
    }

    /// Replaces the fold lists as they were read (used by the file reader).
    pub(super) fn set_fold_repos(&mut self, folds: Vec<RepoFolds>) {
        self.folds = folds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::Section;

    fn id(path: &Path) -> PathBuf {
        path.to_path_buf()
    }

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn fold(name: &str, open: bool) -> (FoldKey, bool) {
        (
            FoldKey::Folder {
                remote: None,
                path: name.to_string(),
            },
            open,
        )
    }

    #[test]
    fn the_defaults_are_the_applications_own_start() {
        let s = Settings::new();
        assert!(s.tabs.tabs().is_empty() && s.tabs.recents().is_empty());
        assert_eq!(s.view.diff.mode, DiffModeSetting::Unified);
        assert!(s.view.diff.word_diff);
        assert!(!s.view.diff.ignore_whitespace && !s.view.diff.whole_file);
        assert_eq!(s.view.file_layout, FileLayoutSetting::Path);
        assert_eq!(s.view.uncommitted_layout, FileLayoutSetting::Path);
        assert_eq!(s.view.stash_layout, FileLayoutSetting::Path);
        assert_eq!(s.view.columns, ColumnWidths::default());
        assert_eq!(s.view.layout, LayoutSettings::default());
        assert!(s.fold_repos().is_empty());
    }

    #[test]
    fn folds_are_kept_per_repository() {
        let mut s = Settings::new();
        s.set_folds(&p("a"), vec![fold("x", false)], id);
        s.set_folds(&p("b"), vec![fold("y", false)], id);
        assert_eq!(s.folds_for(&p("a"), id), [fold("x", false)]);
        assert_eq!(s.folds_for(&p("b"), id), [fold("y", false)]);
        assert!(s.folds_for(&p("c"), id).is_empty());
        s.set_folds(&p("a"), vec![fold("z", true)], id);
        assert_eq!(s.folds_for(&p("a"), id), [fold("z", true)]);
        assert_eq!(s.fold_repos().len(), 2);
    }

    #[test]
    fn the_caller_decides_which_spellings_are_one_repository() {
        let lower = |path: &Path| path.to_string_lossy().to_lowercase();
        let mut s = Settings::new();
        s.set_folds(Path::new("~/Code/A"), vec![fold("x", false)], lower);
        assert_eq!(
            s.folds_for(Path::new("~/code/a"), lower),
            [fold("x", false)]
        );
        s.set_folds(Path::new("~/code/a"), vec![fold("y", false)], lower);
        assert_eq!(s.fold_repos().len(), 1);
    }

    #[test]
    fn an_empty_list_forgets_the_repository() {
        let mut s = Settings::new();
        s.set_folds(&p("a"), vec![fold("x", false)], id);
        s.set_folds(&p("a"), vec![], id);
        assert!(s.fold_repos().is_empty());
    }

    #[test]
    fn the_folds_of_one_repository_are_cut() {
        let mut s = Settings::new();
        let many = (0..MAX_FOLDS_PER_REPO + 5)
            .map(|n| fold(&format!("f{n}"), false))
            .collect();
        s.set_folds(&p("a"), many, id);
        assert_eq!(s.folds_for(&p("a"), id).len(), MAX_FOLDS_PER_REPO);
    }

    #[test]
    fn pruning_keeps_the_folds_of_tabs_and_recents_only() {
        let mut s = Settings::new();
        s.tabs.open(p("tab"), id);
        s.tabs.open(p("was-open"), id);
        s.tabs.close(1, id);
        for name in ["tab", "was-open", "gone"] {
            s.set_folds(&p(name), vec![(FoldKey::Section(Section::Tags), true)], id);
        }
        s.prune_folds(id);
        let kept: Vec<_> = s.fold_repos().iter().map(|r| r.repo.clone()).collect();
        assert_eq!(kept, [p("tab"), p("was-open")], "tabs first, then recents");
    }
}
