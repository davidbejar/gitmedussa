//! Sorting a changed path into a class of [`Changes`].
//!
//! Stub: every path is a rescan.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::Changes;

/// Folders below the work tree, relative to it, whose changes are dropped.
#[derive(Debug, Default)]
pub(crate) struct IgnoredDirs {
    dirs: HashSet<PathBuf>,
}

impl IgnoredDirs {
    pub(crate) fn new(dirs: impl IntoIterator<Item = PathBuf>) -> IgnoredDirs {
        IgnoredDirs {
            dirs: dirs.into_iter().collect(),
        }
    }

    /// True when `rel` is one of the folders or lies below one.
    pub(crate) fn covers(&self, _rel: &Path) -> bool {
        false
    }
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
    /// another.
    pub(crate) fn watch_roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// The object store, which changes a lot and never changes what the views show.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn objects_dir(&self) -> PathBuf {
        self.common.join("objects")
    }

    /// The class of a change at `path` (absolute and canonical, as the operating system reports
    /// it).
    pub(crate) fn classify(&self, _path: &Path, _ignored: &IgnoredDirs) -> Changes {
        Changes::RESCAN
    }

    /// True when nothing below `path` can matter: the object store, or an ignored folder. Used
    /// when the operating system says "rescan below this folder".
    pub(crate) fn subtree_is_noise(&self, _path: &Path, _ignored: &IgnoredDirs) -> bool {
        false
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
                ("/r/.git/info/exclude", Changes::WORK_FILES),
                ("/r/.git/info/attributes", Changes::WORK_FILES),
                ("/r/.git/info/sparse-checkout", Changes::WORK_FILES),
            ],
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
                ("/r/.gitignore", Changes::WORK_FILES),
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
            ("/r/target", Changes::NONE),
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
