//! The safe builder for runs that read working files: `git status` and `git ls-files`.
//!
//! # Why they need their own builder
//!
//! When the stat data of a tracked file (its times, inode, size) no longer matches the index,
//! or the entry is "racily clean" (written in the same second as the index), Git reads the file
//! to compare it with the index. It reads it the way `git add` would, through the clean filter
//! of its `filter` attribute (`filter.<name>.clean` or `filter.<name>.process`): a program named
//! by the config. `read-cache.c` (`ie_modified`, `ce_modified_check_fs`, `ce_compare_data`)
//! calls `index_fd`, which converts through `convert_to_git` (`object-file.c` and `convert.c`
//! at v2.31.0). `git status`, `git diff` of the work tree and `git ls-files --modified` all go
//! this way. The safe diff options do not stop it.
//!
//! # What the builder does
//!
//! 1. It lists every filter driver the config defines, in every scope and every included file:
//!    one `git config -z --includes --get-regexp ^filter\.` run, each time a command is built.
//! 2. It overrides each with `filter.<name>.clean`, `.smudge` and `.process` empty and
//!    `.required` false. Git skips a filter whose command is empty (`apply_filter` in
//!    `convert.c` checks `cmd && *cmd`), and a required filter that does not run would make the
//!    run fail. The overrides go through `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>` and
//!    `GIT_CONFIG_VALUE_<n>` (Git 2.31.0): unlike `-c`, a pair is not split at `=`, so any
//!    driver name works. Command-line settings beat every config file.
//! 3. `status` gets `--ignore-submodules=dirty` right after the subcommand: Git still shows a
//!    submodule whose commit changed (it reads the submodule's `HEAD` itself) but never starts
//!    the child `git status` inside it that the other values start, which would read the
//!    submodule's own config and run its filters.
//! 4. Both get `--literal-pathspecs`, so a path is never read as a pattern.
//!
//! A caller may not add `--ignore-submodules` or `--recurse-submodules` (or an abbreviation)
//! nor set any `GIT_CONFIG*` variable: such a run is refused when it is started. A plain
//! [`Repository::command`] for `status` or `ls-files` is refused as well.
//!
//! If the config cannot be read, or the overrides would not fit in the environment, no command
//! is built: the read fails closed.
//!
//! **Residual gap.** A filter added to the config between the listing and the run is not
//! overridden. That needs someone writing to the config at that moment, which is beyond a
//! repository's own files.

use std::ffi::OsString;

use crate::error::{Error, Result};
use crate::git::{GitCommand, Repository};

/// A `git` subcommand that reads working files, for [`Repository::work_tree_command`]: the only
/// way the product starts one. See the module documentation of this file for the protection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkTreeSubcommand {
    /// `git status`.
    Status,
    /// `git ls-files`.
    LsFiles,
}

impl WorkTreeSubcommand {
    /// The name `git` knows it by.
    pub fn name(self) -> &'static str {
        match self {
            WorkTreeSubcommand::Status => "status",
            WorkTreeSubcommand::LsFiles => "ls-files",
        }
    }

    /// The builder's own options, right after the subcommand.
    pub(crate) fn own_args(self) -> &'static [&'static str] {
        match self {
            WorkTreeSubcommand::Status => &["--ignore-submodules=dirty"],
            WorkTreeSubcommand::LsFiles => &[],
        }
    }
}

/// The most bytes the overrides may take in the environment. Windows limits the whole block to
/// 32,767 characters; a config with so many filter drivers is refused rather than half covered.
const MAX_OVERRIDE_BYTES: usize = 16 * 1024;

/// How `core.autocrlf` is set: what Git does to line endings of a file without `text` or `eol`
/// attributes when it reads it into the index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AutoCrlf {
    /// Not set or false: no conversion.
    #[default]
    False,
    /// `true`: CRLF becomes LF for text files.
    True,
    /// `input`: the same on the way in.
    Input,
}

/// One filter driver the config defines (`filter.<name>.*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilterDriver {
    /// The name as written in the config (`[filter "<name>"]`), bytes.
    pub(crate) name: Vec<u8>,
    /// The last `clean` value is not empty.
    clean: bool,
    /// The last `process` value is not empty.
    process: bool,
}

impl FilterDriver {
    /// Whether Git would run a program for this driver when it reads a working file.
    pub(crate) fn converts_on_the_way_in(&self) -> bool {
        self.clean || self.process
    }
}

/// What the config says about converting working files: the filter drivers and
/// `core.autocrlf`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConversionConfig {
    pub(crate) drivers: Vec<FilterDriver>,
    pub(crate) autocrlf: AutoCrlf,
}

/// The keys [`ConversionConfig::read`] asks for.
const CONVERSION_KEYS: &str = r"^(filter\..+|core\.autocrlf)$";

impl ConversionConfig {
    /// Reads the filter drivers and `core.autocrlf` from every scope, includes followed.
    pub(crate) fn read(repo: &Repository) -> Result<ConversionConfig> {
        let cmd = repo.command().args([
            "config",
            "-z",
            "--includes",
            "--get-regexp",
            CONVERSION_KEYS,
        ]);
        match cmd.run() {
            Ok(out) => Ok(ConversionConfig::parse(&out)),
            // Exit code 1: no key matches.
            Err(Error::GitFailed {
                exit_code: Some(1), ..
            }) => Ok(ConversionConfig::default()),
            Err(e) => Err(e),
        }
    }

    /// Parses `git config -z --get-regexp` output: records ending in NUL, each `key\nvalue` or
    /// `key` alone (a key without a value, which Git reads as true).
    pub(crate) fn parse(out: &[u8]) -> ConversionConfig {
        let mut config = ConversionConfig::default();
        for record in out.split(|&b| b == 0).filter(|r| !r.is_empty()) {
            let (key, value) = match record.iter().position(|&b| b == b'\n') {
                Some(at) => (&record[..at], Some(&record[at + 1..])),
                None => (record, None),
            };
            if key.eq_ignore_ascii_case(b"core.autocrlf") {
                config.autocrlf = parse_autocrlf(value);
                continue;
            }
            let Some(rest) = key.strip_prefix(b"filter.") else {
                continue;
            };
            let Some(dot) = rest.iter().rposition(|&b| b == b'.') else {
                continue;
            };
            let (name, variable) = (&rest[..dot], &rest[dot + 1..]);
            let index = match config.drivers.iter().position(|d| d.name == name) {
                Some(index) => index,
                None => {
                    config.drivers.push(FilterDriver {
                        name: name.to_vec(),
                        clean: false,
                        process: false,
                    });
                    config.drivers.len() - 1
                }
            };
            let set = value.is_some_and(|v| !v.is_empty());
            let driver = &mut config.drivers[index];
            if variable.eq_ignore_ascii_case(b"clean") {
                driver.clean = set;
            } else if variable.eq_ignore_ascii_case(b"process") {
                driver.process = set;
            }
        }
        config
    }

    /// The driver called `name`, if the config defines one.
    pub(crate) fn driver(&self, name: &[u8]) -> Option<&FilterDriver> {
        self.drivers.iter().find(|d| d.name == name)
    }

    /// The `GIT_CONFIG_COUNT` environment that switches every driver off. Fails if a name cannot
    /// be passed to this system's environment or the whole does not fit.
    pub(crate) fn neutralising_env(&self) -> Result<Vec<(OsString, OsString)>> {
        let mut pairs: Vec<(OsString, OsString)> = vec![(
            OsString::from("core.useBuiltinFSMonitor"),
            OsString::from("false"),
        )];
        for driver in &self.drivers {
            for (variable, value) in [
                ("clean", ""),
                ("smudge", ""),
                ("process", ""),
                ("required", "false"),
            ] {
                let mut key = b"filter.".to_vec();
                key.extend_from_slice(&driver.name);
                key.push(b'.');
                key.extend_from_slice(variable.as_bytes());
                pairs.push((os_string(key)?, OsString::from(value)));
            }
        }
        let mut env = vec![(
            OsString::from("GIT_CONFIG_COUNT"),
            OsString::from(pairs.len().to_string()),
        )];
        let mut bytes = 0;
        for (i, (key, value)) in pairs.into_iter().enumerate() {
            bytes += key.len() + value.len() + 40;
            env.push((OsString::from(format!("GIT_CONFIG_KEY_{i}")), key));
            env.push((OsString::from(format!("GIT_CONFIG_VALUE_{i}")), value));
        }
        if bytes > MAX_OVERRIDE_BYTES {
            let longest = self.drivers.iter().map(|d| d.name.len()).max().unwrap_or(0);
            // One driver takes four settings of about 40 bytes plus its name each.
            let detail = if longest * 4 > MAX_OVERRIDE_BYTES / 2 {
                format!(
                    "the repository's config names a filter driver {longest} bytes long, too \
                     long to switch off safely"
                )
            } else {
                format!(
                    "the repository's config defines {} filter drivers, too many to switch off \
                     safely",
                    self.drivers.len()
                )
            };
            return Err(Error::GitIo {
                command: "git config".to_string(),
                detail,
            });
        }
        Ok(env)
    }
}

/// `core.autocrlf`: `input`, or a Git boolean (a key without a value is true).
fn parse_autocrlf(value: Option<&[u8]>) -> AutoCrlf {
    let Some(value) = value else {
        return AutoCrlf::True;
    };
    let value = String::from_utf8_lossy(value).to_ascii_lowercase();
    match value.as_str() {
        "input" => AutoCrlf::Input,
        "true" | "yes" | "on" => AutoCrlf::True,
        other => match other.parse::<i64>() {
            Ok(n) if n != 0 => AutoCrlf::True,
            _ => AutoCrlf::False,
        },
    }
}

/// Config key bytes as an environment value.
fn os_string(bytes: Vec<u8>) -> Result<OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(OsString::from_vec(bytes))
    }
    #[cfg(not(unix))]
    {
        String::from_utf8(bytes)
            .map(OsString::from)
            .map_err(|_| Error::GitIo {
                command: "git config".to_string(),
                detail: "a filter driver's name is not UTF-8".to_string(),
            })
    }
}

impl Repository {
    /// A run of `status` or `ls-files` on this repository (see [`Repository::command`]) that can
    /// never start a clean or process filter named by any config, nor anything inside a
    /// submodule. This is the only way the product starts these subcommands: a plain
    /// [`Repository::command`] for one of them is refused when it is started.
    ///
    /// Costs one short `git config` run, to list the filter drivers. Fails when that run fails
    /// or the overrides do not fit in the environment. See the module documentation of
    /// `git/work_tree.rs` for the protection and its one residual gap.
    pub fn work_tree_command(&self, subcommand: WorkTreeSubcommand) -> Result<GitCommand> {
        let config = ConversionConfig::read(self)?;
        self.work_tree_command_with(subcommand, &config)
    }

    /// [`Repository::work_tree_command`] with a config already read.
    pub(crate) fn work_tree_command_with(
        &self,
        subcommand: WorkTreeSubcommand,
        config: &ConversionConfig,
    ) -> Result<GitCommand> {
        let env = config.neutralising_env()?;
        Ok(self
            .command()
            .global_arg("--literal-pathspecs")
            .arg(subcommand.name())
            .args(subcommand.own_args())
            .work_tree_safe(subcommand.own_args().len(), env))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drivers_and_autocrlf_are_parsed_last_value_wins() {
        let out = b"filter.lfs.clean\ngit-lfs clean -- %f\0filter.lfs.required\ntrue\0\
                    filter.Odd=na.me.process\nprog\0filter.only.smudge\ncat\0\
                    filter.off.clean\nx\0filter.off.clean\n\0core.autocrlf\ninput\0\
                    filter.flag.required\0";
        let config = ConversionConfig::parse(out);
        let names: Vec<&[u8]> = config.drivers.iter().map(|d| d.name.as_slice()).collect();
        assert_eq!(names, [&b"lfs"[..], b"Odd=na.me", b"only", b"off", b"flag"]);
        assert!(config.driver(b"lfs").unwrap().converts_on_the_way_in());
        assert!(config
            .driver(b"Odd=na.me")
            .unwrap()
            .converts_on_the_way_in());
        assert!(!config.driver(b"only").unwrap().converts_on_the_way_in());
        assert!(!config.driver(b"off").unwrap().converts_on_the_way_in());
        assert!(config.driver(b"missing").is_none());
        assert_eq!(config.autocrlf, AutoCrlf::Input);
    }

    #[test]
    fn autocrlf_values_follow_git_booleans() {
        for (value, want) in [
            (Some(&b"true"[..]), AutoCrlf::True),
            (Some(b"Yes"), AutoCrlf::True),
            (Some(b"1"), AutoCrlf::True),
            (None, AutoCrlf::True),
            (Some(b"input"), AutoCrlf::Input),
            (Some(b"false"), AutoCrlf::False),
            (Some(b"0"), AutoCrlf::False),
            (Some(b""), AutoCrlf::False),
        ] {
            assert_eq!(parse_autocrlf(value), want, "{value:?}");
        }
    }

    #[test]
    fn the_environment_switches_every_driver_off() {
        let config = ConversionConfig::parse(b"filter.a=b.clean\nx\0");
        let env = config.neutralising_env().unwrap();
        let text: Vec<String> = env
            .iter()
            .map(|(k, v)| format!("{}={}", k.to_string_lossy(), v.to_string_lossy()))
            .collect();
        assert_eq!(
            text,
            [
                "GIT_CONFIG_COUNT=5",
                "GIT_CONFIG_KEY_0=core.useBuiltinFSMonitor",
                "GIT_CONFIG_VALUE_0=false",
                "GIT_CONFIG_KEY_1=filter.a=b.clean",
                "GIT_CONFIG_VALUE_1=",
                "GIT_CONFIG_KEY_2=filter.a=b.smudge",
                "GIT_CONFIG_VALUE_2=",
                "GIT_CONFIG_KEY_3=filter.a=b.process",
                "GIT_CONFIG_VALUE_3=",
                "GIT_CONFIG_KEY_4=filter.a=b.required",
                "GIT_CONFIG_VALUE_4=false",
            ]
        );
    }

    #[test]
    fn too_many_drivers_fail_closed() {
        let mut out = Vec::new();
        for i in 0..400 {
            out.extend_from_slice(format!("filter.driver-number-{i}.clean\nx\0").as_bytes());
        }
        let config = ConversionConfig::parse(&out);
        let err = config.neutralising_env().unwrap_err().to_string();
        assert!(err.contains("400 filter drivers"), "{err}");
    }

    #[test]
    fn a_driver_name_too_long_fails_closed_and_says_so() {
        let name = "n".repeat(10_000);
        let config = ConversionConfig::parse(format!("filter.{name}.clean\nx\0").as_bytes());
        let err = config.neutralising_env().unwrap_err().to_string();
        assert!(err.contains("10000 bytes long"), "{err}");
        assert!(!err.contains("too many"), "{err}");
    }
}
