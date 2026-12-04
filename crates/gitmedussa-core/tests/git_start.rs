//! The start-up check: find `git`, run `git --version`, compare with the minimum.
mod support;

use gitmedussa_core::{find_git, Error, Git, GitVersion, MINIMUM_GIT_VERSION};
use support::*;

#[test]
fn an_explicit_path_that_does_not_exist_is_git_not_found() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join(git_file_name());
    assert_eq!(find_git(Some(&missing)), Err(Error::GitNotFound));
    assert_eq!(Git::start(Some(&missing)), Err(Error::GitNotFound));
}

#[test]
fn an_explicit_path_to_a_folder_is_git_not_found() {
    let dir = TempDir::new("folder");
    assert_eq!(find_git(Some(dir.path())), Err(Error::GitNotFound));
}

#[test]
fn an_explicit_path_is_used_as_given() {
    let dir = TempDir::new("explicit");
    let fake = install_fake_git(dir.path(), "version\ngit version 2.54.0 (Apple Git-157)");
    assert_eq!(find_git(Some(&fake)), Ok(fake.clone()));
    let git = Git::start(Some(&fake)).unwrap();
    assert_eq!(git.version(), GitVersion::new(2, 54, 0));
    assert_eq!(git.program(), fake);
}

#[test]
fn a_windows_version_is_accepted() {
    let dir = TempDir::new("windows");
    let fake = install_fake_git(dir.path(), "version\ngit version 2.56.1.windows.2");
    assert_eq!(Git::at(fake).unwrap().version(), GitVersion::new(2, 56, 1));
}

#[test]
fn the_minimum_itself_is_accepted() {
    let dir = TempDir::new("minimum");
    let fake = install_fake_git(
        dir.path(),
        &format!("version\ngit version {MINIMUM_GIT_VERSION}"),
    );
    assert_eq!(Git::at(fake).unwrap().version(), MINIMUM_GIT_VERSION);
}

#[test]
fn an_older_git_is_too_old() {
    let dir = TempDir::new("old");
    let fake = install_fake_git(dir.path(), "version\ngit version 2.30.1 (Apple Git-130)");
    assert_eq!(
        Git::at(fake),
        Err(Error::GitTooOld {
            found: GitVersion::new(2, 30, 1),
            minimum: MINIMUM_GIT_VERSION
        })
    );
}

#[test]
fn a_git_that_prints_garbage_is_malformed_output() {
    let dir = TempDir::new("garbage");
    let fake = install_fake_git(dir.path(), "garbage");
    let err = Git::at(fake).unwrap_err();
    assert!(
        matches!(&err, Error::MalformedOutput { command, .. } if command == "git --version"),
        "{err:?}"
    );
}

#[test]
fn a_git_that_fails_is_git_failed() {
    let dir = TempDir::new("fails");
    let fake = install_fake_git(dir.path(), "fail");
    assert_eq!(
        Git::at(fake),
        Err(Error::GitFailed {
            command: "git --version".into(),
            exit_code: Some(3),
            stderr: "fatal: boom".into()
        })
    );
}

#[test]
fn apples_stand_in_without_the_command_line_tools_is_git_not_found() {
    let dir = TempDir::new("xcrun");
    let fake = install_fake_git(dir.path(), "xcrun");
    assert_eq!(Git::at(fake), Err(Error::GitNotFound));
}

#[test]
fn the_git_on_this_machine_is_found_and_new_enough() {
    let git = Git::start(None).expect("the test machines have a current git on PATH");
    assert!(git.program().is_absolute(), "{}", git.program().display());
    assert!(git.version() >= MINIMUM_GIT_VERSION);
}
