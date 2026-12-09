//! What the config says about converting working files (the filter drivers and
//! `core.autocrlf`), and the environment that switches every filter driver off for the typed
//! runs that read working files: `git status` and `git ls-files`.
//!
//! # Why those runs need it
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
//! # What the typed runs do
//!
//! 1. [`ConversionConfig::read`] lists every filter driver the config defines, in every scope
//!    and every included file: one `git config -z --includes --get-regexp` run. A
//!    [`ConversionConfig`] can only come from that run, so a working-tree run always gets the
//!    real list.
//! 2. [`ConversionConfig::neutralising_env`] overrides each driver with
//!    `filter.<name>.clean`, `.smudge` and `.process` empty and `.required` false. Git skips a
//!    filter whose command is empty (`apply_filter` in `convert.c` checks `cmd && *cmd`), and a
//!    required filter that does not run would make the run fail. The overrides go through
//!    `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>` (Git 2.31.0): unlike
//!    `-c`, a pair is not split at `=`, so any driver name works. Command-line settings beat
//!    every config file. A driver's name is repository data, but it can only end up inside a
//!    key that switches that driver off.
//! 3. `status` gets `--ignore-submodules=dirty` right after the subcommand: Git still shows a
//!    submodule whose commit changed (it reads the submodule's `HEAD` itself) but never starts
//!    the child `git status` inside it that the other values start, which would read the
//!    submodule's own config and run its filters.
//! 4. Both get `--literal-pathspecs`, so a path is never read as a pattern.
//!
//! If the config cannot be read, or the overrides would not fit in the environment, no run
//! starts: the read fails closed.
//!
//! **Residual gap.** A filter added to the config between the listing and the run is not
//! overridden. That needs someone writing to the config at that moment, which is beyond a
//! repository's own files.

use std::ffi::OsString;

use crate::error::{Error, Result};
use crate::git::{Repository, Run};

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
/// `core.autocrlf`; and, read in the same run, `core.ignoreCase`.
///
/// Made only by [`ConversionConfig::read`] (and, in the engine's tests, by its parser): the
/// working-tree runs take one as the proof that the config was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConversionConfig {
    drivers: Vec<FilterDriver>,
    autocrlf: AutoCrlf,
    ignore_case: IgnoreCase,
}

/// How `core.ignoreCase` is set, as the conversion config read found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum IgnoreCase {
    /// Not set: false, Git's default.
    #[default]
    NotSet,
    /// The last value, as Git reads a boolean.
    Set(bool),
    /// The first value Git refuses as a boolean. Git reads every value, so one such value fails
    /// `git config --type=bool --get` whatever follows it.
    Refused(Vec<u8>),
}

impl ConversionConfig {
    /// Reads the filter drivers, `core.autocrlf` and `core.ignoreCase` from every scope,
    /// includes followed.
    pub(crate) fn read(repo: &Repository) -> Result<ConversionConfig> {
        match repo.run(Run::ConversionConfig) {
            Ok(out) => Ok(ConversionConfig::parse(&out)),
            // Exit code 1: no key matches.
            Err(Error::GitFailed {
                exit_code: Some(1), ..
            }) => Ok(ConversionConfig::parse(b"")),
            Err(e) => Err(e),
        }
    }

    /// Parses `git config -z --get-regexp` output: records ending in NUL, each `key\nvalue` or
    /// `key` alone (a key without a value, which Git reads as true).
    pub(super) fn parse(out: &[u8]) -> ConversionConfig {
        let mut config = ConversionConfig {
            drivers: Vec::new(),
            autocrlf: AutoCrlf::False,
            ignore_case: IgnoreCase::NotSet,
        };
        for record in out.split(|&b| b == 0).filter(|r| !r.is_empty()) {
            let (key, value) = match record.iter().position(|&b| b == b'\n') {
                Some(at) => (&record[..at], Some(&record[at + 1..])),
                None => (record, None),
            };
            if key.eq_ignore_ascii_case(b"core.autocrlf") {
                config.autocrlf = parse_autocrlf(value);
                continue;
            }
            if key.eq_ignore_ascii_case(b"core.ignorecase") {
                if !matches!(config.ignore_case, IgnoreCase::Refused(_)) {
                    config.ignore_case = match git_bool(value) {
                        Some(value) => IgnoreCase::Set(value),
                        None => IgnoreCase::Refused(value.unwrap_or_default().to_vec()),
                    };
                }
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

    /// How `core.autocrlf` is set.
    pub(crate) fn autocrlf(&self) -> AutoCrlf {
        self.autocrlf
    }

    /// The effective `core.ignoreCase`, as `git config --type=bool --get core.ignorecase` gives
    /// it: not set is false, Git's default. A value Git refuses as a boolean is the error that
    /// command gives. Only this fails: the rest of the read stays usable, since the other runs
    /// do not need the value.
    pub(crate) fn ignore_case(&self) -> Result<bool> {
        match &self.ignore_case {
            IgnoreCase::NotSet => Ok(false),
            IgnoreCase::Set(value) => Ok(*value),
            IgnoreCase::Refused(value) => Err(Error::git_failed(
                "git config",
                Some(128),
                &format!(
                    "fatal: bad boolean config value '{}' for 'core.ignorecase'",
                    String::from_utf8_lossy(value)
                ),
            )),
        }
    }

    /// Whether any driver would run a program when Git reads a working file.
    pub(crate) fn any_converts_on_the_way_in(&self) -> bool {
        self.drivers.iter().any(|d| d.converts_on_the_way_in())
    }

    /// The driver called `name`, if the config defines one.
    pub(crate) fn driver(&self, name: &[u8]) -> Option<&FilterDriver> {
        self.drivers.iter().find(|d| d.name == name)
    }

    /// The `GIT_CONFIG_COUNT` environment that switches every driver off. Fails if a name cannot
    /// be passed to this system's environment or the whole does not fit.
    pub(super) fn neutralising_env(&self) -> Result<Vec<(OsString, OsString)>> {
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

/// A config value as Git reads a boolean (`git_parse_maybe_bool` in Git's `parse.c`): `None` for
/// a value Git refuses. A key without a value is true and an empty value false; then `true`,
/// `yes`, `on`, `false`, `no` and `off` in any case; otherwise an `int` (see [`git_int`]), true
/// when it is not zero.
fn git_bool(value: Option<&[u8]>) -> Option<bool> {
    let Some(value) = value else {
        return Some(true);
    };
    if value.is_empty() {
        return Some(false);
    }
    let is = |word: &[u8]| value.eq_ignore_ascii_case(word);
    if is(b"true") || is(b"yes") || is(b"on") {
        return Some(true);
    }
    if is(b"false") || is(b"no") || is(b"off") {
        return Some(false);
    }
    git_int(value).map(|n| n != 0)
}

/// A config value as Git reads an `int` (`git_parse_signed` in Git's `parse.c`): a number as C's
/// `strtoimax` reads it with base 0 (leading blanks, a sign, `0x` for hex, a leading `0` for
/// octal), then nothing, or one unit `k`, `m` or `g` in any case (times 1024, 1024^2,
/// 1024^3), and the result inside a 32-bit `int`. `None` for anything else.
fn git_int(value: &[u8]) -> Option<i64> {
    let mut at = 0;
    // `isspace` in the C locale, which every run gets (`LC_ALL=C`).
    while value
        .get(at)
        .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
    {
        at += 1;
    }
    let negative = match value.get(at) {
        Some(b'-') => {
            at += 1;
            true
        }
        Some(b'+') => {
            at += 1;
            false
        }
        _ => false,
    };
    // `0x` counts as a prefix only when a hex digit follows; else the `0` is a number of its
    // own and the `x` is what comes after it.
    let hex = value.get(at) == Some(&b'0')
        && value.get(at + 1).is_some_and(|b| b | 0x20 == b'x')
        && value.get(at + 2).is_some_and(u8::is_ascii_hexdigit);
    let radix = if hex {
        at += 2;
        16
    } else if value.get(at) == Some(&b'0') {
        8
    } else {
        10
    };
    let digits = value[at..]
        .iter()
        .take_while(|b| (**b as char).is_digit(radix))
        .count();
    if digits == 0 {
        return None;
    }
    // Past `intmax_t` is out of range, as is anything past an `int` below.
    let mut magnitude: i128 = 0;
    for &b in &value[at..at + digits] {
        let digit = (b as char).to_digit(radix)?;
        magnitude = magnitude * i128::from(radix) + i128::from(digit);
        if magnitude > 1 << 63 {
            return None;
        }
    }
    let number = if negative { -magnitude } else { magnitude };
    let number = i64::try_from(number).ok()?;
    let unit = &value[at + digits..];
    let factor: i64 = match unit {
        b"" => 1,
        b"k" | b"K" => 1 << 10,
        b"m" | b"M" => 1 << 20,
        b"g" | b"G" => 1 << 30,
        _ => return None,
    };
    let max = i64::from(i32::MAX);
    if (number < 0 && (-max - 1) / factor > number) || (number > 0 && max / factor < number) {
        return None;
    }
    Some(number * factor)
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

    /// What `ignore_case` gives for `core.ignorecase` set once to `value` (`None`: a key without
    /// a value).
    fn ignore_case_of(value: Option<&[u8]>) -> Result<bool> {
        let mut out = b"core.ignorecase".to_vec();
        if let Some(value) = value {
            out.push(b'\n');
            out.extend_from_slice(value);
        }
        out.push(0);
        ConversionConfig::parse(&out).ignore_case()
    }

    /// The error Git gives for a value it refuses as a boolean.
    fn refused(value: &str) -> Error {
        Error::git_failed(
            "git config",
            Some(128),
            &format!("fatal: bad boolean config value '{value}' for 'core.ignorecase'"),
        )
    }

    /// Values and what Git 2.54 makes of them with `git config --type=bool`: its words, any case;
    /// an empty value is false and a key without one true; otherwise an `int` as `strtoimax`
    /// reads it (leading blanks, a sign, `0x` hex, `0` octal), with a unit `k`, `m` or `g`, in
    /// the range of a 32-bit `int`. Anything else is refused.
    const BOOLEANS: &[(&str, Option<bool>)] = &[
        ("true", Some(true)),
        ("TRUE", Some(true)),
        ("yes", Some(true)),
        ("On", Some(true)),
        ("false", Some(false)),
        ("No", Some(false)),
        ("oFF", Some(false)),
        ("", Some(false)),
        ("1", Some(true)),
        ("0", Some(false)),
        ("-0", Some(false)),
        ("+1", Some(true)),
        ("2", Some(true)),
        ("-1", Some(true)),
        ("0x10", Some(true)),
        ("0X1", Some(true)),
        ("0x0", Some(false)),
        ("-0x10", Some(true)),
        ("010", Some(true)),
        ("00", Some(false)),
        ("1k", Some(true)),
        ("1K", Some(true)),
        ("0k", Some(false)),
        ("1m", Some(true)),
        ("1G", Some(true)),
        (" 1", Some(true)),
        ("\t0", Some(false)),
        ("2147483647", Some(true)),
        ("2097151k", Some(true)),
        ("2047m", Some(true)),
        ("1g", Some(true)),
        ("maybe", None),
        ("truee", None),
        ("0x", None),
        ("0xg", None),
        ("08", None),
        ("1t", None),
        ("1kb", None),
        ("1.0", None),
        ("1 ", None),
        (" ", None),
        ("+", None),
        ("-", None),
        ("k", None),
        ("2147483648", None),
        ("-2147483649", None),
        ("2097152k", None),
        ("2048m", None),
        ("2g", None),
        ("99999999999999999999999", None),
        ("-99999999999999999999999", None),
    ];

    #[test]
    fn core_ignore_case_is_read_as_git_reads_a_boolean() {
        for (value, want) in BOOLEANS {
            let got = ignore_case_of(Some(value.as_bytes()));
            match want {
                Some(want) => assert_eq!(got, Ok(*want), "{value:?}"),
                None => assert_eq!(got, Err(refused(value)), "{value:?}"),
            }
        }
        // `int` bounds as Git 2.54 checks them (older Git refuses the lowest value).
        assert_eq!(ignore_case_of(Some(b"-2147483648")), Ok(true));
        assert_eq!(ignore_case_of(Some(b"-2097152k")), Ok(true));
        assert_eq!(
            ignore_case_of(Some(b"-2097153k")),
            Err(refused("-2097153k"))
        );
        // A key without a value is true; not set is false, Git's default.
        assert_eq!(ignore_case_of(None), Ok(true));
        assert_eq!(ConversionConfig::parse(b"").ignore_case(), Ok(false));
        assert_eq!(
            ConversionConfig::parse(b"core.autocrlf\ntrue\0").ignore_case(),
            Ok(false)
        );
    }

    #[test]
    fn the_last_value_of_core_ignore_case_wins_unless_one_is_refused() {
        let parse = |out: &[u8]| ConversionConfig::parse(out).ignore_case();
        assert_eq!(
            parse(b"core.ignorecase\ntrue\0core.ignorecase\nfalse\0"),
            Ok(false)
        );
        assert_eq!(parse(b"core.ignorecase\nno\0core.ignorecase\0"), Ok(true));
        // Git reads every value, so one it refuses fails the read wherever it is; the first
        // one it meets is the one it names.
        assert_eq!(
            parse(b"core.ignorecase\nmaybe\0core.ignorecase\ntrue\0"),
            Err(refused("maybe"))
        );
        assert_eq!(
            parse(b"core.ignorecase\ntrue\0core.ignorecase\nmaybe\0core.ignorecase\nperhaps\0"),
            Err(refused("maybe"))
        );
    }

    #[test]
    fn a_refused_core_ignore_case_does_not_fail_the_conversion_config() {
        let config = ConversionConfig::parse(
            b"filter.lfs.clean\ngit-lfs clean\0core.ignorecase\nmaybe\0core.autocrlf\ninput\0",
        );
        assert!(config.driver(b"lfs").unwrap().converts_on_the_way_in());
        assert_eq!(config.autocrlf(), AutoCrlf::Input);
        assert!(config.neutralising_env().is_ok());
        assert!(config.ignore_case().is_err());
    }

    /// The parse against Git itself: each value is set in a real repository and read by the
    /// conversion read, and the answer must be what `git config --type=bool --get` says. The
    /// lowest `int` values are left out: Git versions disagree about them.
    #[test]
    fn core_ignore_case_reads_as_the_installed_git_reads_it() {
        use crate::git::Git;
        use crate::test_support::{git, git_lenient, TempDir};
        let dir = TempDir::new("ignore-case-against-git");
        let root = dir.path().join("r");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, ["init", "-q"]);
        // Git refuses to open a repository with a value it refuses, so it is opened first.
        let repo = Git::start(None).unwrap().open(&root).unwrap();
        let git_says = || -> Option<bool> {
            let (ok, out) = git_lenient(
                &root,
                [
                    "config",
                    "--includes",
                    "--type=bool",
                    "--get",
                    "core.ignorecase",
                ],
            );
            ok.then(|| out.trim() == "true")
        };
        for (value, _) in BOOLEANS {
            let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
            git(&root, ["config", "core.ignorecase", value]);
            let ours = ConversionConfig::read(&repo).unwrap().ignore_case();
            match git_says() {
                Some(git) => assert_eq!(ours, Ok(git), "{value:?}"),
                None => assert_eq!(ours, Err(refused(value)), "{value:?}"),
            }
        }
        let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
        assert_eq!(git_says(), None, "not set");
        assert_eq!(
            ConversionConfig::read(&repo).unwrap().ignore_case(),
            Ok(false)
        );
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
