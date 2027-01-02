//! Listing one folder of a commit's tree through the real object reader and real `git`. Trees
//! with names a disk refuses (a line feed, bytes that are not UTF-8) are made with `git mktree`,
//! so every test runs the same on every system.
mod load_support;
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gitmedussa_core::tree_listing::{
    FolderListing, MAX_TREE_READ, TreeEntryKind, TreeListingError, list_folder, list_folder_at,
};
use gitmedussa_core::{Error, Git, ObjectId, ObjectKind, ObjectReader, list_stashes};
use load_support::install_fake;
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

/// Writes a tree of exactly these bytes (`<mode> <name>\0<20 bytes>` per entry), also one that
/// `git mktree` would not write.
fn raw_tree(root: &Path, entries: &[(&str, &[u8], ObjectId)]) -> ObjectId {
    let mut data = Vec::new();
    for (mode, name, id) in entries {
        data.extend_from_slice(mode.as_bytes());
        data.push(b' ');
        data.extend_from_slice(name);
        data.push(0);
        data.extend_from_slice(id.as_bytes());
    }
    let file = root.join("raw-tree");
    std::fs::write(&file, data).unwrap();
    let id = git(
        root,
        ["hash-object", "-t", "tree", "-w", "--literally", "raw-tree"],
    );
    std::fs::remove_file(file).unwrap();
    ObjectId::from_hex(&id).unwrap()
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
    // A folder asked for by its id is refused alike, and is never taken for a missing one.
    assert!(matches!(
        list_folder(&mut reader, id(&root, "HEAD:src")),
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
fn modes_git_no_longer_writes_are_read_as_git_ls_tree_reads_them() {
    let (_dir, root) = repo("tree-old-modes");
    let modes = [
        "040000",
        "100664",
        "100600",
        "100700",
        "100611",
        "0000000100755",
        "0",
        "20000",
        "140000",
        "37777777777",
    ];
    let names: Vec<String> = (0..modes.len()).map(|n| format!("entry-{n}")).collect();
    let entries: Vec<_> = modes
        .iter()
        .zip(&names)
        .map(|(mode, name)| (*mode, name.as_bytes(), nowhere(1)))
        .collect();
    let tree = raw_tree(&root, &entries);
    let listing = list_folder(&mut reader(&root), tree).unwrap();
    let mut got: Vec<(String, TreeEntryKind)> = listing
        .iter()
        .map(|e| (String::from_utf8_lossy(e.name).into_owned(), e.kind))
        .collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    let mut expected: Vec<(String, TreeEntryKind)> = git(&root, ["ls-tree", &tree.to_string()])
        .lines()
        .map(|line| {
            let (meta, name) = line.split_once('\t').unwrap();
            let kind = match &meta[..6] {
                "100644" => TreeEntryKind::File,
                "100755" => TreeEntryKind::Executable,
                "120000" => TreeEntryKind::Symlink,
                "160000" => TreeEntryKind::Submodule,
                "040000" => TreeEntryKind::Folder,
                mode => panic!("mode {mode}"),
            };
            (name.to_string(), kind)
        })
        .collect();
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(expected.len(), modes.len());
    assert_eq!(got, expected);
}

#[test]
fn a_name_with_a_slash_is_opened_by_its_id_and_never_by_a_path() {
    let (_dir, root) = repo("tree-slash-name");
    let real = mktree(&root, &[("100644", b"real", nowhere(1))]);
    let odd = mktree(&root, &[("100644", b"odd", nowhere(2))]);
    let a = mktree(&root, &[("040000", b"b", real)]);
    let tree = raw_tree(&root, &[("40000", b"a", a), ("40000", b"a/b", odd)]);
    let mut reader = reader(&root);
    let listing = list_folder_at(&mut reader, tree, b"").unwrap();
    assert_eq!(listing.get(1).unwrap().name, b"a/b");
    // The path means the folder `b` in `a`, as everywhere else.
    let by_path = list_folder_at(&mut reader, tree, b"a/b").unwrap();
    assert_eq!(rows(&by_path), [(b"real".as_slice(), BLOB)]);
    let by_id = list_folder(&mut reader, listing.get(1).unwrap().id).unwrap();
    assert_eq!(rows(&by_id), [(b"odd".as_slice(), BLOB)]);
}

#[test]
fn a_folder_over_the_limit_is_refused_by_every_way_in() {
    let (_dir, root) = repo("tree-over-limit");
    // One entry whose name alone is over the limit: a few kilobytes on disk.
    let name = vec![b'a'; MAX_TREE_READ as usize];
    let huge = raw_tree(&root, &[("100644", &name, nowhere(1))]);
    let size = MAX_TREE_READ + 7 + 1 + 20;
    let above = mktree(&root, &[("040000", b"huge", huge)]);
    let commit = commit_tree(&root, huge);
    let refused = Err(TreeListingError::TooLarge { id: huge, size });
    let mut reader = reader(&root);
    assert_eq!(list_folder(&mut reader, huge), refused);
    assert_eq!(list_folder_at(&mut reader, huge, b""), refused);
    assert_eq!(list_folder_at(&mut reader, commit, b""), refused);
    assert_eq!(list_folder_at(&mut reader, above, b"huge"), refused);
    assert_eq!(list_folder(&mut reader, above).unwrap().len(), 1);
}

#[test]
fn the_empty_tree_as_a_root_leaves_the_reader_in_step() {
    let (_dir, root) = nested("tree-empty-root");
    let empty = mktree(&root, &[]);
    let mut reader = reader(&root);
    assert!(list_folder_at(&mut reader, empty, b"").unwrap().is_empty());
    assert!(list_folder(&mut reader, empty).unwrap().is_empty());
    assert_eq!(
        list_folder_at(&mut reader, empty, b"src"),
        Err(TreeListingError::NotFound)
    );
    assert_eq!(
        list_folder_at(&mut reader, id(&root, "HEAD"), b"src")
            .unwrap()
            .len(),
        2
    );
}

/// The fake `git` of the load tests in `mode`, over the real repository at `root`.
fn fake_reader(dir: &TempDir, root: &Path, mode: &str) -> (PathBuf, ObjectReader) {
    let bin = dir.path().join("bin");
    let program = install_fake(&bin, mode, b"");
    let repo = Git::at(program)
        .expect("the fake answers --version")
        .open(root)
        .expect("rev-parse goes to the real git");
    (bin, ObjectReader::new(&repo))
}

/// How many `cat-file --batch` processes the fake was started as.
fn batch_starts(bin: &Path) -> usize {
    std::fs::read_to_string(bin.join("runs.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("cat-file ") && l.ends_with(" --batch"))
        .count()
}

#[test]
fn a_git_that_dies_fails_the_listing_once_and_the_next_one_works() {
    let (dir, root) = nested("tree-die");
    let (bin, mut reader) = fake_reader(&dir, &root, "die-once");
    let commit = id(&root, "HEAD");
    // No retry inside the call: the failure is the caller's to show or to try again.
    let first = list_folder_at(&mut reader, commit, b"src");
    assert!(
        matches!(first, Err(TreeListingError::Git(Error::GitFailed { .. }))),
        "{first:?}"
    );
    assert_eq!(batch_starts(&bin), 1);
    assert_eq!(
        list_folder_at(&mut reader, commit, b"src").unwrap().len(),
        2
    );
    assert_eq!(batch_starts(&bin), 2);
}

#[test]
fn a_commit_with_a_message_of_two_megabytes_is_not_read_whole() {
    let (dir, root) = nested("tree-long-message");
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
    let (bin, mut reader) = fake_reader(&dir, &root, "pass");
    let listing = list_folder_at(&mut reader, id(&root, "HEAD"), b"src").unwrap();
    assert_eq!(listing.len(), 2);
    // The rest of the commit is not read: its process is dropped and the next read starts one.
    assert_eq!(batch_starts(&bin), 2);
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
            "gitMedussa could not read object abababa: an entry has no name.",
        ),
        (
            TreeListingError::Git(Error::GitNotFound),
            "Git was not found on this computer. Install Git and open gitMedussa again.",
        ),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
