//! The history loader against small real repositories created by the tests with `git`.

mod common;

use std::collections::HashMap;

use common::{git, git_stdin, hermetic_env, init_repo, TempDir};
use probe_core::history::{CommitRecord, RefKind, RefName};
use probe_core::loader::{load_snapshot, Walk, WalkOptions, WalkOrder};
use probe_core::snapshot::ChipKind;

/// Subject bytes that are not valid UTF-8 (Latin-1 "é", stray 0xFF 0xFE) plus a tab.
const ODD_SUBJECT: &[u8] = b"Fix caf\xe9 \xff\xfe bytes\tand a tab";

fn data(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(format!("data {}\n", bytes.len()).as_bytes());
    out.extend_from_slice(bytes);
    out.push(b'\n');
}

/// Builds this history with `git fast-import` (so arbitrary bytes reach the objects):
///
/// ```text
/// :4 Merge branch 'feature'   main (HEAD)
/// |\
/// | :3 Add feature            feature, tag light
/// :2 <odd bytes>              origin/main (origin/HEAD -> origin/main)
/// |/
/// :1 Initial commit           tag v1.0 (annotated)
/// ```
fn make_repo(dir: &std::path::Path) -> HashMap<&'static str, String> {
    init_repo(dir);
    let mut s: Vec<u8> = Vec::new();
    let commit = |s: &mut Vec<u8>,
                  r#ref: &str,
                  mark: u32,
                  who: &[u8],
                  when: &str,
                  msg: &[u8],
                  from: &[&str]| {
        s.extend_from_slice(format!("commit {ref}\nmark :{mark}\n", ref = r#ref).as_bytes());
        s.extend_from_slice(b"author ");
        s.extend_from_slice(who);
        s.extend_from_slice(format!(" {when}\n").as_bytes());
        s.extend_from_slice(
            format!("committer Test Committer <committer@example.com> {when}\n").as_bytes(),
        );
        data(s, msg);
        for (i, f) in from.iter().enumerate() {
            s.extend_from_slice(
                format!("{} {f}\n", if i == 0 { "from" } else { "merge" }).as_bytes(),
            );
        }
        s.extend_from_slice(b"M 100644 inline file.txt\n");
        data(s, format!("content {mark}\n").as_bytes());
        s.push(b'\n');
    };
    commit(
        &mut s,
        "refs/heads/main",
        1,
        b"Ada Lovelace <ada@example.com>",
        "1700000000 +0100",
        b"Initial commit\n\nWith a body.\n",
        &[],
    );
    commit(
        &mut s,
        "refs/heads/main",
        2,
        b"Grace Hopper <grace@example.com>",
        "1700000600 -0500",
        ODD_SUBJECT,
        &[":1"],
    );
    commit(
        &mut s,
        "refs/heads/feature",
        3,
        "Zoë Ångström <zoe@example.com>".as_bytes(),
        "1700000300 +0530",
        b"Add feature\nspanning two lines\n\nBody.\n",
        &[":1"],
    );
    commit(
        &mut s,
        "refs/heads/main",
        4,
        b"Ada Lovelace <ada@example.com>",
        "1700000900 +0100",
        b"Merge branch 'feature'\n",
        &[":2", ":3"],
    );
    s.extend_from_slice(b"reset refs/remotes/origin/main\nfrom :2\n\n");
    s.extend_from_slice(b"reset refs/tags/light\nfrom :3\n\n");
    s.extend_from_slice(
        b"tag v1.0\nfrom :1\ntagger Ada Lovelace <ada@example.com> 1700000000 +0100\n",
    );
    data(&mut s, b"Release 1.0\n");
    s.extend_from_slice(b"done\n");
    git_stdin(dir, &["fast-import", "--quiet", "--done"], &s);
    git(
        dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    git(dir, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    let mut ids = HashMap::new();
    ids.insert("initial", git(dir, &["rev-parse", "main~1~1"]));
    ids.insert("odd", git(dir, &["rev-parse", "main~1"]));
    ids.insert("feature", git(dir, &["rev-parse", "feature"]));
    ids.insert("merge", git(dir, &["rev-parse", "main"]));
    ids
}

fn options(order: WalkOrder) -> WalkOptions {
    WalkOptions {
        order,
        extra_env: hermetic_env(),
        ..WalkOptions::default()
    }
}

fn walk_all(dir: &std::path::Path, order: WalkOrder) -> Vec<CommitRecord> {
    Walk::start(dir, &options(order))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

fn by_id<'a>(records: &'a [CommitRecord], hex: &str) -> &'a CommitRecord {
    records.iter().find(|r| r.id.to_hex() == hex).unwrap()
}

fn sorted(mut refs: Vec<RefName>) -> Vec<RefName> {
    refs.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
    refs
}

#[test]
fn reads_every_field_of_every_commit() {
    let tmp = TempDir::new("loader-fields");
    let ids = make_repo(tmp.path());
    let records = walk_all(tmp.path(), WalkOrder::Topo);
    assert_eq!(records.len(), 4);

    let merge = by_id(&records, &ids["merge"]);
    assert_eq!(
        merge.parents.iter().map(|p| p.to_hex()).collect::<Vec<_>>(),
        vec![ids["odd"].clone(), ids["feature"].clone()]
    );
    assert_eq!(merge.subject, "Merge branch 'feature'");
    assert_eq!(merge.author_name, "Ada Lovelace");
    assert_eq!(merge.author_email, "ada@example.com");
    assert_eq!(merge.author_time, 1_700_000_900);
    assert_eq!(merge.author_tz_minutes, 60);

    let odd = by_id(&records, &ids["odd"]);
    assert_eq!(odd.subject, String::from_utf8_lossy(ODD_SUBJECT));
    assert!(odd.subject.contains('\u{fffd}') && odd.subject.contains('\t'));
    assert_eq!(odd.author_tz_minutes, -300);

    let feature = by_id(&records, &ids["feature"]);
    assert_eq!(feature.author_name, "Zoë Ångström");
    assert_eq!(feature.subject, "Add feature spanning two lines");
    assert_eq!(feature.author_tz_minutes, 330);

    let initial = by_id(&records, &ids["initial"]);
    assert!(initial.parents.is_empty());
    assert_eq!(initial.subject, "Initial commit");
}

#[test]
fn attaches_branches_remotes_tags_and_head() {
    let tmp = TempDir::new("loader-refs");
    let ids = make_repo(tmp.path());
    let records = walk_all(tmp.path(), WalkOrder::Topo);

    assert_eq!(
        sorted(by_id(&records, &ids["merge"]).refs.clone()),
        vec![RefName {
            kind: RefKind::LocalBranch,
            name: "main".into(),
            is_head: true
        }]
    );
    // origin/HEAD (a symbolic remote ref) is not a chip.
    assert_eq!(
        by_id(&records, &ids["odd"]).refs,
        vec![RefName::new(RefKind::RemoteBranch, "origin/main")]
    );
    assert_eq!(
        sorted(by_id(&records, &ids["feature"]).refs.clone()),
        vec![
            RefName::new(RefKind::LocalBranch, "feature"),
            RefName::new(RefKind::Tag, "light")
        ]
    );
    // The annotated tag is attached to the commit it points at.
    assert_eq!(
        by_id(&records, &ids["initial"]).refs,
        vec![RefName::new(RefKind::Tag, "v1.0")]
    );
}

#[test]
fn detached_head_is_reported() {
    let tmp = TempDir::new("loader-detached");
    let ids = make_repo(tmp.path());
    git(
        tmp.path(),
        &["update-ref", "--no-deref", "HEAD", &ids["odd"]],
    );
    let records = walk_all(tmp.path(), WalkOrder::Topo);
    assert_eq!(
        sorted(by_id(&records, &ids["odd"]).refs.clone()),
        vec![
            RefName::new(RefKind::DetachedHead, "HEAD"),
            RefName::new(RefKind::RemoteBranch, "origin/main")
        ]
    );
    assert_eq!(
        by_id(&records, &ids["merge"]).refs,
        vec![RefName::new(RefKind::LocalBranch, "main")],
        "main is no longer the checked-out branch"
    );
}

#[test]
fn both_orders_put_children_before_parents() {
    let tmp = TempDir::new("loader-order");
    let ids = make_repo(tmp.path());
    for order in [WalkOrder::Topo, WalkOrder::Date] {
        let records = walk_all(tmp.path(), order);
        let pos: HashMap<String, usize> = records
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.to_hex(), i))
            .collect();
        for r in &records {
            for p in &r.parents {
                assert!(
                    pos[&r.id.to_hex()] < pos[&p.to_hex()],
                    "{order:?}: parent before child"
                );
            }
        }
        assert_eq!(records[0].id.to_hex(), ids["merge"]);
    }
    // Date order follows commit dates where the graph allows: :2 (newer) before :3.
    let dated = walk_all(tmp.path(), WalkOrder::Date);
    assert_eq!(dated[1].id.to_hex(), ids["odd"]);
}

#[test]
fn snapshot_from_a_real_repository() {
    let tmp = TempDir::new("loader-snapshot");
    let ids = make_repo(tmp.path());
    let (snap, stats) = load_snapshot(tmp.path(), &options(WalkOrder::Topo), 2).unwrap();
    assert_eq!(snap.row_count(), 4);
    assert_eq!(stats.commits, 4);
    assert!(stats.first_record.is_some());
    assert_eq!(snap.sha_hex(0), ids["merge"]);
    assert_eq!(snap.dropped_parents(), 0);
    let chips: Vec<_> = snap
        .chips(0)
        .map(|c| (c.kind, c.name.to_string(), c.is_head))
        .collect();
    assert_eq!(chips, vec![(ChipKind::Branch, "main".to_string(), true)]);
    assert_eq!(snap.lane_width(), 2);
}

#[test]
fn empty_repository_gives_no_commits() {
    let tmp = TempDir::new("loader-empty");
    init_repo(tmp.path());
    assert!(walk_all(tmp.path(), WalkOrder::Topo).is_empty());
}

#[test]
fn not_a_repository_is_an_error_with_git_message() {
    let tmp = TempDir::new("loader-norepo");
    let result: Result<Vec<_>, _> =
        Walk::start(tmp.path(), &options(WalkOrder::Topo)).and_then(|w| w.collect());
    let err = result.unwrap_err().to_string();
    assert!(
        err.to_lowercase().contains("not a git repository"),
        "unexpected error: {err}"
    );
}

#[test]
fn dropping_a_walk_early_does_not_hang() {
    let tmp = TempDir::new("loader-drop");
    make_repo(tmp.path());
    let mut walk = Walk::start(tmp.path(), &options(WalkOrder::Topo)).unwrap();
    assert!(walk.next().unwrap().is_ok());
    drop(walk);
}
