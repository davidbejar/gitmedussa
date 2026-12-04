//! What the user chose in the details panel and the program remembers until it quits.

/// How the changed files are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileLayout {
    /// One row per file: its directory, muted, and its name.
    #[default]
    Path,
    /// A row for every directory, then its files by name.
    Tree,
}

/// The details panel's remembered choices. Nothing is written to disk: remembering across
/// restarts comes in a later iteration. The window owns the panel (not the open repository), so
/// these survive closing a repository and opening another. The diff view keeps its own choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailsChoices {
    /// Path or Tree.
    pub file_layout: FileLayout,
}
