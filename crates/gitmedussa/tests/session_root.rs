//! A tab opened from a folder inside a repository is saved as the repository's top once its load
//! has found the top, so that a restored tab has the repository's name before it loads. What is
//! kept per repository (the folds) follows the tab from the folder to the top, and the folder on
//! the command line finds the tab of its repository.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{Remembered, SAVE_PAUSE, StartState};
use gitmedussa_core::panel::{FoldKey, Section};
use gitmedussa_core::settings::{Settings, SettingsStore, lexical_id};
use gitmedussa_core::{CommitGraph, LoadEvent, RepositoryInfo};
use gpui::TestAppContext;
use session_common::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use tabs_common::{Rig, history, open_start};

fn tags() -> Vec<(FoldKey, bool)> {
    vec![(FoldKey::Section(Section::Tags), true)]
}

fn sub() -> PathBuf {
    folder("one").join("deploy")
}

fn start(settings: &Settings, command_line: Option<&Path>) -> StartState {
    StartState::Restored(Box::new(Remembered::new(settings, command_line)))
}

/// Settings saved by an older build: the tab and its folds are named by the folder that was
/// opened, a subfolder of the repository `one`.
fn legacy() -> Settings {
    let mut saved = Settings::new();
    saved.tabs = gitmedussa_core::settings::TabSet::from_parts(
        vec![sub()],
        Some(0),
        Vec::new(),
        |path: &Path| lexical_id(path),
    );
    saved.set_folds(&sub(), tags(), |path: &Path| lexical_id(path));
    saved
}

fn snapshot(rig: &mut Rig<'_>) -> Settings {
    rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx))
}

fn attach(rig: &mut Rig<'_>, store: SettingsStore) -> Arc<AtomicUsize> {
    let (writer, count) = counting_writer();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    rig.cx.run_until_parked();
    count
}

fn pass_the_pause(rig: &mut Rig<'_>) {
    rig.cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    rig.cx.run_until_parked();
}

fn saved(dir: &TempDir) -> Settings {
    Settings::parse(&std::fs::read(dir.file()).expect("a settings file")).settings
}

#[gpui::test]
fn a_tab_opened_from_a_subfolder_is_saved_as_the_top_once_it_has_loaded(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    rig.open_folder(&sub());
    rig.feed(&sub(), history(&folder("one"), 5));
    let kept = snapshot(&mut rig);
    assert_eq!(kept.tabs.tabs(), [folder("one")]);
    assert_eq!(kept.tabs.active(), Some(0));
    assert!(kept.tabs.recents().is_empty());
    // The recents the window lists are by the top at once, one entry for the repository.
    let live = rig
        .main
        .read_with(rig.cx, |m, _| m.recent_repositories().to_vec());
    assert_eq!(live, [folder("one")]);
}

#[gpui::test]
fn a_tab_opened_from_a_subfolder_has_the_repository_name_at_the_next_start_before_it_loads(
    cx: &mut TestAppContext,
) {
    // First run: open from the subfolder, let it load, and what the window would save.
    let first = {
        let mut rig = tabs_common::open(cx);
        rig.open_folder(&sub());
        rig.feed(&sub(), history(&folder("one"), 5));
        snapshot(&mut rig)
    };
    // Second run: another tab is the active one, so the tab opened from the subfolder is not
    // loaded; the tab list is what the first run saved.
    let mut tabs = vec![folder("other")];
    tabs.extend(first.tabs.tabs().iter().cloned());
    let mut second = first.clone();
    second.tabs =
        gitmedussa_core::settings::TabSet::from_parts(tabs, Some(0), Vec::new(), |path: &Path| {
            lexical_id(path)
        });
    let mut rig = open_start(cx, false, start(&second, None));
    assert_eq!(
        rig.titles(),
        [("other".to_string(), true), ("one".to_string(), false)]
    );
    let started = rig.main.read_with(rig.cx, |m, _| m.tabs()[1].started);
    assert!(!started, "the tab was not loaded");
}

#[gpui::test]
fn learning_the_top_asks_for_a_save_and_the_file_has_the_top(cx: &mut TestAppContext) {
    let dir = TempDir::new("learn-top");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, dir.store());
    rig.open_folder(&sub());
    pass_the_pause(&mut rig);
    assert_eq!(saved(&dir).tabs.tabs(), [sub()], "not loaded: the folder");
    let before = session_common::writes(&writes_made);
    rig.feed(&sub(), history(&folder("one"), 5));
    pass_the_pause(&mut rig);
    assert_eq!(session_common::writes(&writes_made), before + 1);
    let file = saved(&dir);
    assert_eq!(file.tabs.tabs(), [folder("one")]);
}

#[gpui::test]
fn the_folds_of_a_legacy_subfolder_tab_move_to_the_top_when_it_loads(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, start(&legacy(), None));
    // The folds were found for the tab as it was saved.
    let before = snapshot(&mut rig);
    assert_eq!(before.fold_repos()[0].repo, sub());
    rig.feed(&sub(), history(&folder("one"), 5));
    let after = snapshot(&mut rig);
    assert_eq!(after.tabs.tabs(), [folder("one")]);
    assert_eq!(after.fold_repos().len(), 1);
    assert_eq!(after.fold_repos()[0].repo, folder("one"));
    assert_eq!(after.fold_repos()[0].folds, tags());
}

#[gpui::test]
fn the_folds_are_found_again_when_the_saved_top_is_restored(cx: &mut TestAppContext) {
    let kept = {
        let mut rig = open_start(cx, false, start(&legacy(), None));
        rig.feed(&sub(), history(&folder("one"), 5));
        snapshot(&mut rig)
    };
    let mut rig = open_start(cx, false, start(&kept, None));
    let remembered = rig.main.read_with(rig.cx, |m, cx| m.remembered_folds(cx));
    assert_eq!(remembered.len(), 1);
    assert_eq!(remembered[0].0, folder("one"));
    rig.feed(&folder("one"), history(&folder("one"), 5));
    assert_eq!(snapshot(&mut rig).fold_repos()[0].folds, tags());
}

#[gpui::test]
fn the_folds_of_a_closed_subfolder_tab_stay_with_its_recent_top(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, start(&legacy(), None));
    rig.feed(&sub(), history(&folder("one"), 5));
    let id = rig.active();
    rig.close(id);
    let kept = snapshot(&mut rig);
    assert!(kept.tabs.tabs().is_empty());
    assert_eq!(kept.tabs.recents(), [folder("one")]);
    assert_eq!(kept.fold_repos().len(), 1);
    assert_eq!(kept.fold_repos()[0].repo, folder("one"));
    assert_eq!(kept.fold_repos()[0].folds, tags());
}

#[gpui::test]
fn opening_the_closed_repository_again_brings_its_folds_back(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, start(&legacy(), None));
    rig.feed(&sub(), history(&folder("one"), 5));
    let id = rig.active();
    rig.close(id);
    rig.open_folder(&sub());
    rig.feed(&sub(), history(&folder("one"), 5));
    let kept = snapshot(&mut rig);
    assert_eq!(kept.tabs.tabs(), [folder("one")]);
    assert_eq!(kept.fold_repos().len(), 1);
    assert_eq!(kept.fold_repos()[0].repo, folder("one"));
    assert_eq!(kept.fold_repos()[0].folds, tags());
}

#[gpui::test]
fn a_repository_with_no_work_tree_is_saved_as_the_folder_that_was_opened(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    rig.open_folder(&sub());
    let bare = vec![
        LoadEvent::Opened(RepositoryInfo {
            work_tree: None,
            git_dir: sub(),
            common_dir: sub(),
            is_bare: true,
            commit_graph: CommitGraph::Single,
            opened_inside_work_tree: false,
        }),
        LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false,
        },
    ];
    rig.feed(&sub(), bare);
    assert_eq!(snapshot(&mut rig).tabs.tabs(), [sub()]);
}

/// A repository on the disk: `top/.git` is a folder, `top/deploy` an ordinary folder inside it.
struct OnDisk {
    _dir: TempDir,
    top: PathBuf,
    deploy: PathBuf,
}

fn on_disk(name: &str) -> OnDisk {
    let dir = TempDir::new(name);
    let top = dir.path().join("hoops");
    let deploy = top.join("deploy");
    std::fs::create_dir_all(top.join(".git")).unwrap();
    std::fs::create_dir_all(&deploy).unwrap();
    OnDisk {
        _dir: dir,
        top,
        deploy,
    }
}

fn saved_tabs(paths: &[&Path], active: usize) -> Settings {
    let mut saved = Settings::new();
    saved.tabs = gitmedussa_core::settings::TabSet::from_parts(
        paths.iter().map(|p| p.to_path_buf()).collect(),
        Some(active),
        Vec::new(),
        |path: &Path| lexical_id(path),
    );
    saved
}

#[gpui::test]
fn a_command_line_subfolder_of_a_saved_top_switches_to_its_tab_and_loads_once(
    cx: &mut TestAppContext,
) {
    let repo = on_disk("cli-sub");
    let other = folder("other");
    let saved = saved_tabs(&[&other, &repo.top], 0);
    let mut rig = open_start(cx, false, start(&saved, Some(&repo.deploy)));
    assert_eq!(rig.titles().len(), 2, "no tab for the subfolder");
    assert_eq!(rig.titles()[1], ("hoops".to_string(), true));
    assert_eq!(rig.load_count(), 1);
    assert_eq!(rig.loads.borrow()[0].0, repo.top);
}

#[gpui::test]
fn a_command_line_folder_with_its_own_git_entry_is_its_own_tab(cx: &mut TestAppContext) {
    let repo = on_disk("cli-nested");
    // A submodule or a linked work tree has a `.git` file of its own.
    std::fs::write(repo.deploy.join(".git"), "gitdir: ../.git/modules/deploy\n").unwrap();
    let saved = saved_tabs(&[&repo.top], 0);
    let rig_tabs = {
        let mut rig = open_start(cx, false, start(&saved, Some(&repo.deploy)));
        rig.titles()
    };
    assert_eq!(rig_tabs.len(), 2);
    assert_eq!(rig_tabs[1], ("deploy".to_string(), true));
}

#[gpui::test]
fn a_command_line_folder_that_is_a_saved_top_is_still_its_tab(cx: &mut TestAppContext) {
    let repo = on_disk("cli-top");
    let saved = saved_tabs(&[&repo.top], 0);
    let rig = open_start(cx, false, start(&saved, Some(&repo.top)));
    assert_eq!(rig.load_count(), 1);
}

/// Retry on the tab shown, as the user does.
fn retry(rig: &mut Rig<'_>) {
    let at = rig
        .cx
        .debug_bounds("retry-load")
        .expect("the error page is drawn")
        .center();
    rig.cx.simulate_click(at, gpui::Modifiers::none());
    rig.cx.run_until_parked();
}

/// A load that found the top of the work tree and then failed.
fn found_the_top_then_failed(top: &Path) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history(top, 0);
    events.truncate(1);
    events.push(tabs_common::failed());
    events
}

#[gpui::test]
fn a_retry_that_fails_keeps_the_repository_name_the_saved_top_and_its_folds(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, start(&legacy(), None));
    rig.feed(&sub(), found_the_top_then_failed(&folder("one")));
    assert_eq!(rig.titles(), [("one".to_string(), true)]);
    retry(&mut rig);
    // The load that retry starts is for the repository's top, and it fails as well.
    rig.feed(&folder("one"), found_the_top_then_failed(&folder("one")));
    assert_eq!(rig.titles(), [("one".to_string(), true)]);
    let kept = snapshot(&mut rig);
    assert_eq!(kept.tabs.tabs(), [folder("one")]);
    assert!(kept.tabs.recents().is_empty(), "{:?}", kept.tabs.recents());
    let live = rig
        .main
        .read_with(rig.cx, |m, _| m.recent_repositories().to_vec());
    assert_eq!(live, [folder("one")]);
    assert_eq!(kept.fold_repos().len(), 1);
    assert_eq!(kept.fold_repos()[0].repo, folder("one"));
    assert_eq!(kept.fold_repos()[0].folds, tags());
}

/// What a load reports for a git directory whose work tree (`core.worktree`) lies elsewhere and
/// does not hold the folder that was opened.
fn work_tree_elsewhere(top: &Path) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    vec![
        LoadEvent::Opened(RepositoryInfo {
            work_tree: Some(top.to_path_buf()),
            git_dir: sub(),
            common_dir: sub(),
            is_bare: false,
            opened_inside_work_tree: false,
            commit_graph: CommitGraph::Single,
        }),
        tabs_common::failed(),
    ]
}

#[gpui::test]
fn a_work_tree_elsewhere_changes_neither_the_name_nor_the_saved_tab_nor_retry(
    cx: &mut TestAppContext,
) {
    let elsewhere = folder("elsewhere").join("work");
    let mut rig = tabs_common::open(cx);
    rig.open_folder(&sub());
    rig.feed(&sub(), work_tree_elsewhere(&elsewhere));
    let check = |rig: &mut Rig<'_>| {
        assert_eq!(rig.titles(), [("deploy".to_string(), true)]);
        let kept = snapshot(rig);
        assert_eq!(kept.tabs.tabs(), [sub()]);
        assert!(kept.tabs.recents().is_empty());
        let live = rig
            .main
            .read_with(rig.cx, |m, _| m.recent_repositories().to_vec());
        assert_eq!(live, [sub()]);
    };
    check(&mut rig);
    retry(&mut rig);
    assert_eq!(
        rig.loads.borrow().last().unwrap().0,
        sub(),
        "retry opens the folder"
    );
    rig.feed(&sub(), work_tree_elsewhere(&elsewhere));
    check(&mut rig);
}
