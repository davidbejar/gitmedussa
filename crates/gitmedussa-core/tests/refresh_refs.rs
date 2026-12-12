//! The refs read of a refresh lists what the history load lists, against the real `git`.
mod load_support;
mod support;

use gitmedussa_core::refresh::same_stashes;
use gitmedussa_core::*;
use load_support::*;
use support::*;

fn sorted(mut refs: Vec<GitRef>) -> Vec<GitRef> {
    refs.sort_by(|a, b| (a.kind, &a.name, a.target).cmp(&(b.kind, &b.name, b.target)));
    refs
}

/// The refs of the last `RefsKnown` of a load of `repo`.
fn loaded_refs(repo: &std::path::Path) -> Vec<GitRef> {
    let l = load(repo, LoadOptions::default());
    sorted(l.refs().last().map(|r| (*r).clone()).unwrap_or_default())
}

fn read(repo: &std::path::Path) -> Vec<GitRef> {
    let opened = Git::start(None).unwrap().open(repo).unwrap();
    sorted(read_refs(&opened).unwrap())
}

fn repo_with_refs(dir: &TempDir) -> std::path::PathBuf {
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, ["init", "-q"]);
    for i in 0..3 {
        git(
            &repo,
            ["commit", "-q", "--allow-empty", "-m", &format!("c{i}")],
        );
    }
    git(&repo, ["branch", "topic", "HEAD~1"]);
    git(&repo, ["tag", "-a", "-m", "release", "v1", "HEAD~2"]);
    git(&repo, ["tag", "light"]);
    git(&repo, ["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
    repo
}

#[test]
fn the_refs_read_lists_what_the_load_lists() {
    let dir = TempDir::new("refs-read");
    let repo = repo_with_refs(&dir);
    let refs = read(&repo);
    assert_eq!(refs.len(), 5, "{refs:?}");
    assert_eq!(refs, loaded_refs(&repo));
}

#[test]
fn a_detached_head_is_read_as_the_load_reads_it() {
    let dir = TempDir::new("refs-read-detached");
    let repo = repo_with_refs(&dir);
    git(&repo, ["checkout", "-q", "--detach", "HEAD~1"]);
    let refs = read(&repo);
    assert!(refs.iter().any(|r| r.kind == RefKind::Head), "{refs:?}");
    assert_eq!(refs, loaded_refs(&repo));
}

#[test]
fn an_unborn_head_has_no_label() {
    let dir = TempDir::new("refs-read-unborn");
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, ["init", "-q"]);
    assert_eq!(read(&repo), Vec::new());
}

#[test]
fn a_head_written_at_a_tag_object_is_read_as_the_commit_it_names() {
    let dir = TempDir::new("refs-read-tag-head");
    let repo = repo_with_refs(&dir);
    let tag = git(&repo, ["rev-parse", "v1"]);
    let commit = git(&repo, ["rev-parse", "v1^{commit}"]);
    assert_ne!(tag, commit, "v1 is a tag object");
    // Git refuses to write it; a hand can.
    std::fs::write(repo.join(".git/HEAD"), format!("{tag}\n")).unwrap();
    let refs = read(&repo);
    let head = refs
        .iter()
        .find(|r| r.kind == RefKind::Head)
        .expect("a HEAD label");
    assert_eq!(head.target.to_string(), commit);
    assert_eq!(refs, loaded_refs(&repo));
}

#[test]
fn the_stash_record_is_read_as_the_load_reads_it() {
    let dir = TempDir::new("refs-read-stashes");
    let repo = repo_with_refs(&dir);
    let opened = Git::start(None).unwrap().open(&repo).unwrap();
    assert_eq!(read_stash_record(&opened).unwrap(), Vec::new());
    for text in ["one", "two"] {
        std::fs::write(repo.join("file.txt"), text).unwrap();
        git(&repo, ["add", "file.txt"]);
        git(&repo, ["stash", "push", "-q", "-m", text]);
    }
    // The load waits 250 ms for the refs before it gives the stashes up (and then announces none);
    // a slow runner can need longer, so this test waits as long as it takes.
    let options = LoadOptions {
        stash_wait: std::time::Duration::from_secs(120),
        ..LoadOptions::default()
    };
    let loaded = load(&repo, options);
    let stashes = loaded.stashes().expect("the load announced its stashes");
    assert_eq!(stashes.len(), 2);
    let record = read_stash_record(&opened).unwrap();
    assert!(same_stashes(&record, stashes), "{record:?}");
    assert_eq!(record.len(), 2);
}
