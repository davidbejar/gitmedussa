//! The scripted history builder: exact commits, parents and paths, for tests of file history.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use gitmedussa_testrepo::{Script, ScriptCommit};

/// A folder under the system temp folder, removed when dropped. Only the folder it made.
struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        Temp(std::env::temp_dir().join(format!(
            "gm-script-{}-{}-{tag}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_linear_script_makes_the_commits_it_describes_and_reports_their_ids() {
    let dir = Temp::new("linear");
    let mut script = Script::new();
    script.add(ScriptCommit::new("one").write("f.txt", "a\nb\n"));
    script.add(ScriptCommit::new("two").write("f.txt", "a\nb\nc\n"));
    let built = script.build(Path::new("git"), &dir.0).unwrap();
    assert_eq!(built.ids.len(), 2);
    let log = git(&dir.0, &["log", "--format=%H %s", "main"]);
    assert_eq!(
        log,
        format!("{} two\n{} one\n", built.ids[1], built.ids[0]),
        "the ids are the commits' own, oldest first"
    );
    assert_eq!(
        git(&dir.0, &["show", "main:f.txt"]),
        "a\nb\nc\n",
        "the contents"
    );
}

#[test]
fn renames_deletes_merges_and_roots_are_written_as_asked() {
    let dir = Temp::new("shapes");
    let mut script = Script::new();
    let a = script.add(ScriptCommit::new("one").write("f.txt", "1\n2\n3\n4\n"));
    let b = script.add(ScriptCommit::new("rename").rename("f.txt", "g.txt"));
    let side = script.add(
        ScriptCommit::new("side")
            .branch("side")
            .parents(&[a])
            .write("s.txt", "s\n"),
    );
    let m = script.add(ScriptCommit::new("merge").parents(&[b, side]));
    let gone = script.add(ScriptCommit::new("delete").delete("g.txt"));
    let orphan = script.add(
        ScriptCommit::new("orphan")
            .branch("orphan")
            .parents(&[])
            .write("o.txt", "o\n"),
    );
    let built = script.build(Path::new("git"), &dir.0).unwrap();
    let parents = |i: usize| git(&dir.0, &["log", "-1", "--format=%P", &built.ids[i]]);
    assert_eq!(
        parents(m).trim(),
        format!("{} {}", built.ids[b], built.ids[side])
    );
    assert_eq!(
        parents(orphan).trim(),
        "",
        "a root commit on its own branch"
    );
    assert_eq!(parents(gone).trim(), built.ids[m]);
    let renamed = git(
        &dir.0,
        &["show", "--format=", "--name-status", "-M", &built.ids[b]],
    );
    assert_eq!(renamed, "R100\tf.txt\tg.txt\n");
    let deleted = git(
        &dir.0,
        &["show", "--format=", "--name-status", &built.ids[gone]],
    );
    assert_eq!(deleted, "D\tg.txt\n");
    assert_eq!(git(&dir.0, &["rev-parse", "HEAD"]).trim(), built.ids[gone]);
}

#[test]
fn hostile_names_are_written_as_they_are_without_a_checkout() {
    let dir = Temp::new("names");
    let mut script = Script::new();
    let names: [&[u8]; 5] = [b"-x", b"a\nb", b"*", b":(top)x", b"dir/\xff\xfe.txt"];
    let mut commit = ScriptCommit::new("names");
    for name in names {
        commit = commit.write(name, "text\n");
    }
    script.add(commit);
    script.build(Path::new("git"), &dir.0).unwrap();
    let listing = Command::new("git")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(&dir.0)
        .args(["ls-tree", "-r", "--name-only", "-z", "main"])
        .output()
        .unwrap()
        .stdout;
    let mut found: Vec<&[u8]> = listing
        .split(|&b| b == 0)
        .filter(|p| !p.is_empty())
        .collect();
    found.sort();
    let mut want = names.to_vec();
    want.sort();
    assert_eq!(found, want);
}

#[test]
fn a_folder_that_is_not_empty_is_refused() {
    let dir = Temp::new("busy");
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join("x"), "x").unwrap();
    let mut script = Script::new();
    script.add(ScriptCommit::new("one").write("f", "x\n"));
    assert!(script.build(Path::new("git"), &dir.0).is_err());
}
