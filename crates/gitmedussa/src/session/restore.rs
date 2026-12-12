//! What the window starts with: the saved tabs, the saved view choices and folds, and the folder
//! given on the command line.

use gitmedussa_core::settings::{lexical_id, RepoFolds, Settings, TabSet, ViewSettings};
use std::path::{Path, PathBuf};

/// What a start of the application restores. Plain data: [`StartState::Restored`](crate::StartState)
/// carries it into the window, which makes the tabs (only the active one loads), the view
/// choices and the folds before it draws its first frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remembered {
    /// The tabs in order, the active one, and the saved recent repositories.
    pub tabs: TabSet,
    /// The view choices.
    pub view: ViewSettings,
    /// The fold choices of the left panel, per repository.
    pub folds: Vec<RepoFolds>,
}

impl Remembered {
    /// What `settings` restores, with the folder given on the command line (made absolute
    /// already) opened as the active tab in addition: the tab that has it when there is one, else
    /// a new tab after the last. A tab has the folder when it is the same spelling, or when the
    /// folder is inside it and no `.git` entry (a folder, or a file as a submodule or a linked
    /// work tree has) lies on the way up from the folder to the tab's: that is the repository
    /// the tab stands for, so it does not load twice. The tabs are saved by their repository's
    /// top, so this is the usual case for a folder inside a repository. That check is a few file
    /// system lookups for this one folder, none for the saved tabs, and no Git run.
    pub fn new(settings: &Settings, command_line: Option<&Path>) -> Remembered {
        let mut tabs = settings.tabs.clone();
        if let Some(path) = command_line {
            let key = lexical_id(path);
            // The same spelling of a saved tab needs no walk. (The walk compares paths as they
            // are; this also ignores letter case and the kind of slash on Windows, as the saved
            // tabs do, so it is not redundant there.)
            let exact = tabs.tabs().iter().any(|tab| lexical_id(tab) == key);
            let holder = if exact {
                None
            } else {
                tab_holding(tabs.tabs(), path, has_git_entry)
            };
            match holder {
                Some(at) => {
                    tabs.set_active(at);
                }
                None => {
                    tabs.open(path.to_path_buf(), lexical_id);
                }
            }
        }
        Remembered {
            tabs,
            view: settings.view,
            folds: settings.fold_repos().to_vec(),
        }
    }

    /// The folder of the tab that is shown first, and the only one that loads at start.
    pub fn first_path(&self) -> Option<&Path> {
        self.tabs.active_path()
    }
}

/// Whether a `.git` entry (a folder, or a file as a submodule or a linked work tree has) lies on
/// the way from `folder` up to `top`, `folder` included and `top` left out: `folder` is another
/// repository than the one at `top`. A few file system checks, no Git run.
pub(crate) fn git_entry_between(folder: &Path, top: &Path) -> bool {
    folder
        .ancestors()
        .take_while(|dir| *dir != top)
        .any(has_git_entry)
}

/// Whether `dir` holds a `.git` entry (a folder, or a file as a submodule or a linked work tree
/// has). One file system lookup.
fn has_git_entry(dir: &Path) -> bool {
    dir.join(".git").symlink_metadata().is_ok()
}

/// The saved tab whose repository holds `folder`: one walk up from `folder`, which ends at the
/// first saved tab (the deepest one, and `folder` itself when it is a saved tab, with no lookup
/// at all) or at the first folder with a `.git` entry (`folder` is another repository then, and
/// no tab holds it). At most one `has_git_entry` lookup for each level. A folder with a `..` in
/// it is in none: nothing is read from the disk to find where it leads.
fn tab_holding(
    tabs: &[PathBuf],
    folder: &Path,
    has_git_entry: impl Fn(&Path) -> bool,
) -> Option<usize> {
    if folder
        .components()
        .any(|part| part == std::path::Component::ParentDir)
    {
        return None;
    }
    // In memory first: with no saved tab above the folder, nothing is looked up on the disk.
    if !tabs.iter().any(|tab| folder.starts_with(tab)) {
        return None;
    }
    for dir in folder.ancestors() {
        if let Some(at) = tabs.iter().position(|tab| tab == dir) {
            return Some(at);
        }
        if has_git_entry(dir) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::settings::lexical_id;
    use std::path::PathBuf;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn settings(tabs: &[&str], active: usize, recents: &[&str]) -> Settings {
        let mut s = Settings::new();
        s.tabs = TabSet::from_parts(
            tabs.iter().map(|n| p(n)).collect(),
            Some(active),
            recents.iter().map(|n| p(n)).collect(),
            |path: &Path| lexical_id(path),
        );
        s
    }

    #[test]
    fn the_saved_tabs_and_the_active_one_come_back() {
        let restore = Remembered::new(&settings(&["a", "b", "c"], 1, &["x"]), None);
        assert_eq!(restore.tabs.tabs(), [p("a"), p("b"), p("c")]);
        assert_eq!(restore.tabs.active(), Some(1));
        assert_eq!(restore.first_path(), Some(p("b").as_path()));
        assert_eq!(restore.tabs.recents(), [p("x")]);
    }

    #[test]
    fn no_saved_tab_and_no_folder_is_the_welcome_screen() {
        let restore = Remembered::new(&Settings::new(), None);
        assert!(restore.tabs.tabs().is_empty());
        assert_eq!(restore.first_path(), None);
    }

    #[test]
    fn a_folder_on_the_command_line_is_a_new_active_tab_after_the_saved_ones() {
        let restore = Remembered::new(&settings(&["a", "b"], 0, &[]), Some(&p("new")));
        assert_eq!(restore.tabs.tabs(), [p("a"), p("b"), p("new")]);
        assert_eq!(restore.tabs.active(), Some(2));
        assert_eq!(restore.first_path(), Some(p("new").as_path()));
    }

    #[test]
    fn a_folder_that_is_a_saved_tab_switches_to_it_without_a_second_tab() {
        let restore = Remembered::new(&settings(&["a", "b", "c"], 0, &[]), Some(&p("c")));
        assert_eq!(restore.tabs.tabs(), [p("a"), p("b"), p("c")]);
        assert_eq!(restore.tabs.active(), Some(2));
        assert_eq!(restore.first_path(), Some(p("c").as_path()));
    }

    #[test]
    fn a_trailing_slash_does_not_make_another_tab() {
        let with_slash = PathBuf::from("~/code/b/");
        let restore = Remembered::new(&settings(&["a", "b"], 0, &[]), Some(&with_slash));
        assert_eq!(restore.tabs.tabs().len(), 2);
        assert_eq!(restore.tabs.active(), Some(1));
    }

    #[test]
    fn a_folder_that_was_a_recent_leaves_the_recents() {
        let restore = Remembered::new(&settings(&["a"], 0, &["x", "y"]), Some(&p("x")));
        assert_eq!(restore.tabs.tabs(), [p("a"), p("x")]);
        assert_eq!(restore.tabs.recents(), [p("y")]);
    }

    #[test]
    fn a_folder_with_no_saved_tab_is_the_only_tab() {
        let restore = Remembered::new(&Settings::new(), Some(&p("only")));
        assert_eq!(restore.tabs.tabs(), [p("only")]);
        assert_eq!(restore.tabs.active(), Some(0));
    }

    #[test]
    fn a_saved_list_with_the_same_folder_twice_has_one_tab() {
        let text =
            b"gitmedussa-settings 1\ntab = ~/code/a\ntab = ~/code/b\ntab = ~/code/a/\nactive = 2\n";
        let parsed = Settings::parse(text);
        let restore = Remembered::new(&parsed.settings, None);
        assert_eq!(restore.tabs.tabs(), [p("a"), p("b")]);
        assert_eq!(
            restore.tabs.active(),
            Some(0),
            "the active tab was the repeat of the first"
        );
    }

    #[test]
    fn the_view_choices_and_the_folds_are_carried() {
        let mut s = settings(&["a"], 0, &[]);
        s.view.diff.whole_file = true;
        s.view
            .layout
            .set_size(gitmedussa_core::settings::LayoutKey::LeftPanel, Some(300.));
        s.set_folds(
            &p("a"),
            vec![(
                gitmedussa_core::panel::FoldKey::Section(gitmedussa_core::panel::Section::Tags),
                true,
            )],
            |path: &Path| lexical_id(path),
        );
        let restore = Remembered::new(&s, None);
        assert_eq!(restore.view, s.view);
        assert_eq!(restore.folds, s.fold_repos());
    }

    // ---- which saved tab holds a folder (no disk: the `.git` lookup is given) ---------------

    use std::cell::RefCell;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// The tab holding `folder`, and the folders whose `.git` was looked for, in order.
    fn holding(tabs: &[&str], folder: &str, git_at: &[&str]) -> (Option<usize>, Vec<PathBuf>) {
        let looked = RefCell::new(Vec::new());
        let found = tab_holding(&paths(tabs), Path::new(folder), |dir| {
            looked.borrow_mut().push(dir.to_path_buf());
            git_at.iter().any(|at| Path::new(at) == dir)
        });
        (found, looked.into_inner())
    }

    #[test]
    fn the_deepest_of_two_nested_saved_tabs_holds_the_folder() {
        assert_eq!(holding(&["/a", "/a/b"], "/a/b/c", &[]).0, Some(1));
        assert_eq!(holding(&["/a/b", "/a"], "/a/b/c", &[]).0, Some(0));
    }

    #[test]
    fn a_folder_with_a_parent_part_is_held_by_no_tab_and_nothing_is_looked_up() {
        let (found, looked) = holding(&["/a"], "/a/b/../c", &[]);
        assert_eq!(found, None);
        assert!(looked.is_empty(), "{looked:?}");
    }

    #[test]
    fn a_tab_holds_by_path_component_not_by_text() {
        assert_eq!(holding(&["/a/foo"], "/a/foobar", &[]).0, None);
        assert_eq!(holding(&["/a/foo"], "/a/foo/bar", &[]).0, Some(0));
    }

    #[test]
    fn a_trailing_separator_makes_no_difference() {
        assert_eq!(holding(&["/a"], "/a/b/", &[]).0, Some(0));
        assert_eq!(holding(&["/a/b"], "/a/b/", &[]).0, Some(0));
        assert_eq!(holding(&["/a/b/"], "/a/b", &[]).0, Some(0));
    }

    #[test]
    fn a_folder_that_is_a_saved_tab_is_found_without_a_lookup() {
        let (found, looked) = holding(&["/x", "/a/b"], "/a/b", &[]);
        assert_eq!(found, Some(1));
        assert!(looked.is_empty(), "{looked:?}");
    }

    #[test]
    fn the_walk_up_stops_at_the_first_git_entry() {
        let (found, looked) = holding(&["/a"], "/a/b/c/d", &["/a/b/c"]);
        assert_eq!(found, None, "another repository");
        assert_eq!(looked, paths(&["/a/b/c/d", "/a/b/c"]));
    }

    #[test]
    fn the_walk_up_stops_at_the_first_saved_tab_with_one_lookup_for_each_level_before_it() {
        let (found, looked) = holding(&["/a", "/a/b"], "/a/b/c/d", &[]);
        assert_eq!(found, Some(1));
        assert_eq!(looked, paths(&["/a/b/c/d", "/a/b/c"]));
    }

    #[test]
    fn with_no_saved_tab_above_the_folder_nothing_is_looked_up() {
        let (found, looked) = holding(&["/x", "/a/foobar", "/a/b/c/d"], "/a/b/c", &[]);
        assert_eq!(found, None);
        assert!(looked.is_empty(), "{looked:?}");
        assert_eq!(holding(&[], "/a/b", &[]), (None, Vec::new()));
    }
}
