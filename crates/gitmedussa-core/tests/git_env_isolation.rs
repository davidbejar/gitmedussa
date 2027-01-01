//! The parent's environment must not redirect or reconfigure the engine's runs (gitMedussa may be
//! started from a Git hook, an alias or a shell with `GIT_DIR`, a pager or an editor set).
//!
//! This file holds a single test because it changes the process environment, which every test
//! in the same executable would see.
mod support;

use gitmedussa_core::Git;
use support::*;

#[test]
fn inherited_git_variables_and_program_names_do_not_reach_git() {
    let dir = TempDir::new("isolation");
    let ours = make_repo(&dir.path().join("ours"), 1);
    let other = make_repo(&dir.path().join("other"), 2);
    let fake = install_fake_git(&dir.path().join("bin"), "record");

    let other_git = other.join(".git");
    let inherited = [
        ("GIT_DIR", other_git.to_string_lossy().into_owned()),
        ("GIT_WORK_TREE", other.to_string_lossy().into_owned()),
        (
            "GIT_INDEX_FILE",
            other_git.join("index").to_string_lossy().into_owned(),
        ),
        (
            "GIT_OBJECT_DIRECTORY",
            other_git.join("objects").to_string_lossy().into_owned(),
        ),
        (
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            other_git.join("objects").to_string_lossy().into_owned(),
        ),
        ("GIT_CONFIG_PARAMETERS", "'user.name'='Leaked'".to_string()),
        ("GIT_CONFIG_COUNT", "1".to_string()),
        ("GIT_CONFIG_KEY_0", "user.name".to_string()),
        ("GIT_CONFIG_VALUE_0", "Leaked".to_string()),
        ("GIT_CONFIG_GLOBAL", "leaked-config".to_string()),
        ("GIT_CONFIG_SYSTEM", "leaked-config".to_string()),
        ("GIT_EXEC_PATH", "leaked-exec-path".to_string()),
        ("GIT_EXTERNAL_DIFF", "leaked-diff".to_string()),
        ("GIT_PAGER", "leaked-pager".to_string()),
        ("GIT_EDITOR", "leaked-editor".to_string()),
        ("GIT_ASKPASS", "leaked-askpass".to_string()),
        ("GIT_SSH", "leaked-ssh".to_string()),
        ("GIT_SSH_COMMAND", "leaked-ssh".to_string()),
        ("GIT_ATTR_SOURCE", "HEAD".to_string()),
        ("GIT_NAMESPACE", "leaked".to_string()),
        ("GIT_TRACE2_EVENT", "leaked-trace".to_string()),
        ("git_trace", "1".to_string()), // Windows names are case-insensitive
        ("LANGUAGE", "de".to_string()),
        ("PAGER", "leaked-pager".to_string()),
        ("EDITOR", "leaked-editor".to_string()),
        ("VISUAL", "leaked-editor".to_string()),
        ("SSH_ASKPASS", "leaked-askpass".to_string()),
    ];
    for (key, value) in &inherited {
        // SAFETY: the only test of this executable, and no thread of the engine has started yet: no
        // other thread reads or writes the environment now.
        unsafe { std::env::set_var(key, value) };
    }

    // Real Git reads the opened repository, not the one the variables name.
    let engine = Git::start(None).unwrap();
    let repo = engine.open(&ours).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &ours));
    assert!(same_folder(repo.git_dir(), &ours.join(".git")));
    let status = gitmedussa_core::read_status(&repo).unwrap().unwrap();
    assert_eq!(
        status.counts().untracked,
        0,
        "the other repository's files are not read"
    );
    assert!(
        gitmedussa_core::panel::list_remotes(&repo)
            .unwrap()
            .is_empty()
    );

    // What a run gets: the `--version` check and the open, recorded by the fake.
    let fake_git = Git::at(&fake).unwrap();
    let _ = fake_git.open(&ours); // the fake prints nothing, so the open fails
    let record = std::fs::read_to_string(dir.path().join("bin").join("record.txt")).unwrap();
    assert_eq!(record.matches("--run--").count(), 2, "{record}");
    for (key, _) in &inherited {
        let key = key.to_ascii_uppercase();
        assert!(
            !record
                .lines()
                .any(|l| l.to_ascii_uppercase().starts_with(&format!("{key}="))),
            "{key} reached git:\n{record}"
        );
    }
    assert!(record.lines().any(|l| l == "LC_ALL=C"), "{record}");

    for (key, _) in &inherited {
        // SAFETY: as above, except that the engine's threads may exist by now: they read the
        // environment only through the standard library, whose lock covers this call too.
        unsafe { std::env::remove_var(key) };
    }
}
