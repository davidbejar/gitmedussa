//! The finder's commands: what the window can do from the keyboard, as entries, and which of
//! them can run now.

use super::source::Entry;
use crate::diff::{DiffChoices, DiffMode};
use crate::main_window::{
    refresh_keys, CLOSE_TAB_KEY, FOCUS_SEARCH_KEY, NEXT_TAB_KEY, OPEN_KEY, PREVIOUS_TAB_KEY,
};
use crate::shell::commit_details::FileLayout;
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
    ToggleDetails,
    DiffUnified,
    DiffSplit,
    DiffInline,
    WordDiff,
    IgnoreWhitespace,
    FilesAsPath,
    FilesAsTree,
    CopyHash,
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
}

impl Command {
    /// Every command, in the order the finder lists them when nothing is typed.
    pub(crate) const ALL: [Command; 28] = [
        Command::OpenRepository,
        Command::Refresh,
        Command::SearchCommits,
        Command::CloseTab,
        Command::NextTab,
        Command::PreviousTab,
        Command::ToggleDetails,
        Command::DiffUnified,
        Command::DiffSplit,
        Command::DiffInline,
        Command::WordDiff,
        Command::IgnoreWhitespace,
        Command::FilesAsPath,
        Command::FilesAsTree,
        Command::CopyHash,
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
            Command::ToggleDetails => "details",
            Command::DiffUnified => "diff-unified",
            Command::DiffSplit => "diff-split",
            Command::DiffInline => "diff-inline",
            Command::WordDiff => "word-diff",
            Command::IgnoreWhitespace => "ignore-whitespace",
            Command::FilesAsPath => "files-path",
            Command::FilesAsTree => "files-tree",
            Command::CopyHash => "copy-hash",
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
    /// The right panel is open (not collapsed to its strip).
    pub(crate) details_open: bool,
    /// A commit (not the work in progress, not a stash) is selected.
    pub(crate) commit_selected: bool,
    /// The diff view choices.
    pub(crate) diff: DiffChoices,
    /// Path or Tree in the right panel.
    pub(crate) files: FileLayout,
}

/// The entries of every command, enabled or not, for `state`.
pub(crate) fn command_entries(_state: &WindowState) -> Vec<Entry> {
    Vec::new()
}

/// The key hint of the binding `binding` (as `KeyBinding::new` is given it), one chip for each
/// key: on macOS `["\u{2318}", "\u{21e7}", "P"]`, elsewhere `["Ctrl", "Shift", "P"]`.
pub(crate) fn hint(_binding: &str, _mac: bool) -> Vec<SharedString> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finder::source::Group;
    use gitmedussa_core::fuzzy::MatchKind;

    fn welcome() -> WindowState {
        WindowState {
            tabs: 0,
            can_refresh: false,
            can_search: false,
            details_open: true,
            commit_selected: false,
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
                Command::DiffUnified,
                Command::DiffSplit,
                Command::DiffInline,
                Command::WordDiff,
                Command::IgnoreWhitespace,
                Command::FilesAsPath,
                Command::FilesAsTree,
                Command::Quit,
            ]
        );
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
