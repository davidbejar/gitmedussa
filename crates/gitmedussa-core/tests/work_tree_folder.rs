//! The files of one untracked folder, listed on demand with a limit.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{Git, Repository, UntrackedFolder, untracked_files};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn listing(root: &Path, folder: &str, limit: usize) -> UntrackedFolder {
    untracked_files(&repository(root), folder.as_bytes(), limit)
        .unwrap()
        .expect("a work tree")
}

fn names(folder: &UntrackedFolder) -> Vec<(String, bool)> {
    folder
        .files()
        .map(|f| (String::from_utf8_lossy(f.path).into_owned(), f.is_folder))
        .collect()
}

/// `f/` holds two untracked files, an ignored one and a repository of its own; `f2/` and
/// `g[x]*/` are other untracked folders.
fn repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    for (path, content) in [
        ("f/a.txt", "a"),
        ("f/deep/b.txt", "b"),
        ("f/noise.log", "ignored"),
        ("f2/c.txt", "c"),
        ("fx.txt", "x"),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    std::fs::create_dir_all(root.join("f").join("nested")).unwrap();
    git(&root.join("f").join("nested"), ["init", "-q"]);
    std::fs::write(root.join("f").join("nested").join("n.txt"), "n").unwrap();
    root
}

#[test]
fn only_that_folders_files_are_listed_without_ignored_ones() {
    let dir = TempDir::new("folder-list");
    let root = repo(&dir);
    let f = listing(&root, "f", 1000);
    assert_eq!(
        names(&f),
        [
            ("f/a.txt".to_string(), false),
            ("f/deep/b.txt".to_string(), false),
            ("f/nested".to_string(), true),
        ]
    );
    assert_eq!((f.total(), f.more()), (3, 0));
}

#[test]
fn the_limit_cuts_the_list_and_the_total_stays_exact() {
    let dir = TempDir::new("folder-limit");
    let root = repo(&dir);
    for i in 0..30 {
        std::fs::write(root.join("f2").join(format!("{i:02}.txt")), "x").unwrap();
    }
    let f = listing(&root, "f2", 10);
    assert_eq!(f.files().len(), 10);
    assert_eq!((f.total(), f.more()), (31, 21));
    let none = listing(&root, "f2", 0);
    assert_eq!((none.files().len(), none.total()), (0, 31));
}

#[test]
fn a_folder_name_is_never_a_pattern() {
    let dir = TempDir::new("folder-literal");
    let root = repo(&dir);
    if cfg!(windows) {
        // `*` cannot be in a Windows file name; `[x]` still can.
        std::fs::create_dir_all(root.join("g[x]")).unwrap();
        std::fs::write(root.join("g[x]").join("d.txt"), "d").unwrap();
        std::fs::create_dir_all(root.join("gx")).unwrap();
        std::fs::write(root.join("gx").join("e.txt"), "e").unwrap();
        assert_eq!(
            names(&listing(&root, "g[x]", 10)),
            [("g[x]/d.txt".to_string(), false)]
        );
    } else {
        std::fs::create_dir_all(root.join("g[x]*")).unwrap();
        std::fs::write(root.join("g[x]*").join("d.txt"), "d").unwrap();
        std::fs::create_dir_all(root.join("gx")).unwrap();
        std::fs::write(root.join("gx").join("e.txt"), "e").unwrap();
        assert_eq!(
            names(&listing(&root, "g[x]*", 10)),
            [("g[x]*/d.txt".to_string(), false)]
        );
    }
}

#[test]
fn a_path_that_leaves_the_work_tree_is_refused() {
    let dir = TempDir::new("folder-escape");
    let root = repo(&dir);
    let repo = repository(&root);
    for bad in ["", "..", "../x", "/abs", "f/../f2"] {
        assert!(
            untracked_files(&repo, bad.as_bytes(), 10).is_err(),
            "{bad:?} was accepted"
        );
    }
}

#[test]
fn without_a_readable_work_tree_there_is_no_listing() {
    let dir = TempDir::new("folder-bare");
    let root = dir.path().join("bare.git");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--bare"]);
    assert!(
        untracked_files(&repository(&root), b"f", 10)
            .unwrap()
            .is_none()
    );
}
