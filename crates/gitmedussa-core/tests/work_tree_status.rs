//! The uncommitted state of real repositories: staged, unstaged and untracked entries, counts,
//! conflicts, submodules, the operation in progress, and the files a filter hides.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{
    read_status, untracked_files, work_tree_diff, Conflict, Git, ObjectId, ObjectReader, Operation,
    Repository, StatusChange, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn status(root: &Path) -> WorkTreeStatus {
    read_status(&repository(root))
        .unwrap()
        .expect("a work tree")
}

fn id(text: &str) -> ObjectId {
    ObjectId::from_hex(text).unwrap()
}

fn text(path: &[u8]) -> String {
    String::from_utf8_lossy(path).into_owned()
}

/// `(path, change)` of every entry of a list.
fn listed<'a>(
    entries: impl Iterator<Item = gitmedussa_core::StatusEntry<'a>>,
) -> Vec<(String, StatusChange)> {
    entries.map(|e| (text(e.path()), e.change())).collect()
}

/// A repository with one commit holding `keep.txt`, `edit.txt`, `gone.txt` and `staged-gone.txt`.
fn base(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    for name in ["keep.txt", "edit.txt", "gone.txt", "staged-gone.txt"] {
        std::fs::write(root.join(name), format!("{name}\n")).unwrap();
    }
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    root
}

#[test]
fn a_clean_repository_has_no_entries_and_knows_its_head() {
    let dir = TempDir::new("status-clean");
    let root = base(&dir);
    let s = status(&root);
    assert!(s.is_clean());
    assert_eq!(s.counts(), Default::default());
    assert_eq!(s.head(), Some(id(&git(&root, ["rev-parse", "HEAD"]))));
    assert_eq!(s.operation(), None);
    assert_eq!(s.filtered_unknown(), 0);
}

#[test]
fn staged_unstaged_and_untracked_entries_with_exact_counts() {
    let dir = TempDir::new("status-lists");
    let root = base(&dir);
    std::fs::write(root.join("new.txt"), "new\n").unwrap();
    git(&root, ["add", "new.txt"]);
    git(&root, ["rm", "-q", "staged-gone.txt"]);
    std::fs::write(root.join("edit.txt"), "edited and longer\n").unwrap();
    std::fs::remove_file(root.join("gone.txt")).unwrap();
    std::fs::write(root.join("loose.txt"), "loose\n").unwrap();
    std::fs::create_dir_all(root.join("folder").join("deep")).unwrap();
    std::fs::write(root.join("folder").join("a.txt"), "a\n").unwrap();
    std::fs::write(root.join("folder").join("deep").join("b.txt"), "b\n").unwrap();
    std::fs::write(root.join(".gitignore"), "*.log\nignored-dir/\n").unwrap();
    std::fs::write(root.join("noise.log"), "ignored\n").unwrap();
    std::fs::create_dir_all(root.join("ignored-dir")).unwrap();
    std::fs::write(root.join("ignored-dir").join("x"), "x\n").unwrap();

    let s = status(&root);
    assert_eq!(
        listed(s.staged()),
        [
            ("new.txt".to_string(), StatusChange::Added),
            ("staged-gone.txt".to_string(), StatusChange::Deleted),
        ]
    );
    assert_eq!(
        listed(s.unstaged()),
        [
            ("edit.txt".to_string(), StatusChange::Modified),
            ("gone.txt".to_string(), StatusChange::Deleted),
        ]
    );
    let untracked: Vec<(String, bool)> =
        s.untracked().map(|u| (text(u.path), u.is_folder)).collect();
    assert_eq!(
        untracked,
        [
            (".gitignore".to_string(), false),
            ("folder".to_string(), true),
            ("loose.txt".to_string(), false),
        ]
    );
    let counts = s.counts();
    assert_eq!(
        (
            counts.staged,
            counts.unstaged,
            counts.untracked,
            counts.conflicted
        ),
        (2, 2, 3, 0)
    );
    assert!(!s.is_clean());

    // The ids and modes are the ones Git has.
    let added = s.staged().next().unwrap();
    assert_eq!(added.old_blob(), None);
    assert_eq!(added.old_mode(), 0);
    assert_eq!(added.new_mode(), 0o100644);
    assert_eq!(
        added.new_blob(),
        Some(id(&git(&root, ["rev-parse", ":new.txt"])))
    );
    let edited = s.unstaged().next().unwrap();
    assert_eq!(
        edited.old_blob(),
        Some(id(&git(&root, ["rev-parse", ":edit.txt"])))
    );
    assert_eq!(edited.new_blob(), None, "the new side is the file on disk");
    assert_eq!((edited.old_mode(), edited.new_mode()), (0o100644, 0o100644));
    let gone = s.unstaged().nth(1).unwrap();
    assert_eq!(gone.new_mode(), 0);
}

#[test]
fn a_path_changed_in_the_index_and_again_on_disk_is_in_both_lists() {
    let dir = TempDir::new("status-both");
    let root = base(&dir);
    std::fs::write(root.join("edit.txt"), "staged version\n").unwrap();
    git(&root, ["add", "edit.txt"]);
    std::fs::write(root.join("edit.txt"), "disk version, longer\n").unwrap();
    let s = status(&root);
    assert_eq!(
        listed(s.staged()),
        [("edit.txt".to_string(), StatusChange::Modified)]
    );
    assert_eq!(
        listed(s.unstaged()),
        [("edit.txt".to_string(), StatusChange::Modified)]
    );
    let staged = s.staged().next().unwrap();
    let unstaged = s.unstaged().next().unwrap();
    assert_eq!(staged.new_blob(), unstaged.old_blob());
    assert_eq!(
        staged.old_blob(),
        Some(id(&git(&root, ["rev-parse", "HEAD:edit.txt"])))
    );
}

#[test]
fn a_staged_rename_has_its_old_path_and_similarity_and_a_mode_change_is_listed() {
    let dir = TempDir::new("status-rename");
    let root = base(&dir);
    git(&root, ["mv", "keep.txt", "moved.txt"]);
    git(&root, ["update-index", "--chmod=+x", "edit.txt"]);
    let s = status(&root);
    let entries: Vec<_> = s.staged().collect();
    assert_eq!(entries.len(), 2, "{:?}", listed(s.staged()));
    let renamed = entries
        .iter()
        .find(|e| e.change() == StatusChange::Renamed)
        .unwrap();
    assert_eq!(text(renamed.path()), "moved.txt");
    assert_eq!(renamed.old_path().map(text), Some("keep.txt".to_string()));
    assert_eq!(renamed.similarity(), Some(100));
    let chmod = entries
        .iter()
        .find(|e| e.change() == StatusChange::Modified)
        .unwrap();
    assert_eq!(text(chmod.path()), "edit.txt");
    assert_eq!((chmod.old_mode(), chmod.new_mode()), (0o100644, 0o100755));
    assert_eq!(chmod.old_blob(), chmod.new_blob());
}

#[test]
fn odd_paths_come_back_as_bytes() {
    let dir = TempDir::new("status-odd-paths");
    let root = base(&dir);
    let names = ["with space.txt", "caf\u{e9}.txt", "tab\there.txt"];
    for name in names {
        if cfg!(windows) && name.contains('\t') {
            continue;
        }
        std::fs::write(root.join(name), "x\n").unwrap();
    }
    let s = status(&root);
    let untracked: Vec<String> = s.untracked().map(|u| text(u.path)).collect();
    for name in names {
        if cfg!(windows) && name.contains('\t') {
            continue;
        }
        assert!(untracked.contains(&name.to_string()), "{untracked:?}");
    }
}

#[test]
fn before_the_first_commit_everything_is_staged_as_added_and_there_is_no_head() {
    let dir = TempDir::new("status-unborn");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&root, ["add", "a.txt"]);
    let s = status(&root);
    assert_eq!(s.head(), None);
    assert_eq!(
        listed(s.staged()),
        [("a.txt".to_string(), StatusChange::Added)]
    );
}

/// A merge of two branches that both changed `edit.txt`, stopped on the conflict.
fn conflicted(dir: &TempDir) -> PathBuf {
    let root = base(dir);
    git(&root, ["checkout", "-q", "-b", "other"]);
    std::fs::write(root.join("edit.txt"), "theirs\n").unwrap();
    git(&root, ["commit", "-q", "-am", "theirs"]);
    git(&root, ["checkout", "-q", "main"]);
    std::fs::write(root.join("edit.txt"), "ours\n").unwrap();
    git(&root, ["commit", "-q", "-am", "ours"]);
    let (ok, _) = git_lenient(&root, ["merge", "-q", "other"]);
    assert!(!ok, "the merge should stop on the conflict");
    root
}

#[test]
fn a_conflict_is_listed_as_unstaged_with_its_kind_and_the_merge_is_in_progress() {
    let dir = TempDir::new("status-conflict");
    let root = conflicted(&dir);
    let s = status(&root);
    assert_eq!(s.operation(), Some(Operation::Merge));
    assert_eq!(
        listed(s.unstaged()),
        [("edit.txt".to_string(), StatusChange::Conflicted)]
    );
    let entry = s.unstaged().next().unwrap();
    assert_eq!(entry.conflict(), Some(Conflict::BothModified));
    // The old side of a conflict is "ours" (stage 2).
    assert_eq!(
        entry.old_blob(),
        Some(id(&git(&root, ["rev-parse", ":2:edit.txt"])))
    );
    assert_eq!(s.counts().conflicted, 1);
    assert_eq!(s.counts().unstaged, 1);
    assert_eq!(s.staged().len(), 0);
}

#[test]
fn a_cherry_pick_that_stopped_is_in_progress() {
    let dir = TempDir::new("status-cherry-pick");
    let root = base(&dir);
    git(&root, ["checkout", "-q", "-b", "other"]);
    std::fs::write(root.join("edit.txt"), "theirs\n").unwrap();
    git(&root, ["commit", "-q", "-am", "theirs"]);
    git(&root, ["checkout", "-q", "main"]);
    std::fs::write(root.join("edit.txt"), "ours\n").unwrap();
    git(&root, ["commit", "-q", "-am", "ours"]);
    let (ok, _) = git_lenient(&root, ["cherry-pick", "other"]);
    assert!(!ok);
    assert_eq!(status(&root).operation(), Some(Operation::CherryPick));
}

#[test]
fn a_rebase_that_stopped_is_in_progress() {
    let dir = TempDir::new("status-rebase");
    let root = base(&dir);
    git(&root, ["checkout", "-q", "-b", "other"]);
    std::fs::write(root.join("edit.txt"), "theirs\n").unwrap();
    git(&root, ["commit", "-q", "-am", "theirs"]);
    git(&root, ["checkout", "-q", "main"]);
    std::fs::write(root.join("edit.txt"), "ours\n").unwrap();
    git(&root, ["commit", "-q", "-am", "ours"]);
    let (ok, _) = git_lenient(&root, ["rebase", "-q", "other"]);
    assert!(!ok);
    assert_eq!(status(&root).operation(), Some(Operation::Rebase));
}

#[test]
fn a_revert_that_stopped_is_in_progress() {
    let dir = TempDir::new("status-revert");
    let root = base(&dir);
    std::fs::write(root.join("edit.txt"), "two\n").unwrap();
    git(&root, ["commit", "-q", "-am", "two"]);
    std::fs::write(root.join("edit.txt"), "three\n").unwrap();
    git(&root, ["commit", "-q", "-am", "three"]);
    let (ok, _) = git_lenient(&root, ["revert", "--no-edit", "HEAD~1"]);
    assert!(!ok);
    assert_eq!(status(&root).operation(), Some(Operation::Revert));
}

#[test]
fn a_submodule_shows_only_a_change_of_its_commit() {
    let dir = TempDir::new("status-submodule");
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    git(&inner, ["init", "-q"]);
    std::fs::write(inner.join("x.txt"), "x\n").unwrap();
    git(&inner, ["add", "."]);
    git(&inner, ["commit", "-q", "-m", "inner"]);
    let root = dir.path().join("super");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let url = inner.to_string_lossy().replace('\\', "/");
    git(
        &root,
        [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            url.as_str(),
            "sub",
        ],
    );
    git(&root, ["commit", "-q", "-m", "add sub"]);
    let sub = root.join("sub");

    // Changes inside the submodule are not looked at.
    std::fs::write(sub.join("x.txt"), "dirty inside\n").unwrap();
    std::fs::write(sub.join("untracked.txt"), "u\n").unwrap();
    assert!(status(&root).is_clean());

    // A new commit inside it is a change of the superproject.
    git(&sub, ["commit", "-q", "-am", "inner two"]);
    let s = status(&root);
    assert_eq!(
        listed(s.unstaged()),
        [("sub".to_string(), StatusChange::Modified)]
    );
    let entry = s.unstaged().next().unwrap();
    assert!(entry.is_submodule());
    assert_eq!((entry.old_mode(), entry.new_mode()), (0o160000, 0o160000));

    git(&root, ["add", "sub"]);
    let s = status(&root);
    assert_eq!(
        listed(s.staged()),
        [("sub".to_string(), StatusChange::Modified)]
    );
    let entry = s.staged().next().unwrap();
    assert!(entry.is_submodule());
    assert_eq!(
        entry.new_blob(),
        Some(id(&git(&sub, ["rev-parse", "HEAD"])))
    );
}

#[test]
fn a_bare_repository_has_no_status() {
    let dir = TempDir::new("status-bare");
    let root = dir.path().join("bare.git");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--bare"]);
    assert!(read_status(&repository(&root)).unwrap().is_none());
}

#[test]
fn a_work_tree_elsewhere_than_the_opened_folder_is_not_read() {
    // The config of the opened folder's repository names a sibling folder as its work tree:
    // gitMedussa does not list (or later read) the files of a folder the user did not open.
    let dir = TempDir::new("status-worktree-elsewhere");
    let root = base(&dir);
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("secret.txt"), "not yours\n").unwrap();
    let value = elsewhere.to_string_lossy().replace('\\', "/");
    git(&root, ["config", "core.worktree", &value]);
    let repo = repository(&root);
    assert!(read_status(&repo).unwrap().is_none());
}

#[test]
fn a_work_tree_above_the_opened_folder_is_not_read() {
    // `home/proj`'s config names `home` as its work tree: opening `home/proj` must not list or
    // read `home/secret.txt`, which is above the folder the user opened.
    let dir = TempDir::new("status-worktree-above");
    let home = dir.path().join("home");
    let proj = home.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(home.join("secret.txt"), "not yours\n").unwrap();
    git(&proj, ["init", "-q"]);
    git(&proj, ["config", "core.worktree", "../.."]);
    let repo = repository(&proj);
    assert!(read_status(&repo).unwrap().is_none());
    assert!(untracked_files(&repo, b"proj", 10).unwrap().is_none());
    let mut reader = ObjectReader::new(&repo);
    assert!(matches!(
        work_tree_diff(
            &repo,
            &mut reader,
            &WorkTreeFileRequest::untracked(b"secret.txt")
        ),
        WorkTreeDiff::NoWorkTree
    ));
}

#[test]
fn a_submodule_opened_on_its_own_is_read() {
    let dir = TempDir::new("status-submodule-alone");
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    git(&inner, ["init", "-q"]);
    std::fs::write(inner.join("x.txt"), "x\n").unwrap();
    git(&inner, ["add", "."]);
    git(&inner, ["commit", "-q", "-m", "inner"]);
    let root = dir.path().join("super");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let url = inner.to_string_lossy().replace('\\', "/");
    git(
        &root,
        [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            url.as_str(),
            "sub",
        ],
    );
    let sub = root.join("sub");
    std::fs::write(sub.join("x.txt"), "changed\n").unwrap();
    assert_eq!(
        listed(status(&sub).unstaged()),
        [("x.txt".to_string(), StatusChange::Modified)]
    );
}

#[test]
fn a_separate_git_dir_is_read_from_its_work_tree() {
    let dir = TempDir::new("status-separate");
    let root = dir.path().join("work");
    let git_dir = dir.path().join("store.git");
    std::fs::create_dir_all(&root).unwrap();
    let git_dir_text = git_dir.to_string_lossy().replace('\\', "/");
    git(&root, ["init", "-q", "--separate-git-dir", &git_dir_text]);
    std::fs::write(root.join("new.txt"), "n\n").unwrap();
    assert_eq!(status(&root).untracked().len(), 1);
}

#[test]
fn a_gitfile_over_4_kib_is_not_read() {
    // Git reads a gitfile whole and trims the trailing blank space; gitMedussa reads at most
    // 4 KiB of it, so a padded one leaves the work tree unread (it fails closed).
    let dir = TempDir::new("status-gitfile-large");
    let root = dir.path().join("work");
    let git_dir = dir.path().join("store.git");
    std::fs::create_dir_all(&root).unwrap();
    let git_dir_text = git_dir.to_string_lossy().replace('\\', "/");
    git(&root, ["init", "-q", "--separate-git-dir", &git_dir_text]);
    let mut content = format!("gitdir: {git_dir_text}\n").into_bytes();
    content.resize(5000, b'\n');
    std::fs::write(root.join(".git"), &content).unwrap();
    let repo = repository(&root);
    assert!(repo.work_tree().is_some(), "Git opens it");
    assert!(read_status(&repo).unwrap().is_none());
}

#[test]
fn a_linked_worktree_reads_its_own_state() {
    let dir = TempDir::new("status-linked");
    let root = conflicted(&dir);
    let linked = dir.path().join("linked");
    let linked_text = linked.to_string_lossy().replace('\\', "/");
    git(
        &root,
        ["worktree", "add", "-q", "--detach", &linked_text, "HEAD~1"],
    );
    let s = status(&linked);
    // The merge belongs to the main checkout, not to this one.
    assert_eq!(s.operation(), None);
    assert!(s.is_clean());
}

struct FilterRepo {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// A repository where `big.bin` uses a filter driver whose clean command is the trap program, as
/// Git LFS does: the index holds a small "pointer" blob, the file on disk the real content.
fn lfs_like() -> FilterRepo {
    let dir = TempDir::new("status-lfs-like");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitattributes"), "*.bin filter=lfsish\n").unwrap();
    std::fs::write(root.join("big.bin"), "the real, much longer content\n").unwrap();
    // An old time, so the entry is not "racily clean" (Git would record its size as 0 then).
    age_file_to(&root.join("big.bin"), 900_000_000);
    // `git add` through a stand-in clean filter (a shell builtin, so it works on Windows too):
    // the index gets a small "pointer" blob and the stat data of the real file on disk, as after
    // a checkout through Git LFS.
    let stand_in = "filter.lfsish.clean=echo pointer-v1";
    git(&root, ["-c", stand_in, "add", "."]);
    git(&root, ["-c", stand_in, "commit", "-q", "-m", "big"]);
    assert_eq!(git(&root, ["cat-file", "-p", ":big.bin"]), "pointer-v1");
    assert!(
        git(&root, ["ls-files", "--debug", "big.bin"]).contains("size: 30"),
        "the index should record the real file's size"
    );
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "filter.lfsish.clean", &program]);
    git(&root, ["config", "filter.lfsish.smudge", &program]);
    git(&root, ["config", "filter.lfsish.required", "true"]);
    FilterRepo {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn a_filtered_file_whose_content_alone_could_tell_is_left_out_and_counted() {
    let t = lfs_like();
    age_file(&t.root.join("big.bin"));
    let s = status(&t.root);
    assert!(!t.marker.exists(), "the filter ran");
    assert!(
        s.unstaged().len() == 0,
        "listed although only the filter could tell: {:?}",
        listed(s.unstaged())
    );
    assert_eq!(s.filtered_unknown(), 1);
    assert!(s.is_clean());
    // The control: plain Git runs the filter for this very file.
    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(
        t.marker.exists(),
        "the filter is not armed, so this test proves nothing"
    );
}

#[test]
fn a_filtered_file_whose_recorded_size_is_zero_is_left_out_too() {
    // Git records a size of 0 for an entry it could not trust when it wrote the index ("racily
    // clean"): it then compares content whatever the size, so only the filter could tell.
    let t = lfs_like();
    git(
        &t.root,
        [
            "-c",
            "filter.lfsish.clean=",
            "-c",
            "filter.lfsish.required=false",
            "update-index",
            "--cacheinfo",
            &format!("100644,{},big.bin", git(&t.root, ["rev-parse", ":big.bin"])),
        ],
    );
    assert!(git(&t.root, ["ls-files", "--debug", "big.bin"]).contains("size: 0"));
    std::fs::write(t.root.join("big.bin"), "another length entirely\n").unwrap();
    let s = status(&t.root);
    assert!(!t.marker.exists(), "the filter ran");
    assert_eq!(s.unstaged().len(), 0);
    assert_eq!(s.filtered_unknown(), 1);
}

#[test]
fn an_empty_blob_with_content_on_disk_is_listed_as_modified() {
    // A recorded size of 0 makes Git compare content, but the index holds the empty blob and the
    // file is not empty: changed, whatever a filter would say for any real filter.
    let t = lfs_like();
    git(
        &t.root,
        [
            "update-index",
            "--cacheinfo",
            "100644,e69de29bb2d1d6434b8b29ae775ad8c2e48c5391,big.bin",
        ],
    );
    assert!(git(&t.root, ["ls-files", "--debug", "big.bin"]).contains("size: 0"));
    let s = status(&t.root);
    assert!(!t.marker.exists(), "the filter ran");
    assert_eq!(
        listed(s.unstaged()),
        [("big.bin".to_string(), StatusChange::Modified)]
    );
    assert_eq!(s.filtered_unknown(), 0);
    let repo = repository(&t.root);
    let entry = s.unstaged().next().unwrap();
    let mut reader = ObjectReader::new(&repo);
    assert!(matches!(
        work_tree_diff(&repo, &mut reader, &WorkTreeFileRequest::unstaged(&entry)),
        WorkTreeDiff::UsesFilter
    ));
}

#[test]
fn the_unknown_count_includes_racily_clean_files() {
    // Three filtered files touched (same size, new time) and one left alone: 3. Then the index
    // file gets a time older than the untouched file's: Git can no longer trust that file's
    // stat data ("racily clean") and compares its content too, so it is unknown as well: 4. A
    // file written in the same second as the index is in that state.
    let t = lfs_like();
    for name in ["a.bin", "b.bin", "c.bin"] {
        std::fs::write(t.root.join(name), "the real, much longer content\n").unwrap();
        age_file_to(&t.root.join(name), 900_000_000);
    }
    git(
        &t.root,
        [
            "-c",
            "filter.lfsish.clean=echo pointer-v1",
            "-c",
            "filter.lfsish.required=false",
            "add",
            ".",
        ],
    );
    for name in ["a.bin", "b.bin", "c.bin"] {
        age_file(&t.root.join(name));
    }
    let s = status(&t.root);
    assert_eq!(s.unstaged().len(), 0);
    assert_eq!(s.filtered_unknown(), 3);
    age_file_to(&t.root.join(".git").join("index"), 800_000_000);
    let s = status(&t.root);
    assert_eq!(s.unstaged().len(), 0);
    assert_eq!(s.filtered_unknown(), 4);
    assert!(!t.marker.exists(), "the filter ran");
}

#[test]
fn a_filtered_file_whose_size_changed_is_listed() {
    let t = lfs_like();
    std::fs::write(t.root.join("big.bin"), "different length now\n").unwrap();
    let s = status(&t.root);
    assert!(!t.marker.exists(), "the filter ran");
    assert_eq!(
        listed(s.unstaged()),
        [("big.bin".to_string(), StatusChange::Modified)]
    );
    assert_eq!(s.filtered_unknown(), 0);
}

#[test]
fn a_filtered_file_that_was_deleted_is_listed() {
    let t = lfs_like();
    std::fs::remove_file(t.root.join("big.bin")).unwrap();
    let s = status(&t.root);
    assert!(!t.marker.exists(), "the filter ran");
    assert_eq!(
        listed(s.unstaged()),
        [("big.bin".to_string(), StatusChange::Deleted)]
    );
}
