//! The recent repositories and the tab list the settings file keeps.

use crate::main_window::{TabEvent, TabInfo};
use crate::page::PageId;
use gitmedussa_core::settings::{lexical_id, TabSet, MAX_RECENTS};
use std::path::{Path, PathBuf};

/// One tab as the session sees it: what [`MainView::tabs`](crate::MainView::tabs) says, less
/// what is not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TabRow {
    pub id: PageId,
    /// The folder that was opened.
    pub path: PathBuf,
    /// The repository the tab stands for (the top of its work tree once loaded); what is saved.
    pub identity: PathBuf,
    pub active: bool,
}

impl From<&TabInfo> for TabRow {
    fn from(tab: &TabInfo) -> TabRow {
        TabRow {
            id: tab.id,
            path: tab.path.clone(),
            identity: tab.identity.clone(),
            active: tab.active,
        }
    }
}

/// The recent repositories, most recent first, at most [`gitmedussa_core::settings::MAX_RECENTS`].
/// A repository enters the list when it is opened or shown and moves to the front when it is
/// opened or shown again; closing its tab keeps it. The open tabs are in the list too.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Recents {
    list: Vec<PathBuf>,
}

impl Recents {
    /// The saved recents (the repositories that were closed), nothing else.
    pub fn from_saved(saved: &TabSet) -> Recents {
        let mut list = saved.recents().to_vec();
        list.truncate(MAX_RECENTS);
        Recents { list }
    }

    /// The repositories, most recent first.
    pub fn list(&self) -> &[PathBuf] {
        &self.list
    }

    /// Takes the open tabs in: the others first and the tab shown in front of them.
    pub fn seed(&mut self, rows: &[TabRow]) {
        for row in rows.iter().filter(|row| !row.active).rev() {
            self.promote(&row.identity);
        }
        for row in rows.iter().filter(|row| row.active) {
            self.promote(&row.identity);
        }
    }

    /// Takes in what a tab event says. `rows` are the tabs now, which may be later than the
    /// event (a subscriber runs after the update that emitted it).
    pub fn apply(&mut self, event: &TabEvent, rows: &[TabRow]) {
        self.name_by_identity(rows);
        match event {
            TabEvent::Opened { id, .. } | TabEvent::Selected { id, .. } => {
                if let Some(row) = rows.iter().find(|row| row.id == *id) {
                    self.promote(&row.identity);
                }
            }
            TabEvent::Closed { tab, .. } => {
                self.rename(&tab.path, &tab.identity);
                if !self.contains(&tab.identity) {
                    self.promote(&tab.identity);
                }
            }
            TabEvent::Moved { .. } | TabEvent::Reloaded { .. } => {}
        }
    }

    /// The loads of some tabs found the top of their repository: each entry listed by the
    /// folder a tab was opened as is listed by the top from now on, and a repeat is dropped.
    pub fn name_by_identity(&mut self, rows: &[TabRow]) {
        for row in rows {
            self.rename(&row.path, &row.identity);
        }
    }

    /// The tab list the settings file keeps for `rows`: the tabs in order with the active one,
    /// and the recents that are not open tabs. A tab is saved by its repository: the top of its
    /// work tree once the load has found it (so a restored tab has the repository's name before
    /// it loads), the folder that was opened until then and for a repository with no work tree.
    pub fn tab_set(&self, rows: &[TabRow]) -> TabSet {
        let tabs = rows.iter().map(|row| row.identity.clone()).collect();
        let active = rows.iter().position(|row| row.active);
        // Two spellings are one repository when their identities are: a recent that was listed
        // by the folder a tab was opened as is the tab's repository.
        let id = |path: &Path| {
            let identity = rows
                .iter()
                .find(|row| row.path == path || row.identity == path)
                .map_or(path, |row| row.identity.as_path());
            lexical_id(identity)
        };
        TabSet::from_parts(tabs, active, self.list.clone(), id)
    }

    fn contains(&self, path: &Path) -> bool {
        let key = lexical_id(path);
        self.list.iter().any(|entry| lexical_id(entry) == key)
    }

    /// Puts `path` first, once.
    fn promote(&mut self, path: &Path) {
        let key = lexical_id(path);
        self.list.retain(|entry| lexical_id(entry) != key);
        self.list.insert(0, path.to_path_buf());
        self.list.truncate(MAX_RECENTS);
    }

    /// A tab opened as `path` turned out to be the repository `identity`: its entry is listed by
    /// the repository from now on, and a repeat is dropped.
    fn rename(&mut self, path: &Path, identity: &Path) {
        let (old, new) = (lexical_id(path), lexical_id(identity));
        if old == new {
            return;
        }
        let Some(at) = self.list.iter().position(|entry| lexical_id(entry) == old) else {
            return;
        };
        self.list[at] = identity.to_path_buf();
        let mut seen: Vec<PathBuf> = Vec::new();
        self.list.retain(|entry| {
            let key = lexical_id(entry);
            let first = !seen.contains(&key);
            seen.push(key);
            first
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::main_window::ClosedTab;
    use gitmedussa_core::settings::{lexical_id, MAX_RECENTS};
    use std::path::Path;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn row(n: u64, name: &str, active: bool) -> TabRow {
        TabRow {
            id: PageId(n),
            path: p(name),
            identity: p(name),
            active,
        }
    }

    fn names(list: &[PathBuf]) -> Vec<String> {
        list.iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn saved(tabs: &[&str], active: usize, recents: &[&str]) -> TabSet {
        TabSet::from_parts(
            tabs.iter().map(|n| p(n)).collect(),
            Some(active),
            recents.iter().map(|n| p(n)).collect(),
            |path: &Path| lexical_id(path),
        )
    }

    fn closed(n: u64, name: &str, index: usize) -> TabEvent {
        TabEvent::Closed {
            tab: ClosedTab {
                id: PageId(n),
                path: p(name),
                identity: p(name),
            },
            index,
        }
    }

    fn opened(n: u64, index: usize) -> TabEvent {
        TabEvent::Opened {
            id: PageId(n),
            index,
        }
    }

    fn selected(n: u64, index: usize) -> TabEvent {
        TabEvent::Selected {
            id: PageId(n),
            index,
        }
    }

    #[test]
    fn the_saved_recents_come_back_in_their_order() {
        let recents = Recents::from_saved(&saved(&["a"], 0, &["x", "y", "z"]));
        assert_eq!(names(recents.list()), ["x", "y", "z"]);
    }

    #[test]
    fn the_open_tabs_join_the_recents_with_the_shown_one_in_front() {
        let mut recents = Recents::from_saved(&saved(&["a", "b", "c"], 1, &["x", "y"]));
        recents.seed(&[row(1, "a", false), row(2, "b", true), row(3, "c", false)]);
        assert_eq!(names(recents.list()), ["b", "a", "c", "x", "y"]);
    }

    #[test]
    fn what_the_file_kept_is_what_the_next_save_writes_so_a_start_changes_nothing() {
        let file = saved(&["a", "b"], 1, &["x", "y"]);
        let mut recents = Recents::from_saved(&file);
        let rows = [row(1, "a", false), row(2, "b", true)];
        recents.seed(&rows);
        assert_eq!(recents.tab_set(&rows), file);
    }

    #[test]
    fn a_new_tab_goes_to_the_front() {
        let mut recents = Recents::from_saved(&saved(&["a"], 0, &["x"]));
        recents.seed(&[row(1, "a", true)]);
        let rows = [row(1, "a", false), row(2, "b", true)];
        recents.apply(&opened(2, 1), &rows);
        recents.apply(&selected(2, 1), &rows);
        assert_eq!(names(recents.list()), ["b", "a", "x"]);
    }

    #[test]
    fn showing_a_tab_again_moves_it_to_the_front() {
        let rows = [row(1, "a", false), row(2, "b", true), row(3, "c", false)];
        let mut recents = Recents::default();
        recents.seed(&rows);
        assert_eq!(names(recents.list()), ["b", "a", "c"]);
        recents.apply(&selected(3, 2), &rows);
        assert_eq!(names(recents.list()), ["c", "b", "a"]);
    }

    #[test]
    fn a_closed_tab_stays_in_the_recents_and_the_neighbour_shown_moves_up() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", false), row(2, "b", true), row(3, "c", false)]);
        // The subscriber runs after both events: the rows are the final ones.
        let rows = [row(1, "a", false), row(3, "c", true)];
        recents.apply(&closed(2, "b", 1), &rows);
        recents.apply(&selected(3, 1), &rows);
        assert_eq!(names(recents.list()), ["c", "b", "a"]);
        let kept = recents.tab_set(&rows);
        assert_eq!(kept.tabs(), [p("a"), p("c")]);
        assert_eq!(kept.active(), Some(1));
        assert_eq!(
            kept.recents(),
            [p("b")],
            "an open tab is not a saved recent"
        );
    }

    #[test]
    fn closing_the_last_or_a_background_tab_keeps_it_as_a_recent() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", true), row(2, "b", false)]);
        recents.apply(&closed(2, "b", 1), &[row(1, "a", true)]);
        assert_eq!(names(recents.list()), ["a", "b"]);
        assert_eq!(recents.tab_set(&[row(1, "a", true)]).recents(), [p("b")]);
    }

    #[test]
    fn a_tab_that_was_never_taken_in_enters_when_it_closes() {
        let mut recents = Recents::from_saved(&saved(&["a"], 0, &["x"]));
        recents.apply(&closed(9, "gone", 0), &[row(1, "a", true)]);
        assert_eq!(names(recents.list()), ["gone", "x"]);
    }

    #[test]
    fn a_duplicate_closed_once_loaded_leaves_one_entry_and_one_tab() {
        // Two tabs for one repository: the newer one is closed when its identity is found.
        let older = TabRow {
            identity: p("top"),
            ..row(1, "top", true)
        };
        let mut recents = Recents::default();
        recents.seed(&[older.clone(), row(2, "top/sub", false)]);
        let rows = [older];
        recents.apply(
            &TabEvent::Closed {
                tab: ClosedTab {
                    id: PageId(2),
                    path: p("top/sub"),
                    identity: p("top"),
                },
                index: 1,
            },
            &rows,
        );
        assert_eq!(recents.list(), [p("top")]);
        let kept = recents.tab_set(&rows);
        assert_eq!(kept.tabs(), [p("top")]);
        assert!(kept.recents().is_empty(), "{:?}", kept.recents());
    }

    #[test]
    fn a_reload_changes_the_page_and_nothing_else() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", false), row(2, "b", true)]);
        let before = recents.clone();
        let rows = [row(1, "a", false), row(5, "b", true)];
        recents.apply(
            &TabEvent::Reloaded {
                old: PageId(2),
                new: PageId(5),
                index: 1,
            },
            &rows,
        );
        assert_eq!(recents, before);
        assert_eq!(recents.tab_set(&rows).active(), Some(1));
    }

    #[test]
    fn a_reload_then_selecting_the_new_page_only_moves_it_to_the_front() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", true), row(2, "b", false)]);
        let rows = [row(1, "a", false), row(7, "b", true)];
        recents.apply(&selected(7, 1), &rows);
        assert_eq!(names(recents.list()), ["b", "a"]);
    }

    #[test]
    fn showing_the_welcome_screen_keeps_every_tab_as_a_recent_and_saves_no_tab() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", false), row(2, "b", true), row(3, "c", false)]);
        // One Closed per tab, last to first, and the rows are empty by the time they are heard.
        for (n, name, index) in [(3, "c", 2), (2, "b", 1), (1, "a", 0)] {
            recents.apply(&closed(n, name, index), &[]);
        }
        assert_eq!(names(recents.list()), ["b", "a", "c"]);
        let kept = recents.tab_set(&[]);
        assert!(kept.tabs().is_empty());
        assert_eq!(kept.active(), None);
        assert_eq!(kept.recents(), [p("b"), p("a"), p("c")]);
    }

    #[test]
    fn moving_a_tab_changes_the_saved_order_and_not_the_recents() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", false), row(2, "b", true), row(3, "c", false)]);
        let before = names(recents.list());
        let rows = [row(3, "c", false), row(1, "a", false), row(2, "b", true)];
        recents.apply(
            &TabEvent::Moved {
                id: PageId(3),
                from: 2,
                to: 0,
            },
            &rows,
        );
        assert_eq!(names(recents.list()), before);
        let kept = recents.tab_set(&rows);
        assert_eq!(kept.tabs(), [p("c"), p("a"), p("b")]);
        assert_eq!(kept.active(), Some(2));
    }

    #[test]
    fn an_event_about_a_page_that_is_gone_changes_nothing() {
        let mut recents = Recents::default();
        recents.seed(&[row(1, "a", true)]);
        let before = recents.clone();
        recents.apply(&opened(4, 1), &[row(1, "a", true)]);
        recents.apply(&selected(4, 1), &[row(1, "a", true)]);
        assert_eq!(recents, before);
    }

    #[test]
    fn there_are_at_most_ten_and_the_oldest_falls_out() {
        let mut recents = Recents::default();
        let mut rows: Vec<TabRow> = Vec::new();
        for n in 0..12u64 {
            for r in &mut rows {
                r.active = false;
            }
            rows.push(row(n, &format!("r{n}"), true));
            recents.apply(&opened(n, rows.len() - 1), &rows);
        }
        assert_eq!(recents.list().len(), MAX_RECENTS);
        assert_eq!(recents.list()[0], p("r11"));
        assert_eq!(recents.list()[MAX_RECENTS - 1], p("r2"));
        // The file keeps the ones that are not tabs: all ten are tabs here.
        assert!(recents.tab_set(&rows).recents().is_empty());
    }

    #[test]
    fn opening_a_repository_that_was_closed_moves_it_to_the_front_once() {
        let mut recents = Recents::from_saved(&saved(&["a"], 0, &["x", "y", "z"]));
        recents.seed(&[row(1, "a", true)]);
        let rows = [row(1, "a", false), row(2, "z", true)];
        recents.apply(&opened(2, 1), &rows);
        assert_eq!(names(recents.list()), ["z", "a", "x", "y"]);
        assert_eq!(recents.tab_set(&rows).recents(), [p("x"), p("y")]);
    }

    #[test]
    fn a_tab_opened_as_a_subfolder_is_listed_by_its_repository() {
        let mut recents = Recents::default();
        let mut tab = row(1, "top/sub", true);
        recents.seed(&[tab.clone()]);
        assert_eq!(names(recents.list()), ["sub"]);
        // The load found the top of the work tree: the same repository, one entry.
        tab.identity = p("top");
        recents.apply(&selected(1, 0), &[tab.clone()]);
        assert_eq!(recents.list(), [p("top")]);
        // The file keeps the repository's top as the tab, not the folder that was opened.
        assert_eq!(recents.tab_set(&[tab]).tabs(), [p("top")]);
    }

    #[test]
    fn a_tab_not_loaded_yet_is_saved_as_the_folder_that_was_opened() {
        // Nothing is read from the disk to find a top: the identity is the opened folder.
        let recents = Recents::default();
        let rows = [row(1, "top/sub", true)];
        assert_eq!(recents.tab_set(&rows).tabs(), [p("top/sub")]);
    }

    #[test]
    fn two_tabs_with_one_top_are_saved_once() {
        let recents = Recents::default();
        let rows = [
            TabRow {
                identity: p("top"),
                ..row(1, "top/sub", true)
            },
            TabRow {
                identity: p("top"),
                ..row(2, "top", false)
            },
        ];
        let kept = recents.tab_set(&rows);
        assert_eq!(kept.tabs(), [p("top")]);
        assert_eq!(kept.active(), Some(0));
    }

    #[test]
    fn the_saved_tabs_are_the_repositories_without_repeats() {
        let recents = Recents::default();
        let rows = [row(1, "a", false), row(2, "a", true), row(3, "b", false)];
        let kept = recents.tab_set(&rows);
        assert_eq!(kept.tabs(), [p("a"), p("b")]);
        assert_eq!(kept.active(), Some(0), "the first of the repeats stays");
    }
}
