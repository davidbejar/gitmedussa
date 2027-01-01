//! The pinning table: the exact command line, engine environment, starting folder and stdin of
//! every typed run. Adding a run, or changing an option of one, fails this test until the table
//! says the same: a new run does not compile until [`next_sample`] and [`kind`] have an arm for
//! it, the test fails unless the chain of samples reaches it (it counts the variants declared
//! in `run.rs`), and its sample then needs a row of its own kind with the same command line.
//! Review a change here as a change of what gitMedussa lets Git do.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Attribute, BlameTarget, OutsideRun, Run, Stdin, TreeDiffOutput};
use crate::git::batch::Mode;
use crate::git::{ConversionConfig, Git, RefName, Repository};
use crate::oid::ObjectId;
use crate::version::GitVersion;

/// The global options every run starts with.
const GLOBAL: &[&str] = &[
    "--no-pager",
    "-c",
    "core.quotePath=false",
    "-c",
    "color.ui=false",
    "-c",
    "color.diff=false",
    "-c",
    "color.branch=false",
    "-c",
    "color.status=false",
    "-c",
    "color.grep=false",
    "-c",
    "color.showBranch=false",
    "-c",
    "log.showSignature=false",
    "-c",
    "log.mailmap=false",
    "-c",
    "i18n.logOutputEncoding=UTF-8",
    "-c",
    "core.fsmonitor=",
    "-c",
    "protocol.allow=never",
];

/// The variables every run gets.
const ENV: &[&str] = &[
    "GIT_TERMINAL_PROMPT=0",
    "GIT_OPTIONAL_LOCKS=0",
    "GIT_NO_LAZY_FETCH=1",
    "GIT_ALLOW_PROTOCOL=none",
    "LC_ALL=C",
];

/// The repository's own options, with a work tree.
const IN_WORK_TREE: &[&str] = &["--git-dir=/pin/repo/.git", "--work-tree=/pin/repo"];
/// The same for a working-tree run.
const READS_WORK_TREE: &[&str] = &[
    "--git-dir=/pin/repo/.git",
    "--work-tree=/pin/repo",
    "--literal-pathspecs",
];
/// Without a work tree.
const BARE: &[&str] = &["--git-dir=/pin/bare.git"];
/// Without a work tree, for a run that takes a path.
const BARE_LITERAL: &[&str] = &["--git-dir=/pin/bare.git", "--literal-pathspecs"];

/// The overrides of a config with the filter driver `lfs`.
const LFS_OFF: &[&str] = &[
    "GIT_CONFIG_COUNT=5",
    "GIT_CONFIG_KEY_0=core.useBuiltinFSMonitor",
    "GIT_CONFIG_VALUE_0=false",
    "GIT_CONFIG_KEY_1=filter.lfs.clean",
    "GIT_CONFIG_VALUE_1=",
    "GIT_CONFIG_KEY_2=filter.lfs.smudge",
    "GIT_CONFIG_VALUE_2=",
    "GIT_CONFIG_KEY_3=filter.lfs.process",
    "GIT_CONFIG_VALUE_3=",
    "GIT_CONFIG_KEY_4=filter.lfs.required",
    "GIT_CONFIG_VALUE_4=false",
];

const COMMIT: &str = "1111111111111111111111111111111111111111";
const PARENT: &str = "2222222222222222222222222222222222222222";
/// `PARENT..COMMIT`, which the later-commits run puts in one argument.
const RANGE: &str =
    "2222222222222222222222222222222222222222..1111111111111111111111111111111111111111";

/// The values the samples borrow.
struct Values<'a> {
    repo: &'a Repository,
    config: &'a ConversionConfig,
    branch: &'a RefName,
    batch: &'a [RefName],
    commit: ObjectId,
    attributes: &'a [Attribute],
    paths: &'a [&'a [u8]],
}

/// The sample after `row` in the chain of one sample of every kind of run, starting from
/// [`first_sample`]. No wildcard: a new run does not compile until it has an arm here, and the
/// arm before it must lead on to it, so the chain holds every kind.
fn next_sample<'a>(row: &Row<'a>, v: &Values<'a>) -> Option<Row<'a>> {
    let repo = v.repo;
    let next = match row {
        Row::In(_, run) => match run {
            Run::History { .. } => Run::Refs,
            Run::Refs => Run::Head,
            Run::Head => Run::Remotes,
            Run::Remotes => Run::TrackingAll,
            Run::TrackingAll => Run::Upstreams,
            Run::Upstreams => Run::TrackingOf(v.branch),
            Run::TrackingOf(_) => Run::TrackingBatch(v.batch),
            Run::TrackingBatch(_) => Run::Objects(Mode::Check),
            Run::Objects(_) => Run::Attributes {
                names: v.attributes,
                paths: v.paths,
            },
            Run::Attributes { .. } => Run::ConversionConfig,
            Run::ConversionConfig => Run::IgnoreCase,
            Run::IgnoreCase => Run::ChangedFiles {
                commit: v.commit,
                first_parent: None,
                output: TreeDiffOutput::Numstat,
                rename_limit: 7,
            },
            Run::ChangedFiles { .. } => Run::Stashes,
            Run::Stashes => Run::RefFormat,
            Run::RefFormat => Run::Status { config: v.config },
            Run::Status { .. } => Run::IgnoredFolders { config: v.config },
            Run::IgnoredFolders { .. } => Run::IndexSizes {
                config: v.config,
                paths: v.paths,
            },
            Run::IndexSizes { .. } => Run::Untracked {
                config: v.config,
                folder: b"-dir",
            },
            Run::Untracked { .. } => Run::FileLog {
                start: v.commit,
                path: b"-dir/\n*",
            },
            Run::FileLog { .. } => Run::LaterCommits {
                start: ObjectId::from_hex(PARENT).unwrap(),
                head: v.commit,
                path: b"-dir/\n*",
            },
            Run::LaterCommits { .. } => Run::IsAncestor {
                ancestor: ObjectId::from_hex(PARENT).unwrap(),
                descendant: v.commit,
            },
            Run::IsAncestor { .. } => Run::Blame {
                target: BlameTarget::Commit(v.commit),
                path: v.paths[0],
                moved: true,
                copied: true,
            },
            Run::Blame { .. } => return Some(Row::Outside(OutsideRun::Version)),
        },
        Row::Outside(run) => match run {
            OutsideRun::Version => {
                return Some(Row::Outside(OutsideRun::Open {
                    folder: Path::new("/pin/folder"),
                }));
            }
            OutsideRun::Open { .. } => return None,
        },
    };
    Some(Row::In(repo, next))
}

/// How many variants the enum that starts at `header` in `source` declares: the comma-separated
/// items at brace depth one, once comments and attributes are left out. A variant may hold
/// fields in braces or parentheses over several lines; those are one item.
fn variants_of(source: &str, header: &str) -> usize {
    let start = source.find(header).expect("the enum is in run.rs") + header.len();
    let mut code = String::new();
    for line in source[start..].lines() {
        code.push_str(line.split("//").next().unwrap_or(""));
        code.push('\n');
    }
    // Leave out attributes: `#[` up to its matching `]`.
    while let Some(at) = code.find("#[") {
        let mut level = 0usize;
        let mut end = at;
        for (i, c) in code[at..].char_indices() {
            match c {
                '[' => level += 1,
                ']' => {
                    level -= 1;
                    if level == 0 {
                        end = at + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        assert!(end > at, "an attribute does not end");
        code.replace_range(at..end, "");
    }
    let (mut depth, mut item, mut count) = (1usize, String::new(), 0usize);
    for c in code.chars() {
        match c {
            '{' | '(' | '[' => {
                depth += 1;
                item.push(c);
            }
            '}' | ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return count + usize::from(!item.trim().is_empty());
                }
                item.push(c);
            }
            ',' if depth == 1 => {
                count += usize::from(!item.trim().is_empty());
                item.clear();
            }
            _ => item.push(c),
        }
    }
    panic!("the enum at {header} does not end");
}

#[test]
fn variants_are_counted_at_brace_depth_one() {
    let source = "enum E<'a> {\n    /// A doc, with a comma, and a } brace.\n    A,\n    #[allow(dead_code)]\n    B(Vec<u8>, &'a str),\n    C {\n        x: u8,\n        y: [u8; 4],\n    },\n    D { z: u8 },\n}\nenum F { G }";
    assert_eq!(variants_of(source, "enum E<'a> {"), 4);
    assert_eq!(variants_of(source, "enum F {"), 1);
}

fn first_sample<'a>(v: &Values<'a>) -> Row<'a> {
    Row::In(
        v.repo,
        Run::History {
            with_head: true,
            starts: &[],
        },
    )
}

/// The command line and stdin a row's run builds.
fn built(row: &Row, git: &Git) -> (Vec<String>, Stdin, super::command::GitCommand) {
    let (cmd, stdin) = match row {
        Row::In(repo, run) => (run.command(repo).unwrap(), run.stdin()),
        Row::Outside(run) => (run.command(&git.program), Stdin::Null),
    };
    (cmd.argv().iter().map(text).collect(), stdin, cmd)
}

/// The kind of a run, for messages.
fn kind(run: &Row) -> &'static str {
    match run {
        Row::In(_, run) => match run {
            Run::History { .. } => "History",
            Run::Refs => "Refs",
            Run::Head => "Head",
            Run::Remotes => "Remotes",
            Run::TrackingAll => "TrackingAll",
            Run::Upstreams => "Upstreams",
            Run::TrackingOf(_) => "TrackingOf",
            Run::TrackingBatch(_) => "TrackingBatch",
            Run::Objects(_) => "Objects",
            Run::Attributes { .. } => "Attributes",
            Run::ConversionConfig => "ConversionConfig",
            Run::IgnoreCase => "IgnoreCase",
            Run::ChangedFiles { .. } => "ChangedFiles",
            Run::Stashes => "Stashes",
            Run::RefFormat => "RefFormat",
            Run::Status { .. } => "Status",
            Run::IgnoredFolders { .. } => "IgnoredFolders",
            Run::IndexSizes { .. } => "IndexSizes",
            Run::Untracked { .. } => "Untracked",
            Run::FileLog { .. } => "FileLog",
            Run::LaterCommits { .. } => "LaterCommits",
            Run::IsAncestor { .. } => "IsAncestor",
            Run::Blame { .. } => "Blame",
        },
        Row::Outside(run) => match run {
            OutsideRun::Version => "Version",
            OutsideRun::Open { .. } => "Open",
        },
    }
}

enum Row<'a> {
    In(&'a Repository, Run<'a>),
    Outside(OutsideRun<'a>),
}

struct Expected {
    /// After the global options.
    argv: Vec<&'static str>,
    /// After the variables every run gets.
    env: Vec<&'static str>,
    cwd: Option<&'static str>,
    stdin: Stdin,
}

fn expect(
    prefix: &[&'static str],
    argv: &[&'static str],
    env: &[&'static str],
    cwd: Option<&'static str>,
    stdin: Stdin,
) -> Expected {
    Expected {
        argv: prefix.iter().chain(argv).copied().collect(),
        env: env.to_vec(),
        cwd,
        stdin,
    }
}

/// The command line of a file-log run after the global options and `--literal-pathspecs`: `first`
/// tells the two runs apart (`--follow`, or `--no-renames`), `rest` follows it. Two global options
/// come first: `core.precomposeUnicode=false` in both (a Mac would rewrite the path), and
/// `diff.renameLimit=1000` for the following run (the limit `--follow` reads); then the end of the
/// options, the revision, `--` and the path.
fn file_log(
    first: &'static str,
    rest: &[&'static str],
    revision: &'static str,
    path: &'static str,
) -> Vec<&'static str> {
    let mut argv: Vec<&'static str> = vec!["-c", "core.precomposeUnicode=false"];
    if first == "--follow" {
        argv.extend(["-c", "diff.renameLimit=1000"]);
    }
    argv.extend([
        "log",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--root",
        "--diff-merges=first-parent",
        "-z",
        "--date=raw",
        "--format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s",
        "--name-status",
        "--no-relative",
        "--ignore-submodules=none",
        first,
    ]);
    argv.extend_from_slice(rest);
    argv.extend(["--end-of-options", revision, "--", path]);
    argv
}

fn text(s: &OsString) -> String {
    s.to_string_lossy().into_owned()
}

#[test]
fn every_typed_run_has_exactly_the_pinned_command_line_and_environment() {
    let git = Git {
        program: PathBuf::from("/pin/bin/git"),
        version: GitVersion::new(2, 31, 0),
        policy: crate::git::silence::Policy::new(crate::git::RunOrigin::User),
    };
    let repo = Repository::for_tests(
        &git,
        Path::new("/pin/repo/.git"),
        Some(Path::new("/pin/repo")),
    );
    let bare = Repository::for_tests(&git, Path::new("/pin/bare.git"), None);
    let config =
        ConversionConfig::parse(b"filter.lfs.clean\ngit-lfs clean -- %f\0core.autocrlf\ninput\0");
    let no_filters = ConversionConfig::parse(b"");
    let branch = RefName::branch("--output=x").unwrap();
    let batch = hostile_batch();
    let commit = ObjectId::from_hex(COMMIT).unwrap();
    let parent = ObjectId::from_hex(PARENT).unwrap();
    let all_attributes = [
        Attribute::Filter,
        Attribute::WorkingTreeEncoding,
        Attribute::Text,
        Attribute::Crlf,
        Attribute::Eol,
        Attribute::Ident,
    ];
    let paths: [&[u8]; 3] = [b"-a", b"b\nc", b"--output=x"];
    let cwd = Some("/pin/repo/.git"); // the work tree does not exist, so the git dir
    let bare_cwd = Some("/pin/bare.git");
    let log = [
        "log",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--date-order",
        "--date=raw",
        "-z",
        "--format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s",
        "--branches",
        "--remotes",
        "--tags",
    ];
    let with_head: Vec<&str> = log.iter().copied().chain(["HEAD", "--"]).collect();
    let without_head: Vec<&str> = log.iter().copied().chain(["--"]).collect();
    // The starts are not arguments: `--ignore-missing --stdin` are, and the ids go to stdin. The
    // option comes first: Git reads stdin where it meets `--stdin`, so an id whose object is gone
    // is ignored only if the option was read before.
    let with_starts: Vec<&str> = log
        .iter()
        .copied()
        .chain(["--ignore-missing", "--stdin", "HEAD", "--"])
        .collect();
    let without_head_start: Vec<&str> = log
        .iter()
        .copied()
        .chain(["--ignore-missing", "--stdin", "--"])
        .collect();
    let refs = [
        "for-each-ref",
        "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(HEAD)",
        "refs/heads",
        "refs/remotes",
        "refs/tags",
    ];
    let diff_tree = [
        "diff-tree",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--no-relative",
        "--ignore-submodules=none",
        "-z",
        "-r",
    ];
    let raw: Vec<&str> = diff_tree
        .iter()
        .copied()
        .chain(["--raw", "-M50%", "-l1000", PARENT, COMMIT, "--"])
        .collect();
    let numstat: Vec<&str> = diff_tree
        .iter()
        .copied()
        .chain([
            "--numstat",
            "-M50%",
            "-l7",
            "--root",
            "--no-commit-id",
            COMMIT,
            "--",
        ])
        .collect();
    let status = [
        "status",
        "--ignore-submodules=dirty",
        "--porcelain=v2",
        "-z",
        "--branch",
        "--no-ahead-behind",
        "--untracked-files=normal",
        "--ignored=no",
        "--find-renames",
    ];
    let ignored_folders = [
        "status",
        "--ignore-submodules=dirty",
        "--porcelain=v2",
        "-z",
        "--untracked-files=normal",
        "--ignored=matching",
        "--no-renames",
    ];
    let config_off = [
        "GIT_CONFIG_COUNT=1",
        "GIT_CONFIG_KEY_0=core.useBuiltinFSMonitor",
        "GIT_CONFIG_VALUE_0=false",
    ];

    // The options of every blame, in order. `-c blame.showRoot=false` keeps the boundary mark of a
    // root commit whatever the config says. `--no-textconv` stops a textconv program and keeps
    // Git's lines the raw blob's. `--no-ignore-revs-file` clears the list a config names, a missing file
    // included: `--ignore-revs-file=` and `-c blame.ignoreRevsFile=` do not. The algorithm and the indent heuristic are Git's
    // defaults, set against `diff.algorithm` and `diff.indentHeuristic`.
    let blame_options = [
        "-c",
        "blame.showRoot=false",
        "blame",
        "--incremental",
        "--no-textconv",
        "--diff-algorithm=myers",
        "--indent-heuristic",
        "--no-ignore-revs-file",
    ];
    let blame_at =
        |more: &[&'static str], rev: &'static str, path: &'static str| -> Vec<&'static str> {
            blame_options
                .iter()
                .copied()
                .chain(more.iter().copied())
                .chain([rev, "--", path])
                .collect()
        };
    let blame_disk = |more: &[&'static str], path: &'static str| -> Vec<&'static str> {
        blame_options
            .iter()
            .copied()
            .chain(more.iter().copied())
            .chain(["--", path])
            .collect()
    };

    let two_starts = [commit, parent];
    let one_start = [parent];
    let rows: Vec<(Row, Expected)> = vec![
        (
            Row::In(
                &repo,
                Run::History {
                    with_head: true,
                    starts: &[],
                },
            ),
            expect(IN_WORK_TREE, &with_head, &["GIT_FLUSH=0"], cwd, Stdin::Null),
        ),
        (
            Row::In(
                &repo,
                Run::History {
                    with_head: true,
                    starts: &two_starts,
                },
            ),
            expect(
                IN_WORK_TREE,
                &with_starts,
                &["GIT_FLUSH=0"],
                cwd,
                Stdin::Ids,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::History {
                    with_head: false,
                    starts: &one_start,
                },
            ),
            expect(
                IN_WORK_TREE,
                &without_head_start,
                &["GIT_FLUSH=0"],
                cwd,
                Stdin::Ids,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::History {
                    with_head: false,
                    starts: &[],
                },
            ),
            expect(
                IN_WORK_TREE,
                &without_head,
                &["GIT_FLUSH=0"],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &bare,
                Run::History {
                    with_head: true,
                    starts: &[],
                },
            ),
            expect(
                BARE,
                &with_head,
                &["GIT_IMPLICIT_WORK_TREE=0", "GIT_FLUSH=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Refs),
            expect(IN_WORK_TREE, &refs, &[], cwd, Stdin::Null),
        ),
        (
            Row::In(&bare, Run::Refs),
            expect(
                BARE,
                &refs,
                &["GIT_IMPLICIT_WORK_TREE=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Head),
            expect(
                IN_WORK_TREE,
                &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Remotes),
            expect(IN_WORK_TREE, &["remote"], &[], cwd, Stdin::Null),
        ),
        (
            Row::In(&repo, Run::TrackingAll),
            expect(
                IN_WORK_TREE,
                &[
                    "for-each-ref",
                    "--format=%(refname)%00%(upstream)%00%(upstream:track)",
                    "refs/heads",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Upstreams),
            expect(
                IN_WORK_TREE,
                &[
                    "for-each-ref",
                    "--format=%(refname)%00%(objectname)%00%(upstream)",
                    "refs/heads",
                    "refs/remotes",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::TrackingOf(&branch)),
            expect(
                IN_WORK_TREE,
                &[
                    "for-each-ref",
                    "--format=%(refname)%00%(upstream)%00%(upstream:track)",
                    "refs/heads/--output=x",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::TrackingBatch(&batch)),
            expect(
                IN_WORK_TREE,
                &[
                    "for-each-ref",
                    "--format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:track)",
                    "--",
                    "refs/heads/--output=x",
                    "refs/remotes/origin/--output=x",
                    "refs/heads/--end-of-options",
                    "refs/heads/%(objectname)",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&bare, Run::TrackingBatch(&batch[..1])),
            expect(
                BARE,
                &[
                    "for-each-ref",
                    "--format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:track)",
                    "--",
                    "refs/heads/--output=x",
                ],
                &["GIT_IMPLICIT_WORK_TREE=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Objects(Mode::Batch)),
            expect(
                IN_WORK_TREE,
                &["cat-file", "--batch"],
                &[],
                cwd,
                Stdin::Piped,
            ),
        ),
        (
            Row::In(&repo, Run::Objects(Mode::Check)),
            expect(
                IN_WORK_TREE,
                &["cat-file", "--batch-check"],
                &[],
                cwd,
                Stdin::Piped,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Attributes {
                    names: &all_attributes,
                    paths: &paths,
                },
            ),
            expect(
                IN_WORK_TREE,
                &[
                    "check-attr",
                    "-z",
                    "--stdin",
                    "filter",
                    "working-tree-encoding",
                    "text",
                    "crlf",
                    "eol",
                    "ident",
                ],
                &[],
                cwd,
                Stdin::Paths,
            ),
        ),
        (
            Row::In(&repo, Run::ConversionConfig),
            expect(
                IN_WORK_TREE,
                &[
                    "config",
                    "-z",
                    "--includes",
                    "--get-regexp",
                    r"^(filter\..+|core\.autocrlf|core\.ignorecase)$",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::IgnoreCase),
            expect(
                IN_WORK_TREE,
                &[
                    "config",
                    "--includes",
                    "--type=bool",
                    "--get",
                    "core.ignorecase",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::ChangedFiles {
                    commit,
                    first_parent: Some(parent),
                    output: TreeDiffOutput::Raw,
                    rename_limit: 1000,
                },
            ),
            expect(IN_WORK_TREE, &raw, &[], cwd, Stdin::Null),
        ),
        (
            Row::In(
                &repo,
                Run::ChangedFiles {
                    commit,
                    first_parent: None,
                    output: TreeDiffOutput::Numstat,
                    rename_limit: 7,
                },
            ),
            expect(IN_WORK_TREE, &numstat, &[], cwd, Stdin::Null),
        ),
        (
            Row::In(&repo, Run::Stashes),
            expect(
                IN_WORK_TREE,
                &[
                    "log",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--submodule=short",
                    "-g",
                    "-z",
                    "--ignore-missing",
                    "--format=%H%x00%P%x00%ct%x00%gd%x00%gs",
                    "refs/stash",
                    "--",
                ],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        // Started only where the common dir holds an entry named `reftable`, after the history.
        (
            Row::In(&repo, Run::RefFormat),
            expect(
                IN_WORK_TREE,
                &["rev-parse", "--show-ref-format"],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&bare, Run::RefFormat),
            expect(
                BARE,
                &["rev-parse", "--show-ref-format"],
                &["GIT_IMPLICIT_WORK_TREE=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(&repo, Run::Status { config: &config }),
            expect(READS_WORK_TREE, &status, LFS_OFF, cwd, Stdin::Null),
        ),
        (
            Row::In(
                &repo,
                Run::Status {
                    config: &no_filters,
                },
            ),
            expect(READS_WORK_TREE, &status, &config_off, cwd, Stdin::Null),
        ),
        (
            Row::In(&repo, Run::IgnoredFolders { config: &config }),
            expect(READS_WORK_TREE, &ignored_folders, LFS_OFF, cwd, Stdin::Null),
        ),
        (
            Row::In(
                &repo,
                Run::IgnoredFolders {
                    config: &no_filters,
                },
            ),
            expect(
                READS_WORK_TREE,
                &ignored_folders,
                &config_off,
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::IndexSizes {
                    config: &config,
                    paths: &paths,
                },
            ),
            expect(
                READS_WORK_TREE,
                &[
                    "ls-files",
                    "--debug",
                    "-z",
                    "--",
                    "-a",
                    "b\nc",
                    "--output=x",
                ],
                LFS_OFF,
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Untracked {
                    config: &config,
                    folder: b"-dir",
                },
            ),
            expect(
                READS_WORK_TREE,
                &[
                    "ls-files",
                    "--others",
                    "--exclude-standard",
                    "-z",
                    "--",
                    "-dir/",
                ],
                LFS_OFF,
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::FileLog {
                    start: commit,
                    path: b"-dir/\n*",
                },
            ),
            expect(
                READS_WORK_TREE,
                &file_log("--follow", &["-M50%", "-l1000"], COMMIT, "-dir/\n*"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &bare,
                Run::FileLog {
                    start: commit,
                    path: b"--output=x",
                },
            ),
            expect(
                BARE_LITERAL,
                &file_log("--follow", &["-M50%", "-l1000"], COMMIT, "--output=x"),
                &["GIT_IMPLICIT_WORK_TREE=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::LaterCommits {
                    start: parent,
                    head: commit,
                    path: b"-dir/\n*",
                },
            ),
            expect(
                READS_WORK_TREE,
                &file_log("--no-renames", &["--no-follow"], RANGE, "-dir/\n*"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::IsAncestor {
                    ancestor: parent,
                    descendant: commit,
                },
            ),
            expect(
                IN_WORK_TREE,
                &["merge-base", "--is-ancestor", PARENT, COMMIT],
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::Commit(commit),
                    path: b"-a",
                    moved: false,
                    copied: false,
                },
            ),
            expect(
                IN_WORK_TREE,
                &blame_at(&[], COMMIT, "-a"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::Commit(commit),
                    path: b"b\nc",
                    moved: true,
                    copied: false,
                },
            ),
            expect(
                IN_WORK_TREE,
                &blame_at(&["-M"], COMMIT, "b\nc"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::Commit(commit),
                    path: b"--output=x",
                    moved: false,
                    copied: true,
                },
            ),
            expect(
                IN_WORK_TREE,
                &blame_at(&["-C"], COMMIT, "--output=x"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::Commit(commit),
                    path: b"-a",
                    moved: true,
                    copied: true,
                },
            ),
            expect(
                IN_WORK_TREE,
                &blame_at(&["-M", "-C"], COMMIT, "-a"),
                &[],
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &bare,
                Run::Blame {
                    target: BlameTarget::Commit(commit),
                    path: b"-a",
                    moved: false,
                    copied: false,
                },
            ),
            expect(
                BARE,
                &blame_at(&[], COMMIT, "-a"),
                &["GIT_IMPLICIT_WORK_TREE=0"],
                bare_cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::WorkTree { config: &config },
                    path: b"-a",
                    moved: true,
                    copied: false,
                },
            ),
            expect(
                READS_WORK_TREE,
                &blame_disk(&["-M"], "-a"),
                LFS_OFF,
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::In(
                &repo,
                Run::Blame {
                    target: BlameTarget::WorkTree {
                        config: &no_filters,
                    },
                    path: b"b\nc",
                    moved: false,
                    copied: false,
                },
            ),
            expect(
                READS_WORK_TREE,
                &blame_disk(&[], "b\nc"),
                &config_off,
                cwd,
                Stdin::Null,
            ),
        ),
        (
            Row::Outside(OutsideRun::Version),
            expect(&[], &["--version"], &[], None, Stdin::Null),
        ),
        (
            Row::Outside(OutsideRun::Open {
                folder: Path::new("/pin/folder"),
            }),
            expect(
                &[],
                &[
                    "rev-parse",
                    "--path-format=absolute",
                    "--git-dir",
                    "--git-common-dir",
                    "--is-bare-repository",
                    "--show-object-format",
                    "--git-path",
                    "objects/info",
                    "--show-toplevel",
                ],
                &[],
                Some("/pin/folder"),
                Stdin::Null,
            ),
        ),
    ];

    let expected_argv = |want: &Expected| -> Vec<String> {
        GLOBAL
            .iter()
            .chain(&want.argv)
            .map(|s| s.to_string())
            .collect()
    };

    // One sample of every kind of run: each needs a row of its own kind whose command line is
    // the one the sample builds (two rows may share it and differ in their environment), so a
    // new run can neither go without a row nor borrow the row of another kind.
    let values = Values {
        repo: &repo,
        config: &config,
        branch: &branch,
        batch: &batch,
        commit,
        attributes: &all_attributes,
        paths: &paths,
    };
    let mut samples = vec![first_sample(&values)];
    while let Some(next) = next_sample(samples.last().unwrap(), &values) {
        assert!(samples.len() < 100, "the chain of samples never ends");
        samples.push(next);
    }
    // The chain is only as long as its arms lead on, so an arm that ends it early (or leaves a
    // variant out) would hide a run. The number of variants in `run.rs` is the check.
    let source = include_str!("../run.rs");
    let declared = variants_of(source, "pub(crate) enum Run<'a> {")
        + variants_of(source, "pub(crate) enum OutsideRun<'a> {");
    assert_eq!(
        samples.len(),
        declared,
        "`Run` and `OutsideRun` declare {declared} variants, the chain of samples reaches {}: a \
         variant is not in the chain, so it has no sample and no pinned row",
        samples.len()
    );
    let mut kinds: Vec<&str> = samples.iter().map(kind).collect();
    kinds.sort_unstable();
    let count = kinds.len();
    kinds.dedup();
    assert_eq!(kinds.len(), count, "a kind of run is sampled twice");
    for sample in &samples {
        let name = kind(sample);
        let (argv, _, _) = built(sample, &git);
        assert!(
            rows.iter()
                .any(|(row, want)| kind(row) == name && expected_argv(want) == argv),
            "the sample of {name} has no pinned row of its kind with its command line {argv:?}"
        );
    }
    for (row, _) in &rows {
        assert!(
            kinds.contains(&kind(row)),
            "the row of {} has no sample",
            kind(row)
        );
    }

    for (row, want) in &rows {
        let name = kind(row);
        let (argv, stdin, cmd) = built(row, &git);
        assert!(cmd.is_watched(), "{name} is not watched for silence");
        // The label is what the user reads in an error and in the silence question: `git` and the
        // subcommand, never the value of an option that comes before it (`-c key=value`).
        let label = cmd.label();
        let word = label
            .strip_prefix("git ")
            .unwrap_or_else(|| panic!("the label of {name} is {label:?}"));
        assert!(
            word.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "the label of {name} is {label:?}, not `git <subcommand>`"
        );
        assert_eq!(argv, expected_argv(want), "the command line of {name}");
        for arg in argv.iter().filter(|a| a.starts_with("--format=")) {
            // `pretty.c` reads a format with a `%` as a format of its own and never looks it up
            // as a `pretty.<name>` alias.
            assert!(arg.contains('%'), "{name}: {arg} could name a pretty alias");
        }
        let env: Vec<String> = cmd
            .engine_env()
            .iter()
            .map(|(k, v)| format!("{}={}", text(k), text(v)))
            .collect();
        let expected_env: Vec<String> =
            ENV.iter().chain(&want.env).map(|s| s.to_string()).collect();
        assert_eq!(env, expected_env, "the environment of {name}");
        assert_eq!(
            cmd.cwd().map(|p| p.to_string_lossy().into_owned()),
            want.cwd.map(str::to_string),
            "the starting folder of {name}"
        );
        assert_eq!(stdin, want.stdin, "the stdin of {name}");
        assert_eq!(
            cmd.has_piped_stdin(),
            want.stdin != Stdin::Null,
            "the stdin pipe of {name}"
        );
    }
}

/// A path Git could read as something else than one file of the work tree is refused before any
/// command is built: nothing empty, no NUL (an argument cannot hold one), no `.` or `..` and no
/// empty part (`a//b`, a leading or trailing `/`). A name that starts with `-` is fine: it
/// comes after `--`.
#[test]
fn a_blame_path_that_is_not_one_file_name_is_refused() {
    let repo = pinned_repository();
    let commit = ObjectId::from_hex(COMMIT).unwrap();
    fn blame<'a>(commit: ObjectId, path: &'a [u8]) -> Run<'a> {
        Run::Blame {
            target: BlameTarget::Commit(commit),
            path,
            moved: false,
            copied: false,
        }
    }
    for ok in [
        b"a".as_slice(),
        b"-x",
        b"a/b/c.txt",
        b"with space",
        b"line\nfeed",
        b"quote\"s",
        b"*",
        b"...",
        b".hidden",
    ] {
        assert!(
            blame(commit, ok).command(&repo).is_ok(),
            "{}",
            String::from_utf8_lossy(ok)
        );
    }
    // Names Windows does not have (see the next test); data like any other elsewhere.
    for name in [&b":(top)x"[..], b"a\\b"] {
        assert_eq!(
            blame(commit, name).command(&repo).is_ok(),
            !cfg!(windows),
            "{}",
            String::from_utf8_lossy(name)
        );
    }
    for bad in [
        b"".as_slice(),
        b"a\0b",
        b".",
        b"..",
        b"a/../b",
        b"./a",
        b"a/./b",
        b"/a",
        b"a/",
        b"a//b",
    ] {
        assert!(
            blame(commit, bad).command(&repo).is_err(),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn a_backslash_and_a_colon_are_not_part_of_a_name_on_windows_only() {
    use super::blame_path_refusal;
    for name in [&b"a\\b"[..], b"C:x", b"a:b", b"dir/f:ads", b"dir\\f"] {
        assert!(
            blame_path_refusal(name, true).is_some(),
            "{} on Windows",
            String::from_utf8_lossy(name)
        );
        assert!(
            blame_path_refusal(name, false).is_none(),
            "{} elsewhere",
            String::from_utf8_lossy(name)
        );
    }
    for name in [&b"a/b.txt"[..], b"-x", b"with space", b"*", b".hidden"] {
        assert!(blame_path_refusal(name, true).is_none());
        assert!(blame_path_refusal(name, false).is_none());
    }
    // The other refusals are the same everywhere.
    for name in [&b""[..], b"a\0b", b"..", b"a//b", b"/a"] {
        assert!(blame_path_refusal(name, true).is_some());
        assert!(blame_path_refusal(name, false).is_some());
    }
}

#[test]
fn the_starts_are_written_to_stdin_as_hex_lines_and_nothing_else() {
    let commit = ObjectId::from_hex(COMMIT).unwrap();
    let parent = ObjectId::from_hex(PARENT).unwrap();
    let starts = [commit, parent];
    let run = Run::History {
        with_head: true,
        starts: &starts,
    };
    assert_eq!(run.input(), format!("{COMMIT}\n{PARENT}\n").into_bytes());
    let none = Run::History {
        with_head: true,
        starts: &[],
    };
    assert_eq!(none.stdin(), Stdin::Null);
    assert!(none.input().is_empty());
}

/// The history run that is started before its starts are known (a reftable repository, whose
/// stash list comes from Git) builds exactly the command of the pinned history run with starts:
/// the same arguments, environment and starting folder, and a piped stdin.
#[test]
fn the_history_that_waits_for_its_starts_is_the_pinned_history_with_starts() {
    let git = Git {
        program: PathBuf::from("/pin/bin/git"),
        version: GitVersion::new(2, 31, 0),
        policy: crate::git::silence::Policy::new(crate::git::RunOrigin::User),
    };
    let repo = Repository::for_tests(
        &git,
        Path::new("/pin/repo/.git"),
        Some(Path::new("/pin/repo")),
    );
    let bare = Repository::for_tests(&git, Path::new("/pin/bare.git"), None);
    let commit = ObjectId::from_hex(COMMIT).unwrap();
    let starts = [commit];
    let env = |cmd: &super::command::GitCommand| -> Vec<String> {
        cmd.engine_env()
            .iter()
            .map(|(k, v)| format!("{}={}", text(k), text(v)))
            .collect()
    };
    for repo in [&repo, &bare] {
        for with_head in [true, false] {
            let waiting = super::history_waiting_command(repo, with_head).unwrap();
            let given = Run::History {
                with_head,
                starts: &starts,
            };
            let pinned = given.command(repo).unwrap();
            let argv = |cmd: &super::command::GitCommand| -> Vec<String> {
                cmd.argv().iter().map(text).collect()
            };
            assert_eq!(argv(&waiting), argv(&pinned), "with_head {with_head}");
            assert!(
                argv(&waiting).iter().any(|a| a == "--stdin"),
                "it reads its starts from stdin"
            );
            assert_eq!(env(&waiting), env(&pinned));
            assert_eq!(waiting.cwd(), pinned.cwd());
            assert!(waiting.has_piped_stdin(), "its stdin is a pipe");
            assert!(waiting.is_watched(), "it is watched for silence");
        }
    }
}

/// A batch whose names look like options, an option end and a format: each is a ref name after
/// `--`, never an option.
fn hostile_batch() -> Vec<RefName> {
    [
        "refs/heads/--output=x",
        "refs/remotes/origin/--output=x",
        "refs/heads/--end-of-options",
        "refs/heads/%(objectname)",
    ]
    .iter()
    .map(|name| RefName::new(name).unwrap())
    .collect()
}

fn pinned_repository() -> Repository {
    let git = Git {
        program: PathBuf::from("/pin/bin/git"),
        version: GitVersion::new(2, 31, 0),
        policy: crate::git::silence::Policy::new(crate::git::RunOrigin::User),
    };
    Repository::for_tests(
        &git,
        Path::new("/pin/repo/.git"),
        Some(Path::new("/pin/repo")),
    )
}

/// `n` branch names of `len` bytes each.
fn branches(n: usize, len: usize) -> Vec<RefName> {
    (0..n)
        .map(|i| {
            let head = format!("refs/heads/{i}-");
            let name = format!("{head}{}", "x".repeat(len - head.len()));
            assert_eq!(name.len(), len);
            RefName::new(&name).unwrap()
        })
        .collect()
}

/// An empty batch would list every ref and count every branch; a batch past the bounds could
/// pass the system's command-line limit; a name outside the two folders is not a branch or the
/// ref a branch tracks. The engine refuses each, and builds nothing.
#[test]
fn a_batch_is_refused_when_empty_past_its_bounds_or_outside_the_branch_folders() {
    let repo = pinned_repository();
    assert!(Run::TrackingBatch(&[]).command(&repo).is_err(), "empty");
    let most = branches(super::BATCH_REFS, 40);
    assert!(Run::TrackingBatch(&most).command(&repo).is_ok());
    let over = branches(super::BATCH_REFS + 1, 40);
    assert!(Run::TrackingBatch(&over).command(&repo).is_err(), "names");
    // The names' lengths add up to exactly the bound, then to one byte more.
    let len = super::BATCH_BYTES / 8;
    let mut full = branches(8, len);
    assert!(Run::TrackingBatch(&full).command(&repo).is_ok());
    full[7] = RefName::new(&format!("{}y", full[7].as_str())).unwrap();
    assert!(Run::TrackingBatch(&full).command(&repo).is_err(), "bytes");
    for outside in [
        "refs/tags/v1",
        "refs/stash",
        "refs/notes/x",
        "refs/headsx/y",
    ] {
        let names = [
            RefName::new("refs/heads/main").unwrap(),
            RefName::new(outside).unwrap(),
        ];
        assert!(
            Run::TrackingBatch(&names).command(&repo).is_err(),
            "{outside}"
        );
    }
}

/// Every name of a batch sits after `--`, once each, in the order given.
#[test]
fn the_names_of_a_batch_follow_the_end_of_the_options_in_order() {
    let repo = pinned_repository();
    let names = branches(super::BATCH_REFS, 20);
    let cmd = Run::TrackingBatch(&names).command(&repo).unwrap();
    let argv: Vec<String> = cmd.argv().iter().map(text).collect();
    let end = argv
        .iter()
        .position(|a| a == "--")
        .expect("an end of options");
    let after: Vec<&str> = argv[end + 1..].iter().map(String::as_str).collect();
    let want: Vec<&str> = names.iter().map(RefName::as_str).collect();
    assert_eq!(after, want);
}

/// The path of a file-log run is checked before any process starts, and the run puts it last,
/// after `--`, with the revision before `--` behind `--end-of-options`.
#[test]
fn the_path_of_a_file_log_run_is_checked_and_placed_after_the_end_of_the_options() {
    let repo = pinned_repository();
    let commit = ObjectId::from_hex(COMMIT).unwrap();
    for path in [&b""[..], b"a\0b", b"\0"] {
        assert!(
            Run::FileLog {
                start: commit,
                path
            }
            .command(&repo)
            .is_err()
        );
        assert!(
            Run::LaterCommits {
                start: commit,
                head: commit,
                path
            }
            .command(&repo)
            .is_err()
        );
        assert!(Run::check_log_path(path).is_err());
    }
    for path in [
        &b"-x"[..],
        b"--output=x",
        b"--",
        b"a b\nc",
        b":(top)x",
        b"*",
        b"\xff",
    ] {
        if !cfg!(unix) && std::str::from_utf8(path).is_err() {
            continue;
        }
        if cfg!(windows) && path.contains(&b':') {
            continue; // refused there, see `the_file_log_and_the_blame_runs_refuse_the_same_paths`
        }
        let cmd = Run::FileLog {
            start: commit,
            path,
        }
        .command(&repo)
        .unwrap();
        let argv: Vec<String> = cmd.argv().iter().map(text).collect();
        let n = argv.len();
        assert_eq!(argv[n - 4], "--end-of-options");
        assert_eq!(argv[n - 3], COMMIT);
        assert_eq!(argv[n - 2], "--");
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert_eq!(
                cmd.argv()[n - 1].as_bytes(),
                path,
                "the path, as it is, is last"
            );
        }
        assert_eq!(
            argv.iter().filter(|a| a.as_str() == "--").count(),
            1 + usize::from(path == b"--"),
            "one `--` of the run, plus the path when it is `--`"
        );
    }
}

/// Windows reads a backslash as a separator and passes text only: both are refused there, not
/// guessed at.
#[test]
fn on_windows_a_file_log_path_with_a_backslash_or_not_utf8_is_refused() {
    assert!(super::log_path_arg(b"dir\\file", true).is_err());
    assert!(super::log_path_arg(b"caf\xe9", true).is_err());
    assert!(super::log_path_arg(b"dir/file", true).is_ok());
    assert!(super::log_path_arg(b"dir\\file", false).is_ok());
    assert!(super::log_path_arg(b"", true).is_err());
}

/// The blame runs and the file-log runs agree on what is not the path of one file: the rule is
/// the same function. A colon and a backslash are not part of a name on Windows; a path with an
/// empty part, `.` or `..` is no file's path anywhere.
#[test]
fn the_file_log_and_the_blame_runs_refuse_the_same_paths() {
    for windows in [true, false] {
        for name in [
            &b"a\\b"[..],
            b"C:x",
            b"a:b",
            b"dir/f:ads",
            b"dir/ok.txt",
            b"-x",
            b"*",
            b"",
            b"a\0b",
            b"..",
            b"a//b",
            b"/a",
            b"a/",
            b"a/./b",
            b".hidden",
        ] {
            assert_eq!(
                super::blame_path_refusal(name, windows).is_none(),
                super::log_path_arg(name, windows).is_ok(),
                "{} (windows: {windows})",
                String::from_utf8_lossy(name)
            );
        }
    }
}

/// The later-commits run asks for `start..head` in one argument of 40 hex digits, two dots and 40
/// more: an id cannot start an option, and neither can the pair.
#[test]
fn the_later_commits_revision_is_two_ids_joined_by_two_dots() {
    let repo = pinned_repository();
    let start = ObjectId::from_hex(PARENT).unwrap();
    let head = ObjectId::from_hex(COMMIT).unwrap();
    let cmd = Run::LaterCommits {
        start,
        head,
        path: b"f",
    }
    .command(&repo)
    .unwrap();
    let argv: Vec<String> = cmd.argv().iter().map(text).collect();
    assert_eq!(argv[argv.len() - 3], RANGE);
    assert_eq!(
        cmd.label(),
        "git log",
        "the `-c` options come before the subcommand and are not it"
    );
    assert!(!argv.iter().any(|a| a == "--follow"), "it does not follow");
    assert!(argv.iter().any(|a| a == "--no-renames"));
    assert!(
        argv.iter().any(|a| a == "--no-follow"),
        "log.follow=true in a config does not make it follow"
    );
}
