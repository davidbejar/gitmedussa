//! Embeds the application icon and version information into `gitmedussa.exe` on Windows.
//!
//! The target is read from `CARGO_CFG_TARGET_OS`, not from the host, so cross builds are right.
//! On other targets this does nothing.
//!
//! The icon has resource id 1: GPUI's Windows platform loads its window class icon with
//! `LoadImageW(module, MAKEINTRESOURCE(1), IMAGE_ICON, ..)`, which is also what Explorer, the Start
//! menu and the taskbar pick as the first icon of the file.

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    bake_commit();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("../../packaging/icons/gitmedussa.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let icon = icon.canonicalize().expect("icon file exists");
    // Resource compilers read `\` as an escape in strings: use forward slashes.
    let icon = icon
        .display()
        .to_string()
        .replace("\\\\?\\", "")
        .replace('\\', "/");

    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts = version
        .split(|c: char| !c.is_ascii_digit())
        .map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "gitMedussa\0"
      VALUE "FileDescription", "gitMedussa\0"
      VALUE "InternalName", "gitmedussa\0"
      VALUE "OriginalFilename", "gitmedussa.exe\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("gitmedussa.rc");
    fs::write(&out, rc).expect("write resource script");
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_required()
        .expect("compile the Windows resource");
}

/// Passes the short commit hash of the build to the crate as `GITMEDUSSA_BUILD_COMMIT`.
///
/// Order: the environment variable `GITMEDUSSA_COMMIT` (CI sets it to the real head commit, since
/// a pull-request build checks out a synthetic merge commit), else `git rev-parse --short=7 HEAD`.
/// With neither, nothing is set and the build still succeeds.
///
/// Rebuild triggers: a change of `GITMEDUSSA_COMMIT`, and these git files, each watched only when
/// it exists (cargo reruns on every build when a watched path is missing) and never a folder (a
/// folder such as `refs/heads` is shared by all worktrees and would rerun on unrelated branches):
/// `HEAD` (branch switch, detached checkout), `packed-refs`, the loose ref file of the current
/// branch, and the reflog `logs/HEAD`. The reflog is per worktree and is appended on every commit,
/// amend, reset and checkout of this checkout, which is what refreshes the hash when the branch
/// lives only in `packed-refs`. In a worktree `.git` is a file and the paths are in the per-worktree
/// or common git dir, so each one is asked from git.
/// Limit: with reflogs turned off and a packed-only branch, the hash can be stale until `HEAD` or
/// `packed-refs` changes. It affects only the version text.
fn bake_commit() {
    println!("cargo:rerun-if-env-changed=GITMEDUSSA_COMMIT");
    let from_env = env::var("GITMEDUSSA_COMMIT")
        .ok()
        .and_then(|v| short_hex(&v));
    let commit = from_env.or_else(|| {
        watch_git_files();
        git(&["rev-parse", "--short=7", "HEAD"]).and_then(|v| short_hex(&v))
    });
    if let Some(commit) = commit {
        println!("cargo:rustc-env=GITMEDUSSA_BUILD_COMMIT={commit}");
    }
}

/// The first 7 characters, lowercased, of `value` when it is 7 to 40 hex characters.
fn short_hex(value: &str) -> Option<String> {
    let value = value.trim();
    let valid = (7..=40).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| value[..7].to_ascii_lowercase())
}

/// Runs git in the crate's folder; `None` when git is missing or fails (a source archive).
fn git(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(env::var("CARGO_MANIFEST_DIR").ok()?)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn watch_git_files() {
    // `--git-path` prints a path relative to the current directory, so make it absolute.
    let watch = |what: &str| {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", what]) {
            if !std::path::Path::new(&path).exists() {
                return;
            }
            println!("cargo:rerun-if-changed={path}");
        }
    };
    watch("HEAD");
    watch("packed-refs");
    watch("logs/HEAD");
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&branch);
    }
}
