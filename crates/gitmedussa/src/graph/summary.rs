//! What the details panel shows the moment a commit is selected, taken from the commit store and
//! the lane layout: no waiting for the details worker. The body, the committer and the files come
//! later, from the worker.

use gitmedussa_core::{ObjectId, RowIndex};
use gpui::SharedString;

/// A parent of the selected commit, and where it is in the graph if it is loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentLink {
    /// The parent's id.
    pub id: ObjectId,
    /// The parent's row in the commit list. `None` while the parent is not loaded (the load is
    /// still running) or is not in the store at all (a shallow clone's missing history): the
    /// panel then shows the id as plain text, not as a link.
    pub row: Option<RowIndex>,
    /// The parent's subject, for the tooltip of the link; known when the row is.
    pub subject: Option<SharedString>,
}

/// A selected commit as the commit store and the layout know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSummary {
    /// The commit's row.
    pub row: RowIndex,
    /// The commit's id.
    pub id: ObjectId,
    /// The parents, first parent first.
    pub parents: Vec<ParentLink>,
    /// Author name.
    pub author_name: SharedString,
    /// Author email address.
    pub author_email: SharedString,
    /// Author time, seconds since 1970.
    pub author_time: i64,
    /// The author's UTC offset in minutes, east positive.
    pub author_utc_offset_minutes: i16,
    /// The first paragraph of the message on one line.
    pub subject: SharedString,
    /// True for a stash entry: some label of the commit is a stash ref.
    pub is_stash: bool,
    /// The lane colour index of the commit's node (the ring around the avatar).
    pub lane_color: u8,
    /// How many rows were loaded when the parents were last looked for: a later search starts
    /// there.
    pub scanned_rows: RowIndex,
}

impl CommitSummary {
    /// The first parent's id, which the changed files are compared with.
    pub fn first_parent(&self) -> Option<ObjectId> {
        self.parents.first().map(|p| p.id)
    }

    /// True while a parent has not been found among the loaded rows.
    pub fn has_unresolved_parent(&self) -> bool {
        self.parents.iter().any(|p| p.row.is_none())
    }
}
