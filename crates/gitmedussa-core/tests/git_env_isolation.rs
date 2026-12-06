//! The parent's `GIT_*` variables must not redirect or reconfigure the engine's runs (gitMedussa
//! may be started from a Git hook, an alias or a shell with `GIT_DIR` set).
//!
//! This file holds a single test because it changes the process environment, which every test
//! in the same executable would see.
mod support;

use gitmedussa_core::Git;
use support::*;

#[test]
fn inherited_git_variables_do_not_reach_git() {
    let dir = TempDir::new("isolation");
    let ours = make_repo(&dir.path().join("ours"), 1);
    let other = make_repo(&dir.path().join("other"), 2);
    let our_head = git(&ours, ["rev-parse", "HEAD"]);
    let fake = install_fake_git(&dir.path().join("bin"), "report");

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
        ("GIT_CONFIG_PARAMETERS", "'user.name'='Leaked'".to_string()),
        ("GIT_CONFIG_COUNT", "1".to_string()),
        ("GIT_CONFIG_KEY_0", "user.name".to_string()),
        ("GIT_CONFIG_VALUE_0", "Leaked".to_string()),
        ("GIT_PAGER", "leaked-pager".to_string()),
        ("git_trace", "1".to_string()), // Windows names are case-insensitive
        ("LANGUAGE", "de".to_string()),
    ];
    for (key, value) in &inherited {
        std::env::set_var(key, value);
    }

    let engine = Git::start(None).unwrap();
    let repo = engine.open(&ours).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &ours));
    assert!(same_folder(repo.git_dir(), &ours.join(".git")));
    let head = repo.command().args(["rev-parse", "HEAD"]).run().unwrap();
    assert_eq!(String::from_utf8(head).unwrap().trim(), our_head);
    let name = repo
        .command()
        .args(["config", "--get", "user.name"])
        .run()
        .map(|out| String::from_utf8(out).unwrap());
    assert_ne!(name.as_deref().map(str::trim), Ok("Leaked"));

    let reported = Git::at(&fake)
        .unwrap()
        .command()
        .arg("rev-parse")
        .run()
        .unwrap();
    let reported = String::from_utf8(reported).unwrap();
    for (key, _) in &inherited {
        let key = key.to_ascii_uppercase();
        assert!(
            !reported
                .lines()
                .any(|l| l.to_ascii_uppercase().starts_with(&format!("{key}="))),
            "{key} reached git:\n{reported}"
        );
    }

    for (key, _) in &inherited {
        std::env::remove_var(key);
    }
}
