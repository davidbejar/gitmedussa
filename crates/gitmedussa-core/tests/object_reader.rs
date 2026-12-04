//! The long-lived object reader against real `git`: contents of every object kind, missing
//! objects, size and type without content, partial reads, bare repositories and linked
//! worktrees, and what happens to the stream when a reply is dropped half read.
mod support;

use std::io::Read;
use std::path::Path;

use gitmedussa_core::{Git, ObjectId, ObjectKind, ObjectRead, ObjectReader, Repository};
use support::*;

/// A repository with `a.txt` (text), `bin.dat` (NULs, CRLFs and every byte value), `empty` (no
/// bytes), a folder, a commit and an annotated tag.
struct Fixture {
    _dir: TempDir,
    root: std::path::PathBuf,
}

const TEXT: &[u8] = b"first line\nsecond line\n";

fn binary_bytes() -> Vec<u8> {
    let mut bytes: Vec<u8> = (0..=255u8).collect();
    bytes.extend_from_slice(b"\r\n\0\r\n\n\r");
    bytes
}

fn fixture() -> Fixture {
    let dir = TempDir::new("objects");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), TEXT).unwrap();
    std::fs::write(root.join("bin.dat"), binary_bytes()).unwrap();
    std::fs::write(root.join("empty"), b"").unwrap();
    std::fs::write(root.join("sub").join("b.txt"), b"in a folder\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    git(&root, ["tag", "-a", "-m", "release one", "v1"]);
    Fixture { _dir: dir, root }
}

fn id(root: &Path, spec: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", spec])).unwrap()
}

fn open(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn read_all(reader: &mut ObjectReader, id: ObjectId) -> Vec<u8> {
    match reader.read(id, u64::MAX).unwrap() {
        ObjectRead::Found { data, .. } => data,
        other => panic!("expected the object, got {other:?}"),
    }
}

#[test]
fn a_blob_comes_back_byte_for_byte() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:a.txt")), TEXT);
    // NULs, CRLFs and every byte value: no text conversion anywhere on the way.
    assert_eq!(
        read_all(&mut reader, id(&f.root, "HEAD:bin.dat")),
        binary_bytes()
    );
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:empty")), b"");
}

#[test]
fn every_kind_of_object_reads_with_its_kind() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    for (spec, kind, git_type) in [
        ("HEAD:a.txt", ObjectKind::Blob, "blob"),
        ("HEAD^{tree}", ObjectKind::Tree, "tree"),
        ("HEAD", ObjectKind::Commit, "commit"),
        ("v1", ObjectKind::Tag, "tag"),
    ] {
        let oid = id(&f.root, spec);
        let ObjectRead::Found { kind: got, data } = reader.read(oid, u64::MAX).unwrap() else {
            panic!("{spec} is missing");
        };
        assert_eq!(got, kind, "{spec}");
        let expected = std::process::Command::new(system_git())
            .current_dir(&f.root)
            .args(["cat-file", git_type, &oid.to_hex().to_string()])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(data, expected, "{spec}");
    }
}

#[test]
fn a_missing_object_is_a_result_and_the_reader_goes_on() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let nowhere = ObjectId::from_bytes([0x5a; 20]);
    assert_eq!(reader.read(nowhere, u64::MAX).unwrap(), ObjectRead::Missing);
    assert!(reader.open(nowhere).unwrap().is_none());
    assert_eq!(reader.info(nowhere).unwrap(), None);
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:a.txt")), TEXT);
}

#[test]
fn info_gives_kind_and_size_without_the_content() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let info = reader.info(id(&f.root, "HEAD:bin.dat")).unwrap().unwrap();
    assert_eq!(info.kind, ObjectKind::Blob);
    assert_eq!(info.size, binary_bytes().len() as u64);
    let info = reader.info(id(&f.root, "HEAD")).unwrap().unwrap();
    assert_eq!(info.kind, ObjectKind::Commit);
    assert_eq!(
        info.size,
        read_all(&mut reader, id(&f.root, "HEAD")).len() as u64
    );
    // Interleaved with content requests, on their separate processes.
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:a.txt")), TEXT);
    assert_eq!(
        reader
            .info(id(&f.root, "HEAD:a.txt"))
            .unwrap()
            .unwrap()
            .size,
        TEXT.len() as u64
    );
}

#[test]
fn a_stream_gives_the_header_first_and_then_the_bytes() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let mut stream = reader.open(id(&f.root, "HEAD:a.txt")).unwrap().unwrap();
    assert_eq!(stream.kind(), ObjectKind::Blob);
    assert_eq!(stream.size(), TEXT.len() as u64);
    let mut first = [0u8; 5];
    stream.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"first");
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, &TEXT[5..]);
    let mut more = [0u8; 4];
    assert_eq!(stream.read(&mut more).unwrap(), 0);
}

#[test]
fn an_empty_object_streams_as_nothing() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let mut stream = reader.open(id(&f.root, "HEAD:empty")).unwrap().unwrap();
    assert_eq!(stream.size(), 0);
    let mut out = Vec::new();
    assert_eq!(stream.read_to_end(&mut out).unwrap(), 0);
    drop(stream);
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:a.txt")), TEXT);
}

#[test]
fn an_object_over_the_cap_is_reported_and_not_read() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let oid = id(&f.root, "HEAD:bin.dat");
    let size = binary_bytes().len() as u64;
    let ObjectRead::TooLarge(info) = reader.read(oid, size - 1).unwrap() else {
        panic!("expected TooLarge");
    };
    assert_eq!((info.kind, info.size), (ObjectKind::Blob, size));
    // Exactly at the cap is fine.
    assert!(matches!(
        reader.read(oid, size).unwrap(),
        ObjectRead::Found { .. }
    ));
    // And the reader is still in step.
    assert_eq!(read_all(&mut reader, id(&f.root, "HEAD:a.txt")), TEXT);
}

#[test]
fn a_bare_repository_is_read() {
    let f = fixture();
    let bare = f._dir.path().join("bare.git");
    git(
        f._dir.path(),
        [
            "clone".as_ref(),
            "-q".as_ref(),
            "--bare".as_ref(),
            f.root.as_os_str(),
            bare.as_os_str(),
        ],
    );
    let repo = open(&bare);
    assert!(repo.is_bare());
    let mut reader = ObjectReader::new(&repo);
    assert_eq!(read_all(&mut reader, id(&bare, "HEAD:a.txt")), TEXT);
    assert_eq!(
        reader.info(id(&bare, "HEAD:a.txt")).unwrap().unwrap().size,
        TEXT.len() as u64
    );
}

#[test]
fn a_linked_worktree_is_read() {
    let f = fixture();
    let linked = f._dir.path().join("linked");
    git(
        &f.root,
        [
            "worktree".as_ref(),
            "add".as_ref(),
            "-q".as_ref(),
            "-b".as_ref(),
            "other".as_ref(),
            linked.as_os_str(),
        ],
    );
    // A commit that exists only through the linked worktree's branch.
    std::fs::write(linked.join("only-here.txt"), b"linked\n").unwrap();
    git(&linked, ["add", "."]);
    git(&linked, ["commit", "-q", "-m", "linked"]);
    let repo = open(&linked);
    assert!(!repo.is_bare());
    let mut reader = ObjectReader::new(&repo);
    assert_eq!(
        read_all(&mut reader, id(&linked, "HEAD:only-here.txt")),
        b"linked\n"
    );
    assert_eq!(read_all(&mut reader, id(&linked, "HEAD:a.txt")), TEXT);
}

#[test]
fn the_reader_and_its_cancel_handle_cross_threads() {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<ObjectReader>();
    assert_send::<gitmedussa_core::ObjectCancel>();
    assert_sync::<gitmedussa_core::ObjectCancel>();
}

#[test]
fn a_reader_made_on_one_thread_serves_on_another() {
    let f = fixture();
    let mut reader = ObjectReader::new(&open(&f.root));
    let oid = id(&f.root, "HEAD:a.txt");
    let data = within(30, "a read on another thread", move || {
        read_all(&mut reader, oid)
    });
    assert_eq!(data, TEXT);
}

#[test]
fn a_replace_ref_with_another_size_keeps_the_framing_in_step() {
    let f = fixture();
    std::fs::write(
        f.root.join("long.txt"),
        "a much longer replacement\n".repeat(50),
    )
    .unwrap();
    git(&f.root, ["add", "long.txt"]);
    git(&f.root, ["commit", "-q", "-m", "two"]);
    let short = id(&f.root, "HEAD:a.txt");
    let long = id(&f.root, "HEAD:long.txt");
    let (short_hex, long_hex) = (short.to_hex().to_string(), long.to_hex().to_string());
    git(&f.root, ["replace", short_hex.as_str(), long_hex.as_str()]);
    let mut reader = ObjectReader::new(&open(&f.root));
    // Whatever Git answers for the replaced object, the reply is self-consistent and the
    // next request is not thrown off by it.
    let first = reader.read(short, u64::MAX).unwrap();
    assert!(matches!(first, ObjectRead::Found { .. }), "{first:?}");
    let ObjectRead::Found { data, .. } = first else {
        unreachable!()
    };
    let info = reader.info(short).unwrap().unwrap();
    assert_eq!(info.size, data.len() as u64);
    assert_eq!(
        read_all(&mut reader, id(&f.root, "HEAD:bin.dat")),
        binary_bytes()
    );
    assert_eq!(read_all(&mut reader, long).len(), 26 * 50);
}
