//! Listing one folder of a commit's tree through the real object reader and real `git`. Trees
//! with names a disk refuses (a line feed, bytes that are not UTF-8) are made with `git mktree`,
//! so every test runs the same on every system.
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gitmedussa_core::tree_listing::{
    FolderListing, TreeEntryKind, TreeListingError, list_folder, list_folder_at,
};
use gitmedussa_core::{Error, Git, ObjectId, ObjectKind, ObjectReader, list_stashes};
use support::*;

const BLOB: TreeEntryKind = TreeEntryKind::File;
const FOLDER: TreeEntryKind = TreeEntryKind::Folder;

fn repo(label: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new(label);
    let root = make_repo(&dir.path().join("repo"), 1);
    (dir, root)
}

fn reader(root: &Path) -> ObjectReader {
    let repo = Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap();
    ObjectReader::new(&repo)
}

fn id(root: &Path, spec: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", spec])).unwrap()
}

/// An id no repository here has an object for.
fn nowhere(byte: u8) -> ObjectId {
    ObjectId::from_bytes([byte; 20])
}

/// Writes a tree with these entries (`mode`, name, id) as they are, whether or not the objects
/// they name exist.
fn mktree(root: &Path, entries: &[(&str, &[u8], ObjectId)]) -> ObjectId {
    let mut command = Command::new(system_git());
    for (name, _) in std::env::vars_os() {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(name);
        }
    }
    let mut child = command
        .current_dir(root)
        .args(["mktree", "-z", "--missing"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = Vec::new();
    for (mode, name, id) in entries {
        let kind = match *mode {
            "040000" => "tree",
            "160000" => "commit",
            _ => "blob",
        };
        input.extend_from_slice(format!("{mode} {kind} {id}\t").as_bytes());
        input.extend_from_slice(name);
        input.push(0);
    }
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "git mktree failed");
    ObjectId::from_hex(String::from_utf8(out.stdout).unwrap().trim()).unwrap()
}

fn commit_tree(root: &Path, tree: ObjectId) -> ObjectId {
    let tree = tree.to_string();
    ObjectId::from_hex(&git(root, ["commit-tree", "-m", "made by hand", &tree])).unwrap()
}

fn rows(listing: &FolderListing) -> Vec<(&[u8], TreeEntryKind)> {
    listing.iter().map(|e| (e.name, e.kind)).collect()
}

/// A commit with files in the root, in `src`, in `src/deep` and in `src-x`.
fn nested(label: &str) -> (TempDir, PathBuf) {
    let (dir, root) = repo(label);
    for file in ["z.txt", "src/main.rs", "src/deep/er/x.txt", "src-x/a b.txt"] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, file).unwrap();
    }
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "files"]);
    (dir, root)
}

#[test]
fn the_root_of_a_commit_lists_its_direct_entries_only() {
    let (_dir, root) = nested("tree-root");
    let mut reader = reader(&root);
    let listing = list_folder_at(&mut reader, id(&root, "HEAD"), b"").unwrap();
    let expected: [(&[u8], _); 3] = [(b"z.txt", BLOB), (b"src", FOLDER), (b"src-x", FOLDER)];
    assert_eq!(rows(&listing), expected);
    assert_eq!(listing.get(0).unwrap().id, id(&root, "HEAD:z.txt"));
    assert_eq!(listing.get(1).unwrap().id, id(&root, "HEAD:src"));
}

#[test]
fn a_folder_is_listed_by_its_path_and_by_its_id_alike() {
    let (_dir, root) = nested("tree-path");
    let mut reader = reader(&root);
    let commit = id(&root, "HEAD");
    let by_path = list_folder_at(&mut reader, commit, b"src").unwrap();
    let expected: [(&[u8], _); 2] = [(b"main.rs", BLOB), (b"deep", FOLDER)];
    assert_eq!(rows(&by_path), expected);
    assert_eq!(
        list_folder(&mut reader, id(&root, "HEAD:src")).unwrap(),
        by_path
    );
    // A tree is a root too, and a path can be several folders long.
    let deep = list_folder_at(&mut reader, id(&root, "HEAD^{tree}"), b"src/deep/er").unwrap();
    assert_eq!(rows(&deep), [(b"x.txt".as_slice(), BLOB)]);
    assert_eq!(
        list_folder_at(&mut reader, id(&root, "HEAD:src"), b"deep/er").unwrap(),
        deep
    );
}

#[test]
fn a_path_that_is_no_folder_is_a_typed_error_and_the_reader_goes_on() {
    let (_dir, root) = repo("tree-no-folder");
    let blob = nowhere(1);
    let tree = mktree(
        &root,
        &[
            ("100644", b"file", blob),
            ("100755", b"run", blob),
            ("120000", b"link", blob),
            ("160000", b"module", blob),
        ],
    );
    let commit = commit_tree(&root, tree);
    let mut reader = reader(&root);
    for (name, kind) in [
        ("file", TreeEntryKind::File),
        ("run", TreeEntryKind::Executable),
        ("link", TreeEntryKind::Symlink),
        ("module", TreeEntryKind::Submodule),
    ] {
        for path in [name.to_string(), format!("{name}/below")] {
            assert_eq!(
                list_folder_at(&mut reader, commit, path.as_bytes()),
                Err(TreeListingError::NotAFolder(kind)),
                "{path}"
            );
        }
    }
    let absent: [&[u8]; 9] = [
        b"nothing",
        b"nothing/below",
        b"/",
        b"/file",
        b"FILE",
        b"fil",
        b".",
        b"..",
        b"fi\0le",
    ];
    for path in absent {
        assert_eq!(
            list_folder_at(&mut reader, commit, path),
            Err(TreeListingError::NotFound),
            "{path:?}"
        );
    }
    assert_eq!(list_folder(&mut reader, tree).unwrap().len(), 4);
}

#[test]
fn a_slash_too_many_in_a_path_finds_nothing() {
    let (_dir, root) = nested("tree-slashes");
    let mut reader = reader(&root);
    let commit = id(&root, "HEAD");
    for path in ["src/", "/src", "src//deep", "src/../src"] {
        assert_eq!(
            list_folder_at(&mut reader, commit, path.as_bytes()),
            Err(TreeListingError::NotFound),
            "{path}"
        );
    }
}

#[test]
fn odd_names_are_listed_and_opened_like_any_other() {
    let (_dir, root) = repo("tree-odd-names");
    let inside = mktree(&root, &[("100644", b"inside", nowhere(1))]);
    let odd: [&[u8]; 7] = [
        b"--batch-all-objects",
        b"-rf",
        b"HEAD",
        b"line\nfeed",
        b"two words",
        b"\xc3\xb1",
        b"\xff\xfe",
    ];
    let tree = mktree(&root, &odd.map(|name| ("040000", name, inside)));
    let commit = commit_tree(&root, tree);
    let mut reader = reader(&root);
    let listing = list_folder_at(&mut reader, commit, b"").unwrap();
    assert_eq!(rows(&listing), odd.map(|name| (name, FOLDER)));
    for name in odd {
        let listing = list_folder_at(&mut reader, commit, name).unwrap();
        assert_eq!(rows(&listing), [(b"inside".as_slice(), BLOB)], "{name:?}");
    }
}

#[test]
fn the_kinds_and_ids_are_those_git_ls_tree_gives() {
    let (_dir, root) = repo("tree-oracle");
    let tree = mktree(
        &root,
        &[
            ("100644", b"plain", nowhere(0)),
            ("100755", b"run.sh", nowhere(b' ')),
            ("120000", b"link", nowhere(b'\n')),
            ("160000", b"module", nowhere(4)),
            ("040000", b"folder", nowhere(5)),
        ],
    );
    let listing = list_folder(&mut reader(&root), tree).unwrap();
    let mut got: Vec<String> = listing
        .iter()
        .map(|e| {
            let mode = match e.kind {
                TreeEntryKind::File => "100644 blob",
                TreeEntryKind::Executable => "100755 blob",
                TreeEntryKind::Symlink => "120000 blob",
                TreeEntryKind::Submodule => "160000 commit",
                TreeEntryKind::Folder => "040000 tree",
            };
            format!("{mode} {}\t{}", e.id, String::from_utf8_lossy(e.name))
        })
        .collect();
    got.sort();
    let mut expected: Vec<String> = git(&root, ["ls-tree", &tree.to_string()])
        .lines()
        .map(str::to_string)
        .collect();
    expected.sort();
    assert_eq!(got, expected);
}

#[test]
fn nothing_below_or_beside_a_folder_is_read() {
    // The folders inside do not exist in the repository: reading any of them would fail.
    let (_dir, root) = repo("tree-lazy");
    let wanted = mktree(
        &root,
        &[
            ("040000", b"gone-too", nowhere(2)),
            ("100644", b"x", nowhere(3)),
        ],
    );
    let tree = mktree(
        &root,
        &[("040000", b"gone", nowhere(1)), ("040000", b"here", wanted)],
    );
    let commit = commit_tree(&root, tree);
    let mut reader = reader(&root);
    assert_eq!(list_folder_at(&mut reader, commit, b"").unwrap().len(), 2);
    assert_eq!(
        list_folder_at(&mut reader, commit, b"here").unwrap().len(),
        2
    );
    assert_eq!(
        list_folder_at(&mut reader, commit, b"gone"),
        Err(TreeListingError::Missing(nowhere(1)))
    );
}

#[test]
fn a_commit_without_files_is_an_empty_folder() {
    let (_dir, root) = repo("tree-empty");
    let listing = list_folder_at(&mut reader(&root), id(&root, "HEAD"), b"").unwrap();
    assert!(listing.is_empty());
}

#[test]
fn an_object_of_another_kind_or_none_is_a_typed_error() {
    let (_dir, root) = nested("tree-kinds");
    git(&root, ["tag", "-a", "-m", "one", "v1"]);
    let mut reader = reader(&root);
    for (spec, kind) in [("HEAD:z.txt", ObjectKind::Blob), ("v1", ObjectKind::Tag)] {
        let id = id(&root, spec);
        let expected = Err(TreeListingError::WrongKind { id, kind });
        assert_eq!(list_folder_at(&mut reader, id, b""), expected, "{spec}");
        assert_eq!(list_folder(&mut reader, id), expected, "{spec}");
    }
    let commit = id(&root, "HEAD");
    assert_eq!(
        list_folder(&mut reader, commit),
        Err(TreeListingError::WrongKind {
            id: commit,
            kind: ObjectKind::Commit
        })
    );
    let missing = Err(TreeListingError::Missing(nowhere(9)));
    assert_eq!(list_folder(&mut reader, nowhere(9)), missing);
    assert_eq!(list_folder_at(&mut reader, nowhere(9), b"src"), missing);
}

#[test]
fn a_stash_lists_its_work_tree_and_its_untracked_files() {
    let (_dir, root) = nested("tree-stash");
    std::fs::write(root.join("src/main.rs"), "changed").unwrap();
    std::fs::write(root.join("src/new.rs"), "untracked").unwrap();
    git(&root, ["stash", "push", "-q", "--include-untracked"]);
    let opened = Git::start(None).unwrap().open(&root).unwrap();
    let stash = list_stashes(&opened).unwrap().remove(0);
    let mut reader = ObjectReader::new(&opened);
    let tracked = list_folder_at(&mut reader, stash.id, b"src").unwrap();
    let expected: [(&[u8], _); 2] = [(b"main.rs", BLOB), (b"deep", FOLDER)];
    assert_eq!(rows(&tracked), expected);
    assert_ne!(tracked.get(0).unwrap().id, id(&root, "HEAD:src/main.rs"));
    // Git keeps the untracked files in a commit of their own.
    let untracked = stash.untracked_commit.unwrap();
    let untracked = list_folder_at(&mut reader, untracked, b"src").unwrap();
    assert_eq!(rows(&untracked), [(b"new.rs".as_slice(), BLOB)]);
}

#[test]
fn a_cancel_refuses_the_listing_through_the_readers_ticket() {
    let (_dir, root) = nested("tree-cancel");
    let commit = id(&root, "HEAD");
    let mut reader = reader(&root);
    let cancel = reader.canceller();
    reader.set_ticket(cancel.ticket());
    assert!(list_folder_at(&mut reader, commit, b"src").is_ok());
    cancel.cancel();
    assert!(matches!(
        list_folder_at(&mut reader, commit, b"src"),
        Err(TreeListingError::Git(Error::Cancelled { .. }))
    ));
    reader.set_ticket(cancel.ticket());
    assert!(list_folder_at(&mut reader, commit, b"src").is_ok());
}

#[test]
fn a_folder_of_fifty_thousand_files_is_listed_whole() {
    let (_dir, root) = repo("tree-wide");
    let names: Vec<String> = (0..50_000).map(|n| format!("file-{n:06}.txt")).collect();
    let entries: Vec<_> = names
        .iter()
        .map(|name| ("100644", name.as_bytes(), nowhere(1)))
        .collect();
    let wide = mktree(&root, &entries);
    let commit = commit_tree(&root, mktree(&root, &[("040000", b"wide", wide)]));
    let listing = list_folder_at(&mut reader(&root), commit, b"wide").unwrap();
    assert!(
        listing
            .iter()
            .map(|e| e.name)
            .eq(names.iter().map(String::as_bytes))
    );
}

#[test]
fn a_commit_with_a_message_of_two_megabytes_is_listed() {
    let (_dir, root) = nested("tree-long-message");
    let message = root.join("message");
    std::fs::write(&message, "a line of text\n".repeat(140_000)).unwrap();
    git(
        &root,
        [
            "commit".as_ref(),
            "-q".as_ref(),
            "--allow-empty".as_ref(),
            "-F".as_ref(),
            message.as_os_str(),
        ],
    );
    let listing = list_folder_at(&mut reader(&root), id(&root, "HEAD"), b"src").unwrap();
    assert_eq!(listing.len(), 2);
}

#[test]
fn errors_say_what_happened_in_plain_words() {
    let id = nowhere(0xab);
    for (error, text) in [
        (
            TreeListingError::Missing(id),
            "The repository has no object abababa.",
        ),
        (
            TreeListingError::WrongKind {
                id,
                kind: ObjectKind::Blob,
            },
            "Object abababa is a blob, not a folder.",
        ),
        (
            TreeListingError::NotFound,
            "The commit has no folder with this path.",
        ),
        (
            TreeListingError::NotAFolder(TreeEntryKind::Submodule),
            "This path is a submodule, not a folder.",
        ),
        (
            TreeListingError::TooLarge { id, size: 70 << 20 },
            "Object abababa is too large to list (73400320 bytes).",
        ),
        (
            TreeListingError::Malformed {
                id,
                detail: "an entry has no name",
            },
            "gitMedussa could not read the folder abababa: an entry has no name.",
        ),
        (
            TreeListingError::Git(Error::GitNotFound),
            "Git was not found on this computer. Install Git and open gitMedussa again.",
        ),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
