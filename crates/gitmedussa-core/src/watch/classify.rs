//! Sorting a changed path into a class of [`Changes`].
//!
//! What the watcher drops, and why that hides nothing the views show:
//!
//! - `*.lock` files anywhere in a git dir. Git writes `x.lock` and renames it to `x`; the rename
//!   is reported on `x` too, so the change itself is still seen.
//! - `objects/`: new objects alone change nothing; a commit, fetch or gc that makes them visible
//!   also moves a ref or the index.
//! - Reflogs (`logs/`) except the stash's: each ref move also changes the ref itself. The stash's
//!   reflog is the list of stashes, and dropping an older stash changes only that file.
//! - Files Git writes for itself (`ORIG_HEAD`, `FETCH_HEAD`, `COMMIT_EDITMSG`, `gc.pid`, hooks,
//!   the rerere cache, Git LFS objects, temporary stash indexes, split-index shared files whose
//!   `index` is always rewritten with them), and temporary files renamed onto a file that is
//!   reported (`packed-refs.new`, `info/refs_*`, `sharedindex_*`) or that live only during an
//!   operation whose markers are reported (`rebased-patches`).
//!
//! `config` stays a rescan, although Git rewrites it on every `branch -m` and `branch -D` (it
//! moves or drops the branch's section). The configuration decides more than refs: the remotes
//! the left panel lists, `core.worktree`, the filters and line endings the status and diffs use,
//! sparse checkout, and `core.bare`. Telling a branch section apart from those would need the
//! file read and compared, which is the reload's work.
//! - For a linked worktree, the main checkout's own index and operation markers, and every other
//!   worktree's files except their `HEAD` and refs.
//!
//! Working files are not dropped by name: a repository may track `target/`, `node_modules/` or a
//! file ending in `~`, and an untracked editor file is a real change in the Untracked list. Only
//! the folders the caller names as ignored are dropped. A path in a git dir that is not
//! recognised is [`Changes::RESCAN`].

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use super::Changes;

/// Folders below the work tree, relative to it, whose changes are dropped.
#[derive(Debug, Default)]
pub(crate) struct IgnoredDirs {
    dirs: HashSet<PathBuf>,
    /// Every folder that holds one of `dirs` at some depth, below the work tree itself.
    above: HashSet<PathBuf>,
}

impl IgnoredDirs {
    pub(crate) fn new(dirs: impl IntoIterator<Item = PathBuf>) -> IgnoredDirs {
        let dirs: HashSet<PathBuf> = dirs
            .into_iter()
            .filter(|d| d.components().next().is_some())
            .collect();
        let above = dirs
            .iter()
            .flat_map(|d| {
                d.ancestors()
                    .skip(1)
                    .take_while(|a| !a.as_os_str().is_empty())
            })
            .map(Path::to_path_buf)
            .collect();
        IgnoredDirs { dirs, above }
    }

    /// True when `rel` is one of the folders itself.
    pub(crate) fn lists(&self, rel: &Path) -> bool {
        self.dirs.contains(rel)
    }

    /// True when `rel` is one of the folders, or a folder that holds one at some depth. Making,
    /// renaming or moving something at such a path can change which folders Git ignores
    /// there, so the list should be read again.
    pub(crate) fn lists_or_holds(&self, rel: &Path) -> bool {
        self.dirs.contains(rel) || self.above.contains(rel)
    }

    /// True when `rel` lies strictly below one of the folders. Compares whole components. The
    /// folder's own path is not covered: deleting it, or replacing it with a file of the same
    /// name, changes the status.
    pub(crate) fn covers(&self, rel: &Path) -> bool {
        !self.dirs.is_empty()
            && rel
                .ancestors()
                .skip(1)
                .take_while(|a| !a.as_os_str().is_empty())
                .any(|a| self.dirs.contains(a))
    }
}

/// Which checkout's files a git dir holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    /// An ordinary repository: the git dir is the common dir and belongs to this checkout.
    Both,
    /// The git dir of a linked worktree: `HEAD`, `index` and the operation markers are ours.
    PerWorktree,
    /// The common dir seen from a linked worktree: refs are shared, but `HEAD`, `index` and the
    /// markers there belong to the main checkout.
    Common,
}

/// The canonical folders of one repository.
#[derive(Debug, Clone)]
pub(crate) struct Classifier {
    work: Option<PathBuf>,
    git: PathBuf,
    common: PathBuf,
}

impl Classifier {
    pub(crate) fn new(work: Option<PathBuf>, git: PathBuf, common: PathBuf) -> Classifier {
        Classifier { work, git, common }
    }

    /// The folders to watch: the work tree, git dir and common dir, without any that lies inside
    /// another, in sorted order.
    pub(crate) fn watch_roots(&self) -> Vec<PathBuf> {
        let mut all: Vec<&PathBuf> = self.work.iter().collect();
        all.push(&self.git);
        all.push(&self.common);
        let mut roots: Vec<PathBuf> = all
            .iter()
            .filter(|p| !all.iter().any(|q| q != *p && p.starts_with(q)))
            .map(|p| (*p).clone())
            .collect();
        roots.sort();
        roots.dedup();
        roots
    }

    /// The object store, which changes a lot and never changes what the views show.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn objects_dir(&self) -> PathBuf {
        self.common.join("objects")
    }

    /// The class of a change at `path` (absolute and canonical, as the operating system reports
    /// it). A path outside every folder is a rescan: it means the folders were not matched, and
    /// dropping it could make the watcher deaf.
    pub(crate) fn classify(&self, path: &Path, ignored: &IgnoredDirs) -> Changes {
        if self.git != self.common {
            if let Ok(rel) = path.strip_prefix(&self.git) {
                return git_path(rel, Scope::PerWorktree);
            }
            if let Ok(rel) = path.strip_prefix(&self.common) {
                return git_path(rel, Scope::Common);
            }
        } else if let Ok(rel) = path.strip_prefix(&self.git) {
            return git_path(rel, Scope::Both);
        }
        if let Some(work) = &self.work {
            if let Ok(rel) = path.strip_prefix(work) {
                return work_path(rel, ignored);
            }
        }
        Changes::RESCAN
    }

    /// True when `path` is the git dir, the common dir, or the common dir's `worktrees` folder
    /// or one of its worktree folders: folders whose own metadata means nothing.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub(crate) fn is_git_folder(&self, path: &Path) -> bool {
        if path == self.git || path == self.common {
            return true;
        }
        let Ok(rel) = path.strip_prefix(&self.common) else {
            return false;
        };
        let mut it = names(rel);
        it.next().is_some_and(|n| n == "worktrees") && it.nth(1).is_none()
    }

    /// True when `path` is one of the ignored folders itself (not a path inside one).
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub(crate) fn is_ignored_dir(&self, path: &Path, ignored: &IgnoredDirs) -> bool {
        self.work
            .as_ref()
            .and_then(|work| path.strip_prefix(work).ok())
            .is_some_and(|rel| ignored.lists(rel))
    }

    /// The classes of a change at `path` that the system reports as a creation or a rename
    /// there (not a deletion alone, not a change of contents or metadata): its own class, plus
    /// [`Changes::IGNORE_RULES`] when `path` is an ignored folder or a folder that holds one.
    /// A folder made again where a listed one was, a file that replaced it, or a folder above
    /// it renamed (with the `.gitignore` it holds) can each change which folders Git ignores,
    /// and the watcher hears only the path itself, never what moved with it. Which system
    /// reports a move as a rename is in the callers (`records.rs`, `fsevents_flags.rs`).
    pub(crate) fn classify_made_or_moved(&self, path: &Path, ignored: &IgnoredDirs) -> Changes {
        let changes = self.classify(path, ignored);
        let moves_listed = changes == Changes::WORK_FILES
            && self
                .work
                .as_ref()
                .and_then(|work| path.strip_prefix(work).ok())
                .is_some_and(|rel| ignored.lists_or_holds(rel));
        if moves_listed {
            changes | Changes::IGNORE_RULES
        } else {
            changes
        }
    }

    /// True when nothing below `path` can matter: the object store, a nested repository's object
    /// store, or an ignored folder (itself or a folder inside one). Used when the operating
    /// system says "rescan below this folder"; the path itself still has its own class.
    pub(crate) fn subtree_is_noise(&self, path: &Path, ignored: &IgnoredDirs) -> bool {
        for dir in [&self.git, &self.common] {
            if let Ok(rel) = path.strip_prefix(dir) {
                return names(rel).next().is_some_and(|n| n == "objects");
            }
        }
        if let Some(work) = &self.work {
            if let Ok(rel) = path.strip_prefix(work) {
                if ignored.lists(rel) || ignored.covers(rel) {
                    return true;
                }
                let mut it = names(rel).skip_while(|n| *n != ".git");
                return it.next().is_some() && it.next().is_some_and(|n| n == "objects");
            }
        }
        false
    }
}

/// The normal components of a relative path.
fn names(rel: &Path) -> impl Iterator<Item = &OsStr> + Clone {
    rel.components().filter_map(|c| match c {
        Component::Normal(n) => Some(n),
        _ => None,
    })
}

fn is_lock(name: &OsStr) -> bool {
    name.as_encoded_bytes().ends_with(b".lock")
}

/// Files Git writes for its own use, at the top of a git dir.
const NOISE_FILES: &[&str] = &[
    "ORIG_HEAD",
    "FETCH_HEAD",
    "AUTO_MERGE",
    "COMMIT_EDITMSG",
    "MERGE_MSG",
    "MERGE_MODE",
    "MERGE_RR",
    "SQUASH_MSG",
    "TAG_EDITMSG",
    "NOTES_EDITMSG",
    "EDIT_DESCRIPTION",
    "description",
    "gc.pid",
    "gc.log",
    "fsmonitor--daemon.ipc",
    // Written by `pack-refs` (and `gc`), then renamed onto `packed-refs`, which is reported.
    "packed-refs.new",
    // The patches `rebase --apply` replays; the operation shows in `rebase-apply/`.
    "rebased-patches",
];

/// Folders Git keeps for its own use, at the top of a git dir.
const NOISE_DIRS: &[&str] = &["objects", "hooks", "lfs", "rr-cache", "fsmonitor--daemon"];

/// Prefixes of files Git writes for its own use, at the top of a git dir.
/// `sharedindex_` is the temporary file a split index writes before renaming it to
/// `sharedindex.<id>`; `index` is always rewritten with it.
const NOISE_PREFIXES: &[&str] = &["index.stash.", "sharedindex.", "sharedindex_", "BISECT_"];

/// The markers of an operation in progress (Git's `wt_status_get_state`).
const OPERATION_FILES: &[&str] = &[
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "REBASE_HEAD",
];
const OPERATION_DIRS: &[&str] = &["rebase-merge", "rebase-apply", "sequencer"];

/// A path inside a git dir, relative to it.
fn git_path(rel: &Path, scope: Scope) -> Changes {
    let mut it = names(rel);
    let Some(first) = it.next() else {
        // The git dir itself was created, removed or moved.
        return Changes::RESCAN;
    };
    if names(rel).any(is_lock) {
        return Changes::NONE;
    }
    let Some(first) = first.to_str() else {
        return Changes::RESCAN;
    };
    let rest = it;
    let only = rest.clone().next().is_none();
    // `HEAD`, `index` and the markers of this checkout, not another one's.
    let ours = scope != Scope::Common;
    let mine = |c: Changes| if ours { c } else { Changes::NONE };

    match first {
        "refs" if is(rel, &["refs", "stash"]) => Changes::STASH,
        "refs" => Changes::REFS,
        "logs" if is(rel, &["logs", "refs", "stash"]) => Changes::STASH,
        "logs" => Changes::NONE,
        "HEAD" | "packed-refs" | "shallow" if only => Changes::REFS,
        // A reftable holds every ref and reflog, the stash's included.
        "reftable" => Changes::REFS | Changes::STASH,
        "index" if only => mine(Changes::INDEX),
        f if only && OPERATION_FILES.contains(&f) => mine(Changes::OPERATION),
        f if OPERATION_DIRS.contains(&f) => mine(Changes::OPERATION),
        "config" if only => Changes::RESCAN,
        "config.worktree" if only => mine(Changes::RESCAN),
        "info" => info_path(rest, ours),
        "modules" => {
            // Submodule git dirs: a moved submodule HEAD changes this repository's status.
            if rest.clone().any(|n| n == "objects" || n == "logs") {
                Changes::NONE
            } else {
                Changes::WORK_FILES
            }
        }
        "worktrees" => other_worktree(rest),
        "gitdir" | "commondir" | "locked" if only && scope == Scope::PerWorktree => Changes::NONE,
        f if NOISE_DIRS.contains(&f) => Changes::NONE,
        f if only && NOISE_FILES.contains(&f) => Changes::NONE,
        f if only && NOISE_PREFIXES.iter().any(|p| f.starts_with(p)) => Changes::NONE,
        _ => Changes::RESCAN,
    }
}

/// `info/` of a git dir: what decides untracked files and attributes.
fn info_path<'a>(mut rest: impl Iterator<Item = &'a OsStr>, ours: bool) -> Changes {
    match rest.next().and_then(OsStr::to_str) {
        None => Changes::NONE,
        Some("exclude") => Changes::WORK_FILES | Changes::IGNORE_RULES,
        Some("attributes") => Changes::WORK_FILES,
        Some("sparse-checkout") if ours => Changes::WORK_FILES | Changes::IGNORE_RULES,
        Some("sparse-checkout") => Changes::NONE,
        // Written by `update-server-info` from the refs, through a temporary `refs_*` file.
        Some("refs") => Changes::NONE,
        Some(name) if name.starts_with("refs_") => Changes::NONE,
        Some(_) => Changes::RESCAN,
    }
}

/// `worktrees/<name>/...` of another checkout: only its `HEAD` and refs can show in the views.
fn other_worktree<'a>(rest: impl Iterator<Item = &'a OsStr> + Clone) -> Changes {
    let mut inside = rest.skip(1);
    match inside.next().and_then(OsStr::to_str) {
        None => Changes::REFS,
        Some("HEAD") if inside.next().is_none() => Changes::REFS,
        Some("refs" | "reftable") => Changes::REFS,
        Some(_) => Changes::NONE,
    }
}

/// A `.gitignore`, in any case: on a case-insensitive volume Git's open of `.gitignore` finds it
/// whatever its case, and on another volume the extra signal costs one read.
fn is_ignore_file(name: &OsStr) -> bool {
    name.as_encoded_bytes().eq_ignore_ascii_case(b".gitignore")
}

/// True when `rel` is exactly the given components.
fn is(rel: &Path, parts: &[&str]) -> bool {
    names(rel).eq(parts.iter().map(OsStr::new))
}

/// A path among the working files, relative to the work tree.
fn work_path(rel: &Path, ignored: &IgnoredDirs) -> Changes {
    if names(rel).next().is_none() {
        // The work tree itself was created, removed or moved.
        return Changes::RESCAN;
    }
    if ignored.covers(rel) {
        return Changes::NONE;
    }
    let mut position = None;
    for (i, n) in names(rel).enumerate() {
        if n == ".git" {
            position = Some(i);
            break;
        }
    }
    let Some(i) = position else {
        return if names(rel).last().is_some_and(is_ignore_file) {
            Changes::WORK_FILES | Changes::IGNORE_RULES
        } else {
            Changes::WORK_FILES
        };
    };
    let mut after = names(rel).skip(i + 1);
    match after.next() {
        // `.git` at the top is the pointer file to this checkout's git dir (the git dir itself
        // was matched before): if it changes, the repository must be opened again.
        None if i == 0 => Changes::RESCAN,
        // A nested repository or a submodule's pointer file.
        None => Changes::WORK_FILES,
        Some(n) if n == "objects" || n == "logs" => Changes::NONE,
        Some(_) if names(rel).skip(i + 1).any(is_lock) => Changes::NONE,
        Some(_) => Changes::WORK_FILES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    /// An ordinary repository at `/r`.
    fn normal() -> Classifier {
        Classifier::new(Some(p("/r")), p("/r/.git"), p("/r/.git"))
    }

    /// A linked worktree at `/w` of the repository at `/r`.
    fn linked() -> Classifier {
        Classifier::new(Some(p("/w")), p("/r/.git/worktrees/w"), p("/r/.git"))
    }

    fn none() -> IgnoredDirs {
        IgnoredDirs::default()
    }

    fn class(c: &Classifier, path: &str) -> Changes {
        c.classify(&p(path), &none())
    }

    #[track_caller]
    fn check(c: &Classifier, cases: &[(&str, Changes)]) {
        for (path, want) in cases {
            assert_eq!(class(c, path), *want, "{path}");
        }
    }

    #[test]
    fn refs_and_head_are_refs() {
        check(
            &normal(),
            &[
                ("/r/.git/HEAD", Changes::REFS),
                ("/r/.git/refs/heads/main", Changes::REFS),
                ("/r/.git/refs/heads/feature/deep/x", Changes::REFS),
                ("/r/.git/refs/tags/v1.0", Changes::REFS),
                ("/r/.git/refs/remotes/origin/main", Changes::REFS),
                ("/r/.git/refs/heads", Changes::REFS),
                ("/r/.git/packed-refs", Changes::REFS),
                ("/r/.git/shallow", Changes::REFS),
            ],
        );
    }

    #[test]
    fn the_stash_ref_and_its_reflog_are_stash() {
        check(
            &normal(),
            &[
                ("/r/.git/refs/stash", Changes::STASH),
                ("/r/.git/logs/refs/stash", Changes::STASH),
            ],
        );
    }

    #[test]
    fn reftable_may_hold_the_stash_too() {
        check(
            &normal(),
            &[
                (
                    "/r/.git/reftable/tables.list",
                    Changes::REFS | Changes::STASH,
                ),
                (
                    "/r/.git/reftable/0x01-0x02-abcd.ref",
                    Changes::REFS | Changes::STASH,
                ),
            ],
        );
    }

    #[test]
    fn the_index_and_operation_markers() {
        check(
            &normal(),
            &[
                ("/r/.git/index", Changes::INDEX),
                ("/r/.git/MERGE_HEAD", Changes::OPERATION),
                ("/r/.git/CHERRY_PICK_HEAD", Changes::OPERATION),
                ("/r/.git/REVERT_HEAD", Changes::OPERATION),
                ("/r/.git/REBASE_HEAD", Changes::OPERATION),
                ("/r/.git/rebase-merge", Changes::OPERATION),
                ("/r/.git/rebase-merge/done", Changes::OPERATION),
                ("/r/.git/rebase-apply/next", Changes::OPERATION),
                ("/r/.git/sequencer/todo", Changes::OPERATION),
            ],
        );
    }

    /// Temporary files Git renames onto a file it then reports, or that only live during an
    /// operation whose markers are reported (names seen with Git 2.54).
    #[test]
    fn temporary_files_of_housekeeping_are_dropped() {
        check(
            &normal(),
            &[
                ("/r/.git/packed-refs.new", Changes::NONE),
                ("/r/.git/info/refs_0x3S96", Changes::NONE),
                ("/r/.git/sharedindex_O2bvlj", Changes::NONE),
                ("/r/.git/rebased-patches", Changes::NONE),
                // The files they become are still reported.
                ("/r/.git/packed-refs", Changes::REFS),
                ("/r/.git/index", Changes::INDEX),
                ("/r/.git/rebase-apply/next", Changes::OPERATION),
                // Only those exact names: a look-alike is still unknown.
                ("/r/.git/packed-refs.old", Changes::RESCAN),
                ("/r/.git/info/other", Changes::RESCAN),
            ],
        );
    }

    #[test]
    fn git_noise_is_dropped() {
        check(
            &normal(),
            &[
                ("/r/.git/index.lock", Changes::NONE),
                ("/r/.git/HEAD.lock", Changes::NONE),
                ("/r/.git/refs/heads/main.lock", Changes::NONE),
                ("/r/.git/refs/stash.lock", Changes::NONE),
                ("/r/.git/packed-refs.lock", Changes::NONE),
                ("/r/.git/config.lock", Changes::NONE),
                ("/r/.git/objects", Changes::NONE),
                ("/r/.git/objects/ab/cdef0123", Changes::NONE),
                ("/r/.git/objects/pack/pack-1.pack", Changes::NONE),
                ("/r/.git/objects/pack/tmp_pack_x", Changes::NONE),
                ("/r/.git/objects/info/commit-graph", Changes::NONE),
                ("/r/.git/logs/HEAD", Changes::NONE),
                ("/r/.git/logs/refs/heads/main", Changes::NONE),
                ("/r/.git/ORIG_HEAD", Changes::NONE),
                ("/r/.git/FETCH_HEAD", Changes::NONE),
                ("/r/.git/AUTO_MERGE", Changes::NONE),
                ("/r/.git/COMMIT_EDITMSG", Changes::NONE),
                ("/r/.git/MERGE_MSG", Changes::NONE),
                ("/r/.git/MERGE_MODE", Changes::NONE),
                ("/r/.git/SQUASH_MSG", Changes::NONE),
                ("/r/.git/BISECT_LOG", Changes::NONE),
                ("/r/.git/gc.pid", Changes::NONE),
                ("/r/.git/gc.log", Changes::NONE),
                ("/r/.git/description", Changes::NONE),
                ("/r/.git/hooks/pre-commit", Changes::NONE),
                ("/r/.git/index.stash.4242", Changes::NONE),
                ("/r/.git/sharedindex.0123abcd", Changes::NONE),
                ("/r/.git/lfs/objects/ab/cd/abcd", Changes::NONE),
                ("/r/.git/rr-cache/abc/preimage", Changes::NONE),
                ("/r/.git/fsmonitor--daemon.ipc", Changes::NONE),
                ("/r/.git/info/refs", Changes::NONE),
            ],
        );
    }

    #[test]
    fn what_decides_untracked_files_is_work_files() {
        check(
            &normal(),
            &[
                ("/r/.git/info/exclude", WORK_AND_RULES),
                ("/r/.git/info/attributes", Changes::WORK_FILES),
                ("/r/.git/info/sparse-checkout", WORK_AND_RULES),
            ],
        );
    }

    /// An ignore-rule file is a working file too: its class is added, never instead.
    const WORK_AND_RULES: Changes = Changes(Changes::WORK_FILES.0 | Changes::IGNORE_RULES.0);

    #[test]
    fn a_gitignore_anywhere_in_the_work_tree_is_an_ignore_rule() {
        check(
            &normal(),
            &[
                ("/r/.gitignore", WORK_AND_RULES),
                ("/r/src/.gitignore", WORK_AND_RULES),
                ("/r/src/deep/er/.gitignore", WORK_AND_RULES),
                // Git opens `.gitignore` by name, which a case-insensitive volume also matches
                // in another case; the extra read costs little.
                ("/r/.GITIGNORE", WORK_AND_RULES),
                ("/r/sub/.GitIgnore", WORK_AND_RULES),
                // A nested repository cannot be told from a folder by its path.
                ("/r/vendor/lib/.gitignore", WORK_AND_RULES),
                // Only that exact name.
                ("/r/.gitignore.swp", Changes::WORK_FILES),
                ("/r/.gitignore~", Changes::WORK_FILES),
                ("/r/x.gitignore", Changes::WORK_FILES),
                ("/r/gitignore", Changes::WORK_FILES),
                ("/r/.gitignore/inner", Changes::WORK_FILES),
                ("/r/.gitattributes", Changes::WORK_FILES),
                // A git dir's files are not work-tree rules: a nested repository's own
                // exclude file and a `.gitignore` inside a git dir change nothing here.
                ("/r/vendor/lib/.git/info/exclude", Changes::WORK_FILES),
                ("/r/vendor/lib/.git/.gitignore", Changes::WORK_FILES),
                ("/r/.git/.gitignore", Changes::RESCAN),
            ],
        );
    }

    #[test]
    fn ignore_rule_files_of_a_linked_worktree_and_its_common_dir() {
        check(
            &linked(),
            &[
                ("/w/.gitignore", WORK_AND_RULES),
                ("/w/src/.gitignore", WORK_AND_RULES),
                // Git reads `info/exclude` from the common dir for every worktree.
                ("/r/.git/info/exclude", WORK_AND_RULES),
                // Git does not read a per-worktree one; it raised work files before and keeps
                // them, with the rules class (an extra read, never a missed one).
                ("/r/.git/worktrees/w/info/exclude", WORK_AND_RULES),
                // The sparse checkout is per worktree: ours counts, the main checkout's not.
                ("/r/.git/worktrees/w/info/sparse-checkout", WORK_AND_RULES),
                ("/r/.git/info/sparse-checkout", Changes::NONE),
                ("/r/.git/info/attributes", Changes::WORK_FILES),
                // The main checkout's own `.gitignore` is not in this worktree's folders.
                ("/r/.gitignore", Changes::RESCAN),
            ],
        );
    }

    #[test]
    fn ignore_rule_files_of_a_submodule_checkout_and_a_bare_repository() {
        let sub = Classifier::new(
            Some(p("/r/sub")),
            p("/r/.git/modules/sub"),
            p("/r/.git/modules/sub"),
        );
        check(
            &sub,
            &[
                ("/r/.git/modules/sub/info/exclude", WORK_AND_RULES),
                ("/r/.git/modules/sub/info/sparse-checkout", WORK_AND_RULES),
                ("/r/sub/.gitignore", WORK_AND_RULES),
            ],
        );
        let bare = Classifier::new(None, p("/b.git"), p("/b.git"));
        check(&bare, &[("/b.git/info/exclude", WORK_AND_RULES)]);
    }

    #[test]
    fn a_gitignore_inside_an_ignored_folder_stays_silent() {
        // Git never looks inside a folder it ignores as a whole, so rules there change nothing
        // it reports; the folder stops being ignored only through a rule outside it.
        let c = normal();
        let ignored = IgnoredDirs::new([p("target"), p("web/node_modules")]);
        for path in [
            "/r/target/.gitignore",
            "/r/target/debug/.gitignore",
            "/r/web/node_modules/pkg/.gitignore",
        ] {
            assert_eq!(c.classify(&p(path), &ignored), Changes::NONE, "{path}");
        }
        assert_eq!(
            c.classify(&p("/r/web/.gitignore"), &ignored),
            WORK_AND_RULES
        );
    }

    /// The same files as Windows reports them: a verbatim drive path, names joined one by one
    /// (a `\\?\` path does not split on `/`).
    #[cfg(windows)]
    #[test]
    fn ignore_rule_files_in_windows_path_forms() {
        let root = p(r"\\?\C:\r");
        let at = |rel: &[&str]| rel.iter().fold(root.clone(), |path, name| path.join(name));
        let c = Classifier::new(Some(root.clone()), at(&[".git"]), at(&[".git"]));
        for (rel, want) in [
            (&[".gitignore"][..], WORK_AND_RULES),
            (&["src", "deep", ".gitignore"][..], WORK_AND_RULES),
            (&[".git", "info", "exclude"][..], WORK_AND_RULES),
            (&[".git", "info", "sparse-checkout"][..], WORK_AND_RULES),
            (&[".git", "info", "attributes"][..], Changes::WORK_FILES),
            (&["src", "a.rs"][..], Changes::WORK_FILES),
        ] {
            assert_eq!(c.classify(&at(rel), &none()), want, "{rel:?}");
        }
        // A record name holds `\` between its names; joined, it splits as the system's own.
        assert_eq!(
            c.classify(&root.join(r"src\.gitignore"), &none()),
            WORK_AND_RULES
        );
        assert_eq!(
            c.classify(&root.join(r".git\info\exclude"), &none()),
            WORK_AND_RULES
        );
    }

    #[test]
    fn unknown_git_paths_and_the_folders_themselves_rescan() {
        check(
            &normal(),
            &[
                ("/r/.git", Changes::RESCAN),
                ("/r/.git/config", Changes::RESCAN),
                ("/r/.git/something-new", Changes::RESCAN),
                ("/r/.git/info/grafts", Changes::RESCAN),
                ("/r", Changes::RESCAN),
                ("/elsewhere/file", Changes::RESCAN),
            ],
        );
    }

    #[test]
    fn working_files_are_never_dropped_by_name() {
        check(
            &normal(),
            &[
                ("/r/src/main.rs", Changes::WORK_FILES),
                ("/r/target/debug/build/x", Changes::WORK_FILES),
                ("/r/node_modules/a/index.js", Changes::WORK_FILES),
                ("/r/.main.rs.swp", Changes::WORK_FILES),
                ("/r/main.rs~", Changes::WORK_FILES),
                ("/r/notes.lock", Changes::WORK_FILES),
                ("/r/objects/file", Changes::WORK_FILES),
                ("/r/.gitignore", WORK_AND_RULES),
            ],
        );
    }

    #[test]
    fn nested_repositories_drop_their_own_noise() {
        check(
            &normal(),
            &[
                ("/r/vendor/lib/.git/objects/aa/bb", Changes::NONE),
                ("/r/vendor/lib/.git/logs/HEAD", Changes::NONE),
                ("/r/vendor/lib/.git/index.lock", Changes::NONE),
                ("/r/vendor/lib/.git/HEAD", Changes::WORK_FILES),
                ("/r/vendor/lib/.git", Changes::WORK_FILES),
            ],
        );
    }

    #[test]
    fn ignored_dirs_are_dropped_by_whole_components() {
        let c = normal();
        let ignored = IgnoredDirs::new([p("target"), p("web/node_modules")]);
        let cases = [
            ("/r/target/debug/foo", Changes::NONE),
            ("/r/web/node_modules/a/b.js", Changes::NONE),
            ("/r/targets/x", Changes::WORK_FILES),
            ("/r/src/target/x", Changes::WORK_FILES),
            ("/r/web/index.js", Changes::WORK_FILES),
            ("/r/.git/index", Changes::INDEX),
        ];
        for (path, want) in cases {
            assert_eq!(c.classify(&p(path), &ignored), want, "{path}");
        }
    }

    /// A listed folder deleted and replaced by a file of the same name (or by another folder)
    /// changes the status: events on its own path are heard, only those strictly inside it
    /// are dropped.
    #[test]
    fn a_listed_folder_itself_is_heard_and_only_its_contents_are_dropped() {
        let c = normal();
        let ignored = IgnoredDirs::new([p("target"), p("web/node_modules")]);
        let cases = [
            ("/r/target", Changes::WORK_FILES),
            ("/r/web/node_modules", Changes::WORK_FILES),
            ("/r/target/x", Changes::NONE),
            ("/r/web/node_modules/a", Changes::NONE),
            ("/r/web", Changes::WORK_FILES),
        ];
        for (path, want) in cases {
            assert_eq!(c.classify(&p(path), &ignored), want, "{path}");
        }
        assert!(ignored.lists(Path::new("target")));
        assert!(!ignored.lists(Path::new("target/x")));
        assert!(!ignored.covers(Path::new("target")));
        assert!(ignored.covers(Path::new("target/x")));
    }

    /// The folders whose own creation or move asks for the list again: the listed ones and every
    /// folder above one, by whole components, never the work tree itself.
    #[test]
    fn a_listed_folder_and_the_folders_above_it_are_held() {
        let ignored = IgnoredDirs::new([p("target"), p("web/deps/js"), p("")]);
        for rel in ["target", "web/deps/js", "web/deps", "web"] {
            assert!(ignored.lists_or_holds(Path::new(rel)), "{rel}");
        }
        for rel in [
            "",
            "targets",
            "target/x",
            "web/deps/js/x",
            "web/dep",
            "we",
            "src",
        ] {
            assert!(!ignored.lists_or_holds(Path::new(rel)), "{rel}");
        }
        assert!(!IgnoredDirs::default().lists_or_holds(Path::new("web")));
        let c = normal();
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        assert_eq!(c.classify_made_or_moved(&p("/r/web"), &ignored), rules);
        assert_eq!(c.classify_made_or_moved(&p("/r/target"), &ignored), rules);
        assert_eq!(
            c.classify_made_or_moved(&p("/r/target/x"), &ignored),
            Changes::NONE
        );
        assert_eq!(
            c.classify_made_or_moved(&p("/r/src"), &ignored),
            Changes::WORK_FILES
        );
        assert_eq!(
            c.classify_made_or_moved(&p("/r"), &ignored),
            Changes::RESCAN
        );
        assert_eq!(
            c.classify_made_or_moved(&p("/r/.git/index"), &ignored),
            Changes::INDEX
        );
        // A git dir inside a listed folder keeps its own class.
        let inside = Classifier::new(Some(p("/r")), p("/r/build/gd"), p("/r/build/gd"));
        let build = IgnoredDirs::new([p("build")]);
        assert_eq!(
            inside.classify_made_or_moved(&p("/r/build/gd/HEAD"), &build),
            Changes::REFS
        );
        assert_eq!(inside.classify_made_or_moved(&p("/r/build"), &build), rules);
    }

    #[test]
    fn a_linked_worktree_sorts_its_own_dir_and_the_common_dir() {
        check(
            &linked(),
            &[
                // Its own git dir.
                ("/r/.git/worktrees/w/HEAD", Changes::REFS),
                ("/r/.git/worktrees/w/index", Changes::INDEX),
                ("/r/.git/worktrees/w/MERGE_HEAD", Changes::OPERATION),
                ("/r/.git/worktrees/w/rebase-merge/done", Changes::OPERATION),
                ("/r/.git/worktrees/w/refs/bisect/bad", Changes::REFS),
                ("/r/.git/worktrees/w/logs/HEAD", Changes::NONE),
                ("/r/.git/worktrees/w/index.lock", Changes::NONE),
                ("/r/.git/worktrees/w/ORIG_HEAD", Changes::NONE),
                ("/r/.git/worktrees/w/gitdir", Changes::NONE),
                ("/r/.git/worktrees/w/commondir", Changes::NONE),
                ("/r/.git/worktrees/w/locked", Changes::NONE),
                ("/r/.git/worktrees/w/config.worktree", Changes::RESCAN),
                // The common dir: shared refs, and the main checkout's own files.
                ("/r/.git/refs/heads/x", Changes::REFS),
                ("/r/.git/packed-refs", Changes::REFS),
                ("/r/.git/refs/stash", Changes::STASH),
                ("/r/.git/HEAD", Changes::REFS),
                ("/r/.git/index", Changes::NONE),
                ("/r/.git/MERGE_HEAD", Changes::NONE),
                ("/r/.git/rebase-merge/done", Changes::NONE),
                ("/r/.git/info/sparse-checkout", Changes::NONE),
                ("/r/.git/config.worktree", Changes::NONE),
                ("/r/.git/objects/aa/bb", Changes::NONE),
                ("/r/.git/config", Changes::RESCAN),
                // Its working files; `.git` there is the pointer file to its git dir.
                ("/w/src/a.rs", Changes::WORK_FILES),
                ("/w/.git", Changes::RESCAN),
            ],
        );
    }

    #[test]
    fn other_worktrees_matter_only_for_their_refs() {
        for c in [normal(), linked()] {
            check(
                &c,
                &[
                    ("/r/.git/worktrees", Changes::REFS),
                    ("/r/.git/worktrees/other", Changes::REFS),
                    ("/r/.git/worktrees/other/HEAD", Changes::REFS),
                    ("/r/.git/worktrees/other/refs/bisect/bad", Changes::REFS),
                    ("/r/.git/worktrees/other/index", Changes::NONE),
                    ("/r/.git/worktrees/other/MERGE_HEAD", Changes::NONE),
                    ("/r/.git/worktrees/other/logs/HEAD", Changes::NONE),
                    ("/r/.git/worktrees/other/gitdir", Changes::NONE),
                ],
            );
        }
    }

    #[test]
    fn submodule_git_dirs_under_modules_change_the_status() {
        check(
            &normal(),
            &[
                ("/r/.git/modules/sub/HEAD", Changes::WORK_FILES),
                ("/r/.git/modules/sub/refs/heads/main", Changes::WORK_FILES),
                ("/r/.git/modules/a/b/HEAD", Changes::WORK_FILES),
                ("/r/.git/modules/sub/objects/aa/bb", Changes::NONE),
                ("/r/.git/modules/sub/logs/HEAD", Changes::NONE),
                ("/r/.git/modules/sub/index.lock", Changes::NONE),
            ],
        );
    }

    #[test]
    fn a_submodule_checkout_has_its_git_dir_in_the_superproject() {
        let c = Classifier::new(
            Some(p("/r/sub")),
            p("/r/.git/modules/sub"),
            p("/r/.git/modules/sub"),
        );
        check(
            &c,
            &[
                ("/r/.git/modules/sub/HEAD", Changes::REFS),
                ("/r/.git/modules/sub/index", Changes::INDEX),
                ("/r/.git/modules/sub/objects/aa/bb", Changes::NONE),
                ("/r/sub/file.c", Changes::WORK_FILES),
                ("/r/sub/.git", Changes::RESCAN),
            ],
        );
        assert_eq!(
            c.watch_roots(),
            [p("/r/.git/modules/sub"), p("/r/sub")],
            "two folders, neither inside the other"
        );
    }

    #[test]
    fn a_bare_repository_has_no_working_files() {
        let c = Classifier::new(None, p("/b.git"), p("/b.git"));
        check(
            &c,
            &[
                ("/b.git/HEAD", Changes::REFS),
                ("/b.git/refs/heads/main", Changes::REFS),
                ("/b.git/objects/aa/bb", Changes::NONE),
            ],
        );
        assert_eq!(c.watch_roots(), [p("/b.git")]);
    }

    #[test]
    fn folders_inside_another_are_not_watched_twice() {
        assert_eq!(normal().watch_roots(), [p("/r")]);
        assert_eq!(linked().watch_roots(), [p("/r/.git"), p("/w")]);
    }

    #[test]
    fn only_the_object_store_and_ignored_dirs_are_noise_below() {
        let c = normal();
        let ignored = IgnoredDirs::new([p("target")]);
        assert!(c.subtree_is_noise(&p("/r/.git/objects"), &ignored));
        assert!(c.subtree_is_noise(&p("/r/.git/objects/ab"), &ignored));
        assert!(c.subtree_is_noise(&p("/r/target"), &ignored));
        assert!(c.subtree_is_noise(&p("/r/target/debug"), &ignored));
        assert!(c.subtree_is_noise(&p("/r/vendor/lib/.git/objects"), &ignored));
        assert!(!c.subtree_is_noise(&p("/r/.git/refs"), &ignored));
        assert!(!c.subtree_is_noise(&p("/r/.git/logs"), &ignored));
        assert!(!c.subtree_is_noise(&p("/r/.git"), &ignored));
        assert!(!c.subtree_is_noise(&p("/r/src"), &ignored));
        assert!(!c.subtree_is_noise(&p("/r"), &ignored));
        assert!(!c.subtree_is_noise(&p("/elsewhere"), &ignored));
    }
}
