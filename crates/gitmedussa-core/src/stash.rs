//! The stashes of a repository: every entry of the `refs/stash` reflog, its helper commits, the
//! files it holds and their diffs.

use crate::changes::{changed_files_capped, ChangedFiles};
use crate::details::{diff_blobs, DiffOutcome, FileRequest};
use crate::error::{Error, Result};
use crate::git::{ObjectReader, Repository, Run};
use crate::oid::ObjectId;

/// One stash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    /// The stash commit itself: the work tree as it was (tracked files).
    pub id: ObjectId,
    /// The `n` of `stash@{n}`, as Git numbers it (0 is the newest). Not always the position in
    /// the list: an entry Git or gitMedussa skips keeps its number.
    pub index: usize,
    /// The message as `git stash list` shows it, for example `WIP on main: 1a2b3c4 subject` or
    /// `On main: my message`. Bytes, not necessarily UTF-8.
    pub message: Box<[u8]>,
    /// When it was made, seconds since 1970: the stash commit's author time when the load
    /// announces it (what its row shows), its committer time from [`list_stashes`]. They are the
    /// same second for a stash that `git stash` made.
    pub time: i64,
    /// The branch the message names; `None` for a stash made on a detached `HEAD` (`(no
    /// branch)`) or a message of another shape.
    pub branch: Option<Box<[u8]>>,
    /// The commit the stash was made on (its first parent).
    pub base: ObjectId,
    /// The helper commit that holds the index (its second parent). Never drawn.
    pub index_commit: ObjectId,
    /// The helper commit that holds the untracked files, if they were stashed (its third
    /// parent). Never drawn.
    pub untracked_commit: Option<ObjectId>,
}

/// The files one stash holds.
#[derive(Clone, Debug)]
pub struct StashFiles {
    /// The tracked files, against the commit the stash was made on.
    pub tracked: ChangedFiles,
    /// The untracked files it saved, all added; `None` when it saved none.
    pub untracked: Option<ChangedFiles>,
}

/// Every stash of `repo`, newest first, read from the reflog of `refs/stash` with one run of the
/// safe `git log` builder (so no external diff, textconv, pager or signature program can run):
///
/// ```text
/// git log --no-ext-diff --no-textconv --submodule=short -g -z --ignore-missing
///     --format=%H%x00%P%x00%ct%x00%gd%x00%gs refs/stash --
/// ```
///
/// `-g` (`--walk-reflogs`) walks the reflog entries instead of the history, so every stash comes
/// out, not only the newest. `--ignore-missing` makes a repository without stashes an empty
/// list (Git 2.31's `revision.c` then has no revision and no default, so nothing else is
/// walked). `stash` and `reflog` themselves are no typed run: the engine never starts them.
///
/// An entry whose commit does not have two or three parents is not a stash (anything can be
/// written to that reflog): it is left out, and the others keep their number. So does an entry
/// whose commit is missing, which Git skips: each number is read from `%gd`.
///
/// This is Git's own list, and no more: it does not check that an entry has the shape of a stash
/// (the loader does, from the records of its own log, and takes its stashes from the reflog file
/// without a run), so an ordinary merge written to the reflog is listed. Nothing in the product
/// calls it; the tests use it as the list `git stash list` gives.
pub fn list_stashes(repo: &Repository) -> Result<Vec<Stash>> {
    parse_list(&repo.run(Run::Stashes)?)
}

/// The words for errors of the listing.
const COMMAND: &str = "git log -g refs/stash";

/// Parses the listing: five NUL-ended fields per entry.
pub(crate) fn parse_list(out: &[u8]) -> Result<Vec<Stash>> {
    let bad = |detail: &str| Error::malformed_output(COMMAND, detail);
    let fields: Vec<&[u8]> = out.split(|&b| b == 0).collect();
    // The output ends with a NUL, so the last piece is empty.
    let (last, fields) = fields.split_last().ok_or_else(|| bad("no output"))?;
    if !last.is_empty() || fields.len() % 5 != 0 {
        return Err(bad("an entry with a missing field"));
    }
    let mut stashes = Vec::with_capacity(fields.len() / 5);
    for [id, parents, time, selector, message] in fields.as_chunks::<5>().0 {
        let index = stash_number(selector)
            .ok_or_else(|| bad("an entry that is not from the stash reflog"))?;
        let id = parse_id(id)?;
        let parents = parents
            .split(|&b| b == b' ')
            .filter(|p| !p.is_empty())
            .map(parse_id)
            .collect::<Result<Vec<_>>>()?;
        let time = std::str::from_utf8(time)
            .ok()
            .and_then(|t| t.parse::<i64>().ok())
            .ok_or_else(|| bad("a time that is not a number"))?;
        let (base, index_commit, untracked_commit) = match parents[..] {
            [base, index_commit] => (base, index_commit, None),
            [base, index_commit, untracked] => (base, index_commit, Some(untracked)),
            _ => continue,
        };
        stashes.push(Stash {
            id,
            index,
            message: (*message).into(),
            time,
            branch: branch_of(message).map(Into::into),
            base,
            index_commit,
            untracked_commit,
        });
    }
    Ok(stashes)
}

/// The `n` of `stash@{n}` (or `refs/stash@{n}`), as `%gd` prints it. Git skips a reflog entry
/// whose commit is missing without renumbering the others, so the row position is not `n`.
pub(crate) fn stash_number(selector: &[u8]) -> Option<usize> {
    let rest = selector
        .strip_prefix(b"stash@{")
        .or_else(|| selector.strip_prefix(b"refs/stash@{"))?;
    let digits = rest.strip_suffix(b"}")?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

fn parse_id(text: &[u8]) -> Result<ObjectId> {
    ObjectId::from_hex_bytes(text).map_err(|e| Error::object_id(COMMAND, e))
}

/// The most files of each list [`stash_files`] keeps: a stash can hold a whole ignored folder
/// (500,000 files would be 50 MB of paths and records), and the details panel shows a thousand.
pub const STASH_FILES_CAP: usize = 1_000;

/// The files `stash` holds: the tracked ones against the commit it was made on (the stash
/// commit holds the work tree, staged changes included), and the untracked ones it saved, all
/// added. Each list is the list run of a commit's changed files ([`changed_files_capped`], one
/// safe `git diff-tree` run, no line counts) and keeps at most [`STASH_FILES_CAP`] files: the
/// rest are counted ([`ChangedFiles::omitted`]), not kept. A file that the stash both deleted
/// from the index and saved as untracked is in both. Each file diffs with [`stash_file_diff`] (or
/// the details worker) from [`FileRequest::new`]`(stash.id, &file)`.
///
/// [`changed_files_capped`]: crate::changed_files_capped
/// [`ChangedFiles::omitted`]: crate::ChangedFiles::omitted
pub fn stash_files(repo: &Repository, stash: &Stash) -> Result<StashFiles> {
    stash_files_capped(repo, stash, STASH_FILES_CAP)
}

/// [`stash_files`] with another cap. For tests of the cap only.
#[doc(hidden)]
pub fn stash_files_capped(repo: &Repository, stash: &Stash, cap: usize) -> Result<StashFiles> {
    let tracked = changed_files_capped(repo, stash.id, Some(stash.base), cap)?;
    let untracked = match stash.untracked_commit {
        Some(commit) => Some(changed_files_capped(repo, commit, None, cap)?),
        None => None,
    };
    Ok(StashFiles { tracked, untracked })
}

/// The diff of one file of a stash (or of any two-blob request) on the calling thread, through
/// `reader`: what [`DetailsWorker::request_file`](crate::DetailsWorker::request_file) answers
/// for the same request.
pub fn stash_file_diff(reader: &mut ObjectReader, request: &FileRequest) -> DiffOutcome {
    diff_blobs(reader, request)
}

/// The branch a stash message names: `WIP on <branch>: ...` (`git stash`) or
/// `On <branch>: ...` (`git stash push -m`). A ref name cannot hold a `:`, so the first one ends
/// it. `(no branch)` is a detached `HEAD`.
pub(crate) fn branch_of(message: &[u8]) -> Option<&[u8]> {
    let rest = message
        .strip_prefix(b"WIP on ")
        .or_else(|| message.strip_prefix(b"On "))?;
    let end = rest.iter().position(|&b| b == b':')?;
    let branch = &rest[..end];
    (!branch.is_empty() && branch != b"(no branch)").then_some(branch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listing_is_parsed_and_odd_entries_left_out() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let c = "3".repeat(40);
        let out = format!(
            "{a}\0{b} {c}\0{t}\0stash@{{0}}\0WIP on main: 1 x\0\
             {b}\0{a}\0{t}\0stash@{{1}}\0odd\0\
             {c}\0{a} {b} {c}\0{t}\0stash@{{2}}\0On dev: m\0",
            t = 1700000000
        );
        let list = parse_list(out.as_bytes()).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].index, 0);
        assert_eq!(list[0].untracked_commit, None);
        assert_eq!(list[1].index, 2);
        assert_eq!(
            list[1].untracked_commit,
            Some(ObjectId::from_hex(&c).unwrap())
        );
        assert_eq!(list[1].branch.as_deref(), Some(&b"dev"[..]));
        assert_eq!(list[1].time, 1700000000);
        assert_eq!(parse_list(b"").unwrap(), []);
    }

    #[test]
    fn a_listing_of_another_shape_is_an_error() {
        let a = "1".repeat(40);
        for bad in [
            format!("{a}\0{a} {a}\0"),
            format!("{a}\0{a} {a}\0x\0stash@{{0}}\0m\0"),
            format!("{a}\0{a} {a}\01\0HEAD@{{0}}\0m\0"),
            format!("{a}\0{a} {a}\01\0stash@{{0}}\0m"),
        ] {
            assert!(parse_list(bad.as_bytes()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_number_comes_from_the_selector() {
        assert_eq!(stash_number(b"stash@{0}"), Some(0));
        assert_eq!(stash_number(b"refs/stash@{12}"), Some(12));
        for bad in [
            &b"stash@{}"[..],
            b"stash@{x}",
            b"stash@{1",
            b"HEAD@{0}",
            b"stash@{-1}",
        ] {
            assert_eq!(
                stash_number(bad),
                None,
                "{:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn the_branch_comes_from_the_message() {
        assert_eq!(
            branch_of(b"WIP on main: 1234567 subject"),
            Some(&b"main"[..])
        );
        assert_eq!(
            branch_of(b"On feature/x: my: message"),
            Some(&b"feature/x"[..])
        );
        assert_eq!(branch_of(b"WIP on (no branch): 1234567 subject"), None);
        assert_eq!(branch_of(b"On (no branch): msg"), None);
        assert_eq!(branch_of(b"something else"), None);
        assert_eq!(branch_of(b"On : empty"), None);
    }
}
