//! The ignore-rule files on real files: a `.gitignore` anywhere in the work tree,
//! `info/exclude` and `info/sparse-checkout` raise [`Changes::IGNORE_RULES`] along with the work
//! files when they are created, edited, renamed or deleted. A folder on the ignored list is
//! heard again when it is itself deleted or replaced, and created or renamed, it or a folder
//! above it raises the rules class too (the fix round's gaps 1 and 2).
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

/// The folders Git ignores as a whole in `root`, as the product reads them for the watcher.
fn listed(root: &Path) -> Vec<PathBuf> {
    let repo = gitmedussa_core::Git::start(None)
        .unwrap()
        .open(root)
        .unwrap();
    gitmedussa_core::ignored_folders(&repo)
        .unwrap()
        .unwrap()
        .into_folders()
}

/// A watched repository whose `web/.gitignore` ignores `node_modules/`, and whose top
/// `.gitignore` ignores `target/`; both folders exist, and the watcher has Git's list.
fn watched_with_listed_folders(dir: &TempDir) -> (PathBuf, Watched) {
    let root = repo(dir);
    write(&root, ".gitignore", "target/\n");
    write(&root, "web/.gitignore", "node_modules/\n");
    write(&root, "web/index.js", "i\n");
    git(&root, ["add", ".gitignore", "web"]);
    git(&root, ["commit", "-q", "-m", "rules"]);
    write(&root, "target/debug/x.o", "o");
    write(&root, "web/node_modules/pkg/i.js", "j");
    let w = watch(&root);
    let folders = listed(&root);
    assert_eq!(folders, [rel("target"), rel("web/node_modules")]);
    w.watcher.set_ignored_dirs(folders);
    w.settle();
    (root, w)
}

/// Gap 2, and the Windows gap it closes: a listed folder replaced by a file of the same name
/// raises the rules class, so the list is read again. Git no longer lists `target`, and once the
/// watcher has that list, edits of the file are heard. On Windows a record that only says the
/// listed path was modified is dropped while `target` is listed, so without the new list those
/// edits were silent.
#[test]
fn a_listed_folder_replaced_by_a_file_raises_the_rules_class_and_its_edits_are_heard_after() {
    let dir = TempDir::new("rules-replaced-reread");
    let (root, w) = watched_with_listed_folders(&dir);

    std::fs::remove_dir_all(root.join("target")).unwrap();
    std::fs::write(root.join("target"), "now a file\n").unwrap();
    expect_rules(&w, "the listed folder replaced by a file");

    let folders = listed(&root);
    assert_eq!(folders, [rel("web/node_modules")]);
    w.watcher.set_ignored_dirs(folders);
    w.settle();
    let mut n = 0;
    let seen = w.until_class(Changes::WORK_FILES, || {
        n += 1;
        std::fs::write(root.join("target"), format!("edit {n}\n")).unwrap();
    });
    assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
}

/// Gap 2: a listed folder made again where one was deleted raises the rules class. Deleting it
/// alone does not: nothing is left there to change, and the old entry keeps a rebuild silent.
/// That part is checked on Windows only: FSEvents reports a recent creation's flag again on a
/// later event of the same path (measured: a folder made 5 s before it was deleted was
/// reported made and removed; made 20 s before, removed only), and this folder is seconds old.
/// The flags themselves are checked in `fsevents_flags.rs`.
#[test]
fn a_listed_folder_deleted_costs_a_status_read_and_made_again_raises_the_rules_class() {
    let dir = TempDir::new("rules-recreated");
    let (root, w) = watched_with_listed_folders(&dir);

    std::fs::remove_dir_all(root.join("target")).unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    if cfg!(windows) {
        assert!(!seen.contains(RULES), "deleted: {seen:?}");
    }

    write(&root, "target/debug/y.o", "o");
    expect_rules(&w, "made again");
}

/// Gap 2: a listed folder renamed raises the rules class.
#[test]
fn a_listed_folder_renamed_raises_the_rules_class() {
    let dir = TempDir::new("rules-listed-renamed");
    let (root, w) = watched_with_listed_folders(&dir);
    std::fs::rename(root.join("target"), root.join("target-old")).unwrap();
    expect_rules(&w, "the listed folder renamed");
}

/// Gap 1: a folder that holds a `.gitignore` (and so a listed folder below it) renamed. Only the
/// folder's own path is reported, and the list named the old place.
#[test]
fn a_folder_above_a_listed_folder_renamed_raises_the_rules_class() {
    let dir = TempDir::new("rules-parent-renamed");
    let (root, w) = watched_with_listed_folders(&dir);
    std::fs::rename(root.join("web"), root.join("app")).unwrap();
    expect_rules(&w, "the folder holding the .gitignore renamed");
    assert_eq!(listed(&root), [rel("target"), rel("app/node_modules")]);
}

/// Gap 1, the other way: a folder moved to the place above a listed folder that had gone.
#[test]
fn a_folder_moved_into_the_place_above_a_listed_folder_raises_the_rules_class() {
    let dir = TempDir::new("rules-parent-moved-in");
    let (root, w) = watched_with_listed_folders(&dir);
    std::fs::rename(root.join("web"), dir.path().join("away")).unwrap();
    w.until_quiet(Changes::WORK_FILES);
    write(dir.path(), "other/node_modules/new.js", "n\n");
    std::fs::rename(dir.path().join("other"), root.join("web")).unwrap();
    expect_rules(&w, "a folder moved in where the listed folder's parent was");
}

/// What the re-reads must not cost: an edit beside a listed folder, in the folder above it, and
/// writes inside it raise no rules class.
#[test]
fn edits_beside_and_inside_a_listed_folder_raise_no_rules_class() {
    let dir = TempDir::new("rules-beside");
    let (root, w) = watched_with_listed_folders(&dir);
    write(&root, "web/index.js", "edited\n");
    write(&root, "web/new.js", "new\n");
    write(&root, "web/node_modules/pkg/more.js", "m\n");
    write(&root, "target/debug/z.o", "z");
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.intersects(RULES | Changes::RESCAN), "{seen:?}");
}

/// A listed folder moved into another folder of the work tree. Both systems hear it as work
/// files. macOS reports both paths as renamed, which raises the rules class. Windows is
/// expected to report the move as removed and added (`target` removed, `old/target` added,
/// neither listed nor above a listed folder), which raises no rules class: the new place is
/// then not listed until the next read, a cost and never a hidden change. That expectation
/// comes from the documented records and is not verified on a Windows machine, so this test
/// asserts the rules class on macOS only and does not assert its absence on Windows.
#[test]
fn a_listed_folder_moved_into_another_folder_is_heard_and_on_macos_raises_the_rules_class() {
    let dir = TempDir::new("rules-moved-within");
    let (root, w) = watched_with_listed_folders(&dir);
    std::fs::create_dir_all(root.join("old")).unwrap();
    w.until_quiet(Changes::WORK_FILES);
    std::fs::rename(root.join("target"), root.join("old").join("target")).unwrap();
    if cfg!(target_os = "macos") {
        expect_rules(&w, "the listed folder moved into another folder");
    } else {
        let seen = w.until_class(Changes::WORK_FILES, || {});
        assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
        eprintln!(
            "FACT moved within the work tree on this system: {:?}",
            seen | w.settle()
        );
    }
}
