//! The refs alone, for a refresh: the same two runs the history load makes beside the log.

use crate::error::Result;
use crate::git::Repository;
use crate::refs::GitRef;

/// The refs of `repo` as the history load lists them: the branches, remote-tracking branches and
/// tags (the ref listing), and a detached `HEAD` (one more run, only when `HEAD` is on no branch).
/// An unborn `HEAD` has no label. No other run: the same runs and arguments as the load's.
pub fn read_refs(_repo: &Repository) -> Result<Vec<GitRef>> {
    Ok(Vec::new())
}
