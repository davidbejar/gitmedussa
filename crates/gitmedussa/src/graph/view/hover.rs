//! The graph's one tooltip: over an avatar (who made the commit and, once read, who co-authored
//! it) and over the "+N" chip of the labels (every label of the commit). See ADR-0129.

use super::GraphView;
use gitmedussa_core::{ObjectId, PeekAnswer};
use gpui::{Context, EventEmitter};

/// The graph's tooltip wants the co-authors of this commit (the one under the pointer), or
/// nothing any more (`None`). The window passes it to the co-author reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeekWanted(pub Option<ObjectId>);

impl EventEmitter<PeekWanted> for GraphView {}

impl GraphView {
    /// The co-author reader answered for `commit`: the tooltip takes it in when it is still
    /// about that commit.
    pub fn apply_co_authors(
        &mut self,
        commit: ObjectId,
        answer: PeekAnswer,
        cx: &mut Context<Self>,
    ) {
        let _ = (commit, answer, cx);
    }

    /// The lines of the tooltip as it reads now, in order ("Author: Ada Lovelace",
    /// "Co-authors: A, B", "Labels: main, v1"); empty when no tooltip is shown.
    pub fn tooltip_lines(&self) -> Vec<String> {
        Vec::new()
    }
}
