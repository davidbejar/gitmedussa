//! The changed files of a commit, against real `git` (and scripted fakes for failures): every
//! status, rename records with odd paths, modes, submodules, binary files, root and merge
//! commits, the hostile-repository traps, cancelling and failing runs.
mod load_support;
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gitmedussa_core::{
    changed_files, ChangeStatus, ChangedFile, ChangedFiles, ChangedFilesRun, Error, Git,
    LineCounts, ObjectId, Repository,
};
use support::*;

// ---- helpers -------------------------------------------------------------------------------

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
}

fn fixture(label: &str) -> Fixture {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    Fixture { _dir: dir, root }
}

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn lines(prefix: &str, n: usize) -> String {
    (0..n).map(|i| format!("{prefix} line {i}\n")).collect()
}

/// Stages everything and commits (also when nothing changed); returns the new commit.
fn commit_all(root: &Path, message: &str) -> ObjectId {
    add_all(root);
    commit_index(root, message)
}

/// `git add -A`, tried up to three times: on macOS, adding a thousand files now and then fails
/// with "unable to create temporary file: Invalid argument" in `git add` itself (seen about once
/// in six runs of the rename-limit test); adding again is harmless.
fn add_all(root: &Path) {
    for _ in 0..2 {
        let mut cmd = Command::new(system_git());
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                cmd.env_remove(k);
            }
        }
        let done = cmd
            .current_dir(root)
            .args(["-c", "core.autocrlf=false", "add", "-A"])
            .output()
            .unwrap();
        if done.status.success() {
            return;
        }
    }
    git(root, ["add", "-A"]);
}

fn commit_index(root: &Path, message: &str) -> ObjectId {
    git(root, ["commit", "-q", "--allow-empty", "-m", message]);
    rev(root, "HEAD")
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

/// The changed files of `commit` against its first parent, if it has one.
fn changes_of(root: &Path, revision: &str) -> ChangedFiles {
    let commit = rev(root, revision);
    let parent = std::process::Command::new(system_git())
        .current_dir(root)
        .args(["rev-parse", "--verify", "-q", &format!("{revision}^1")])
        .output()
        .unwrap();
    let parent = parent
        .status
        .success()
        .then(|| ObjectId::from_hex(String::from_utf8_lossy(&parent.stdout).trim()).unwrap());
    changed_files(&repository(root), commit, parent).expect("the run succeeds")
}

fn find<'a>(files: &'a ChangedFiles, path: &str) -> ChangedFile<'a> {
    files
        .iter()
        .find(|f| f.path() == path.as_bytes())
        .unwrap_or_else(|| panic!("{path} is not listed"))
}

fn paths(files: &ChangedFiles) -> Vec<String> {
    files
        .iter()
        .map(|f| String::from_utf8_lossy(f.path()).into_owned())
        .collect()
}

fn text(added: u32, removed: u32) -> LineCounts {
    LineCounts::Text { added, removed }
}

/// A blob written to the repository from outside the work tree; returns its id.
fn blob(root: &Path, content: &[u8]) -> ObjectId {
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let mut child = cmd
        .current_dir(root)
        .args(["hash-object", "-w", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(content).unwrap();
    let out = child.wait_with_output().unwrap();
    ObjectId::from_hex(String::from_utf8_lossy(&out.stdout).trim()).unwrap()
}

/// Puts an entry in the index without touching the work tree (symlinks, submodules and odd
/// names work the same on every system this way).
fn stage(root: &Path, mode: &str, id: ObjectId, path: &str) {
    git(
        root,
        [
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{id},{path}"),
        ],
    );
}

// ---- statuses ------------------------------------------------------------------------------

#[test]
fn added_modified_and_deleted_files_are_listed_with_line_counts_and_blob_ids() {
    let f = fixture("cf-amd");
    write(&f.root, "a.txt", "one\ntwo\nthree\n");
    write(&f.root, "b.txt", "x\ny\n");
    write(&f.root, "c.txt", "untouched\n");
    commit_all(&f.root, "one");
    write(&f.root, "a.txt", "one\nTWO\nthree\nfour\n");
    std::fs::remove_file(f.root.join("b.txt")).unwrap();
    write(&f.root, "dir/d.txt", &lines("d", 4));
    commit_all(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    assert_eq!(paths(&files), ["a.txt", "b.txt", "dir/d.txt"]);

    let a = find(&files, "a.txt");
    assert_eq!(a.status(), ChangeStatus::Modified);
    assert_eq!(a.line_counts(), text(2, 1));
    assert_eq!(a.old_blob(), Some(rev(&f.root, "HEAD~1:a.txt")));
    assert_eq!(a.new_blob(), Some(rev(&f.root, "HEAD:a.txt")));
    assert_eq!((a.old_mode(), a.new_mode()), (0o100644, 0o100644));
    assert_eq!(a.old_path(), None);
    assert_eq!(a.similarity(), None);

    let b = find(&files, "b.txt");
    assert_eq!(b.status(), ChangeStatus::Deleted);
    assert_eq!(b.line_counts(), text(0, 2));
    assert_eq!(b.old_blob(), Some(rev(&f.root, "HEAD~1:b.txt")));
    assert_eq!(b.new_blob(), None, "a deleted file has no new side");
    assert_eq!((b.old_mode(), b.new_mode()), (0o100644, 0));

    let d = find(&files, "dir/d.txt");
    assert_eq!(d.status(), ChangeStatus::Added);
    assert_eq!(d.line_counts(), text(4, 0));
    assert_eq!(d.old_blob(), None, "an added file has no old side");
    assert_eq!(d.new_blob(), Some(rev(&f.root, "HEAD:dir/d.txt")));
    assert_eq!((d.old_mode(), d.new_mode()), (0, 0o100644));

    let s = files.summary();
    assert_eq!(
        (s.added, s.modified, s.deleted, s.renamed, s.type_changed),
        (1, 1, 1, 0, 0)
    );
    assert_eq!((s.lines_added, s.lines_removed, s.binary), (6, 3, 0));
    assert_eq!(files.len(), 3);
}

#[test]
fn an_empty_commit_changes_nothing() {
    let f = fixture("cf-empty");
    write(&f.root, "a.txt", "one\n");
    commit_all(&f.root, "one");
    commit_index(&f.root, "empty");
    let files = changes_of(&f.root, "HEAD");
    assert!(files.is_empty());
    assert_eq!(files.len(), 0);
    assert_eq!(files.iter().count(), 0);
    assert_eq!(
        *files.summary(),
        gitmedussa_core::ChangeSummary {
            lines_final: true,
            ..Default::default()
        }
    );
}

#[test]
fn a_pure_rename_keeps_its_blob_and_has_no_line_changes() {
    let f = fixture("cf-rename");
    write(&f.root, "old/name.txt", &lines("r", 12));
    commit_all(&f.root, "one");
    git(&f.root, ["mv", "old/name.txt", "new name.txt"]);
    commit_all(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    let r = find(&files, "new name.txt");
    assert_eq!(r.status(), ChangeStatus::Renamed);
    assert_eq!(r.old_path(), Some(&b"old/name.txt"[..]));
    assert_eq!(r.similarity(), Some(100));
    assert_eq!(r.line_counts(), text(0, 0));
    assert_eq!(r.old_blob(), r.new_blob());
    assert_eq!(files.summary().renamed, 1);
    assert_eq!(files.summary().added + files.summary().deleted, 0);
}

#[test]
fn a_rename_with_edits_has_a_score_below_100_and_its_own_line_counts() {
    let f = fixture("cf-rename-edit");
    write(&f.root, "a.txt", &lines("r", 10));
    commit_all(&f.root, "one");
    git(&f.root, ["mv", "a.txt", "b.txt"]);
    let mut changed = lines("r", 10).replace("r line 4\n", "edited\nextra\n");
    changed.push_str("tail\n");
    write(&f.root, "b.txt", &changed);
    commit_all(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    let r = find(&files, "b.txt");
    assert_eq!(r.status(), ChangeStatus::Renamed);
    assert_eq!(r.old_path(), Some(&b"a.txt"[..]));
    let score = r.similarity().expect("a rename has a score");
    assert!((50..100).contains(&score), "score {score}");
    assert_eq!(r.line_counts(), text(3, 1));
    assert_ne!(r.old_blob(), r.new_blob());
    assert_eq!(files.summary().lines_added, 3);
    assert_eq!(files.summary().lines_removed, 1);
}

#[test]
fn a_rename_is_found_even_when_the_config_turns_rename_detection_off_or_to_copies() {
    for value in ["false", "copies"] {
        let f = fixture("cf-rename-config");
        write(&f.root, "a.txt", &lines("r", 12));
        write(&f.root, "keep.txt", &lines("k", 3));
        commit_all(&f.root, "one");
        git(&f.root, ["config", "diff.renames", value]);
        git(&f.root, ["mv", "a.txt", "b.txt"]);
        // A copy of an unchanged file: with copy detection on it would be a `C` record.
        write(&f.root, "copy.txt", &lines("k", 3));
        commit_all(&f.root, "two");
        let files = changes_of(&f.root, "HEAD");
        assert_eq!(
            find(&files, "b.txt").status(),
            ChangeStatus::Renamed,
            "{value}"
        );
        assert_eq!(
            find(&files, "copy.txt").status(),
            ChangeStatus::Added,
            "{value}"
        );
    }
}

#[test]
fn a_mode_only_change_is_modified_with_the_same_blob_on_both_sides() {
    let f = fixture("cf-mode");
    write(&f.root, "run.sh", "echo\n");
    commit_all(&f.root, "one");
    git(&f.root, ["update-index", "--chmod=+x", "run.sh"]);
    commit_index(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    let m = find(&files, "run.sh");
    assert_eq!(m.status(), ChangeStatus::Modified);
    assert_eq!((m.old_mode(), m.new_mode()), (0o100644, 0o100755));
    assert_eq!(m.old_blob(), m.new_blob());
    assert_eq!(m.line_counts(), text(0, 0));
    assert!(m.is_mode_only_change());
    assert!(!m.is_symlink() && !m.is_submodule());
}

#[test]
fn a_symlink_is_listed_with_its_mode_and_a_type_change_is_its_own_status() {
    let f = fixture("cf-symlink");
    write(&f.root, "a.txt", "text\n");
    commit_all(&f.root, "one");
    let target = blob(&f.root, b"a.txt");
    stage(&f.root, "120000", target, "link");
    commit_index(&f.root, "two");
    let files = changes_of(&f.root, "HEAD");
    let l = find(&files, "link");
    assert_eq!(l.status(), ChangeStatus::Added);
    assert_eq!(l.new_mode(), 0o120000);
    assert!(l.is_symlink());
    assert_eq!(l.new_blob(), Some(target));

    // The same path turns from a file into a symlink.
    stage(&f.root, "120000", target, "a.txt");
    commit_index(&f.root, "three");
    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    let t = find(&files, "a.txt");
    assert_eq!(t.status(), ChangeStatus::TypeChanged);
    assert_eq!((t.old_mode(), t.new_mode()), (0o100644, 0o120000));
    assert!(!t.is_mode_only_change());
    assert_eq!(files.summary().type_changed, 1);
    assert_eq!(files.summary().modified, 0);
}

#[test]
fn a_binary_file_has_no_line_counts() {
    let f = fixture("cf-binary");
    std::fs::write(f.root.join("img.bin"), b"\x89PNG\0\0\x01").unwrap();
    write(&f.root, "t.txt", "a\n");
    commit_all(&f.root, "one");
    std::fs::write(f.root.join("img.bin"), b"\x89PNG\0\0\x02\x03").unwrap();
    write(&f.root, "t.txt", "a\nb\n");
    commit_all(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    let b = find(&files, "img.bin");
    assert_eq!(b.status(), ChangeStatus::Modified);
    assert_eq!(b.line_counts(), LineCounts::Binary);
    let s = files.summary();
    assert_eq!(s.binary, 1);
    assert_eq!(
        (s.lines_added, s.lines_removed),
        (1, 0),
        "binary files add nothing"
    );
}

#[test]
fn a_submodule_entry_is_a_gitlink_with_commit_ids_and_no_line_counts() {
    let f = fixture("cf-submodule");
    let (one, two) = (
        ObjectId::from_hex(&"1".repeat(40)).unwrap(),
        ObjectId::from_hex(&"2".repeat(40)).unwrap(),
    );
    stage(&f.root, "160000", one, "libs/sub");
    commit_index(&f.root, "one");
    let files = changes_of(&f.root, "HEAD");
    let added = find(&files, "libs/sub");
    assert_eq!(added.status(), ChangeStatus::Added);
    assert!(added.is_submodule());
    assert_eq!(added.line_counts(), LineCounts::Submodule);

    stage(&f.root, "160000", two, "libs/sub");
    commit_index(&f.root, "two");
    let files = changes_of(&f.root, "HEAD");
    let m = find(&files, "libs/sub");
    assert_eq!(m.status(), ChangeStatus::Modified);
    assert_eq!((m.old_mode(), m.new_mode()), (0o160000, 0o160000));
    assert_eq!((m.old_blob(), m.new_blob()), (Some(one), Some(two)));
    assert!(m.is_submodule());
    assert_eq!(m.line_counts(), LineCounts::Submodule);
    assert_eq!(files.summary().modified, 1);
    assert_eq!(
        (files.summary().lines_added, files.summary().lines_removed),
        (0, 0)
    );
}

// ---- which commits ------------------------------------------------------------------------

#[test]
fn a_root_commit_is_compared_with_the_empty_tree() {
    let f = fixture("cf-root");
    write(&f.root, "a.txt", "1\n2\n");
    write(&f.root, "src/b.txt", "x\n");
    commit_all(&f.root, "root");
    let files = changes_of(&f.root, "HEAD");
    assert_eq!(paths(&files), ["a.txt", "src/b.txt"]);
    assert!(files.iter().all(|f| f.status() == ChangeStatus::Added));
    assert_eq!(files.summary().lines_added, 3);
}

#[test]
fn a_merge_is_compared_with_its_first_parent_only() {
    let f = fixture("cf-merge");
    write(&f.root, "f.txt", &lines("f", 6));
    commit_all(&f.root, "base");
    git(&f.root, ["checkout", "-q", "-b", "topic"]);
    write(
        &f.root,
        "f.txt",
        &lines("f", 6).replace("f line 2\n", "topic edit\n"),
    );
    write(&f.root, "t.txt", "topic file\n");
    commit_all(&f.root, "topic");
    git(&f.root, ["checkout", "-q", "main"]);
    write(&f.root, "m.txt", "main file\n");
    commit_all(&f.root, "main");
    git(&f.root, ["merge", "-q", "--no-ff", "-m", "merge", "topic"]);

    let files = changes_of(&f.root, "HEAD");
    // What the merge brought in from the second parent, and nothing of the first parent's own
    // work (m.txt). A combined diff would list neither file: the merge is clean.
    assert_eq!(paths(&files), ["f.txt", "t.txt"]);
    assert_eq!(find(&files, "t.txt").status(), ChangeStatus::Added);
    assert!(!paths(&files).contains(&"m.txt".to_string()));
    // Against the second parent the answer is different: it would list m.txt.
    let second = changed_files(
        &repository(&f.root),
        rev(&f.root, "HEAD"),
        Some(rev(&f.root, "HEAD^2")),
    )
    .unwrap();
    assert!(paths(&second).contains(&"m.txt".to_string()));
}

// ---- odd paths ----------------------------------------------------------------------------

#[test]
fn a_path_with_a_space_works_everywhere() {
    let f = fixture("cf-space");
    write(&f.root, "my dir/a file.txt", "x\n");
    commit_all(&f.root, "one");
    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    assert_eq!(files.get(0).unwrap().path(), b"my dir/a file.txt");
}

#[cfg(unix)]
#[test]
fn quotes_newlines_tabs_and_renames_with_such_paths_come_through_byte_for_byte() {
    let f = fixture("cf-odd");
    let old = "q\"uote\nnew\tline.txt";
    let new = "dir x/after \"it\"\n\there.txt";
    write(&f.root, old, &lines("o", 12));
    write(&f.root, "plain.txt", "p\n");
    commit_all(&f.root, "one");
    std::fs::create_dir_all(f.root.join("dir x")).unwrap();
    git(&f.root, ["mv", old, new]);
    write(&f.root, "tab\there\nnewline.txt", "t\n");
    commit_all(&f.root, "two");

    let files = changes_of(&f.root, "HEAD");
    let r = find(&files, new);
    assert_eq!(r.status(), ChangeStatus::Renamed);
    assert_eq!(r.old_path(), Some(old.as_bytes()));
    assert_eq!(r.line_counts(), text(0, 0));
    let added = find(&files, "tab\there\nnewline.txt");
    assert_eq!(added.status(), ChangeStatus::Added);
    assert_eq!(added.line_counts(), text(1, 0));
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_kept_as_bytes() {
    use std::os::unix::ffi::OsStrExt;
    let f = fixture("cf-nonutf8");
    let name: &[u8] = b"caf\xe9 \xff.txt";
    let id = blob(&f.root, b"one\ntwo\n");
    // Straight into the index with -z, so the file system (macOS refuses such names) is not asked.
    let mut input = b"100644 ".to_vec();
    input.extend_from_slice(id.to_hex().as_str().as_bytes());
    input.extend_from_slice(b"\t");
    input.extend_from_slice(name);
    input.push(0);
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let mut child = cmd
        .current_dir(&f.root)
        .args(["update-index", "--add", "-z", "--index-info"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    assert!(child.wait().unwrap().success());
    commit_index(&f.root, "odd");
    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1);
    assert_eq!(files.get(0).unwrap().path(), name);
    assert_eq!(std::ffi::OsStr::from_bytes(name).as_bytes(), name);
    assert_eq!(files.get(0).unwrap().line_counts(), text(2, 0));
}

// ---- size ---------------------------------------------------------------------------------

#[test]
fn a_commit_with_many_files_is_listed_completely() {
    let f = fixture("cf-large");
    write(&f.root, "seed.txt", "seed\n");
    commit_all(&f.root, "one");
    for i in 0..1200 {
        write(
            &f.root,
            &format!("d{}/file-{i}.txt", i % 50),
            &format!("line {i}\n"),
        );
    }
    commit_all(&f.root, "many");
    let files = changes_of(&f.root, "HEAD");
    assert_eq!(files.len(), 1200);
    assert_eq!(files.summary().added, 1200);
    assert_eq!(files.summary().lines_added, 1200);
    // Sorted as Git sorts: by path, bytes.
    let listed = paths(&files);
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(listed, sorted);
}

/// 20,000 files in one commit: time and retained memory (run with `--ignored --nocapture`).
#[test]
#[ignore = "measurement: 20,000 changed files"]
fn measure_twenty_thousand_changed_files() {
    let f = fixture("cf-measure");
    write(&f.root, "seed.txt", "seed\n");
    commit_all(&f.root, "one");
    for i in 0..20_000 {
        write(
            &f.root,
            &format!("src/module-{}/sub-{}/file-number-{i}.rs", i % 100, i % 7),
            &format!("fn f{i}() {{}}\n"),
        );
    }
    commit_all(&f.root, "many");
    let commit = rev(&f.root, "HEAD");
    let parent = rev(&f.root, "HEAD~1");
    let repo = repository(&f.root);
    let (mut first_best, mut done_best) = (std::time::Duration::MAX, std::time::Duration::MAX);
    let mut kept = None;
    for _ in 0..5 {
        let start = std::time::Instant::now();
        let first_at = std::cell::Cell::new(None);
        let files = ChangedFilesRun::start(&repo, commit, Some(parent))
            .unwrap()
            .collect_with(|list| {
                assert_eq!(list.len(), 20_000);
                first_at.set(Some(start.elapsed()));
            })
            .unwrap();
        done_best = done_best.min(start.elapsed());
        first_best = first_best.min(first_at.get().unwrap());
        kept = Some(files);
    }
    let files = kept.unwrap();
    assert_eq!(files.len(), 20_000);
    println!(
        "20000 files: list after {first_best:?}, complete after {done_best:?} (best of 5); \
         retained {} bytes ({} bytes per file)",
        files.retained_bytes(),
        files.retained_bytes() / files.len()
    );
}

// ---- hostile repository -------------------------------------------------------------------

#[test]
fn a_hostile_config_starts_nothing_and_changes_nothing_in_the_answer() {
    let f = fixture("cf-trap");
    write(&f.root, "a.txt", "old line\n");
    write(&f.root, "r.txt", &lines("r", 12));
    let one = ObjectId::from_hex(&"1".repeat(40)).unwrap();
    git(&f.root, ["add", "a.txt", "r.txt"]);
    stage(&f.root, "160000", one, "sub");
    commit_index(&f.root, "one");
    write(&f.root, "a.txt", "new line\n");
    git(&f.root, ["add", "a.txt"]);
    git(&f.root, ["mv", "r.txt", "moved.txt"]);
    stage(
        &f.root,
        "160000",
        ObjectId::from_hex(&"2".repeat(40)).unwrap(),
        "sub",
    );
    commit_all(&f.root, "two");

    let program = install_fake_git(&f._dir.path().join("trap"), "marker");
    let marker = f._dir.path().join("trap").join("marker");
    let program = program.to_string_lossy().replace('\\', "/");
    git(&f.root, ["config", "diff.external", &program]);
    write(&f.root, ".gitattributes", "*.txt diff=evil\n");
    git(&f.root, ["config", "diff.evil.textconv", &program]);
    git(&f.root, ["config", "diff.evil.command", &program]);
    git(&f.root, ["config", "diff.submodule", "diff"]);
    git(&f.root, ["config", "diff.ignoreSubmodules", "all"]);
    git(&f.root, ["config", "diff.relative", "true"]);

    // The trap is armed: plain `git diff-tree -p` starts the program.
    git(
        &f.root,
        [
            "diff-tree",
            "-p",
            "--ext-diff",
            "--textconv",
            "HEAD~1",
            "HEAD",
        ],
    );
    assert!(marker.exists(), "git did not run the configured program");
    std::fs::remove_file(&marker).unwrap();

    let files = changes_of(&f.root, "HEAD");
    assert!(!marker.exists(), "an external program ran");
    assert_eq!(paths(&files), ["a.txt", "moved.txt", "sub"]);
    assert_eq!(find(&files, "a.txt").line_counts(), text(1, 1));
    assert_eq!(find(&files, "moved.txt").status(), ChangeStatus::Renamed);
    assert_eq!(find(&files, "sub").line_counts(), LineCounts::Submodule);
}

// ---- scripted runs: failing, hanging, garbled ---------------------------------------------

struct Scripted {
    _dir: TempDir,
    bin: PathBuf,
    repo: Repository,
}

/// A repository whose `git` is the scripted fake: the `--raw` run prints `raw`, the `--numstat`
/// run prints `counts` (see `tests/support/fake_log_git.rs`).
fn scripted(mode: &str, raw: &[u8], counts: &[u8]) -> Scripted {
    let dir = TempDir::new("cf-fake");
    let repo_dir = make_repo(&dir.path().join("repo"), 1);
    let bin = dir.path().join("bin");
    let program = load_support::install_fake(&bin, mode, raw);
    std::fs::write(bin.join("numstat.bin"), counts).unwrap();
    let repo = Git::at(program).unwrap().open(&repo_dir).unwrap();
    Scripted {
        _dir: dir,
        bin,
        repo,
    }
}

fn oid(c: char) -> ObjectId {
    ObjectId::from_hex(&c.to_string().repeat(40)).unwrap()
}

fn fake_result(mode: &str, raw: &[u8], counts: &[u8]) -> Result<ChangedFiles, Error> {
    let s = scripted(mode, raw, counts);
    changed_files(&s.repo, oid('a'), Some(oid('b')))
}

/// Another run on a scripted repository that is already set up (`replay` mode): only the two
/// outputs change, which is much cheaper than a new repository.
fn replay(s: &Scripted, raw: &[u8], counts: &[u8]) -> Result<ChangedFiles, Error> {
    std::fs::write(s.bin.join("log.bin"), raw).unwrap();
    std::fs::write(s.bin.join("numstat.bin"), counts).unwrap();
    changed_files(&s.repo, oid('a'), Some(oid('b')))
}

fn raw(status: &str, path: &str) -> Vec<u8> {
    format!(
        ":100644 100644 {} {} {status}\0{path}\0",
        "a".repeat(40),
        "b".repeat(40)
    )
    .into_bytes()
}

fn diff_tree_lines(s: &Scripted) -> Vec<String> {
    let runs = std::fs::read_to_string(s.bin.join("runs.txt")).unwrap();
    runs.lines()
        .filter(|l| l.contains("diff-tree"))
        .map(|l| l[l.find("diff-tree").unwrap()..].to_string())
        .collect()
}

#[test]
fn the_exact_command_lines_are_two_diff_tree_runs_with_typed_ids() {
    let (a, b) = ("b".repeat(40), "a".repeat(40));
    let one = raw("M", "a.txt");
    let head = "diff-tree --no-ext-diff --no-textconv --submodule=short --no-relative \
                --ignore-submodules=none -z -r";
    let s = scripted("replay\n0", &one, b"1\t0\ta.txt\0");
    changed_files(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let mut lines = diff_tree_lines(&s);
    lines.sort();
    assert_eq!(
        lines,
        [
            format!("{head} --numstat -M50% -l1000 {a} {b} --"),
            format!("{head} --raw -M50% -l1000 {a} {b} --"),
        ]
    );

    let s = scripted("replay\n0", &one, b"1\t0\ta.txt\0");
    changed_files(&s.repo, oid('a'), None).unwrap();
    let mut lines = diff_tree_lines(&s);
    lines.sort();
    assert_eq!(
        lines,
        [
            format!("{head} --numstat -M50% -l1000 --root --no-commit-id {b} --"),
            format!("{head} --raw -M50% -l1000 --root --no-commit-id {b} --"),
        ]
    );
}

#[test]
fn a_failing_run_is_a_git_failure_with_the_exit_code() {
    match fake_result("replay\n3", b"", b"") {
        Err(Error::GitFailed {
            command, exit_code, ..
        }) => {
            assert_eq!(command, "git diff-tree");
            assert_eq!(exit_code, Some(3));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unknown_object_surfaces_gits_own_message() {
    let f = fixture("cf-missing");
    write(&f.root, "a.txt", "x\n");
    let commit = commit_all(&f.root, "one");
    let err = changed_files(&repository(&f.root), commit, Some(oid('c'))).unwrap_err();
    match err {
        Error::GitFailed {
            stderr, command, ..
        } => {
            assert_eq!(command, "git diff-tree");
            assert!(
                stderr.contains("fatal") || stderr.contains("error"),
                "{stderr}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn garbage_in_the_list_is_malformed_output_naming_the_command() {
    let shared = scripted("replay\n0", b"", b"");
    for garbage in [
        &b"hello\n"[..],
        b"hello\0",
        b":100644 100644 xx yy M\0a.txt\0",
        b":100644 100644 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb Q\0a.txt\0",
        // Counts where a record is expected: the list group has no counts in it.
        b"1\t0\ta.txt\0",
    ] {
        match replay(&shared, garbage, b"") {
            Err(Error::MalformedOutput { command, .. }) => assert_eq!(command, "git diff-tree"),
            other => panic!("{:?}: {other:?}", String::from_utf8_lossy(garbage)),
        }
    }
}

#[test]
fn a_truncated_or_inconsistent_list_or_count_group_is_malformed() {
    let shared = scripted("replay\n0", b"", b"");
    let list = raw("M", "a.txt");
    let counts = b"1\t0\ta.txt\0".to_vec();
    assert!(replay(&shared, &list, &counts).is_ok());
    // Cut anywhere short of the end of either group: never accepted.
    for cut in 1..list.len() {
        let r = replay(&shared, &list[..cut], &counts);
        assert!(
            matches!(r, Err(Error::MalformedOutput { .. })),
            "list cut at {cut}: {r:?}"
        );
    }
    for cut in 0..counts.len() {
        let r = replay(&shared, &list, &counts[..cut]);
        assert!(
            matches!(r, Err(Error::MalformedOutput { .. })),
            "counts cut at {cut}: {r:?}"
        );
    }
    // The counts name another path than the record; more counts than records; hostile numbers.
    for bad in [
        &b"1\t0\tb.txt\0"[..],
        b"1\t0\ta.txt\x001\t0\tb.txt\0",
        b"x\t0\ta.txt\0",
        b"1\t0\t\0a.txt\0a.txt\0",
        b"1\ta.txt\0",
    ] {
        let r = replay(&shared, &list, bad);
        assert!(
            matches!(r, Err(Error::MalformedOutput { .. })),
            "{:?}: {r:?}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn a_rename_record_must_name_both_paths_in_the_counts() {
    let shared = scripted("replay\n0", b"", b"");
    let mut list = raw("R090", "old.txt");
    list.extend_from_slice(b"new.txt\0");
    let good = b"2\t1\t\0old.txt\0new.txt\0";
    let files = replay(&shared, &list, good).unwrap();
    assert_eq!(files.get(0).unwrap().line_counts(), text(2, 1));
    for bad in [
        &b"2\t1\t\0old.txt\0other\0"[..],
        b"2\t1\t\0other\0new.txt\0",
    ] {
        assert!(matches!(
            replay(&shared, &list, bad),
            Err(Error::MalformedOutput { .. })
        ));
    }
}

/// True when the number in a heartbeat file stops changing: the process that beats it is gone.
/// It beats every 20 ms, so 150 ms of silence is enough; polls instead of fixed waits.
fn stops_beating(file: &Path) -> bool {
    let read = || std::fs::read_to_string(file).ok();
    for _ in 0..50 {
        let first = read();
        std::thread::sleep(std::time::Duration::from_millis(150));
        if first.is_some() && read() == first {
            return true;
        }
    }
    false
}

fn wait_beating(file: &Path) {
    for _ in 0..500 {
        if file.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{} never appeared", file.display());
}

#[test]
fn a_run_that_is_cancelled_from_another_thread_returns_the_cancelled_error() {
    let s = scripted("replay-hang", b"", b"");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let cancel = run.canceller();
    let heartbeat = s.bin.join("heartbeat");
    let waiter = std::thread::spawn(move || {
        wait_beating(&heartbeat);
        cancel.cancel();
        heartbeat
    });
    let result = within(30, "the cancelled run", move || run.collect());
    match result {
        Err(Error::Cancelled { command }) => assert_eq!(command, "git diff-tree"),
        other => panic!("{other:?}"),
    }
    assert!(
        stops_beating(&waiter.join().unwrap()),
        "git was left running"
    );
}

#[test]
fn a_run_cancelled_before_it_is_read_is_cancelled_too() {
    let s = scripted("replay-hang", b"", b"");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    run.canceller().cancel();
    let result = within(30, "the cancelled run", move || run.collect());
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
}

#[test]
fn a_cancel_after_the_run_ended_changes_nothing() {
    let f = fixture("cf-late-cancel");
    write(&f.root, "a.txt", "x\n");
    let commit = commit_all(&f.root, "one");
    let run = ChangedFilesRun::start(&repository(&f.root), commit, None).unwrap();
    let cancel = run.canceller();
    let files = run.collect().unwrap();
    cancel.cancel();
    assert_eq!(files.len(), 1);
}

// ---- the two phases -----------------------------------------------------------------------

/// Runs `collect_with` on a thread; the list of phase one comes back on the channel.
fn collect_in_background(
    run: ChangedFilesRun,
) -> (
    std::sync::mpsc::Receiver<ChangedFiles>,
    std::thread::JoinHandle<Result<ChangedFiles, Error>>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        run.collect_with(move |list| {
            let _ = tx.send(list);
        })
    });
    (rx, handle)
}

fn two_file_list() -> Vec<u8> {
    let mut list = raw("M", "a.txt");
    list.extend(raw("M", "dir/b.txt"));
    list
}

#[test]
fn the_list_is_delivered_before_the_counts_are_read_and_a_cancel_then_stops_the_counts() {
    // The `--numstat` run of this script never prints anything: only a list delivered before the
    // counts can reach the channel.
    let s = scripted("counts-hang", &two_file_list(), b"");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let cancel = run.canceller();
    let (rx, handle) = collect_in_background(run);
    let list = rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the list arrives while the counts are still being computed");

    assert_eq!(list.len(), 2);
    assert_eq!(paths(&list), ["a.txt", "dir/b.txt"]);
    assert!(!list.counts_known());
    assert!(!list.summary().lines_final);
    assert_eq!(list.summary().modified, 2, "the status counts are known");
    assert_eq!(list.get(0).unwrap().line_counts(), LineCounts::Pending);
    assert_eq!(list.get(0).unwrap().old_blob(), Some(oid('a')));

    wait_beating(&s.bin.join("heartbeat")); // the count run is up and hanging
    cancel.cancel();
    match handle.join().unwrap() {
        Err(Error::Cancelled { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(
        stops_beating(&s.bin.join("heartbeat")),
        "git was left running"
    );
}

#[test]
fn a_failure_of_the_count_run_after_the_list_is_an_error_and_the_list_was_delivered() {
    let s = scripted("counts-fail\n3", &two_file_list(), b"");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let (rx, handle) = collect_in_background(run);
    let result = handle.join().unwrap();
    match result {
        Err(Error::GitFailed {
            stderr, exit_code, ..
        }) => {
            assert_eq!(exit_code, Some(3));
            assert!(stderr.contains("counts boom"), "{stderr}");
        }
        other => panic!("{other:?}"),
    }
    let list = rx.try_recv().expect("phase one was delivered");
    assert_eq!(list.len(), 2);
    assert!(!list.counts_known());
}

#[test]
fn malformed_counts_after_the_list_are_an_error_too() {
    let s = scripted("replay\n0", &two_file_list(), b"1\t0\tnope.txt\0");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let (rx, handle) = collect_in_background(run);
    assert!(matches!(
        handle.join().unwrap(),
        Err(Error::MalformedOutput { .. })
    ));
    assert!(rx.try_recv().is_ok());
}

#[test]
fn a_failing_list_run_delivers_no_list() {
    let s = scripted("replay\n3", &two_file_list(), b"");
    let run = ChangedFilesRun::start(&s.repo, oid('a'), Some(oid('b'))).unwrap();
    let (rx, handle) = collect_in_background(run);
    assert!(matches!(
        handle.join().unwrap(),
        Err(Error::GitFailed { .. })
    ));
    assert!(rx.try_recv().is_err());
}

#[test]
fn the_counts_complete_the_very_same_list_without_copying_it() {
    let f = fixture("cf-phases");
    write(&f.root, "a.txt", &lines("a", 5));
    write(&f.root, "b.txt", "b\n");
    std::fs::write(f.root.join("img.bin"), b"\0\x01").unwrap();
    write(&f.root, "r.txt", &lines("r", 12));
    let one = ObjectId::from_hex(&"1".repeat(40)).unwrap();
    git(&f.root, ["add", "-A"]);
    stage(&f.root, "160000", one, "sub");
    commit_index(&f.root, "one");
    write(
        &f.root,
        "a.txt",
        &lines("a", 5).replace("a line 1\n", "x\ny\n"),
    );
    std::fs::remove_file(f.root.join("b.txt")).unwrap();
    std::fs::write(f.root.join("img.bin"), b"\0\x02").unwrap();
    git(&f.root, ["mv", "r.txt", "r2.txt"]);
    write(&f.root, "new.txt", "n\n");
    stage(
        &f.root,
        "160000",
        ObjectId::from_hex(&"2".repeat(40)).unwrap(),
        "sub",
    );
    git(&f.root, ["add", "-A"]);
    stage(
        &f.root,
        "160000",
        ObjectId::from_hex(&"2".repeat(40)).unwrap(),
        "sub",
    );
    let commit = commit_index(&f.root, "two");

    let repo = repository(&f.root);
    let parent = rev(&f.root, "HEAD~1");
    let all_at_once = changed_files(&repo, commit, Some(parent)).unwrap();

    let run = ChangedFilesRun::start(&repo, commit, Some(parent)).unwrap();
    let (rx, handle) = collect_in_background(run);
    let done = handle.join().unwrap().unwrap();
    let first = rx.try_recv().expect("phase one");

    assert!(!first.counts_known() && done.counts_known() && all_at_once.counts_known());
    assert!(done.shares_list_with(&first), "one list, not a copy");
    assert!(!done.shares_list_with(&all_at_once));
    assert_eq!(paths(&first), paths(&done));
    // Phase one knows statuses, ids, modes, paths and the status counts; not the line counts.
    let (s1, s2) = (first.summary(), done.summary());
    assert_eq!(
        (
            s1.added,
            s1.modified,
            s1.deleted,
            s1.renamed,
            s1.type_changed
        ),
        (
            s2.added,
            s2.modified,
            s2.deleted,
            s2.renamed,
            s2.type_changed
        )
    );
    assert!(!s1.lines_final && s2.lines_final);
    assert_eq!((s1.lines_added, s1.lines_removed, s1.binary), (0, 0, 0));
    for (a, b) in first.iter().zip(done.iter()) {
        assert_eq!(a.status(), b.status());
        assert_eq!(a.old_blob(), b.old_blob());
        assert_eq!(a.new_blob(), b.new_blob());
        assert_eq!((a.old_mode(), a.new_mode()), (b.old_mode(), b.new_mode()));
        if a.is_submodule() {
            // Known from the modes alone.
            assert_eq!(a.line_counts(), LineCounts::Submodule);
        } else {
            assert_eq!(a.line_counts(), LineCounts::Pending);
        }
    }
    // The two-phase result equals the one-shot result.
    assert_eq!(done.summary(), all_at_once.summary());
    for (a, b) in done.iter().zip(all_at_once.iter()) {
        assert_eq!(a.path(), b.path());
        assert_eq!(a.old_path(), b.old_path());
        assert_eq!(a.line_counts(), b.line_counts());
    }
    assert_eq!(find(&done, "a.txt").line_counts(), text(2, 1));
    assert_eq!(find(&done, "img.bin").line_counts(), LineCounts::Binary);
    assert_eq!(done.summary().binary, 1);
    assert!(all_at_once.get(0).is_some());
}

#[test]
fn an_empty_commit_still_delivers_its_list_once_with_the_counts_known() {
    let f = fixture("cf-empty-phases");
    write(&f.root, "a.txt", "x\n");
    commit_all(&f.root, "one");
    let commit = commit_index(&f.root, "empty");
    let run =
        ChangedFilesRun::start(&repository(&f.root), commit, Some(rev(&f.root, "HEAD~1"))).unwrap();
    let (rx, handle) = collect_in_background(run);
    let done = handle.join().unwrap().unwrap();
    let first = rx.try_recv().expect("the callback ran");
    assert!(rx.try_recv().is_err(), "once");
    assert!(first.is_empty() && first.counts_known() && first.summary().lines_final);
    assert!(done.is_empty() && done.counts_known());
}

#[test]
fn the_one_shot_call_gives_the_final_value() {
    let f = fixture("cf-oneshot");
    write(&f.root, "a.txt", "x\n");
    commit_all(&f.root, "one");
    let files = changes_of(&f.root, "HEAD");
    assert!(files.counts_known() && files.summary().lines_final);
}
