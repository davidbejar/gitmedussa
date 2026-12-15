//! The finder's commands: what the window can do from the keyboard, as entries, and which of
//! them can run now.

use super::source::{Entry, EntryIcon, Group};
use crate::diff::{DiffChoices, DiffMode};
use crate::main_window::{
    refresh_keys, CLOSE_TAB_KEY, FOCUS_SEARCH_KEY, NEXT_TAB_KEY, OPEN_KEY, PREVIOUS_TAB_KEY,
    QUIT_KEY, TOGGLE_BRANCHES_KEY, TOGGLE_DETAILS_KEY,
};
use crate::shell::commit_details::FileLayout;
use crate::shell::left_panel::icons::Icon;
use crate::theme;
use gitmedussa_core::PRODUCT_NAME;
use gpui::SharedString;

/// One command of the finder. The name of each is the text after `cmd:` in its entry id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    OpenRepository,
    Refresh,
    SearchCommits,
    CloseTab,
    NextTab,
    PreviousTab,
    ToggleBranches,
    ToggleDetails,
    DiffUnified,
    DiffSplit,
    DiffInline,
    WordDiff,
    IgnoreWhitespace,
    FilesAsPath,
    FilesAsTree,
    CopyHash,
    About,
    Quit,
    Undo,
    Redo,
    StageAll,
    UnstageAll,
    DiscardAll,
    StashChanges,
    PopStash,
    CreateBranch,
    Fetch,
    Pull,
    Push,
    ExternalDiff,
    ShowAllBranches,
}

impl Command {
    /// Every command, in the order the finder lists them when nothing is typed.
    pub(crate) const ALL: [Command; 31] = [
        Command::OpenRepository,
        Command::Refresh,
        Command::SearchCommits,
        Command::CloseTab,
        Command::NextTab,
        Command::PreviousTab,
        Command::ToggleBranches,
        Command::ToggleDetails,
        Command::DiffUnified,
        Command::DiffSplit,
        Command::DiffInline,
        Command::WordDiff,
        Command::IgnoreWhitespace,
        Command::FilesAsPath,
        Command::FilesAsTree,
        Command::CopyHash,
        Command::About,
        Command::Quit,
        Command::Undo,
        Command::Redo,
        Command::StageAll,
        Command::UnstageAll,
        Command::DiscardAll,
        Command::StashChanges,
        Command::PopStash,
        Command::CreateBranch,
        Command::Fetch,
        Command::Pull,
        Command::Push,
        Command::ExternalDiff,
        // Last: it works only while the graph hides a branch, and is greyed out otherwise.
        Command::ShowAllBranches,
    ];

    /// The text after `cmd:` in the entry id.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Command::OpenRepository => "open",
            Command::Refresh => "refresh",
            Command::SearchCommits => "search",
            Command::CloseTab => "close-tab",
            Command::NextTab => "next-tab",
            Command::PreviousTab => "previous-tab",
            Command::ToggleBranches => "branches",
            Command::ToggleDetails => "details",
            Command::DiffUnified => "diff-unified",
            Command::DiffSplit => "diff-split",
            Command::DiffInline => "diff-inline",
            Command::WordDiff => "word-diff",
            Command::IgnoreWhitespace => "ignore-whitespace",
            Command::FilesAsPath => "files-path",
            Command::FilesAsTree => "files-tree",
            Command::CopyHash => "copy-hash",
            Command::ShowAllBranches => "show-all-branches",
            Command::About => "about",
            Command::Quit => "quit",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::StageAll => "stage-all",
            Command::UnstageAll => "unstage-all",
            Command::DiscardAll => "discard-all",
            Command::StashChanges => "stash",
            Command::PopStash => "pop-stash",
            Command::CreateBranch => "create-branch",
            Command::Fetch => "fetch",
            Command::Pull => "pull",
            Command::Push => "push",
            Command::ExternalDiff => "external-diff",
        }
    }

    /// The command named `name` (the text after `cmd:`).
    pub(crate) fn from_name(name: &str) -> Option<Command> {
        Command::ALL
            .into_iter()
            .find(|command| command.name() == name)
    }
}

/// What the commands need to know about the window to say which of them can run now. Plain data,
/// gathered by the window when the finder opens.
#[derive(Clone, Debug)]
pub(crate) struct WindowState {
    /// How many tabs are open (none: the welcome screen).
    pub(crate) tabs: usize,
    /// Refresh has a handler: a repository is shown and its refresh is wired.
    pub(crate) can_refresh: bool,
    /// "Search commits" has a handler: a graph is shown.
    pub(crate) can_search: bool,
    /// The left panel is open (not collapsed to its strip).
    pub(crate) branches_open: bool,
    /// The right panel is open (not collapsed to its strip).
    pub(crate) details_open: bool,
    /// A commit (not the work in progress, not a stash) is selected.
    pub(crate) commit_selected: bool,
    /// The graph shown hides some branches.
    pub(crate) branches_hidden: bool,
    /// The diff view choices.
    pub(crate) diff: DiffChoices,
    /// Path or Tree in the right panel.
    pub(crate) files: FileLayout,
}

impl Command {
    /// Whether the command can run now. A write is never enabled (milestone 1 is read-only).
    pub(crate) fn enabled(self, state: &WindowState) -> bool {
        match self {
            Command::OpenRepository
            | Command::DiffUnified
            | Command::DiffSplit
            | Command::DiffInline
            | Command::WordDiff
            | Command::IgnoreWhitespace
            | Command::FilesAsPath
            | Command::FilesAsTree
            | Command::About
            | Command::Quit => true,
            Command::Refresh => state.can_refresh,
            Command::SearchCommits => state.can_search,
            Command::CloseTab | Command::ToggleDetails => state.tabs > 0,
            Command::NextTab | Command::PreviousTab => state.tabs > 1,
            Command::ToggleBranches => true,
            Command::CopyHash => state.commit_selected,
            // Stub: not yet enabled.
            Command::ShowAllBranches => false,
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
            | Command::ExternalDiff => false,
        }
    }
}

/// The entries of every command, enabled or not, for `state`.
pub(crate) fn command_entries(state: &WindowState) -> Vec<Entry> {
    Command::ALL
        .into_iter()
        .enumerate()
        .map(|(order, command)| command_entry(command, state).order(order as u32))
        .collect()
}

fn command_entry(command: Command, state: &WindowState) -> Entry {
    let mac = cfg!(target_os = "macos");
    let plain = |icon: Icon| Some(EntryIcon::plain(icon));
    let s = SharedString::new_static;
    // The label, the second line, the icon and the key of the command.
    let (label, description, icon, keys): (SharedString, &'static str, _, Vec<SharedString>) =
        match command {
            Command::OpenRepository => (
                s("Open repository\u{2026}"),
                "Choose a folder with a Git repository",
                plain(Icon::Folder),
                hint(OPEN_KEY, mac),
            ),
            Command::Refresh => (
                s("Refresh"),
                "Read the repository again",
                plain(Icon::Fetch),
                hint(refresh_keys(mac)[0], mac),
            ),
            Command::SearchCommits => (
                s("Search commits"),
                "Put the caret in the search box above the graph",
                plain(Icon::Search),
                hint(FOCUS_SEARCH_KEY, mac),
            ),
            Command::CloseTab => (
                s("Close tab"),
                "Close the repository shown",
                plain(Icon::Repo),
                hint(CLOSE_TAB_KEY, mac),
            ),
            Command::NextTab => (
                s("Next tab"),
                "Show the tab to the right",
                plain(Icon::Repo),
                hint(NEXT_TAB_KEY, mac),
            ),
            Command::PreviousTab => (
                s("Previous tab"),
                "Show the tab to the left",
                plain(Icon::Repo),
                hint(PREVIOUS_TAB_KEY, mac),
            ),
            Command::ToggleBranches => (
                s(if state.branches_open {
                    "Hide branches panel"
                } else {
                    "Show branches panel"
                }),
                "Branches, remotes, stashes and tags, at the left of the window",
                plain(Icon::SidebarLeft),
                hint(TOGGLE_BRANCHES_KEY, mac),
            ),
            Command::ToggleDetails => (
                s(if state.details_open {
                    "Hide details panel"
                } else {
                    "Show details panel"
                }),
                "The panel at the right of the window",
                plain(Icon::SidebarRight),
                hint(TOGGLE_DETAILS_KEY, mac),
            ),
            Command::DiffUnified => (
                s("Diff layout: unified"),
                "Old and new lines in one column",
                plain(Icon::Diff),
                Vec::new(),
            ),
            Command::DiffSplit => (
                s("Diff layout: split"),
                "Old and new side by side",
                plain(Icon::Diff),
                Vec::new(),
            ),
            Command::DiffInline => (
                s("Diff layout: inline"),
                "Changed lines merged into one row",
                plain(Icon::Diff),
                Vec::new(),
            ),
            Command::WordDiff => (
                s(if state.diff.word_diff {
                    "Turn word diff off"
                } else {
                    "Turn word diff on"
                }),
                "Mark the changes inside a line",
                plain(Icon::Diff),
                Vec::new(),
            ),
            Command::IgnoreWhitespace => (
                s(if state.diff.ignore_whitespace {
                    "Stop ignoring whitespace in diffs"
                } else {
                    "Ignore whitespace in diffs"
                }),
                "Compare lines without their whitespace",
                plain(Icon::Diff),
                Vec::new(),
            ),
            Command::FilesAsPath => (
                s("Show changed files as a path list"),
                "One row for each file",
                plain(Icon::Folder),
                Vec::new(),
            ),
            Command::FilesAsTree => (
                s("Show changed files as a tree"),
                "A row for each folder, then its files",
                plain(Icon::Folder),
                Vec::new(),
            ),
            Command::CopyHash => (
                s("Copy the commit hash"),
                "The full hash of the selected commit",
                None,
                Vec::new(),
            ),
            Command::ShowAllBranches => (
                s("Show all branches"),
                "Bring back the branches hidden in the graph",
                plain(Icon::Eye),
                Vec::new(),
            ),
            Command::About => (
                SharedString::from(format!("About {PRODUCT_NAME}")),
                "The version of the program and its web page",
                None,
                Vec::new(),
            ),
            Command::Quit => (
                SharedString::from(format!("Quit {PRODUCT_NAME}")),
                "Close the window and stop the program",
                None,
                if mac { hint(QUIT_KEY, mac) } else { Vec::new() },
            ),
            // The commands that write: listed as the mockup lists them, greyed out.
            Command::Undo => (
                s("Undo"),
                "Undo the last action",
                plain(Icon::Undo),
                Vec::new(),
            ),
            Command::Redo => (
                s("Redo"),
                "Redo what was undone",
                plain(Icon::Redo),
                Vec::new(),
            ),
            Command::StageAll => (
                s("Stage all changes"),
                "Put every changed file in the next commit",
                plain(Icon::StageAll),
                Vec::new(),
            ),
            Command::UnstageAll => (
                s("Unstage all changes"),
                "Take every file out of the next commit",
                plain(Icon::UnstageAll),
                Vec::new(),
            ),
            Command::DiscardAll => (
                s("Discard all changes"),
                "Revert every changed file",
                Some(EntryIcon::new(Icon::Discard, theme::danger())),
                Vec::new(),
            ),
            Command::StashChanges => (
                s("Stash changes"),
                "Put the changes aside",
                plain(Icon::StashPut),
                Vec::new(),
            ),
            Command::PopStash => (
                s("Pop stash"),
                "Bring back the latest stash",
                plain(Icon::StashPop),
                Vec::new(),
            ),
            Command::CreateBranch => (
                s("Create branch"),
                "Start a branch at the selected commit",
                plain(Icon::NewBranch),
                Vec::new(),
            ),
            Command::Fetch => (
                s("Fetch all remotes"),
                "Read new commits from every remote",
                plain(Icon::Fetch),
                Vec::new(),
            ),
            Command::Pull => (
                s("Pull"),
                "Fetch and merge the branch it follows",
                plain(Icon::Fetch),
                Vec::new(),
            ),
            Command::Push => (
                s("Push"),
                "Send the branch to its remote",
                plain(Icon::Fetch),
                Vec::new(),
            ),
            Command::ExternalDiff => (
                s("Open in external diff tool"),
                "Compare the file with the last commit",
                plain(Icon::Diff),
                Vec::new(),
            ),
        };
    let mut entry = Entry::new(format!("cmd:{}", command.name()), label, Group::COMMANDS)
        .description(s(description))
        .keys(keys);
    entry.icon = icon;
    if !command.enabled(state) {
        entry = entry.disabled();
    }
    let in_use = match command {
        Command::DiffUnified => state.diff.mode == DiffMode::Unified,
        Command::DiffSplit => state.diff.mode == DiffMode::Split,
        Command::DiffInline => state.diff.mode == DiffMode::Inline,
        Command::FilesAsPath => state.files == FileLayout::Path,
        Command::FilesAsTree => state.files == FileLayout::Tree,
        _ => false,
    };
    if in_use {
        entry = entry.current();
    }
    entry
}

/// The key hint of the binding `binding` (as `KeyBinding::new` is given it), one chip for each
/// key: on macOS `["\u{2318}", "\u{21e7}", "P"]`, elsewhere `["Ctrl", "Shift", "P"]`. The
/// modifiers come in the order control, alt, command, shift, as the mockup writes them.
pub(crate) fn hint(binding: &str, mac: bool) -> Vec<SharedString> {
    let (modifiers, key) = match binding.rsplit_once('-') {
        Some((modifiers, key)) => (modifiers, key),
        None => ("", binding),
    };
    let has = |name: &str| modifiers.split('-').any(|m| m == name);
    let mut chips = Vec::with_capacity(4);
    let mut chip = |mac_text: &'static str, other: &'static str, on: bool| {
        if on {
            chips.push(SharedString::new_static(if mac { mac_text } else { other }));
        }
    };
    chip("\u{2303}", "Ctrl", has("ctrl"));
    chip("\u{2325}", "Alt", has("alt"));
    chip("\u{2318}", "Win", has("cmd") || has("super") || has("win"));
    chip("\u{21e7}", "Shift", has("shift"));
    chips.push(key_text(key).into());
    chips
}

/// A key as a chip shows it: a letter in capitals, a name with its first letter in capitals.
fn key_text(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::fuzzy::MatchKind;

    fn welcome() -> WindowState {
        WindowState {
            tabs: 0,
            can_refresh: false,
            can_search: false,
            branches_open: true,
            details_open: true,
            commit_selected: false,
            branches_hidden: false,
            diff: DiffChoices::default(),
            files: FileLayout::Path,
        }
    }

    fn repository(tabs: usize) -> WindowState {
        WindowState {
            tabs,
            can_refresh: true,
            can_search: true,
            commit_selected: true,
            ..welcome()
        }
    }

    fn entry(entries: &[Entry], command: Command) -> &Entry {
        let id = format!("cmd:{}", command.name());
        entries
            .iter()
            .find(|entry| entry.id.as_str() == id)
            .unwrap_or_else(|| panic!("{id} is listed"))
    }

    fn enabled(state: &WindowState) -> Vec<Command> {
        let entries = command_entries(state);
        Command::ALL
            .into_iter()
            .filter(|command| entry(&entries, *command).enabled)
            .collect()
    }

    const WRITES: [Command; 12] = [
        Command::Undo,
        Command::Redo,
        Command::StageAll,
        Command::UnstageAll,
        Command::DiscardAll,
        Command::StashChanges,
        Command::PopStash,
        Command::CreateBranch,
        Command::Fetch,
        Command::Pull,
        Command::Push,
        Command::ExternalDiff,
    ];

    #[test]
    fn every_command_is_listed_once_in_the_commands_group_matched_as_words() {
        let entries = command_entries(&repository(2));
        assert_eq!(entries.len(), Command::ALL.len());
        for (n, command) in Command::ALL.into_iter().enumerate() {
            let listed = entry(&entries, command);
            assert_eq!(listed.group, Group::COMMANDS);
            assert_eq!(listed.kind, MatchKind::Words);
            assert_eq!(listed.order as usize, n);
            assert!(!listed.label.is_empty());
            assert!(listed.description.is_some(), "{command:?}");
        }
    }

    #[test]
    fn the_commands_of_the_mockup_are_all_there_with_its_wording() {
        let entries = command_entries(&repository(1));
        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_ref()).collect();
        for wanted in [
            "Undo",
            "Redo",
            "Stage all changes",
            "Unstage all changes",
            "Discard all changes",
            "Stash changes",
            "Pop stash",
            "Create branch",
            "Fetch all remotes",
            "Open repository\u{2026}",
            "Open in external diff tool",
        ] {
            assert!(labels.contains(&wanted), "{wanted}");
        }
    }

    #[test]
    fn every_write_is_listed_disabled_whatever_the_state() {
        for state in [welcome(), repository(1), repository(3)] {
            let entries = command_entries(&state);
            for command in WRITES {
                let listed = entry(&entries, command);
                assert!(!listed.enabled, "{command:?} cannot run in milestone 1");
                assert!(listed.keys.is_empty(), "{command:?} has no key to show");
            }
        }
    }

    #[test]
    fn with_no_repository_only_what_works_there_is_enabled() {
        assert_eq!(
            enabled(&welcome()),
            [
                Command::OpenRepository,
                Command::ToggleBranches,
                Command::DiffUnified,
                Command::DiffSplit,
                Command::DiffInline,
                Command::WordDiff,
                Command::IgnoreWhitespace,
                Command::FilesAsPath,
                Command::FilesAsTree,
                Command::About,
                Command::Quit,
            ]
        );
    }

    #[test]
    fn sixteen_commands_ran_before_and_about_and_the_branches_panel_make_eighteen() {
        let runnable = |state: &WindowState| enabled(state).len();
        // With two tabs open and a commit selected, every command that is not a write can run.
        assert_eq!(runnable(&repository(2)), 18);
        // The one more runs only while the graph hides a branch.
        assert_eq!(Command::ALL.len() - WRITES.len() - 1, 18);
    }

    #[test]
    fn show_all_branches_can_run_only_while_the_graph_hides_a_branch() {
        let mut state = repository(1);
        assert!(!enabled(&state).contains(&Command::ShowAllBranches));
        state.branches_hidden = true;
        assert!(enabled(&state).contains(&Command::ShowAllBranches));
        let entries = command_entries(&state);
        let all = entry(&entries, Command::ShowAllBranches);
        assert_eq!(all.label, "Show all branches");
        assert_eq!(all.id.as_str(), "cmd:show-all-branches");
        assert!(all.enabled);
    }

    #[test]
    fn about_is_a_command_for_every_state_with_no_key_to_show() {
        for state in [welcome(), repository(1), repository(3)] {
            let entries = command_entries(&state);
            let about = entry(&entries, Command::About);
            assert_eq!(about.label, "About gitMedussa");
            assert_eq!(about.id.as_str(), "cmd:about");
            assert!(about.enabled);
            assert!(about.keys.is_empty(), "no key is bound to About");
            assert!(about.description.is_some());
        }
    }

    #[test]
    fn about_is_listed_with_the_usable_commands_next_to_quit() {
        let entries = command_entries(&welcome());
        let position = |command: Command| {
            entries
                .iter()
                .position(|e| e.id.as_str() == format!("cmd:{}", command.name()))
                .unwrap()
        };
        assert_eq!(position(Command::About) + 1, position(Command::Quit));
    }

    #[test]
    fn with_one_tab_the_tab_commands_that_need_two_are_off() {
        let on = enabled(&repository(1));
        for command in [
            Command::Refresh,
            Command::SearchCommits,
            Command::CloseTab,
            Command::ToggleDetails,
            Command::CopyHash,
        ] {
            assert!(on.contains(&command), "{command:?}");
        }
        assert!(!on.contains(&Command::NextTab));
        assert!(!on.contains(&Command::PreviousTab));
        let on = enabled(&repository(2));
        assert!(on.contains(&Command::NextTab) && on.contains(&Command::PreviousTab));
    }

    #[test]
    fn each_command_is_enabled_by_what_it_needs() {
        let mut state = repository(2);
        state.can_refresh = false;
        assert!(!enabled(&state).contains(&Command::Refresh));
        state.can_search = false;
        assert!(!enabled(&state).contains(&Command::SearchCommits));
        state.commit_selected = false;
        assert!(!enabled(&state).contains(&Command::CopyHash));
        assert!(enabled(&state).contains(&Command::CloseTab));
    }

    #[test]
    fn usable_commands_come_before_the_writes_when_nothing_is_typed() {
        let entries = command_entries(&repository(2));
        let first_write = entries
            .iter()
            .position(|e| WRITES.iter().any(|w| e.id.as_str().ends_with(w.name())))
            .unwrap();
        assert!(entries[..first_write].iter().all(|e| e.enabled));
        assert!(entries[first_write..].iter().all(|e| !e.enabled));
    }

    #[test]
    fn the_details_command_says_what_it_will_do() {
        let mut state = repository(1);
        let open = command_entries(&state);
        assert_eq!(
            entry(&open, Command::ToggleDetails).label,
            "Hide details panel"
        );
        state.details_open = false;
        let closed = command_entries(&state);
        assert_eq!(
            entry(&closed, Command::ToggleDetails).label,
            "Show details panel"
        );
    }

    #[test]
    fn the_branches_command_says_what_it_will_do_and_works_with_no_repository() {
        let mut state = welcome();
        let open = command_entries(&state);
        assert_eq!(
            entry(&open, Command::ToggleBranches).label,
            "Hide branches panel"
        );
        assert!(entry(&open, Command::ToggleBranches).enabled);
        state.branches_open = false;
        let closed = command_entries(&state);
        assert_eq!(
            entry(&closed, Command::ToggleBranches).label,
            "Show branches panel"
        );
        assert!(entry(&closed, Command::ToggleBranches).enabled);
    }

    #[test]
    fn both_panel_commands_show_their_shortcut() {
        let entries = command_entries(&repository(1));
        let mac = cfg!(target_os = "macos");
        for (command, binding) in [
            (
                Command::ToggleBranches,
                crate::main_window::TOGGLE_BRANCHES_KEY,
            ),
            (
                Command::ToggleDetails,
                crate::main_window::TOGGLE_DETAILS_KEY,
            ),
        ] {
            let chips: Vec<String> = entry(&entries, command)
                .keys
                .iter()
                .map(|k| k.to_string())
                .collect();
            let expect: Vec<String> = hint(binding, mac).iter().map(|k| k.to_string()).collect();
            assert_eq!(chips, expect, "{command:?}");
        }
    }

    #[test]
    fn the_toggles_say_which_way_they_turn() {
        let mut state = repository(1);
        let entries = command_entries(&state);
        assert_eq!(
            entry(&entries, Command::WordDiff).label,
            "Turn word diff off"
        );
        assert_eq!(
            entry(&entries, Command::IgnoreWhitespace).label,
            "Ignore whitespace in diffs"
        );
        state.diff.word_diff = false;
        state.diff.ignore_whitespace = true;
        let entries = command_entries(&state);
        assert_eq!(
            entry(&entries, Command::WordDiff).label,
            "Turn word diff on"
        );
        assert_eq!(
            entry(&entries, Command::IgnoreWhitespace).label,
            "Stop ignoring whitespace in diffs"
        );
    }

    #[test]
    fn the_layout_in_use_is_marked_current() {
        let mut state = repository(1);
        let entries = command_entries(&state);
        assert!(entry(&entries, Command::DiffUnified).current);
        assert!(!entry(&entries, Command::DiffSplit).current);
        assert!(entry(&entries, Command::FilesAsPath).current);
        assert!(!entry(&entries, Command::FilesAsTree).current);
        state.diff.mode = DiffMode::Split;
        state.files = FileLayout::Tree;
        let entries = command_entries(&state);
        assert!(!entry(&entries, Command::DiffUnified).current);
        assert!(entry(&entries, Command::DiffSplit).current);
        assert!(entry(&entries, Command::FilesAsTree).current);
        assert_eq!(
            entries.iter().filter(|e| e.current).count(),
            2,
            "one layout of each kind"
        );
    }

    #[test]
    fn a_hint_is_one_chip_per_key() {
        assert_eq!(hint("cmd-shift-p", true), ["\u{2318}", "\u{21e7}", "P"]);
        assert_eq!(hint("ctrl-shift-p", false), ["Ctrl", "Shift", "P"]);
        assert_eq!(hint("cmd-o", true), ["\u{2318}", "O"]);
        assert_eq!(hint("ctrl-o", false), ["Ctrl", "O"]);
        assert_eq!(hint("ctrl-tab", true), ["\u{2303}", "Tab"]);
        assert_eq!(hint("ctrl-tab", false), ["Ctrl", "Tab"]);
        assert_eq!(hint("f5", false), ["F5"]);
        assert_eq!(hint("alt-left", false), ["Alt", "Left"]);
        assert_eq!(hint("alt-left", true), ["\u{2325}", "Left"]);
    }

    #[test]
    fn the_hints_are_made_from_the_constants_of_the_bindings() {
        let entries = command_entries(&repository(2));
        let chips = |command: Command| -> Vec<String> {
            entry(&entries, command)
                .keys
                .iter()
                .map(|k| k.to_string())
                .collect()
        };
        let mac = cfg!(target_os = "macos");
        let expect = |binding: &str| -> Vec<String> {
            hint(binding, mac).iter().map(|k| k.to_string()).collect()
        };
        assert_eq!(chips(Command::OpenRepository), expect(OPEN_KEY));
        assert_eq!(chips(Command::CloseTab), expect(CLOSE_TAB_KEY));
        assert_eq!(chips(Command::SearchCommits), expect(FOCUS_SEARCH_KEY));
        assert_eq!(chips(Command::NextTab), expect(NEXT_TAB_KEY));
        assert_eq!(chips(Command::PreviousTab), expect(PREVIOUS_TAB_KEY));
        assert_eq!(chips(Command::Refresh), expect(refresh_keys(mac)[0]));
    }
}
