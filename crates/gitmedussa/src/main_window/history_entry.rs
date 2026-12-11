//! The ways into the file history from the open diff: what the History button of the diff header
//! does. Where the history starts depends on what the diff shows (working choices, to be
//! confirmed): the commit of a commit's file; HEAD's commit for an uncommitted file; nothing for a
//! stash file, whose diff has no button.

use super::MainView;
use crate::history::ViewKind;
use crate::page::PageId;
use gitmedussa_core::{ObjectId, RefKind};
use gpui::{Context, Window};

impl MainView {
    /// The History button of the diff of page `id` was pressed: opens the history of the file the
    /// diff shows, in Diff view. Nothing happens when the diff is a stash file's, is waiting for
    /// another commit's list, or (an uncommitted file) HEAD is not known.
    pub(super) fn open_history_from_diff(
        &mut self,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match crate::graph::file_diff::commit_file_history_target(self, id) {
            Some(target) => target,
            None => crate::graph::wip_diff::working_file_path(self, id)
                .and_then(|path| Some((path, self.head_of(id, cx)?))),
        };
        if let Some((path, start)) = target {
            self.open_file_history(&path, start, ViewKind::Diff, window, cx);
        }
    }

    /// HEAD's commit as the graph of page `id` knows it: the checked-out branch or a detached HEAD.
    fn head_of(&self, id: PageId, cx: &Context<Self>) -> Option<ObjectId> {
        let graph = self.page(id)?.graph.as_ref()?;
        graph
            .read(cx)
            .refs()
            .iter()
            .find(|git_ref| git_ref.kind == RefKind::Head || git_ref.is_checked_out)
            .map(|git_ref| git_ref.target)
    }
}
