//! Hide and Solo on a repository made by the real Git, read by the real loader (DES-0161,
//! DES-0162): a detached `HEAD`, an annotated tag and a stash with untracked files, each on a
//! line of its own.

use gitmedussa::{LoadStatus, Session};
use gitmedussa_core::{CommitRows, GitRef, HiddenRefs, LoadOptions, RefKind, check_layout};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TIME_OUT: Duration = Duration::from_secs(120);

fn git(folder: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath="])
        .args(["-c", "tag.gpgsign=false"])
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn commit(folder: &Path, name: &str) {
    std::fs::write(folder.join(name), name).unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "-q", "-m", name]);
}

/// Removes the folder when the test ends.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lines from `root`, one commit each: `main`, `feature`, `release` (the annotated tag `v1`),
/// `lost` (no ref, but a stash was made on it) and `detached` (`HEAD`).
fn repository() -> Folder {
    let folder = Folder(
        std::env::temp_dir().join(format!("gitmedussa-hide-rule-real-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0).unwrap();
    let repo = &folder.0;
    git(repo, &["init", "-q", "-b", "main"]);
    commit(repo, "root");
    git(repo, &["branch", "base"]);
    commit(repo, "main");
    git(repo, &["checkout", "-q", "-b", "feature", "base"]);
    commit(repo, "feature");
    git(repo, &["checkout", "-q", "--detach", "base"]);
    commit(repo, "release");
    git(repo, &["tag", "-a", "-m", "Version 1", "v1"]);
    git(repo, &["checkout", "-q", "--detach", "base"]);
    commit(repo, "lost");
    std::fs::write(repo.join("lost"), "changed").unwrap();
    std::fs::write(repo.join("loose"), "untracked").unwrap();
    git(repo, &["stash", "push", "-q", "-u", "-m", "half done"]);
    git(repo, &["checkout", "-q", "--detach", "base"]);
    commit(repo, "detached");
    git(repo, &["branch", "-D", "-q", "base"]);
    folder
}

/// Loads `folder` to the end with `hidden` given before anything is known, as a rebuild does.
fn load(folder: &Path, hidden: &HiddenRefs) -> Session {
    let options = LoadOptions {
        // The refs are always there in time on a loaded machine too: the stash is a stash.
        stash_wait: TIME_OUT,
        ..LoadOptions::default()
    };
    let mut session = Session::start(folder, options);
    session.set_hidden(hidden.clone());
    let started = Instant::now();
    while session.is_open() {
        assert!(started.elapsed() < TIME_OUT, "the load does not end");
        session.drain_now();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        matches!(session.status(), LoadStatus::Finished { .. }),
        "{:?}",
        session.status()
    );
    session
}

fn shown(session: &mut Session) -> BTreeSet<String> {
    check_layout(session.layout()).expect("the layout joins up");
    let rows = session.rows();
    (0..rows.row_count())
        .map(|k| rows.commit(k).unwrap().subject.to_string())
        .collect()
}

fn named(session: &Session, kind: RefKind, name: &str) -> GitRef {
    session
        .refs()
        .iter()
        .find(|r| r.kind == kind && r.name == name)
        .unwrap_or_else(|| panic!("{name} is listed"))
        .clone()
}

#[test]
fn head_and_the_stash_stay_and_the_annotated_tag_follows_the_solo() {
    const STASH: &str = "On (no branch): half done";
    let folder = repository();
    let set =
        |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| n.to_string()).collect() };
    let mut session = load(&folder.0, &HiddenRefs::new());
    assert_eq!(
        shown(&mut session),
        set(&[
            "root", "main", "feature", "release", "lost", "detached", STASH
        ]),
        "the stash is one row, without its two helper commits"
    );
    let (feature, v1) = (
        named(&session, RefKind::LocalBranch, "feature"),
        named(&session, RefKind::Tag, "v1"),
    );
    let solo = |keep: &GitRef| {
        let mut hidden = HiddenRefs::new();
        assert!(hidden.solo_ref(session.refs(), keep));
        hidden
    };
    let mut tag_hidden = HiddenRefs::new();
    assert!(tag_hidden.hide(&v1));
    let cases = [
        (
            solo(&feature),
            set(&["root", "feature", "lost", "detached", STASH]),
        ),
        (
            solo(&v1),
            set(&["root", "release", "lost", "detached", STASH]),
        ),
        (
            tag_hidden,
            set(&["root", "main", "feature", "lost", "detached", STASH]),
        ),
    ];
    for (hidden, want) in cases {
        assert!(session.set_hidden(hidden.clone()));
        assert_eq!(shown(&mut session), want, "{hidden:?} after the load");
        let mut again = load(&folder.0, &hidden);
        assert_eq!(again.hidden(), &hidden);
        assert_eq!(shown(&mut again), want, "{hidden:?} before the load");
    }
}
