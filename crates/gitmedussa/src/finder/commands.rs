//! The finder's commands: what the window can do from the keyboard, as entries, and which of
//! them can run now.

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
