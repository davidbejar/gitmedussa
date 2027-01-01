//! Finding the `git` program.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The file name of the program on this system.
const GIT_FILE_NAME: &str = if cfg!(windows) { "git.exe" } else { "git" };

/// Finds the `git` program and returns its absolute path. Does not run it (see
/// [`Git::start`](crate::Git::start) for the version check).
///
/// - With `explicit` (a path the caller chose; 0.5.1 has no setting for it and the application
///   passes `None`): that file, or [`Error::GitNotFound`] if it is not a file.
/// - Otherwise the first `git` in the folders of `PATH`, skipping relative and empty entries so
///   that a `git` in the working folder (perhaps a repository someone else made) is never picked.
///   On macOS a file must also be executable.
/// - On Windows, when `PATH` has none, where Git for Windows' installer puts it:
///   `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%` and, for
///   a per-user install, `%LOCALAPPDATA%\Programs`.
/// - Nothing found: [`Error::GitNotFound`].
///
/// A Mac app started from the Finder gets the short system `PATH`
/// (`/usr/bin:/bin:/usr/sbin:/sbin`), so it finds Apple's `/usr/bin/git`, not one installed with
/// Homebrew. 0.5.1 has no setting for a path of the user's own; `explicit` is how a caller picks
/// another.
pub fn find_git(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return if is_runnable(path) {
            Ok(std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
        } else {
            Err(Error::GitNotFound)
        };
    }
    if let Some(found) = search_path(std::env::var_os("PATH").as_deref(), GIT_FILE_NAME) {
        return Ok(found);
    }
    if cfg!(windows) {
        if let Some(found) = windows_install_candidates(|name| std::env::var_os(name))
            .into_iter()
            .find(|c| is_runnable(c))
        {
            return Ok(found);
        }
    }
    Err(Error::GitNotFound)
}

/// The first runnable `file_name` in the absolute folders of a PATH value.
fn search_path(path_var: Option<&OsStr>, file_name: &str) -> Option<PathBuf> {
    std::env::split_paths(path_var?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(file_name))
        .find(|candidate| is_runnable(candidate))
}

/// A regular file (following links) that, on macOS, has an execute bit.
fn is_runnable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && has_execute_bit(&meta))
}

#[cfg(unix)]
fn has_execute_bit(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn has_execute_bit(_meta: &std::fs::Metadata) -> bool {
    true
}

/// Where Git for Windows installs itself, from the environment: `Git\cmd\git.exe` under the
/// 64-bit and the 32-bit program folders (the installer's default is the common program folder)
/// and under `%LOCALAPPDATA%\Programs` (an install without administrator rights). Duplicates
/// are dropped; missing variables are skipped.
fn windows_install_candidates(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    for name in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(value) = var(name) {
            bases.push(PathBuf::from(value));
        }
    }
    if let Some(local) = var("LOCALAPPDATA") {
        bases.push(Path::new(&local).join("Programs"));
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in bases {
        let candidate = base.join("Git").join("cmd").join("git.exe");
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str) -> Dir {
            let path = std::env::temp_dir()
                .join(format!("gitmedussa-locate-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Dir(path)
        }

        fn with_file(self, name: &str) -> Dir {
            let file = self.0.join(name);
            std::fs::write(&file, b"").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            self
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn path_var(dirs: &[&Path]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn the_first_folder_on_path_with_git_wins() {
        let empty = Dir::new("empty");
        let first = Dir::new("first").with_file("git-test");
        let second = Dir::new("second").with_file("git-test");
        let var = path_var(&[&empty.0, &first.0, &second.0]);
        assert_eq!(
            search_path(Some(&var), "git-test"),
            Some(first.0.join("git-test"))
        );
    }

    #[test]
    fn relative_and_empty_path_entries_are_skipped() {
        // A relative entry would be looked up from the working folder, which may be a
        // repository someone else made: never run a `git` from there.
        let here = Dir::new("relative").with_file("git-test");
        let var = OsString::from(if cfg!(windows) {
            ".;;relative"
        } else {
            ".::relative"
        });
        let old = std::env::current_dir().unwrap();
        // Only this test changes the working folder, and it restores it at once.
        std::env::set_current_dir(&here.0).unwrap();
        let found = search_path(Some(&var), "git-test");
        std::env::set_current_dir(old).unwrap();
        assert_eq!(found, None);
    }

    #[test]
    fn a_folder_named_git_is_not_the_program() {
        let dir = Dir::new("folder-named-git");
        std::fs::create_dir(dir.0.join("git-test")).unwrap();
        let var = path_var(&[&dir.0]);
        assert_eq!(search_path(Some(&var), "git-test"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_run_is_skipped() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Dir::new("not-executable");
        let file = dir.0.join("git-test");
        std::fs::write(&file, b"").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let var = path_var(&[&dir.0]);
        assert_eq!(search_path(Some(&var), "git-test"), None);
    }

    #[test]
    fn no_path_finds_nothing() {
        assert_eq!(search_path(None, "git-test"), None);
    }

    #[test]
    fn git_for_windows_is_looked_for_where_its_installer_puts_it() {
        let var = |name: &str| -> Option<OsString> {
            match name {
                "ProgramW6432" => Some(r"C:\Program Files".into()),
                "ProgramFiles" => Some(r"C:\Program Files".into()),
                "ProgramFiles(x86)" => Some(r"C:\Program Files (x86)".into()),
                "LOCALAPPDATA" => Some(r"C:\Users\me\AppData\Local".into()),
                _ => None,
            }
        };
        let expected: Vec<PathBuf> = [
            PathBuf::from(r"C:\Program Files"),
            PathBuf::from(r"C:\Program Files (x86)"),
            Path::new(r"C:\Users\me\AppData\Local").join("Programs"),
        ]
        .iter()
        .map(|base| base.join("Git").join("cmd").join("git.exe"))
        .collect();
        assert_eq!(windows_install_candidates(var), expected);
    }

    #[test]
    fn missing_variables_give_fewer_candidates() {
        let var = |name: &str| -> Option<OsString> {
            (name == "ProgramFiles").then(|| OsString::from(r"D:\Apps"))
        };
        assert_eq!(
            windows_install_candidates(var),
            vec![
                Path::new(r"D:\Apps")
                    .join("Git")
                    .join("cmd")
                    .join("git.exe")
            ]
        );
    }
}
