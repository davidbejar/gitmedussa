//! Where the settings file lives: the per-user application folder of each system.
//!
//! - macOS: `~/Library/Application Support/gitMedussa`, from the `HOME` variable.
//! - Windows: `%APPDATA%\gitMedussa`.
//! - Other systems (not products, but the code builds there): `$XDG_CONFIG_HOME/gitMedussa`, or
//!   `~/.config/gitMedussa`.
//!
//! The variable `GITMEDUSSA_SETTINGS_DIR`, when it is set and not empty, names the folder instead
//! (on every system). Tests and the benchmark use it so that they never read or write the
//! settings of the person running them.
//!
//! The lookups are passed in, so a test never reads the real environment. A variable that is
//! missing, empty or (for the system folders) not an absolute path gives no folder; the store
//! then works in memory only.

use std::ffi::OsString;
use std::path::PathBuf;

/// The name of the folder inside the per-user application folder.
pub const FOLDER_NAME: &str = "gitMedussa";

/// The name of the settings file inside the folder.
pub const FILE_NAME: &str = "settings.txt";

/// The environment variable that overrides the folder.
pub const OVERRIDE_VAR: &str = "GITMEDUSSA_SETTINGS_DIR";

/// The systems the folder is resolved for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// macOS.
    MacOs,
    /// Windows.
    Windows,
    /// Anything else.
    Other,
}

impl Platform {
    /// The system this program was built for.
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Other
        }
    }
}

/// The settings folder for `platform`, with `var` looking up environment variables. `None` if it
/// cannot be told. Nothing is created or read from the disk.
pub fn resolve_folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let non_empty = |name: &str| var(name).filter(|value| !value.is_empty());
    if let Some(dir) = non_empty(OVERRIDE_VAR) {
        return Some(PathBuf::from(dir));
    }
    let absolute = |name: &str| {
        non_empty(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    match platform {
        Platform::MacOs => absolute("HOME").map(|home| {
            home.join("Library")
                .join("Application Support")
                .join(FOLDER_NAME)
        }),
        Platform::Windows => absolute("APPDATA").map(|dir| dir.join(FOLDER_NAME)),
        Platform::Other => absolute("XDG_CONFIG_HOME")
            .map(|dir| dir.join(FOLDER_NAME))
            .or_else(|| absolute("HOME").map(|home| home.join(".config").join(FOLDER_NAME))),
    }
}

/// [`resolve_folder`] for this system and the real environment.
pub fn default_folder() -> Option<PathBuf> {
    resolve_folder(Platform::current(), |name| std::env::var_os(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn abs(name: &str) -> OsString {
        if cfg!(windows) {
            OsString::from(format!("C:\\{name}"))
        } else {
            OsString::from(format!("/{name}"))
        }
    }

    fn env<'a>(pairs: &'a [(&'a str, OsString)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        let map: HashMap<&str, OsString> = pairs.iter().map(|(k, v)| (*k, v.clone())).collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn macos_uses_application_support_under_the_home_folder() {
        let home = abs("home");
        let got = resolve_folder(Platform::MacOs, env(&[("HOME", home.clone())]));
        let want = PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("gitMedussa");
        assert_eq!(got, Some(want));
    }

    #[test]
    fn windows_uses_appdata() {
        let appdata = abs("appdata");
        let got = resolve_folder(Platform::Windows, env(&[("APPDATA", appdata.clone())]));
        assert_eq!(got, Some(PathBuf::from(appdata).join("gitMedussa")));
    }

    #[test]
    fn other_systems_use_xdg_config_home_then_dot_config() {
        let xdg = abs("xdg");
        let got = resolve_folder(Platform::Other, env(&[("XDG_CONFIG_HOME", xdg.clone())]));
        assert_eq!(got, Some(PathBuf::from(xdg).join("gitMedussa")));
        let home = abs("home");
        let got = resolve_folder(Platform::Other, env(&[("HOME", home.clone())]));
        assert_eq!(
            got,
            Some(PathBuf::from(home).join(".config").join("gitMedussa"))
        );
    }

    #[test]
    fn each_system_reads_only_its_own_variable() {
        let all = [("HOME", abs("home")), ("APPDATA", abs("appdata"))];
        let mac = resolve_folder(Platform::MacOs, env(&all)).unwrap();
        assert!(mac.starts_with(abs("home")));
        let win = resolve_folder(Platform::Windows, env(&all)).unwrap();
        assert!(win.starts_with(abs("appdata")));
        assert_eq!(
            resolve_folder(Platform::MacOs, env(&[("APPDATA", abs("a"))])),
            None
        );
        assert_eq!(
            resolve_folder(Platform::Windows, env(&[("HOME", abs("h"))])),
            None
        );
    }

    #[test]
    fn a_missing_empty_or_relative_variable_gives_no_folder() {
        assert_eq!(resolve_folder(Platform::MacOs, env(&[])), None);
        assert_eq!(
            resolve_folder(Platform::MacOs, env(&[("HOME", OsString::new())])),
            None
        );
        assert_eq!(
            resolve_folder(Platform::MacOs, env(&[("HOME", "relative/home".into())])),
            None
        );
        assert_eq!(
            resolve_folder(Platform::Windows, env(&[("APPDATA", "rel".into())])),
            None
        );
        assert_eq!(resolve_folder(Platform::Other, env(&[])), None);
    }

    #[test]
    fn the_override_wins_on_every_system() {
        let dir = abs("elsewhere");
        for platform in [Platform::MacOs, Platform::Windows, Platform::Other] {
            let got = resolve_folder(
                platform,
                env(&[
                    (OVERRIDE_VAR, dir.clone()),
                    ("HOME", abs("home")),
                    ("APPDATA", abs("appdata")),
                ]),
            );
            assert_eq!(got, Some(PathBuf::from(&dir)), "{platform:?}");
        }
    }

    #[test]
    fn an_empty_override_is_ignored() {
        let got = resolve_folder(
            Platform::MacOs,
            env(&[(OVERRIDE_VAR, OsString::new()), ("HOME", abs("home"))]),
        );
        assert!(got.unwrap().ends_with("gitMedussa"));
    }

    #[test]
    fn the_file_is_a_plain_name_inside_the_folder() {
        assert!(!FILE_NAME.contains(['/', '\\']));
        assert!(!FOLDER_NAME.contains(['/', '\\']));
    }
}
