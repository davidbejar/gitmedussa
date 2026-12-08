//! The ignore-rule files on real files: a `.gitignore` anywhere in the work tree,
//! `info/exclude` and `info/sparse-checkout` raise [`Changes::IGNORE_RULES`] along with the work
//! files when they are created, edited, renamed or deleted, and a folder on the ignored list
//! is heard again when it is itself deleted or replaced.
//!
//! The rules of `watch_real.rs` hold (see `support/watching.rs`): every wait polls with a
//! generous timeout, a probe file proves the watch live, and a rescan is never accepted in place
//! of a class ([`Watched::until_class`]).
mod support;

#[path = "support/watching.rs"]
mod watching;

use std::path::{Path, PathBuf};

use gitmedussa_core::Changes;
use support::*;
use watching::*;

const RULES: Changes = Changes::IGNORE_RULES;

fn rel(path: &str) -> PathBuf {
    path.split('/').collect()
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(rel(path));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// Waits for a signal holding both the work files and the rules class.
fn expect_rules(w: &Watched, what: &str) {
    let seen = w.until_class(Changes::WORK_FILES | RULES, || {});
    assert!(seen.contains(RULES), "{what}: {seen:?}");
    w.settle();
}

#[test]
fn a_gitignore_created_edited_renamed_and_deleted_raises_the_rules_class() {
    let dir = TempDir::new("rules-gitignore");
    let root = repo(&dir);
    let w = watch(&root);

    write(&root, ".gitignore", "build/\n");
    expect_rules(&w, "created at the top");
    write(&root, ".gitignore", "build/\nout/\n");
    expect_rules(&w, "edited");
    write(&root, "src/deep/.gitignore", "*.o\n");
    expect_rules(&w, "created in a new folder");
    std::fs::rename(root.join(".gitignore"), root.join("old-rules")).unwrap();
    expect_rules(&w, "renamed away");
    std::fs::rename(root.join("old-rules"), root.join(".gitignore")).unwrap();
    expect_rules(&w, "renamed back");
    std::fs::remove_file(root.join(rel("src/deep/.gitignore"))).unwrap();
    expect_rules(&w, "deleted");
}

#[test]
fn an_ordinary_edit_does_not_raise_the_rules_class() {
    let dir = TempDir::new("rules-ordinary");
    let root = repo(&dir);
    write(&root, ".gitignore", "build/\n");
    let w = watch(&root);
    write(&root, "a.txt", "edited\n");
    write(&root, "src/b.txt", "b\n");
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.intersects(RULES | Changes::RESCAN), "{seen:?}");
}

#[test]
fn the_exclude_and_sparse_checkout_files_raise_the_rules_class() {
    let dir = TempDir::new("rules-info");
    let root = repo(&dir);
    let info = root.join(".git").join("info");
    std::fs::create_dir_all(&info).unwrap();
    let w = watch(&root);

    std::fs::write(info.join("exclude"), "cache/\n").unwrap();
    expect_rules(&w, "info/exclude written");
    // Written directly: `git sparse-checkout` also writes `config`, which is a rescan.
    std::fs::write(info.join("sparse-checkout"), "/*\n").unwrap();
    expect_rules(&w, "info/sparse-checkout written");
    std::fs::remove_file(info.join("exclude")).unwrap();
    expect_rules(&w, "info/exclude deleted");
}

/// A linked worktree reads `info/exclude` from the common dir, which its watcher watches.
#[test]
fn a_linked_worktree_hears_the_common_exclude_file_and_its_own_rules() {
    let dir = TempDir::new("rules-linked");
    let root = repo(&dir);
    let linked = dir.path().join("linked");
    git(
        &root,
        [
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            linked.to_str().unwrap(),
        ],
    );
    let w = watch(&linked);
    let common_info = root.join(".git").join("info");
    std::fs::create_dir_all(&common_info).unwrap();
    std::fs::write(common_info.join("exclude"), "cache/\n").unwrap();
    expect_rules(&w, "the common info/exclude");
    write(&linked, "src/.gitignore", "*.o\n");
    expect_rules(&w, "its own .gitignore");
}

/// Item 17: a folder on the ignored list, deleted and replaced by a file of the same name, is a
/// change of the status and must be heard; writes inside it stay silent.
#[test]
fn a_listed_folder_replaced_by_a_file_is_heard() {
    let dir = TempDir::new("rules-replaced");
    let root = repo(&dir);
    write(&root, "target/debug/x.o", "o");
    let w = watch(&root);
    w.watcher.set_ignored_dirs([PathBuf::from("target")]);

    std::fs::remove_dir_all(root.join("target")).unwrap();
    std::fs::write(root.join("target"), "now a file\n").unwrap();
    let seen = w.until_class(Changes::WORK_FILES, || {});
    assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
}
