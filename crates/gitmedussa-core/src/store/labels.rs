//! Ref labels per row.

use crate::refs::GitRef;

/// The refs and the rows they were resolved to.
#[derive(Debug, Default)]
pub(super) struct Labels {
    _todo: Vec<GitRef>,
}
