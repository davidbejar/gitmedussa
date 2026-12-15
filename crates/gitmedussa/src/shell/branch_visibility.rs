//! What the places that offer hiding and soloing a branch tell the window: the left panel's eye,
//! the graph's labels, the details panel's chips and the right-click menu all send a
//! [`BranchCommand`], and a right-click asks for the menu with [`BranchMenuRequested`]. The window
//! applies a command to the graph of the page ([`crate::graph::GraphView::hide`] and the rest).

use gitmedussa_core::GitRef;
use gpui::{Pixels, Point};

/// A change of which branches the graph shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchCommand {
    /// Hide the branch.
    Hide(GitRef),
    /// Show the branch again.
    Show(GitRef),
    /// Hide these branches at once (a whole remote).
    HideAll(Vec<GitRef>),
    /// Show these branches again at once (a whole remote).
    ShowAllOf(Vec<GitRef>),
    /// Show only this branch.
    Solo(GitRef),
    /// Show every branch.
    ShowAll,
}

/// A right-click on a branch asked for the menu of Hide, Solo and Show all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchMenuRequested {
    /// Where the click was, in window coordinates.
    pub position: Point<Pixels>,
    /// The branch it was on.
    pub branch: GitRef,
}
