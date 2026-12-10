//! The open tabs, the active one and the recent repositories: the rules, with no file and no UI.
//!
//! A tab is a repository folder. Which paths count as the same repository is the caller's
//! decision: every method that compares paths takes an `id` function that maps a path to an
//! identity (for example the repository's top folder, canonicalised), and two paths are the same
//! repository when their identities are equal. [`lexical_id`] is a plain stand-in that never
//! touches the disk.
//!
//! The rules:
//!
//! - Opening a repository that is already a tab switches to that tab. Otherwise a new tab is
//!   added at the end and becomes the active one.
//! - Closing a tab puts its path first in the recent repositories (most recent first, no
//!   duplicates, at most [`MAX_RECENTS`]). A repository that is a tab is never in the recents.
//! - Closing the active tab activates the tab that took its place (or the one before it, if it was
//!   the last). Closing another tab keeps the active tab where it is.

use std::path::{Path, PathBuf};

/// How many recent repositories are kept.
pub const MAX_RECENTS: usize = 10;

/// How many tabs are read from or written to the file; a guard against a damaged file, far above
/// what a person opens.
pub const MAX_SAVED_TABS: usize = 100;

/// What [`TabSet::open`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// A new tab was added at this index (the end) and is now active.
    Added(usize),
    /// The repository was already open: the tab at this index is now active.
    Switched(usize),
}

/// The open tabs, the active one and the recent repositories. The fields are private because they
/// hold rules: no two tabs are the same repository, `active` is a valid index whenever there is a
/// tab, a recent is never also a tab, and there are at most [`MAX_RECENTS`] of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabSet {
    tabs: Vec<PathBuf>,
    active: Option<usize>,
    recents: Vec<PathBuf>,
}

/// An identity that compares paths as text: trailing separators do not count, and on Windows
/// neither do letter case or the kind of slash. It does not touch the disk; use it when no
/// better identity (the repository's top folder) is known.
pub fn lexical_id(path: &Path) -> PathBuf {
    let clean: PathBuf = path.components().collect();
    if cfg!(windows) {
        PathBuf::from(clean.to_string_lossy().to_lowercase())
    } else {
        clean
    }
}

impl TabSet {
    /// No tabs and no recents.
    pub fn new() -> TabSet {
        TabSet::default()
    }

    /// A set from stored parts, put right: duplicates (by `id`, the first one stays) are dropped
    /// from the tabs and the recents, a recent that is also a tab is dropped, the lists are cut to
    /// [`MAX_SAVED_TABS`] and [`MAX_RECENTS`], and `active` (an index into `tabs` as given) is
    /// mapped to the same tab after the clean-up, or to the first tab if it named none.
    pub fn from_parts<K: PartialEq>(
        tabs: Vec<PathBuf>,
        active: Option<usize>,
        recents: Vec<PathBuf>,
        id: impl Fn(&Path) -> K,
    ) -> TabSet {
        let wanted = active.and_then(|i| tabs.get(i));
        let wanted = wanted.map(|path| id(path));
        let mut set = TabSet::new();
        // Identities of the tabs kept, in step with `set.tabs`.
        let mut seen: Vec<K> = Vec::new();
        let mut active = None;
        for path in tabs.into_iter().take(2 * MAX_SAVED_TABS) {
            if set.tabs.len() == MAX_SAVED_TABS {
                break;
            }
            let key = id(&path);
            if seen.contains(&key) {
                continue;
            }
            if active.is_none() && wanted.as_ref() == Some(&key) {
                active = Some(set.tabs.len());
            }
            seen.push(key);
            set.tabs.push(path);
        }
        // Only the first `2 * MAX_SAVED_TABS` tabs are looked at, so a damaged file cannot make
        // the search for duplicates slow.
        set.active = if set.tabs.is_empty() {
            None
        } else {
            Some(active.unwrap_or(0))
        };
        for path in recents.into_iter().take(2 * MAX_SAVED_TABS) {
            if set.recents.len() == MAX_RECENTS {
                break;
            }
            let key = id(&path);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            set.recents.push(path);
        }
        set
    }

    /// The open tabs, left to right.
    pub fn tabs(&self) -> &[PathBuf] {
        &self.tabs
    }

    /// The index of the active tab; `None` exactly when there is no tab.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// The path of the active tab.
    pub fn active_path(&self) -> Option<&Path> {
        self.active.map(|i| self.tabs[i].as_path())
    }

    /// The recent repositories, most recent first.
    pub fn recents(&self) -> &[PathBuf] {
        &self.recents
    }

    /// Opens `path`: see the module documentation. A path that was a recent leaves the recents.
    pub fn open<K: PartialEq>(&mut self, path: PathBuf, id: impl Fn(&Path) -> K) -> Opened {
        let key = id(&path);
        if let Some(at) = self.tabs.iter().position(|tab| id(tab) == key) {
            self.active = Some(at);
            return Opened::Switched(at);
        }
        self.recents.retain(|recent| id(recent) != key);
        self.tabs.push(path);
        self.active = Some(self.tabs.len() - 1);
        Opened::Added(self.tabs.len() - 1)
    }

    /// Closes the tab at `index` and returns its path, which is now the first recent. `None`
    /// (and nothing changes) if there is no such tab.
    pub fn close<K: PartialEq>(
        &mut self,
        index: usize,
        id: impl Fn(&Path) -> K,
    ) -> Option<PathBuf> {
        if index >= self.tabs.len() {
            return None;
        }
        let path = self.tabs.remove(index);
        let key = id(&path);
        self.recents.retain(|recent| id(recent) != key);
        self.recents.insert(0, path.clone());
        self.recents.truncate(MAX_RECENTS);
        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(active) if active > index => Some(active - 1),
            Some(active) if active == index => Some(index.min(self.tabs.len() - 1)),
            other => other,
        };
        Some(path)
    }

    /// Activates the tab at `index`; `false` (and nothing changes) if there is no such tab.
    pub fn set_active(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.active = Some(index);
        true
    }

    /// Moves the tab at `from` so that it ends up at index `to`; the active tab stays the same
    /// tab. `false` (and nothing changes) if either index is out of range.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        let len = self.tabs.len();
        if from >= len || to >= len {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self.active.map(|active| {
            if active == from {
                to
            } else if from < active && active <= to {
                active - 1
            } else if to <= active && active < from {
                active + 1
            } else {
                active
            }
        });
        true
    }

    /// Removes the recent at `index`; `false` if there is none.
    pub fn forget_recent(&mut self, index: usize) -> bool {
        if index >= self.recents.len() {
            return false;
        }
        self.recents.remove(index);
        true
    }

    /// Removes every recent.
    pub fn clear_recents(&mut self) {
        self.recents.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn ps(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|n| p(n)).collect()
    }

    fn id(path: &Path) -> PathBuf {
        path.to_path_buf()
    }

    fn set_with(tabs: &[&str]) -> TabSet {
        let mut set = TabSet::new();
        for t in tabs {
            set.open(p(t), id);
        }
        set
    }

    #[test]
    fn a_new_set_is_empty_with_no_active_tab() {
        let set = TabSet::new();
        assert!(set.tabs().is_empty() && set.recents().is_empty());
        assert_eq!(set.active(), None);
        assert_eq!(set.active_path(), None);
    }

    #[test]
    fn opening_adds_a_tab_at_the_end_and_activates_it() {
        let mut set = TabSet::new();
        assert_eq!(set.open(p("a"), id), Opened::Added(0));
        assert_eq!(set.open(p("b"), id), Opened::Added(1));
        assert_eq!(set.tabs(), ps(&["a", "b"]));
        assert_eq!(set.active(), Some(1));
        assert_eq!(set.active_path(), Some(p("b").as_path()));
    }

    #[test]
    fn opening_an_open_repository_switches_to_its_tab() {
        let mut set = set_with(&["a", "b", "c"]);
        assert_eq!(set.open(p("a"), id), Opened::Switched(0));
        assert_eq!(set.tabs().len(), 3);
        assert_eq!(set.active(), Some(0));
    }

    #[test]
    fn the_caller_decides_what_the_same_repository_is() {
        let mut set = TabSet::new();
        let top = |path: &Path| path.ancestors().nth(1).unwrap().to_path_buf();
        set.open(PathBuf::from("~/code/a/sub1"), top);
        assert_eq!(
            set.open(PathBuf::from("~/code/a/sub2"), top),
            Opened::Switched(0)
        );
        assert_eq!(set.tabs().len(), 1);
    }

    #[test]
    fn opening_a_recent_takes_it_out_of_the_recents() {
        let mut set = set_with(&["a", "b"]);
        set.close(0, id);
        assert_eq!(set.recents(), ps(&["a"]));
        set.open(p("a"), id);
        assert!(set.recents().is_empty());
    }

    #[test]
    fn closing_puts_the_tab_first_among_the_recents() {
        let mut set = set_with(&["a", "b", "c"]);
        assert_eq!(set.close(0, id), Some(p("a")));
        assert_eq!(set.close(0, id), Some(p("b")));
        assert_eq!(set.recents(), ps(&["b", "a"]));
        assert_eq!(set.tabs(), ps(&["c"]));
    }

    #[test]
    fn a_recent_is_never_listed_twice_and_moves_to_the_front() {
        let mut set = set_with(&["a", "b"]);
        set.close(0, id);
        set.close(0, id);
        assert_eq!(set.recents(), ps(&["b", "a"]));
        set.open(p("a"), id);
        set.close(0, id);
        assert_eq!(set.recents(), ps(&["a", "b"]));
    }

    #[test]
    fn a_recent_with_the_same_identity_is_replaced_by_the_newer_spelling() {
        let lower = |path: &Path| path.to_string_lossy().to_lowercase();
        let mut set = TabSet::new();
        set.open(PathBuf::from("~/Code/Repo"), lower);
        set.close(0, lower);
        set.open(PathBuf::from("~/code/other"), lower);
        set.open(PathBuf::from("~/code/repo"), lower);
        set.close(1, lower);
        assert_eq!(set.recents(), [PathBuf::from("~/code/repo")]);
    }

    #[test]
    fn the_recents_are_capped_at_ten_dropping_the_oldest() {
        let mut set = TabSet::new();
        for n in 0..14 {
            set.open(p(&format!("r{n}")), id);
            set.close(0, id);
        }
        assert_eq!(set.recents().len(), MAX_RECENTS);
        assert_eq!(set.recents()[0], p("r13"));
        assert_eq!(set.recents()[9], p("r4"));
    }

    #[test]
    fn closing_the_active_tab_activates_the_one_that_takes_its_place() {
        let mut set = set_with(&["a", "b", "c", "d"]);
        set.set_active(1);
        set.close(1, id);
        assert_eq!(set.active_path(), Some(p("c").as_path()));
        set.close(2, id);
        assert_eq!(
            set.active_path(),
            Some(p("c").as_path()),
            "closing the last, not the active"
        );
        set.set_active(1);
        set.close(1, id);
        assert_eq!(
            set.active_path(),
            Some(p("a").as_path()),
            "the last one: the one before"
        );
    }

    #[test]
    fn closing_another_tab_keeps_the_active_tab() {
        let mut set = set_with(&["a", "b", "c", "d"]);
        set.set_active(2);
        set.close(0, id);
        assert_eq!(set.active_path(), Some(p("c").as_path()));
        assert_eq!(set.active(), Some(1));
        set.close(2, id);
        assert_eq!(set.active_path(), Some(p("c").as_path()));
    }

    #[test]
    fn closing_the_last_tab_leaves_no_active_tab() {
        let mut set = set_with(&["a"]);
        set.close(0, id);
        assert_eq!(set.active(), None);
        assert!(set.tabs().is_empty());
    }

    #[test]
    fn closing_a_tab_that_does_not_exist_changes_nothing() {
        let mut set = set_with(&["a", "b"]);
        let before = set.clone();
        assert_eq!(set.close(2, id), None);
        assert_eq!(set, before);
    }

    #[test]
    fn set_active_checks_the_index() {
        let mut set = set_with(&["a", "b"]);
        assert!(set.set_active(0));
        assert_eq!(set.active(), Some(0));
        assert!(!set.set_active(2));
        assert_eq!(set.active(), Some(0));
    }

    #[test]
    fn moving_a_tab_reorders_and_the_active_tab_follows_its_tab() {
        for (from, to, active, want_order, want_active) in [
            (0, 2, 0, ["b", "c", "a", "d"], 2),
            (2, 0, 2, ["c", "a", "b", "d"], 0),
            (0, 2, 1, ["b", "c", "a", "d"], 0),
            (2, 0, 1, ["c", "a", "b", "d"], 2),
            (0, 2, 3, ["b", "c", "a", "d"], 3),
            (1, 1, 1, ["a", "b", "c", "d"], 1),
            (3, 0, 0, ["d", "a", "b", "c"], 1),
        ] {
            let mut set = set_with(&["a", "b", "c", "d"]);
            set.set_active(active);
            let active_before = set.active_path().unwrap().to_path_buf();
            assert!(set.move_tab(from, to));
            assert_eq!(set.tabs(), ps(&want_order), "{from}->{to}");
            assert_eq!(
                set.active(),
                Some(want_active),
                "{from}->{to} active {active}"
            );
            assert_eq!(set.active_path(), Some(active_before.as_path()));
        }
    }

    #[test]
    fn moving_out_of_range_changes_nothing() {
        let mut set = set_with(&["a", "b"]);
        let before = set.clone();
        assert!(!set.move_tab(2, 0));
        assert!(!set.move_tab(0, 2));
        assert_eq!(set, before);
    }

    #[test]
    fn recents_can_be_forgotten_one_by_one_or_all() {
        let mut set = set_with(&["a", "b", "c"]);
        set.close(0, id);
        set.close(0, id);
        assert!(set.forget_recent(0));
        assert_eq!(set.recents(), ps(&["a"]));
        assert!(!set.forget_recent(1));
        set.clear_recents();
        assert!(set.recents().is_empty());
    }

    #[test]
    fn from_parts_puts_stored_data_right() {
        let set = TabSet::from_parts(
            ps(&["a", "b", "a", "c"]),
            Some(3),
            ps(&["b", "x", "y", "x", "c", "z"]),
            id,
        );
        assert_eq!(set.tabs(), ps(&["a", "b", "c"]));
        assert_eq!(set.active_path(), Some(p("c").as_path()));
        assert_eq!(set.recents(), ps(&["x", "y", "z"]));
    }

    #[test]
    fn from_parts_with_a_bad_active_index_uses_the_first_tab() {
        let set = TabSet::from_parts(ps(&["a", "b"]), Some(7), vec![], id);
        assert_eq!(set.active(), Some(0));
        let set = TabSet::from_parts(ps(&["a", "b"]), None, vec![], id);
        assert_eq!(set.active(), Some(0));
        let set = TabSet::from_parts(vec![], Some(0), ps(&["a"]), id);
        assert_eq!(set.active(), None);
    }

    #[test]
    fn from_parts_maps_the_active_tab_through_the_removed_duplicates() {
        let set = TabSet::from_parts(ps(&["a", "a", "b"]), Some(2), vec![], id);
        assert_eq!(set.active(), Some(1));
        let set = TabSet::from_parts(ps(&["a", "a", "b"]), Some(1), vec![], id);
        assert_eq!(
            set.active(),
            Some(0),
            "the duplicate stands for the first one"
        );
    }

    #[test]
    fn from_parts_cuts_the_lists() {
        let many: Vec<PathBuf> = (0..300).map(|n| p(&format!("t{n}"))).collect();
        let set = TabSet::from_parts(many.clone(), Some(250), many.clone(), id);
        assert_eq!(set.tabs().len(), MAX_SAVED_TABS);
        assert_eq!(set.active(), Some(0), "the active tab was cut off");
        assert_eq!(set.recents().len(), MAX_RECENTS);
        assert_eq!(set.recents()[0], p("t100"));
    }

    #[test]
    fn the_lexical_id_ignores_trailing_separators() {
        assert_eq!(
            lexical_id(Path::new("~/code/a/")),
            lexical_id(Path::new("~/code/a"))
        );
        assert_ne!(
            lexical_id(Path::new("~/code/a")),
            lexical_id(Path::new("~/code/b"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_lexical_id_ignores_case_and_slash_kind_on_windows() {
        assert_eq!(
            lexical_id(Path::new("C:\\Code\\Repo\\")),
            lexical_id(Path::new("c:/code/repo"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_lexical_id_is_case_sensitive_off_windows() {
        assert_ne!(
            lexical_id(Path::new("~/Code")),
            lexical_id(Path::new("~/code"))
        );
    }
}
