//! The guard of the ignored-folder read takes `core.ignoreCase` from every config scope, as Git
//! does: the user's global config, a file it includes, and the repository's own config over both.
//!
//! This file holds a single test because it changes the process environment (`HOME` and
//! `XDG_CONFIG_HOME`, where Git finds the user's global config), which every test in the same
//! executable would see. The system scope is not written: that would change this machine.
mod support;

use std::path::Path;

use gitmedussa_core::{ignored_folders, Git};
use support::*;

/// Whether the read of `root` reported no folder: the guard fired.
#[cfg(any(target_os = "macos", windows))]
fn guarded(root: &Path) -> bool {
    let repo = Git::start(None).unwrap().open(root).unwrap();
    let list = ignored_folders(&repo).unwrap().expect("a work tree");
    match list.folders() {
        [] => true,
        [folder] if *folder == Path::new("build") => false,
        other => panic!("unexpected folders: {other:?}"),
    }
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn the_guard_reads_core_ignore_case_from_the_global_config() {
    let dir = TempDir::new("ignore-case-scopes");
    let home = dir.path().join("home");
    let xdg = dir.path().join("xdg");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&xdg).unwrap();
    // SAFETY: the only test of this executable, and no thread of the engine has started yet: no
    // other thread reads or writes the environment now.
    unsafe {
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_CONFIG_HOME", &xdg);
    }
    let global = home.join(".gitconfig");

    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitignore"), "build/\n").unwrap();
    std::fs::create_dir_all(root.join("build")).unwrap();
    std::fs::write(root.join("build").join("a.o"), "o").unwrap();
    git(&root, ["add", ".gitignore"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);

    std::fs::write(&global, "[core]\n\tignorecase = false\n").unwrap();
    assert!(guarded(&root), "false in the global config");
    std::fs::write(&global, "[core]\n\tignorecase = yes\n").unwrap();
    assert!(!guarded(&root), "yes in the global config");

    // The repository's own config wins over the global one.
    git(&root, ["config", "core.ignorecase", "false"]);
    assert!(guarded(&root), "false here over yes in the global config");
    std::fs::write(&global, "[core]\n\tignorecase = false\n").unwrap();
    git(&root, ["config", "core.ignorecase", "true"]);
    assert!(!guarded(&root), "true here over false in the global config");

    // A file the global config includes.
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    let included = dir.path().join("included.cfg");
    std::fs::write(&included, "[core]\n\tignorecase = off\n").unwrap();
    let include = included.to_string_lossy().replace('\\', "/");
    std::fs::write(
        &global,
        format!("[core]\n\tignorecase = true\n[include]\n\tpath = {include}\n"),
    )
    .unwrap();
    assert!(guarded(&root), "off in a file the global config includes");

    // The global config of `XDG_CONFIG_HOME` is read too (before `~/.gitconfig`).
    std::fs::remove_file(&global).unwrap();
    std::fs::create_dir_all(xdg.join("git")).unwrap();
    std::fs::write(xdg.join("git").join("config"), "[core]\n\tignorecase = 0\n").unwrap();
    assert!(guarded(&root), "0 in the XDG global config");
}
