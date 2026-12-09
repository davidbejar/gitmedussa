//! The refs alone, for a refresh: the same two runs the history load makes beside the log.

use crate::error::{Error, Result};
use crate::git::{Repository, Run};
use crate::load::refs::{parse_for_each_ref, parse_head};
use crate::oid::ObjectId;
use crate::refs::GitRef;

/// The refs of `repo` as the history load lists them: the branches, remote-tracking branches and
/// tags (the ref listing), and a detached `HEAD` (one more run, only when `HEAD` is on no branch).
/// An unborn `HEAD` has no label. No other run: the same runs and arguments as the load's.
pub fn read_refs(repo: &Repository) -> Result<Vec<GitRef>> {
    let parsed = parse_for_each_ref(&repo.run(Run::Refs)?)?;
    let mut refs = parsed.refs;
    if !parsed.head_on_branch {
        match repo.run(Run::Head) {
            Ok(output) => refs.extend(parse_head(&output)?),
            // An unborn HEAD: nothing to label.
            Err(Error::GitFailed { .. }) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(refs)
}

/// The stash record of `repo` as the history load reads it to find its starts: `(id, n)` for
/// each entry of `stash@{n}`. Read from the reflog file in the common dir with no Git run; in a
/// repository whose common dir holds an entry named `reftable`, a `rev-parse
/// --show-ref-format` run and, in the reftable format, Git's own stash list, both run in
/// `repo`'s origin. A list that fails or has another shape is no stashes, as in the load; a run
/// that the silence watchdog stopped is the error, so the refresh ends as stopped.
pub fn read_stash_record(repo: &Repository) -> Result<Vec<(ObjectId, usize)>> {
    crate::load::stash_record(repo)
}
