//! Putting the live window's state into the settings the store holds.

use gitmedussa_core::panel::FoldKey;
use gitmedussa_core::settings::{lexical_id, Settings, TabSet, ViewSettings};
use std::path::PathBuf;

/// What the window says about the folds of one repository: the choices that differ from the
/// panel's default (none when the user put everything back).
pub(crate) type Folds = (PathBuf, Vec<(FoldKey, bool)>);

/// Replaces the tabs and the view choices of `settings` with the window's, and keeps the folds it
/// is told about (an empty list forgets the repository's). Folds of a repository the window did
/// not mention stay as the file had them, as long as the repository is a tab or a recent; the
/// others are dropped, so the file stays small.
pub(crate) fn fill(settings: &mut Settings, tabs: TabSet, view: ViewSettings, folds: Vec<Folds>) {
    settings.tabs = tabs;
    settings.view = view;
    for (repo, choices) in folds {
        settings.set_folds(&repo, choices, lexical_id);
    }
    settings.prune_folds(lexical_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::panel::Section;
    use std::path::Path;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("~/code/{name}"))
    }

    fn tags() -> Vec<(FoldKey, bool)> {
        vec![(FoldKey::Section(Section::Tags), true)]
    }

    fn tabs(open: &[&str], recents: &[&str]) -> TabSet {
        TabSet::from_parts(
            open.iter().map(|n| p(n)).collect(),
            Some(0),
            recents.iter().map(|n| p(n)).collect(),
            |path: &Path| lexical_id(path),
        )
    }

    fn repos(settings: &Settings) -> Vec<PathBuf> {
        settings
            .fold_repos()
            .iter()
            .map(|r| r.repo.clone())
            .collect()
    }

    #[test]
    fn the_tabs_and_the_view_choices_are_the_windows() {
        let mut settings = Settings::new();
        settings.view.diff.whole_file = true;
        let mut view = ViewSettings::default();
        view.layout
            .set_size(gitmedussa_core::settings::LayoutKey::LeftPanel, Some(300.));
        fill(&mut settings, tabs(&["a", "b"], &["x"]), view, vec![]);
        assert_eq!(settings.tabs, tabs(&["a", "b"], &["x"]));
        assert_eq!(settings.view, view);
    }

    #[test]
    fn the_folds_of_a_repository_are_the_windows_and_an_empty_list_forgets_them() {
        let mut settings = Settings::new();
        settings.set_folds(&p("a"), tags(), |path: &Path| lexical_id(path));
        fill(
            &mut settings,
            tabs(&["a", "b"], &[]),
            ViewSettings::default(),
            vec![(p("b"), tags()), (p("a"), vec![])],
        );
        assert_eq!(repos(&settings), [p("b")]);
        assert_eq!(settings.fold_repos()[0].folds, tags());
    }

    #[test]
    fn a_repository_the_window_did_not_mention_keeps_its_saved_folds_while_it_is_a_recent() {
        let mut settings = Settings::new();
        settings.set_folds(&p("old"), tags(), |path: &Path| lexical_id(path));
        settings.set_folds(&p("gone"), tags(), |path: &Path| lexical_id(path));
        fill(
            &mut settings,
            tabs(&["a"], &["old"]),
            ViewSettings::default(),
            vec![(p("a"), tags())],
        );
        assert_eq!(
            repos(&settings),
            [p("a"), p("old")],
            "tabs first, then recents"
        );
    }

    #[test]
    fn the_order_does_not_depend_on_the_order_the_window_lists_the_folds() {
        let one = vec![(p("b"), tags()), (p("a"), tags())];
        let two = vec![(p("a"), tags()), (p("b"), tags())];
        let (mut first, mut second) = (Settings::new(), Settings::new());
        fill(
            &mut first,
            tabs(&["a", "b"], &[]),
            ViewSettings::default(),
            one,
        );
        fill(
            &mut second,
            tabs(&["a", "b"], &[]),
            ViewSettings::default(),
            two,
        );
        assert_eq!(first.to_text(), second.to_text());
    }
}
