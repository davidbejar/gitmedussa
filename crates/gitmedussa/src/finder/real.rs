//! The window's own finder source: the open and recent repositories, the refs of the repository
//! shown, its changed files and the commands, and what running each of them does.
//!
//! `entries` is asked once each time the finder opens and builds the list from what the window
//! already holds in memory: the tabs, the refs the graph loaded, the files the right panel lists.
//! No Git run, no file system read, nothing kept while the finder is closed. `run` gets only the
//! id of the entry, after the finder has closed, and looks the thing up again in the state of
//! that moment; an id whose thing is gone does nothing.

use super::commands::{command_entries, Command};
use super::home::home_folder;
use super::source::{Entry, EntryId, FinderMode, FinderSource};
use super::sources::{
    file_entries, parse, ref_entries, repository_entries, FileFact, FileList, RefTarget, Target,
};
use crate::diff::DiffMode;
use crate::main_window::{
    About, CloseTab, FocusSearch, MainView, NextTab, OpenRepository, PreviousTab, Quit, Refresh,
    ToggleBranchesPanel, ToggleDetailsPanel,
};
use crate::shell::commit_details::format::lossy;
use crate::shell::commit_details::model::Files;
use crate::shell::commit_details::FileLayout;
use crate::shell::left_panel::jump_to_commit;
use crate::shell::uncommitted::List;
use gitmedussa_core::{ChangeStatus, RefKind};
use gpui::{App, ClipboardItem, ClipboardKind, Context, Window};
use std::path::PathBuf;
use std::rc::Rc;

/// The most changed files the finder lists. A commit that changed more has the rest in the right
/// panel; the box is built for a few thousand entries.
const FILE_LIMIT: usize = 5_000;

/// What gives the recent repositories, most recent first.
type Recents = Rc<dyn Fn(&MainView) -> Vec<PathBuf>>;

/// The source every window starts with.
pub struct RealSource {
    recents: Recents,
}

impl RealSource {
    /// The source with the window's own list of recent repositories.
    pub fn new() -> RealSource {
        RealSource::with_recents(recent_repositories)
    }

    /// The source with another list of recent repositories (for tests).
    pub fn with_recents(recents: impl Fn(&MainView) -> Vec<PathBuf> + 'static) -> RealSource {
        RealSource {
            recents: Rc::new(recents),
        }
    }
}

impl Default for RealSource {
    fn default() -> Self {
        RealSource::new()
    }
}

/// The recent repositories of the window, most recent first: [`MainView::recent_repositories`],
/// at most ten paths, cloned once per finder open.
fn recent_repositories(main: &MainView) -> Vec<PathBuf> {
    main.recent_repositories().to_vec()
}

impl FinderSource for RealSource {
    fn entries(&self, mode: FinderMode, main: &MainView, cx: &App) -> Vec<Entry> {
        let mut entries = Vec::new();
        if mode == FinderMode::Everything {
            entries.extend(repository_entries(
                &main.tabs(),
                &(self.recents)(main),
                home_folder().as_deref(),
            ));
            if let Some(graph) = main.graph() {
                let graph = graph.read(cx);
                entries.extend(ref_entries(graph.refs(), graph.stashes()));
            }
            entries.extend(changed_file_entries(main, cx));
        }
        entries.extend(command_entries(&main.finder_window_state(cx)));
        entries
    }

    fn run(
        &self,
        id: &EntryId,
        main: &mut MainView,
        window: &mut Window,
        cx: &mut Context<MainView>,
    ) {
        let Some(target) = parse(id.as_str()) else {
            return;
        };
        match target {
            Target::Repository(page) => {
                main.select_page(page, window, cx);
            }
            Target::Recent(path) => {
                // Only a repository the list still has: the id names it, the list decides.
                if (self.recents)(main).iter().any(|recent| recent == path) {
                    main.open_repository(path.to_path_buf(), cx);
                }
            }
            Target::Ref(target) => jump_to_ref(main, &target, window, cx),
            Target::File { list, index, path } => open_file(main, list, index, path, window, cx),
            Target::Command(command) => run_command(main, command, window, cx),
        }
    }
}

// ---- files -----------------------------------------------------------------------------------

/// The changed files of the list the right panel shows now: the work in progress, a stash, or the
/// selected commit; none when nothing is selected or the list has not arrived.
fn changed_file_entries(main: &MainView, cx: &App) -> Vec<Entry> {
    if main.uncommitted_shown() {
        let Some(panel) = main.uncommitted() else {
            return Vec::new();
        };
        let panel = panel.read(cx);
        let Some(snapshot) = panel.snapshot() else {
            return Vec::new();
        };
        let mut facts: Vec<FileFact<'_>> = Vec::new();
        for (list, entries) in [
            (FileList::Staged, &snapshot.staged),
            (FileList::Unstaged, &snapshot.unstaged),
        ] {
            for (index, entry) in entries.iter().enumerate() {
                facts.push(FileFact {
                    list,
                    index,
                    path: &entry.request.path,
                    status: entry.status(),
                });
            }
        }
        facts.extend(
            snapshot
                .untracked
                .iter()
                .enumerate()
                .filter(|(_, item)| !item.is_folder)
                .map(|(index, item)| FileFact {
                    list: FileList::Untracked,
                    index,
                    path: &item.path,
                    status: ChangeStatus::Added,
                }),
        );
        file_entries(facts.into_iter().take(FILE_LIMIT))
    } else if main.stash_shown() {
        let Some(panel) = main.stash_panel() else {
            return Vec::new();
        };
        let panel = panel.read(cx);
        file_entries(
            panel
                .listed_entries()
                .iter()
                .enumerate()
                .take(FILE_LIMIT)
                .map(|(index, entry)| FileFact {
                    list: FileList::Stash,
                    index,
                    path: &entry.path,
                    status: entry.status,
                }),
        )
    } else {
        let Some(panel) = main.details() else {
            return Vec::new();
        };
        let panel = panel.read(cx);
        let Some(Files::Listed { listing, .. }) = panel.shown().map(|shown| &shown.files) else {
            return Vec::new();
        };
        file_entries(
            listing
                .files()
                .iter()
                .enumerate()
                .take(FILE_LIMIT)
                .map(|(index, file)| FileFact {
                    list: FileList::Commit,
                    index,
                    path: file.path(),
                    status: file.status(),
                }),
        )
    }
}

/// Opens the diff of the file the id names, through the call a click on its row in the right
/// panel makes. Does nothing unless the list the id names is the one shown and still has that
/// path at that place.
fn open_file(
    main: &mut MainView,
    list: FileList,
    index: usize,
    path: &str,
    _window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let wip = main.uncommitted_shown();
    let stash = main.stash_shown() && !wip;
    match list {
        FileList::Commit if !wip && !stash => {
            let Some(panel) = main.details() else {
                return;
            };
            let same = panel
                .read(cx)
                .shown()
                .is_some_and(|shown| match &shown.files {
                    Files::Listed { listing, .. } => listing
                        .files()
                        .get(index)
                        .is_some_and(|file| lossy(file.path()) == path),
                    _ => false,
                });
            if same {
                panel.update(cx, |panel, cx| panel.select_file_at(index, cx));
            }
        }
        FileList::Stash if stash => {
            let Some(panel) = main.stash_panel() else {
                return;
            };
            let same = panel
                .read(cx)
                .listed_entries()
                .get(index)
                .is_some_and(|entry| lossy(&entry.path) == path);
            if same {
                panel.update(cx, |panel, cx| panel.select_entry(index, cx));
            }
        }
        FileList::Staged | FileList::Unstaged | FileList::Untracked if wip => {
            let Some(panel) = main.uncommitted() else {
                return;
            };
            let found: Option<Box<[u8]>> = panel.read(cx).snapshot().and_then(|snapshot| {
                let bytes: &[u8] = match list {
                    FileList::Staged => &snapshot.staged.get(index)?.request.path,
                    FileList::Unstaged => &snapshot.unstaged.get(index)?.request.path,
                    _ => {
                        let item = snapshot.untracked.get(index)?;
                        if item.is_folder {
                            return None;
                        }
                        &item.path
                    }
                };
                (lossy(bytes) == path).then(|| Box::from(bytes))
            });
            let Some(bytes) = found else {
                return;
            };
            let list = match list {
                FileList::Staged => List::Staged,
                FileList::Unstaged => List::Unstaged,
                _ => List::Untracked,
            };
            panel.update(cx, |panel, cx| panel.choose_file(list, &bytes, cx));
        }
        _ => {}
    }
}

// ---- refs ------------------------------------------------------------------------------------

/// Selects the commit of the ref the id names, as a click on that ref in the left panel does. A
/// ref that a refresh has taken away since the finder opened does nothing.
fn jump_to_ref(
    main: &mut MainView,
    target: &RefTarget<'_>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let (Some(page), Some(graph)) = (main.active_page(), main.graph()) else {
        return;
    };
    let commit = {
        let graph = graph.read(cx);
        let find = |kind: RefKind, name: Option<&str>| {
            graph
                .refs()
                .iter()
                .find(|r| r.kind == kind && name.is_none_or(|name| r.name == name))
                .map(|r| r.target)
        };
        match target {
            RefTarget::Head => find(RefKind::Head, None),
            RefTarget::Local(name) => find(RefKind::LocalBranch, Some(name)),
            RefTarget::Remote(name) => find(RefKind::RemoteBranch, Some(name)),
            RefTarget::Tag(name) => find(RefKind::Tag, Some(name)),
            RefTarget::Stash(id) => graph
                .stashes()
                .iter()
                .find(|stash| stash.id == *id)
                .map(|stash| stash.id),
        }
    };
    if let Some(commit) = commit {
        jump_to_commit(main, page, &graph, &commit, window, cx);
    }
}

// ---- commands --------------------------------------------------------------------------------

/// Runs `command` if it can run now: the state is read again, since the window may have changed
/// since the finder opened. The ones with an action dispatch it, as the key and the menu do.
fn run_command(
    main: &mut MainView,
    command: Command,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    if !command.enabled(&main.finder_window_state(cx)) {
        return;
    }
    match command {
        Command::OpenRepository => window.dispatch_action(Box::new(OpenRepository), cx),
        Command::Refresh => window.dispatch_action(Box::new(Refresh), cx),
        Command::SearchCommits => window.dispatch_action(Box::new(FocusSearch), cx),
        Command::CloseTab => window.dispatch_action(Box::new(CloseTab), cx),
        Command::NextTab => window.dispatch_action(Box::new(NextTab), cx),
        Command::PreviousTab => window.dispatch_action(Box::new(PreviousTab), cx),
        Command::Quit => window.dispatch_action(Box::new(Quit), cx),
        Command::About => window.dispatch_action(Box::new(About), cx),
        Command::ToggleBranches => window.dispatch_action(Box::new(ToggleBranchesPanel), cx),
        Command::ToggleDetails => window.dispatch_action(Box::new(ToggleDetailsPanel), cx),
        Command::DiffUnified => choose_diff_mode(main, DiffMode::Unified, cx),
        Command::DiffSplit => choose_diff_mode(main, DiffMode::Split, cx),
        Command::DiffInline => choose_diff_mode(main, DiffMode::Inline, cx),
        Command::WordDiff => {
            let on = !main.diff_choices().get().word_diff;
            match main.diff_view() {
                Some(view) => view.update(cx, |view, cx| view.set_word_diff(on, cx)),
                None => {
                    let choices = main.diff_choices();
                    choices.set(crate::diff::DiffChoices {
                        word_diff: on,
                        ..choices.get()
                    });
                }
            }
        }
        Command::IgnoreWhitespace => {
            let on = !main.diff_choices().get().ignore_whitespace;
            match main.diff_view() {
                Some(view) => view.update(cx, |view, cx| view.set_ignore_whitespace(on, cx)),
                None => {
                    let choices = main.diff_choices();
                    choices.set(crate::diff::DiffChoices {
                        ignore_whitespace: on,
                        ..choices.get()
                    });
                }
            }
        }
        Command::FilesAsPath => choose_file_layout(main, FileLayout::Path, cx),
        Command::FilesAsTree => choose_file_layout(main, FileLayout::Tree, cx),
        Command::CopyHash => {
            let selected = main
                .graph()
                .and_then(|graph| graph.read(cx).selected_commit_id());
            if let Some(commit) = selected {
                cx.write_clipboard(
                    ClipboardKind::Standard,
                    ClipboardItem::new_string(commit.to_hex().as_str().to_string()),
                );
            }
        }
        Command::ShowAllBranches => {
            if let Some(graph) = main.graph() {
                crate::shell::branch_visibility::apply(
                    &graph,
                    &crate::shell::branch_visibility::BranchCommand::ShowAll,
                    cx,
                );
            }
        }
        // Milestone 1 is read-only: these are listed greyed out and `enabled` is false for them.
        Command::Undo
        | Command::Redo
        | Command::StageAll
        | Command::UnstageAll
        | Command::DiscardAll
        | Command::StashChanges
        | Command::PopStash
        | Command::CreateBranch
        | Command::Fetch
        | Command::Pull
        | Command::Push
        | Command::ExternalDiff => {}
    }
}

/// The diff layout, in the diff shown if there is one (it lays itself out again), else for the
/// next diff.
fn choose_diff_mode(main: &mut MainView, mode: DiffMode, cx: &mut Context<MainView>) {
    match main.diff_view() {
        Some(view) => view.update(cx, |view, cx| view.set_mode(mode, cx)),
        None => {
            let choices = main.diff_choices();
            choices.set(crate::diff::DiffChoices {
                mode,
                ..choices.get()
            });
        }
    }
}

/// Path or Tree for every list of the right panel, as the window keeps the choice.
fn choose_file_layout(main: &mut MainView, layout: FileLayout, cx: &mut Context<MainView>) {
    let mut choices = main.panel_choices(cx);
    choices.details.file_layout = layout;
    choices.uncommitted = layout;
    choices.stash = layout;
    main.set_panel_choices(choices, cx);
}
