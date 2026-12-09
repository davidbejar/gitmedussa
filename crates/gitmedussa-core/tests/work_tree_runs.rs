//! The product's reads of the work tree (the status, with its check of what only a filter could
//! tell, and the listing of an untracked folder) never start a clean filter, a process filter or
//! anything inside a submodule that a repository's config or attributes name.
//!
//! Each trap is first shown armed: plain `git` runs the program (a marker file appears). Only
//! then does the product read the work tree, and the marker must never appear.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{read_status, untracked_files, Git, Repository};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct FilterTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// A repository with `a.txt` (attribute `filter=x`) and `b.txt` (attribute `filter=p`, set in
/// `.git/info/attributes`), committed before the filters are configured. Then `filter.x.clean`
/// and `filter.p.process` (required) name the trap program, and both files get an old
/// modification time with the same size, so Git must compare their content.
fn filter_trap() -> FilterTrap {
    let dir = TempDir::new("wt-filter-trap");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitattributes"), "a.txt filter=x\n").unwrap();
    std::fs::write(root.join("a.txt"), "hello\n").unwrap();
    std::fs::write(root.join("b.txt"), "world\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    std::fs::write(
        root.join(".git").join("info").join("attributes"),
        "b.txt filter=p\n",
    )
    .unwrap();
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "filter.x.clean", &program]);
    git(&root, ["config", "filter.p.process", &program]);
    git(&root, ["config", "filter.p.required", "true"]);
    age_file(&root.join("a.txt"));
    age_file(&root.join("b.txt"));
    FilterTrap {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn the_filter_trap_is_armed_plain_git_status_runs_the_filter() {
    let t = filter_trap();
    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(
        t.marker.exists(),
        "plain git status did not run the filter, so the tests below prove nothing"
    );
}

#[test]
fn the_status_never_runs_a_clean_or_process_filter() {
    let t = filter_trap();
    let repo = repository(&t.root);
    let status = read_status(&repo).unwrap().unwrap();
    assert!(!t.marker.exists(), "a filter ran");
    // The raw content equals what was committed: nothing is modified.
    assert_eq!(status.counts().unstaged, 0);
}

#[test]
fn the_check_of_what_only_a_filter_could_tell_never_runs_one_either() {
    // A file of the same size with other content: Git lists it as modified, and the product
    // asks `check-attr` and `ls-files --debug` whether only the filter could tell.
    let t = filter_trap();
    std::fs::write(t.root.join("a.txt"), "HELLO\n").unwrap();
    age_file(&t.root.join("a.txt"));
    let repo = repository(&t.root);
    let status = read_status(&repo).unwrap().unwrap();
    assert!(!t.marker.exists(), "a filter ran");
    assert_eq!(status.filtered_unknown(), 1);
}

#[test]
fn the_untracked_listing_never_runs_a_filter() {
    let t = filter_trap();
    std::fs::create_dir_all(t.root.join("new")).unwrap();
    std::fs::write(t.root.join("new").join("a.txt"), "x\n").unwrap();
    std::fs::write(t.root.join(".gitattributes"), "*.txt filter=x\n").unwrap();
    let repo = repository(&t.root);
    let listing = untracked_files(&repo, b"new", 100).unwrap().unwrap();
    assert!(!t.marker.exists(), "a filter ran");
    assert_eq!(listing.total(), 1);
}

#[test]
fn filters_from_an_included_file_with_odd_names_are_neutralised_too() {
    let t = filter_trap();
    let (program, marker) = marker_program(&t.root.parent().unwrap().join("trap2"));
    // A file included from the repository's config, as a system or user file could be: a name
    // with `=`, dots and capitals, which `-c` could not even express.
    let include = t.root.parent().unwrap().join("included.gitconfig");
    std::fs::write(
        &include,
        format!("[filter \"Odd=na.me\"]\n\tclean = {program}\n\trequired = true\n"),
    )
    .unwrap();
    let include_value = include.to_string_lossy().replace('\\', "/");
    git(&t.root, ["config", "include.path", &include_value]);
    // The working `.gitattributes` is what Git reads first; it need not be committed.
    std::fs::write(t.root.join(".gitattributes"), "a.txt filter=Odd=na.me\n").unwrap();

    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(marker.exists(), "the included filter is not armed");
    std::fs::remove_file(&marker).unwrap();

    let repo = repository(&t.root);
    read_status(&repo).unwrap().unwrap();
    assert!(!marker.exists(), "the included filter ran");
}

struct SubmoduleTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// A superproject with a submodule whose *own* config names a clean filter and an fsmonitor
/// hook, with a touched file inside it.
fn submodule_trap() -> SubmoduleTrap {
    let dir = TempDir::new("wt-submodule-trap");
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    git(&inner, ["init", "-q"]);
    std::fs::write(inner.join(".gitattributes"), "x.txt filter=x\n").unwrap();
    std::fs::write(inner.join("x.txt"), "inner\n").unwrap();
    git(&inner, ["add", "."]);
    git(&inner, ["commit", "-q", "-m", "inner one"]);
    let root = dir.path().join("super");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let inner_url = inner.to_string_lossy().replace('\\', "/");
    git(
        &root,
        [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            inner_url.as_str(),
            "sub",
        ],
    );
    git(&root, ["commit", "-q", "-m", "super one"]);
    let (program, marker) = marker_program(&dir.path().join("trap"));
    let sub = root.join("sub");
    git(&sub, ["config", "filter.x.clean", &program]);
    age_file(&sub.join("x.txt"));
    SubmoduleTrap {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn the_submodule_trap_is_armed_plain_git_status_runs_the_submodules_filter() {
    let t = submodule_trap();
    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(
        t.marker.exists(),
        "plain git status did not run the submodule's filter, so the test below proves nothing"
    );
}

#[test]
fn the_status_never_runs_anything_in_a_submodule() {
    let t = submodule_trap();
    let repo = repository(&t.root);
    read_status(&repo).unwrap().unwrap();
    assert!(!t.marker.exists(), "the submodule's filter ran");
}

/// File and folder names that are also patterns or pathspec magic: the status's check of what
/// only a filter could tell and the listing of an untracked folder read them as names. `[a].txt`
/// as a pattern also matches `a.txt`; `:(glob)x/f` as magic means `x/f`, and `:(glob)y/` means
/// `y/`. Windows forbids `:` in a file name, so the magic names are tested on unix only.
#[test]
fn names_that_look_like_patterns_are_read_as_names() {
    let dir = TempDir::new("wt-pattern-names");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitattributes"), "* filter=x\n").unwrap();
    let mut filtered = vec!["[a].txt", "a.txt"];
    if cfg!(unix) {
        filtered.extend([":(glob)x/f", "x/f"]);
    }
    for path in &filtered {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "one\n").unwrap();
    }
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "filter.x.clean", &program]);
    // Same size, other content: only the filter could tell whether they changed.
    let changed: &[&str] = if cfg!(unix) {
        &["[a].txt", ":(glob)x/f"]
    } else {
        &["[a].txt"]
    };
    for path in changed {
        std::fs::write(root.join(path), "two\n").unwrap();
        age_file(&root.join(path));
    }
    let mut untracked = vec!["[b]", "b"];
    if cfg!(unix) {
        untracked.extend([":(glob)y", "y"]);
    }
    for folder in &untracked {
        std::fs::create_dir_all(root.join(folder)).unwrap();
        std::fs::write(root.join(folder).join("file"), "new\n").unwrap();
    }

    let repo = repository(&root);
    let status = read_status(&repo).unwrap().unwrap();
    let listed: Vec<String> = status
        .unstaged()
        .map(|e| String::from_utf8_lossy(e.path()).into_owned())
        .collect();
    assert!(listed.is_empty(), "listed as changed: {listed:?}");
    assert_eq!(status.filtered_unknown(), changed.len());
    for folder in untracked.iter().filter(|f| f.starts_with(['[', ':'])) {
        let listing = untracked_files(&repo, folder.as_bytes(), 100)
            .unwrap()
            .unwrap();
        let files: Vec<String> = listing
            .files()
            .map(|e| String::from_utf8_lossy(e.path).into_owned())
            .collect();
        assert_eq!(files, [format!("{folder}/file")], "the files of {folder}");
    }
    assert!(!marker.exists(), "a filter ran");
}
