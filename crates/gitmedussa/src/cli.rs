//! The command line: `--version` and the bench modes. Pure, so it is tested without GPUI.

use crate::StartState;
use crate::bench::{REPO_SCENARIOS_READY, RepoUse, SCENARIOS, ScenarioDef};
use gitmedussa_core::{PRODUCT_NAME, VERSION};
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

/// What was asked for on the command line.
#[derive(Debug)]
pub enum Command {
    /// The normal application: no arguments, or one folder path to open.
    Run {
        /// The folder to open at start-up, as given (not yet made absolute).
        path: Option<PathBuf>,
    },
    /// `--version`: print the version and exit, without a window.
    Version,
    /// `--bench <scenario> ...`: the normal application, measured.
    Bench(BenchArgs),
}

/// The arguments of `--bench`.
#[derive(Debug)]
pub struct BenchArgs {
    pub scenario: &'static ScenarioDef,
    pub out: PathBuf,
    pub seconds: Option<u64>,
    pub launch_epoch_ms: Option<u64>,
    /// The repository folder the scenario runs on, as given. Always together with `dataset`.
    pub repo: Option<PathBuf>,
    /// The name of the dataset in `repo`, written to the result: results are compared only with
    /// results of the same dataset. Always together with `repo`.
    pub dataset: Option<String>,
    /// The other repositories a tabs scenario opens as tabs, in order, as given (`--tab`, once
    /// per folder). Empty for every other scenario.
    pub tabs: Vec<PathBuf>,
    /// The file a history scenario opens the history of (`--file`), as given: a path from the top
    /// of the work tree. `None` for every other scenario.
    pub file: Option<String>,
}

impl BenchArgs {
    /// What the window shows when the bench run opens it: the repository folder when `--repo` was
    /// given (opened the way a folder on the command line is, so the load starts before GPUI does),
    /// otherwise the welcome screen. The `first-rows-restored` scenario starts from a session of
    /// tabs built in memory instead.
    pub fn start_state(&self) -> StartState {
        match &self.repo {
            // A saved session of several tabs, made in memory: no settings file is read.
            Some(path) if self.scenario.name == "first-rows-restored" => {
                crate::bench::restored_state(path, &self.tabs)
            }
            Some(path) => StartState::from_command_line(Some(path.clone())),
            None => StartState::Welcome,
        }
    }
}

/// Why the command line was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    UnknownArgument(String),
    MissingValue(&'static str),
    UnknownScenario(String),
    MissingOut,
    MissingSeconds(&'static str),
    SecondsNotAllowed(&'static str),
    BadNumber { flag: &'static str, value: String },
    WithoutBench(&'static str),
    Repeated(&'static str),
    VersionAlone,
    RepoNeedsDataset,
    DatasetNeedsRepo,
    BadDataset(String),
    RepoNotAllowed(&'static str),
    RepoRequired(&'static str),
    RepoScenariosNotReady,
    TabNotAllowed(&'static str),
    TabsRequired(&'static str),
    FileNotAllowed(&'static str),
    FileRequired(&'static str),
    BadFile(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownArgument(arg) => write!(f, "unknown argument `{arg}`"),
            CliError::MissingValue(flag) => write!(f, "`{flag}` needs a value"),
            CliError::UnknownScenario(name) => {
                let known: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
                write!(f, "unknown scenario `{name}` (known: {})", known.join(", "))
            }
            CliError::MissingOut => write!(f, "`--bench` needs `--out <file>`"),
            CliError::MissingSeconds(name) => {
                write!(f, "the {name} scenario needs `--seconds <n>`")
            }
            CliError::SecondsNotAllowed(name) => {
                write!(f, "the {name} scenario does not take `--seconds`")
            }
            CliError::BadNumber { flag, value } => {
                write!(
                    f,
                    "bad value `{value}` for `{flag}`: expected a whole number"
                )?;
                if *flag == "--seconds" {
                    write!(f, " of at least 1")?;
                }
                Ok(())
            }
            CliError::WithoutBench(flag) => write!(f, "`{flag}` only works with `--bench`"),
            CliError::Repeated(flag) => write!(f, "`{flag}` given more than once"),
            CliError::VersionAlone => {
                write!(f, "`--version` cannot be combined with other arguments")
            }
            CliError::RepoNeedsDataset => {
                write!(
                    f,
                    "`--repo` needs `--dataset <name>`: results are compared by dataset"
                )
            }
            CliError::DatasetNeedsRepo => write!(f, "`--dataset` needs `--repo <folder>`"),
            CliError::BadDataset(name) => write!(
                f,
                "bad dataset name `{name}`: use letters, digits, `.`, `_` and `-` (not `.` or `..`)"
            ),
            CliError::RepoNotAllowed(name) => {
                write!(
                    f,
                    "the {name} scenario does not take `--repo` or `--dataset`"
                )
            }
            CliError::RepoRequired(name) => {
                write!(
                    f,
                    "the {name} scenario needs `--repo <folder> --dataset <name>`"
                )
            }
            CliError::TabNotAllowed(name) => {
                write!(f, "the {name} scenario does not take `--tab`")
            }
            CliError::TabsRequired(name) => {
                write!(
                    f,
                    "the {name} scenario needs `--tab <folder>` at least once"
                )
            }
            CliError::FileNotAllowed(name) => {
                write!(f, "the {name} scenario does not take `--file`")
            }
            CliError::FileRequired(name) => {
                write!(f, "the {name} scenario needs `--file <path>`")
            }
            CliError::BadFile(value) => write!(
                f,
                "bad value `{value}` for `--file`: a path from the top of the work tree, not empty, \
                 not absolute, with no line break"
            ),
            CliError::RepoScenariosNotReady => write!(
                f,
                "a bench run on a repository is not available until the graph view lands: \
                 the product cannot open a repository in a bench run yet"
            ),
        }
    }
}

/// The usage text, printed after an error.
pub const USAGE: &str = "usage: gitmedussa [<folder> | --version | --bench <scenario> --out <file> [--seconds <n>] [--launch-epoch-ms <n>] [--repo <folder> --dataset <name> [--tab <folder>]... [--file <path>]]]";

/// The line `--version` prints.
pub fn version_line() -> String {
    format!("{PRODUCT_NAME} {VERSION}")
}

/// Parses the arguments after the program name.
pub fn parse<I: IntoIterator<Item = OsString>>(args: I) -> Result<Command, CliError> {
    parse_inner(args, REPO_SCENARIOS_READY)
}

/// [`parse`], with whether a bench run on a repository is available given by the caller.
fn parse_inner<I: IntoIterator<Item = OsString>>(
    args: I,
    repo_ready: bool,
) -> Result<Command, CliError> {
    let args: Vec<OsString> = args.into_iter().collect();
    if args.is_empty() {
        return Ok(Command::Run { path: None });
    }
    // A single argument that is not an option is the folder to open. Anything else keeps the
    // option logic below (a stray word next to options is an unknown argument).
    if let [only] = args.as_slice() {
        if !only.as_encoded_bytes().starts_with(b"-") {
            return Ok(Command::Run {
                path: Some(PathBuf::from(only)),
            });
        }
    }
    if args.iter().any(|arg| arg == "--version") {
        return if args.len() == 1 {
            Ok(Command::Version)
        } else {
            Err(CliError::VersionAlone)
        };
    }

    let mut scenario: Option<OsString> = None;
    let mut out: Option<PathBuf> = None;
    let mut seconds: Option<u64> = None;
    let mut launch_epoch_ms: Option<u64> = None;
    let mut repo: Option<PathBuf> = None;
    let mut dataset: Option<OsString> = None;
    let mut tabs: Vec<PathBuf> = Vec::new();
    let mut file: Option<String> = None;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        let flag = match arg.to_str() {
            Some("--bench") => "--bench",
            Some("--out") => "--out",
            Some("--seconds") => "--seconds",
            Some("--launch-epoch-ms") => "--launch-epoch-ms",
            Some("--repo") => "--repo",
            Some("--dataset") => "--dataset",
            Some("--tab") => "--tab",
            Some("--file") => "--file",
            _ => {
                return Err(CliError::UnknownArgument(
                    arg.to_string_lossy().into_owned(),
                ));
            }
        };
        let value = rest.next().ok_or(CliError::MissingValue(flag))?;
        let repeated = match flag {
            "--bench" => scenario.replace(value).is_some(),
            "--out" => out.replace(PathBuf::from(value)).is_some(),
            "--seconds" => seconds.replace(number(flag, &value, 1)?).is_some(),
            "--repo" => repo.replace(PathBuf::from(value)).is_some(),
            "--dataset" => dataset.replace(value).is_some(),
            "--tab" => {
                tabs.push(PathBuf::from(value));
                false
            }
            "--file" => file.replace(file_path(&value)?).is_some(),
            _ => launch_epoch_ms.replace(number(flag, &value, 0)?).is_some(),
        };
        if repeated {
            return Err(CliError::Repeated(flag));
        }
    }

    let Some(scenario) = scenario else {
        let stray = [
            ("--out", out.is_some()),
            ("--seconds", seconds.is_some()),
            ("--launch-epoch-ms", launch_epoch_ms.is_some()),
            ("--repo", repo.is_some()),
            ("--dataset", dataset.is_some()),
            ("--tab", !tabs.is_empty()),
            ("--file", file.is_some()),
        ];
        let (flag, _) = stray
            .iter()
            .find(|(_, given)| *given)
            .expect("an argument was given");
        return Err(CliError::WithoutBench(flag));
    };
    let name = scenario.to_string_lossy().into_owned();
    let scenario = SCENARIOS
        .iter()
        .find(|def| def.name == name)
        .ok_or(CliError::UnknownScenario(name))?;
    let out = out.ok_or(CliError::MissingOut)?;
    let dataset = match (&repo, dataset) {
        (Some(_), None) => return Err(CliError::RepoNeedsDataset),
        (None, Some(_)) => return Err(CliError::DatasetNeedsRepo),
        (_, dataset) => dataset.map(dataset_name).transpose()?,
    };
    match (scenario.takes_seconds, seconds) {
        (true, None) => return Err(CliError::MissingSeconds(scenario.name)),
        (false, Some(_)) => return Err(CliError::SecondsNotAllowed(scenario.name)),
        _ => {}
    }
    match (scenario.repo, repo.is_some()) {
        (RepoUse::Never, true) => return Err(CliError::RepoNotAllowed(scenario.name)),
        (RepoUse::Required | RepoUse::Tabs | RepoUse::File, false) => {
            return Err(CliError::RepoRequired(scenario.name));
        }
        _ => {}
    }
    match (scenario.repo, tabs.is_empty()) {
        (RepoUse::Tabs, true) => return Err(CliError::TabsRequired(scenario.name)),
        (RepoUse::Tabs, false) | (_, true) => {}
        (_, false) => return Err(CliError::TabNotAllowed(scenario.name)),
    }
    match (scenario.repo, file.is_some()) {
        (RepoUse::File, false) => return Err(CliError::FileRequired(scenario.name)),
        (RepoUse::File, true) | (_, false) => {}
        (_, true) => return Err(CliError::FileNotAllowed(scenario.name)),
    }
    if repo.is_some() && !repo_ready {
        return Err(CliError::RepoScenariosNotReady);
    }
    Ok(Command::Bench(BenchArgs {
        scenario,
        out,
        seconds,
        launch_epoch_ms,
        repo,
        dataset,
        tabs,
        file,
    }))
}

/// A dataset name: it is a comparison key and goes into file names, so it is a plain name.
fn dataset_name(value: OsString) -> Result<String, CliError> {
    match value.to_str() {
        Some(name)
            if !name.is_empty()
                && name != "."
                && name != ".."
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) =>
        {
            Ok(name.to_owned())
        }
        _ => Err(CliError::BadDataset(value.to_string_lossy().into_owned())),
    }
}

/// A path inside the repository, from the top of the work tree: not empty, not absolute, no line
/// break (the run writes it into its result, and a path that left the work tree is no file of it).
fn file_path(value: &OsString) -> Result<String, CliError> {
    match value.to_str() {
        Some(path)
            if !path.is_empty()
                && !path.starts_with(['/', '\\'])
                && !path.contains(['\n', '\r']) =>
        {
            Ok(path.to_owned())
        }
        _ => Err(CliError::BadFile(value.to_string_lossy().into_owned())),
    }
}

/// A whole number of at least `min`.
fn number(flag: &'static str, value: &OsString, min: u64) -> Result<u64, CliError> {
    value
        .to_str()
        .and_then(|text| text.parse::<u64>().ok())
        .filter(|n| *n >= min)
        .ok_or_else(|| CliError::BadNumber {
            flag,
            value: value.to_string_lossy().into_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Command, CliError> {
        parse(args.iter().map(OsString::from))
    }

    /// Parses as if the repository scenarios were available.
    fn ready(args: &[&str]) -> Result<Command, CliError> {
        parse_inner(args.iter().map(OsString::from), true)
    }

    fn ready_bench(args: &[&str]) -> BenchArgs {
        match ready(args) {
            Ok(Command::Bench(b)) => b,
            other => panic!("expected a bench command, got {other:?}"),
        }
    }

    fn ready_error(args: &[&str]) -> CliError {
        ready(args).expect_err("the arguments are refused")
    }

    fn bench(args: &[&str]) -> BenchArgs {
        match parse_strs(args) {
            Ok(Command::Bench(b)) => b,
            other => panic!("expected a bench command, got {other:?}"),
        }
    }

    fn error(args: &[&str]) -> CliError {
        parse_strs(args).expect_err("the arguments are refused")
    }

    #[test]
    fn no_arguments_run_the_normal_application() {
        assert!(matches!(parse_strs(&[]), Ok(Command::Run { path: None })));
    }

    #[test]
    fn version_asks_for_the_version() {
        assert!(matches!(parse_strs(&["--version"]), Ok(Command::Version)));
    }

    #[test]
    fn the_version_line_is_the_name_then_the_version() {
        assert_eq!(version_line(), format!("gitMedussa {}", VERSION));
    }

    #[test]
    fn version_cannot_be_combined_with_anything() {
        assert_eq!(error(&["--version", "--bench"]), CliError::VersionAlone);
        assert_eq!(
            error(&["--bench", "startup", "--version"]),
            CliError::VersionAlone
        );
    }

    #[test]
    fn bench_startup_takes_an_output_file() {
        let b = bench(&["--bench", "startup", "--out", "result.json"]);
        assert_eq!(b.scenario.name, "startup");
        assert_eq!(b.out, PathBuf::from("result.json"));
        assert_eq!(b.seconds, None);
        assert_eq!(b.launch_epoch_ms, None);
    }

    #[test]
    fn bench_startup_takes_the_launch_epoch() {
        let b = bench(&[
            "--bench",
            "startup",
            "--launch-epoch-ms",
            "1764768000123",
            "--out",
            "r.json",
        ]);
        assert_eq!(b.launch_epoch_ms, Some(1_764_768_000_123));
    }

    #[test]
    fn bench_idle_takes_seconds() {
        let b = bench(&["--bench", "idle", "--seconds", "30", "--out", "r.json"]);
        assert_eq!(b.scenario.name, "idle");
        assert_eq!(b.seconds, Some(30));
    }

    #[test]
    fn options_may_come_before_the_scenario_is_named_by_bench() {
        let b = bench(&["--out", "r.json", "--bench", "startup"]);
        assert_eq!(b.scenario.name, "startup");
    }

    #[test]
    fn unknown_arguments_are_refused() {
        assert_eq!(
            error(&["--frobnicate"]),
            CliError::UnknownArgument("--frobnicate".into())
        );
        assert_eq!(
            error(&["--bench", "startup", "--out", "r.json", "--extra"]),
            CliError::UnknownArgument("--extra".into())
        );
    }

    #[test]
    fn a_single_word_is_the_folder_to_open() {
        match parse_strs(&["some/folder"]) {
            Ok(Command::Run { path }) => assert_eq!(path, Some(PathBuf::from("some/folder"))),
            other => panic!("expected a run command, got {other:?}"),
        }
    }

    #[test]
    fn a_folder_may_be_a_dot_or_have_spaces() {
        for folder in [".", "..", "my repo", "/"] {
            match parse_strs(&[folder]) {
                Ok(Command::Run { path }) => assert_eq!(path, Some(PathBuf::from(folder))),
                other => panic!("{folder:?}: expected a run command, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_word_next_to_other_arguments_is_still_refused() {
        assert_eq!(
            error(&["somefile", "other"]),
            CliError::UnknownArgument("somefile".into())
        );
        assert_eq!(
            error(&["--bench", "startup", "--out", "r.json", "folder"]),
            CliError::UnknownArgument("folder".into())
        );
        assert_eq!(error(&["--version", "folder"]), CliError::VersionAlone);
    }

    #[test]
    fn a_lone_option_is_never_taken_for_a_folder() {
        assert_eq!(
            error(&["--frobnicate"]),
            CliError::UnknownArgument("--frobnicate".into())
        );
        assert_eq!(error(&["-x"]), CliError::UnknownArgument("-x".into()));
    }

    #[test]
    fn the_usage_text_names_the_folder() {
        assert!(USAGE.contains("<folder>"));
    }

    #[test]
    fn an_unknown_scenario_is_refused() {
        assert_eq!(
            error(&["--bench", "teleport", "--out", "r.json"]),
            CliError::UnknownScenario("teleport".into())
        );
    }

    #[test]
    fn a_flag_without_its_value_is_refused() {
        assert_eq!(error(&["--bench"]), CliError::MissingValue("--bench"));
        assert_eq!(
            error(&["--bench", "startup", "--out"]),
            CliError::MissingValue("--out")
        );
    }

    #[test]
    fn bench_needs_an_output_file() {
        assert_eq!(error(&["--bench", "startup"]), CliError::MissingOut);
    }

    #[test]
    fn idle_needs_seconds() {
        assert_eq!(
            error(&["--bench", "idle", "--out", "r.json"]),
            CliError::MissingSeconds("idle")
        );
    }

    #[test]
    fn startup_does_not_take_seconds() {
        assert_eq!(
            error(&["--bench", "startup", "--out", "r.json", "--seconds", "3"]),
            CliError::SecondsNotAllowed("startup")
        );
    }

    #[test]
    fn numbers_must_be_whole_and_seconds_at_least_one() {
        for value in ["abc", "-1", "1.5", "", "0"] {
            assert_eq!(
                error(&["--bench", "idle", "--out", "r", "--seconds", value]),
                CliError::BadNumber {
                    flag: "--seconds",
                    value: value.into()
                },
                "value {value:?}"
            );
        }
        assert_eq!(
            error(&[
                "--bench",
                "startup",
                "--out",
                "r",
                "--launch-epoch-ms",
                "soon"
            ]),
            CliError::BadNumber {
                flag: "--launch-epoch-ms",
                value: "soon".into()
            }
        );
    }

    #[test]
    fn bench_options_without_bench_are_refused() {
        assert_eq!(error(&["--out", "r.json"]), CliError::WithoutBench("--out"));
        assert_eq!(
            error(&["--seconds", "3"]),
            CliError::WithoutBench("--seconds")
        );
        assert_eq!(
            error(&["--launch-epoch-ms", "3"]),
            CliError::WithoutBench("--launch-epoch-ms")
        );
    }

    #[test]
    fn a_flag_given_twice_is_refused() {
        assert_eq!(
            error(&["--bench", "startup", "--out", "a", "--out", "b"]),
            CliError::Repeated("--out")
        );
        assert_eq!(
            error(&["--bench", "startup", "--bench", "idle", "--out", "a"]),
            CliError::Repeated("--bench")
        );
    }

    #[test]
    fn every_error_has_a_message_that_names_the_problem() {
        let message = |args: &[&str]| error(args).to_string();
        assert!(message(&["--frobnicate"]).contains("--frobnicate"));
        let unknown = message(&["--bench", "teleport", "--out", "r"]);
        assert!(
            unknown.contains("teleport") && unknown.contains("startup") && unknown.contains("idle")
        );
        assert!(message(&["--bench", "startup"]).contains("--out"));
        assert!(message(&["--bench", "idle", "--out", "r"]).contains("--seconds"));
        assert!(
            message(&["--bench", "startup", "--out", "r", "--seconds", "1"]).contains("--seconds")
        );
        assert!(message(&["--bench", "idle", "--out", "r", "--seconds", "x"]).contains("`x`"));
        assert!(message(&["--version", "x"]).contains("--version"));
        let history = |args: &[&str]| {
            let mut all = vec!["--bench", "history", "--seconds", "1", "--out", "r"];
            all.extend(args);
            ready_error(&all).to_string()
        };
        assert!(history(&["--repo", "x", "--dataset", "d"]).contains("--file <path>"));
        assert!(history(&["--repo", "x", "--dataset", "d", "--file", ""]).contains("--file"));
        let other = ready_error(&[
            "--bench",
            "search",
            "--out",
            "r",
            "--repo",
            "x",
            "--dataset",
            "d",
            "--file",
            "a",
        ]);
        assert!(other.to_string().contains("search") && other.to_string().contains("--file"));
        assert!(USAGE.contains("--file <path>"));
    }

    const FIRST_ROWS: &[&str] = &[
        "--bench",
        "first-rows",
        "--out",
        "r.json",
        "--repo",
        "some/folder",
        "--dataset",
        "synthetic-100k",
    ];

    #[test]
    fn the_welcome_frame_scenarios_carry_no_repository() {
        let b = bench(&["--bench", "startup", "--out", "r.json"]);
        assert_eq!((b.repo, b.dataset), (None, None));
        let b = bench(&["--bench", "idle", "--seconds", "30", "--out", "r.json"]);
        assert_eq!((b.repo, b.dataset), (None, None));
    }

    #[test]
    fn a_repository_and_its_dataset_name_are_carried_to_the_scenario() {
        let b = ready_bench(FIRST_ROWS);
        assert_eq!(b.scenario.name, "first-rows");
        assert_eq!(b.repo, Some(PathBuf::from("some/folder")));
        assert_eq!(b.dataset.as_deref(), Some("synthetic-100k"));
        // The order of the options does not matter.
        let b = ready_bench(&[
            "--dataset",
            "small",
            "--repo",
            "r",
            "--out",
            "o.json",
            "--bench",
            "first-rows",
        ]);
        assert_eq!(b.repo, Some(PathBuf::from("r")));
        assert_eq!(b.dataset.as_deref(), Some("small"));
    }

    #[test]
    fn idle_may_take_a_repository_and_scroll_needs_one_and_seconds() {
        let b = ready_bench(&[
            "--bench",
            "idle",
            "--seconds",
            "30",
            "--out",
            "r.json",
            "--repo",
            "x",
            "--dataset",
            "d",
        ]);
        assert_eq!(b.repo, Some(PathBuf::from("x")));
        let b = ready_bench(&[
            "--bench",
            "scroll",
            "--seconds",
            "300",
            "--out",
            "r.json",
            "--repo",
            "x",
            "--dataset",
            "d",
        ]);
        assert_eq!((b.scenario.name, b.seconds), ("scroll", Some(300)));
        assert_eq!(
            ready_error(&[
                "--bench",
                "scroll",
                "--out",
                "r",
                "--repo",
                "x",
                "--dataset",
                "d"
            ]),
            CliError::MissingSeconds("scroll")
        );
    }

    const TABS: [&str; 10] = [
        "--bench",
        "idle-tabs",
        "--seconds",
        "35",
        "--out",
        "r.json",
        "--repo",
        "a",
        "--dataset",
        "d",
    ];

    fn with(args: &[&'static str], more: &[&'static str]) -> Vec<&'static str> {
        args.iter().chain(more).copied().collect()
    }

    #[test]
    fn a_tabs_scenario_takes_its_other_tabs_in_order() {
        let b = ready_bench(&with(&TABS, &["--tab", "b", "--tab", "c"]));
        assert_eq!(b.scenario.name, "idle-tabs");
        assert_eq!(b.tabs, vec![PathBuf::from("b"), PathBuf::from("c")]);
        assert_eq!(b.repo, Some(PathBuf::from("a")));
    }

    #[test]
    fn a_tabs_scenario_needs_at_least_one_other_tab() {
        assert_eq!(ready_error(&TABS), CliError::TabsRequired("idle-tabs"));
    }

    #[test]
    fn only_a_tabs_scenario_takes_a_tab_and_the_others_carry_none() {
        assert_eq!(
            ready_error(&[
                "--bench",
                "first-rows",
                "--out",
                "r",
                "--repo",
                "x",
                "--dataset",
                "d",
                "--tab",
                "b"
            ]),
            CliError::TabNotAllowed("first-rows")
        );
        let b = ready_bench(&[
            "--bench",
            "first-rows",
            "--out",
            "r",
            "--repo",
            "x",
            "--dataset",
            "d",
        ]);
        assert!(b.tabs.is_empty());
    }

    const HISTORY: [&str; 12] = [
        "--bench",
        "history",
        "--seconds",
        "30",
        "--out",
        "r.json",
        "--repo",
        "a",
        "--dataset",
        "d",
        "--file",
        "src/graph/layout.rs",
    ];

    #[test]
    fn a_history_scenario_takes_the_file_it_opens_the_history_of() {
        let b = ready_bench(&HISTORY);
        assert_eq!(b.scenario.name, "history");
        assert_eq!(b.file.as_deref(), Some("src/graph/layout.rs"));
        assert_eq!(b.repo, Some(PathBuf::from("a")));
        assert_eq!(b.seconds, Some(30));
    }

    #[test]
    fn a_history_scenario_needs_a_file_a_repository_and_seconds() {
        let without_file = &HISTORY[..10];
        assert_eq!(ready_error(without_file), CliError::FileRequired("history"));
        assert_eq!(
            ready_error(&[
                "--bench",
                "history",
                "--seconds",
                "30",
                "--out",
                "r.json",
                "--file",
                "a.rs"
            ]),
            CliError::RepoRequired("history")
        );
        let mut no_seconds = HISTORY.to_vec();
        no_seconds.drain(2..4);
        assert_eq!(
            ready_error(&no_seconds),
            CliError::MissingSeconds("history")
        );
    }

    #[test]
    fn only_a_history_scenario_takes_a_file() {
        for name in ["first-rows", "search"] {
            assert_eq!(
                ready_error(&[
                    "--bench",
                    name,
                    "--out",
                    "r",
                    "--repo",
                    "x",
                    "--dataset",
                    "d",
                    "--file",
                    "a.rs"
                ]),
                CliError::FileNotAllowed(name)
            );
        }
        assert!(
            ready_bench(&[
                "--bench",
                "first-rows",
                "--out",
                "r",
                "--repo",
                "x",
                "--dataset",
                "d"
            ])
            .file
            .is_none()
        );
    }

    #[test]
    fn a_file_is_a_path_inside_the_repository() {
        for bad in ["", "/etc/passwd", "a\nb"] {
            let mut args = HISTORY.to_vec();
            args[11] = bad;
            assert_eq!(
                ready_error(&args),
                CliError::BadFile(bad.to_owned()),
                "{bad:?}"
            );
        }
        let mut twice = HISTORY.to_vec();
        twice.extend(["--file", "b.rs"]);
        assert_eq!(ready_error(&twice), CliError::Repeated("--file"));
    }

    #[test]
    fn a_file_means_nothing_without_bench() {
        assert_eq!(error(&["--file", "a.rs"]), CliError::WithoutBench("--file"));
    }

    #[test]
    fn a_tab_means_nothing_without_bench() {
        assert_eq!(error(&["--tab", "b"]), CliError::WithoutBench("--tab"));
    }

    #[test]
    fn the_new_scenarios_are_known_and_need_a_repository() {
        for name in ["search", "idle-tabs"] {
            assert!(
                crate::bench::SCENARIOS.iter().any(|s| s.name == name),
                "{name}"
            );
        }
        assert_eq!(
            ready_error(&["--bench", "search", "--out", "r"]),
            CliError::RepoRequired("search")
        );
        let b = ready_bench(&[
            "--bench",
            "search",
            "--out",
            "r",
            "--repo",
            "x",
            "--dataset",
            "d",
        ]);
        assert_eq!(b.scenario.name, "search");
    }

    #[test]
    fn a_repository_and_a_dataset_name_come_together_or_not_at_all() {
        assert_eq!(
            ready_error(&["--bench", "first-rows", "--out", "r", "--repo", "x"]),
            CliError::RepoNeedsDataset
        );
        assert_eq!(
            ready_error(&[
                "--bench",
                "idle",
                "--seconds",
                "3",
                "--out",
                "r",
                "--dataset",
                "d"
            ]),
            CliError::DatasetNeedsRepo
        );
    }

    #[test]
    fn the_start_up_scenario_does_not_take_a_repository() {
        assert_eq!(
            ready_error(&[
                "--bench",
                "startup",
                "--out",
                "r",
                "--repo",
                "x",
                "--dataset",
                "d"
            ]),
            CliError::RepoNotAllowed("startup")
        );
    }

    #[test]
    fn the_repository_scenarios_need_a_repository() {
        assert_eq!(
            ready_error(&["--bench", "first-rows", "--out", "r"]),
            CliError::RepoRequired("first-rows")
        );
        assert_eq!(
            ready_error(&["--bench", "scroll", "--seconds", "300", "--out", "r"]),
            CliError::RepoRequired("scroll")
        );
    }

    #[test]
    fn a_dataset_name_is_a_plain_name() {
        for name in ["", "a b", "a/b", "..", "x\"y"] {
            assert_eq!(
                ready_error(&[
                    "--bench",
                    "first-rows",
                    "--out",
                    "r",
                    "--repo",
                    "x",
                    "--dataset",
                    name
                ]),
                CliError::BadDataset(name.into()),
                "name {name:?}"
            );
        }
    }

    #[test]
    fn repository_options_without_bench_or_twice_or_without_a_value_are_refused() {
        assert_eq!(error(&["--repo", "x"]), CliError::WithoutBench("--repo"));
        assert_eq!(
            error(&["--dataset", "d"]),
            CliError::WithoutBench("--dataset")
        );
        assert_eq!(
            ready_error(&[
                "--bench",
                "first-rows",
                "--out",
                "r",
                "--repo",
                "x",
                "--repo",
                "y"
            ]),
            CliError::Repeated("--repo")
        );
        assert_eq!(
            ready_error(&["--bench", "first-rows", "--out", "r", "--dataset"]),
            CliError::MissingValue("--dataset")
        );
    }

    #[test]
    fn a_repository_run_is_accepted_by_the_real_parser() {
        match parse_strs(FIRST_ROWS) {
            Ok(Command::Bench(b)) => {
                assert_eq!(b.scenario.name, "first-rows");
                assert_eq!(b.dataset.as_deref(), Some("synthetic-100k"));
            }
            other => panic!("expected a bench command, got {other:?}"),
        }
        let idle = [
            "--bench",
            "idle",
            "--seconds",
            "3",
            "--out",
            "r",
            "--repo",
            "x",
            "--dataset",
            "d",
        ];
        assert!(matches!(parse_strs(&idle), Ok(Command::Bench(_))));
    }

    #[test]
    fn the_switch_can_refuse_a_repository_run_again_without_naming_the_folder() {
        let args = FIRST_ROWS.iter().map(OsString::from);
        let refused = parse_inner(args, false).expect_err("refused while the switch is off");
        assert_eq!(refused, CliError::RepoScenariosNotReady);
        let message = refused.to_string();
        assert!(!message.contains("some/folder"), "{message}");
        // The welcome-frame runs are not affected.
        assert!(
            parse_inner(
                ["--bench", "startup", "--out", "r.json"]
                    .iter()
                    .map(OsString::from),
                false
            )
            .is_ok()
        );
    }

    #[test]
    fn a_bench_run_with_a_repository_starts_on_that_repository_made_absolute() {
        let b = ready_bench(FIRST_ROWS);
        let StartState::Repository(path) = b.start_state() else {
            panic!("a repository run starts on the repository, not the welcome screen");
        };
        assert!(path.is_absolute(), "{path:?}");
        assert!(path.ends_with("some/folder"), "{path:?}");
    }

    #[test]
    fn a_bench_run_without_a_repository_starts_on_the_welcome_screen() {
        let b = bench(&["--bench", "startup", "--out", "r.json"]);
        assert_eq!(b.start_state(), StartState::Welcome);
        let b = bench(&["--bench", "idle", "--seconds", "3", "--out", "r.json"]);
        assert_eq!(b.start_state(), StartState::Welcome);
    }

    #[test]
    fn a_restored_run_starts_from_a_saved_session_made_in_memory_with_the_repository_active() {
        let b = ready_bench(&[
            "--bench",
            "first-rows-restored",
            "--out",
            "r.json",
            "--repo",
            "a",
            "--dataset",
            "d",
            "--tab",
            "b",
            "--tab",
            "c",
        ]);
        let StartState::Restored(restored) = b.start_state() else {
            panic!("a restored run starts from a restored session");
        };
        let tabs = restored.tabs.tabs();
        assert_eq!(tabs.len(), 3);
        assert!(tabs.iter().all(|path| path.is_absolute()), "{tabs:?}");
        assert!(tabs[0].ends_with("a") && tabs[1].ends_with("b") && tabs[2].ends_with("c"));
        assert_eq!(restored.tabs.active(), Some(0));
        assert!(restored.first_path().unwrap().ends_with("a"));
    }

    #[test]
    fn the_usage_text_names_the_repository_options() {
        assert!(USAGE.contains("--repo <folder>") && USAGE.contains("--dataset <name>"));
    }
}
