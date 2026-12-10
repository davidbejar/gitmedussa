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
/// restarts comes in a later iteration. Each repository page has its own panel, and the window
/// gives each new panel the choices of the last one (`crate::page::PanelChoices`), so they
/// survive closing a repository and opening another. The diff view keeps its own choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailsChoices {
    /// Path or Tree.
    pub file_layout: FileLayout,
}
