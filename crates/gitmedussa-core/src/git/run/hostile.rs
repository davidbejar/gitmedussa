//! Every typed run against an armed repository, with hostile data in every slot it has.
//!
//! The repository's config names a trap program for everything a read could start: a textconv
//! driver, an external diff, a merge driver (which `--remerge-diff` would start), the signature
//! program (which `%G?` or `--show-signature` would start), a pager, a clean, smudge and process
//! filter, and a file-system monitor hook. A `pretty.evil` alias asks for `%G?`, and
//! `format.pretty=evil` makes it the default format. The data is hostile too: a branch called
//! `--output=x` and one called `evil`, a tag called `-t`, a remote called `--upload-pack=x`, a
//! stash message full of format directives, and paths that start with `-` or hold a line feed.
//!
//! Each run must start no trap, change nothing below the test folder (the git dir included, so
//! no `tmp_objdir-*` either) and write no file. The traps are first shown to fire for plain Git,
//! except the pager, which needs a terminal.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::{Attribute, OutsideRun, Run, TreeDiffOutput};
use crate::git::batch::Mode;
use crate::git::{ConversionConfig, Git, RefName, Repository};
use crate::oid::ObjectId;
use crate::test_support::{age_file_to, git, git_lenient, marker_program, TempDir};

/// Every file and folder below `dir`, with the bytes of each file.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                out.insert(path.clone(), None);
                stack.push(path);
            } else if kind.is_symlink() {
                out.insert(path.clone(), Some(b"<symlink>".to_vec()));
            } else {
                out.insert(path.clone(), Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    out
}

struct Armed {
    _dir: TempDir,
    base: PathBuf,
    root: PathBuf,
    markers: Vec<(&'static str, PathBuf)>,
}

impl Armed {
    /// The traps that fired since the last call, by name; their markers are removed.
    fn fired(&self) -> Vec<&'static str> {
        let mut fired = Vec::new();
        for (name, marker) in &self.markers {
            if marker.exists() {
                fired.push(*name);
                let _ = std::fs::remove_file(marker);
            }
        }
        fired
    }
}

/// Builds the armed repository. The history is made first, the traps set last, so that making
/// it starts none of them.
fn armed() -> Armed {
    armed_in(None)
}

/// [`armed`] with the ref storage `format` (`--ref-format`), or Git's default.
fn armed_in(format: Option<&str>) -> Armed {
    let dir = TempDir::new("hostile-runs");
    let base = dir.path().to_path_buf();
    let root = base.join("r");
    std::fs::create_dir_all(&root).unwrap();
    match format {
        Some(format) => git(&root, ["init", "-q", &format!("--ref-format={format}")]),
        None => git(&root, ["init", "-q"]),
    };
    std::fs::write(
        root.join(".gitattributes"),
        "*.txt diff=t merge=evil filter=f\n*.md filter=g\n",
    )
    .unwrap();
    std::fs::write(root.join("a.txt"), "a\nb\nc\n").unwrap();
    std::fs::write(root.join("-x.txt"), "dash\n").unwrap();
    std::fs::write(root.join("b.md"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-qm", "base"]);
    git(&root, ["checkout", "-qb", "side"]);
    std::fs::write(root.join("a.txt"), "a\nSIDE\nc\n").unwrap();
    git(&root, ["commit", "-qam", "side"]);
    git(&root, ["checkout", "-q", "main"]);
    std::fs::write(root.join("a.txt"), "a\nMAIN\nc\n").unwrap();
    std::fs::write(root.join("b.md"), "two\n").unwrap();
    git(&root, ["commit", "-qam", "main"]);
    let _ = git_lenient(&root, ["merge", "-q", "side"]);
    std::fs::write(root.join("a.txt"), "a\nRESOLVED\nc\n").unwrap();
    git(&root, ["add", "a.txt"]);
    git(&root, ["commit", "-qm", "merge"]);
    // A commit with a signature header, so `%G?` would start the signature program.
    let tree = git(&root, ["rev-parse", "HEAD^{tree}"]);
    let signed = format!(
        "tree {tree}\nauthor x <x@x> 1 +0000\ncommitter x <x@x> 1 +0000\ngpgsig -----BEGIN \
         PGP SIGNATURE-----\n \n abc\n -----END PGP SIGNATURE-----\n\nsigned\n"
    );
    std::fs::write(base.join("signed.txt"), signed).unwrap();
    let signed_file = base.join("signed.txt").to_string_lossy().into_owned();
    let signed = git(
        &root,
        ["hash-object", "-t", "commit", "-w", signed_file.as_str()],
    );
    std::fs::remove_file(base.join("signed.txt")).unwrap();
    git(&root, ["update-ref", "refs/heads/signed", signed.as_str()]);
    // Hostile names.
    git(&root, ["update-ref", "refs/heads/--output=x", "HEAD"]);
    git(&root, ["update-ref", "refs/heads/evil", "HEAD"]);
    git(&root, ["update-ref", "refs/tags/-t", "HEAD"]);
    git(&root, ["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
    git(
        &root,
        [
            "config",
            "remote.origin.url",
            "https://example.invalid/r.git",
        ],
    );
    git(
        &root,
        [
            "config",
            "remote.--upload-pack=x.url",
            "https://example.invalid/x.git",
        ],
    );
    git(&root, ["config", "branch.main.remote", "origin"]);
    git(&root, ["config", "branch.main.merge", "refs/heads/main"]);
    git(&root, ["config", "branch.--output=x.remote", "origin"]);
    git(
        &root,
        ["config", "branch.--output=x.merge", "refs/heads/main"],
    );
    // A stash whose message is made of format directives and options.
    std::fs::write(root.join("a.txt"), "a\nSTASHED\nc\n").unwrap();
    git(
        &root,
        [
            "stash",
            "push",
            "-q",
            "-m",
            "%G? %H %(signature) %x00 --output=x evil",
        ],
    );
    // Uncommitted changes: one staged, one on disk only, untracked files with hostile names.
    std::fs::write(root.join("a.txt"), "a\nSTAGED\nc\n").unwrap();
    git(&root, ["add", "a.txt"]);
    std::fs::write(root.join("-x.txt"), "DASH\n").unwrap();
    std::fs::create_dir_all(root.join("-dir")).unwrap();
    std::fs::write(root.join("-dir").join("--output=x"), "x\n").unwrap();
    #[cfg(unix)]
    std::fs::write(root.join("line\nfeed.txt"), "x\n").unwrap();

    // The traps.
    let mut markers = Vec::new();
    let mut trap = |name: &'static str| {
        let (program, marker) = marker_program(&base.join("traps").join(name));
        markers.push((name, marker));
        program
    };
    let settings = [
        ("diff.t.textconv", trap("textconv")),
        ("diff.t.command", trap("diff-command")),
        ("merge.evil.driver", format!("{} %O %A %B", trap("merge"))),
        ("gpg.program", trap("gpg")),
        ("gpg.ssh.program", trap("gpg-ssh")),
        ("gpg.x509.program", trap("gpg-x509")),
        ("core.pager", trap("pager")),
        ("diff.external", trap("external")),
        ("filter.f.clean", trap("clean")),
        ("filter.g.clean", trap("clean-g")),
        ("filter.f.smudge", trap("smudge")),
        ("filter.f.process", trap("process")),
        ("core.fsmonitor", trap("fsmonitor")),
        ("core.sshCommand", trap("ssh")),
        ("remote.origin.uploadpack", trap("upload-pack")),
    ];
    for (key, value) in &settings {
        git(&root, ["config", key, value.as_str()]);
    }
    for (key, value) in [
        ("pretty.evil", "%H %G?"),
        ("format.pretty", "evil"),
        ("log.showSignature", "true"),
        ("diff.submodule", "diff"),
        ("color.ui", "always"),
        ("status.showUntrackedFiles", "all"),
        ("pager.log", "true"),
        ("pager.status", "true"),
        ("core.untrackedCache", "true"),
    ] {
        git(&root, ["config", key, value]);
    }
    // Stat data that no longer matches the index, so Git has to read the files.
    for file in ["a.txt", "-x.txt", "b.md"] {
        age_file_to(&root.join(file), 1_000_000_000);
    }
    Armed {
        _dir: dir,
        base,
        root,
        markers,
    }
}

/// Plain Git starts the traps: the repository is armed.
fn assert_armed(armed: &Armed) {
    let root = &armed.root;
    // The process filter, which does not speak the protocol, would stop the other controls.
    let plain = |args: &[&str]| {
        let mut all = vec!["-c", "filter.f.process="];
        all.extend_from_slice(args);
        let _ = git_lenient(root, all);
        armed.fired()
    };
    // `log` and `show` run external diffs with `--ext-diff`, `diff` without it too.
    let fired = plain(&["show", "--ext-diff", "main~1"]);
    assert!(
        fired.contains(&"external"),
        "diff.external is armed: {fired:?}"
    );
    assert!(
        fired.contains(&"diff-command"),
        "diff.t.command is armed: {fired:?}"
    );
    let fired = plain(&["log", "-p", "--no-ext-diff", "-1", "main~1"]);
    assert!(fired.contains(&"textconv"), "textconv is armed: {fired:?}");
    // Plain blame starts the textconv program, and on the work tree the clean filter too.
    let fired = plain(&["blame", "--incremental", "HEAD", "--", "a.txt"]);
    assert!(fired.contains(&"textconv"), "blame is armed: {fired:?}");
    age_file_to(&root.join("a.txt"), 1_020_000_000);
    let _ = git_lenient(root, ["blame", "--incremental", "--", "a.txt"]);
    let fired = armed.fired();
    assert!(
        fired.contains(&"process"),
        "blame of the work tree is armed with the filter: {fired:?}"
    );
    let fired = plain(&["log", "-1", "signed"]);
    assert!(
        fired.contains(&"gpg"),
        "the signature program is armed: {fired:?}"
    );
    // An empty `process` switches `clean` off too, so the clean trap has a driver of its own.
    let fired = plain(&["status"]);
    assert!(
        fired.contains(&"fsmonitor"),
        "the fsmonitor hook is armed: {fired:?}"
    );
    assert!(
        fired.contains(&"clean-g"),
        "the clean filter is armed: {fired:?}"
    );
    age_file_to(&root.join("a.txt"), 1_050_000_000);
    let _ = git_lenient(root, ["-c", "core.fsmonitor=", "status"]);
    let fired = armed.fired();
    assert!(
        fired.contains(&"process"),
        "the process filter is armed: {fired:?}"
    );
    // The runs above refreshed the index; make the stat data stale again.
    for file in ["a.txt", "-x.txt", "b.md"] {
        age_file_to(&root.join(file), 1_100_000_000);
    }
}

fn repository(armed: &Armed) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(&armed.root)
        .unwrap()
}

/// Runs `what`, then checks that no trap fired and nothing below the test folder changed.
fn observe<T>(
    armed: &Armed,
    label: &str,
    what: impl FnOnce() -> crate::Result<T>,
) -> crate::Result<T> {
    let before = tree(&armed.base);
    let result = what();
    let fired = armed.fired();
    let after = tree(&armed.base);
    assert!(fired.is_empty(), "{label} started {fired:?}");
    let changed: Vec<_> = after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone())
        .chain(before.keys().filter(|p| !after.contains_key(*p)).cloned())
        .collect();
    assert!(changed.is_empty(), "{label} changed {changed:?}");
    result
}

/// [`observe`], and the run succeeds.
fn check<T>(armed: &Armed, label: &str, what: impl FnOnce() -> crate::Result<T>) -> T {
    let result = observe(armed, label, what);
    assert!(
        result.is_ok(),
        "{label} failed: {:?}",
        result.as_ref().err()
    );
    result.unwrap()
}

/// A run that waits for input that never comes (a stdin left open, ids never written) is a
/// failure with a message, not a test that never ends.
#[test]
fn no_typed_run_starts_a_program_or_writes_whatever_the_data() {
    crate::test_support::within(
        60,
        "the runs of every kind on hostile data (a run is waiting for its input)",
        every_typed_run_on_hostile_data,
    );
}

fn every_typed_run_on_hostile_data() {
    let armed = armed();
    assert_armed(&armed);
    let repo = repository(&armed);
    let git = repo.git().clone();

    check(&armed, "--version", || {
        OutsideRun::Version.command(git.program()).run()
    });
    check(&armed, "open", || {
        OutsideRun::Open {
            folder: &armed.root.join("-dir"),
        }
        .command(git.program())
        .run()
    });
    for with_head in [true, false] {
        let out = check(&armed, "history", || {
            repo.run(Run::History {
                with_head,
                starts: &[],
            })
        });
        assert!(!out.is_empty());
    }
    let refs = check(&armed, "refs", || repo.run(Run::Refs));
    let refs = String::from_utf8_lossy(&refs);
    assert!(refs.contains("refs/heads/--output=x"), "{refs}");
    assert!(refs.contains("refs/tags/-t"), "{refs}");
    check(&armed, "head", || repo.run(Run::Head));
    let remotes = check(&armed, "remotes", || repo.run(Run::Remotes));
    assert!(
        String::from_utf8_lossy(&remotes).contains("--upload-pack=x"),
        "the remote with an option's name is listed"
    );
    check(&armed, "tracking", || repo.run(Run::TrackingAll));
    check(&armed, "upstreams", || repo.run(Run::Upstreams));
    for branch in ["--output=x", "evil", "main", "-t"] {
        let name = RefName::branch(branch).unwrap();
        let out = check(&armed, "tracking of one branch", || {
            repo.run(Run::TrackingOf(&name))
        });
        if branch == "--output=x" {
            assert!(String::from_utf8_lossy(&out).contains("refs/heads/--output=x"));
        }
    }
    // A batch: names that look like options, an option end, a format and a missing branch are
    // ref names, and Git answers for exactly the refs that exist. A fetch refspec maps the
    // configured merge refs to `origin/main`, so two branches have an upstream.
    crate::test_support::git(
        &armed.root,
        [
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    );
    let batch: Vec<RefName> = [
        "refs/heads/--output=x",
        "refs/remotes/origin/main",
        "refs/heads/--end-of-options",
        "refs/heads/%(objectname)",
        "refs/heads/evil",
        "refs/heads/-t",
        "refs/heads/main",
    ]
    .iter()
    .map(|name| RefName::new(name).unwrap())
    .collect();
    let out = check(&armed, "tracking of a batch", || {
        repo.run(Run::TrackingBatch(&batch))
    });
    let head = git_text(&armed.root, &["rev-parse", "HEAD"]);
    let remote = git_text(&armed.root, &["rev-parse", "refs/remotes/origin/main"]);
    let lines: Vec<String> = String::from_utf8_lossy(&out)
        .lines()
        .map(|line| line.replace('\0', "|"))
        .collect();
    assert_eq!(
        lines,
        [
            format!("refs/heads/--output=x|{head}|refs/remotes/origin/main|[ahead 2]"),
            format!("refs/heads/evil|{head}||"),
            format!("refs/heads/main|{head}|refs/remotes/origin/main|[ahead 2]"),
            format!("refs/remotes/origin/main|{remote}||"),
        ],
        "one line per existing ref asked for, and nothing else"
    );

    let head = git_text(&armed.root, &["rev-parse", "HEAD"]);
    let blob = git_text(&armed.root, &["rev-parse", "HEAD:a.txt"]);
    let signed = git_text(&armed.root, &["rev-parse", "signed"]);
    // Start ids go in the command line after `HEAD`: the same hostile data, and the start is
    // read as a commit, never as an option.
    let start = ObjectId::from_hex(&head).unwrap();
    let out = check(&armed, "history with a start", || {
        repo.run(Run::History {
            with_head: true,
            starts: &[start],
        })
    });
    assert!(!out.is_empty());
    // One id whose object is not there costs only itself (`--ignore-missing` before `--stdin`),
    // and the history is still all there.
    let missing = ObjectId::from_hex(&"1".repeat(40)).unwrap();
    let with_missing = check(&armed, "history with a missing start", || {
        repo.run(Run::History {
            with_head: true,
            starts: &[missing, start, missing],
        })
    });
    assert_eq!(with_missing, out);
    for mode in [Mode::Batch, Mode::Check] {
        let out = check(&armed, "objects", || {
            let mut stream = repo.stream(Run::Objects(mode))?;
            let mut stdin = stream.take_stdin().expect("a piped stdin");
            for id in [&blob, &signed, &head] {
                stdin.write_all(format!("{id}\n").as_bytes()).unwrap();
            }
            drop(stdin);
            let mut out = Vec::new();
            stream.read_to_end(&mut out).unwrap();
            stream.finish()?;
            Ok(out)
        });
        assert!(String::from_utf8_lossy(&out).contains(&blob));
    }

    let mut paths: Vec<&[u8]> = vec![b"a.txt", b"-x.txt", b"--output=x", b"-dir/--output=x"];
    if cfg!(unix) {
        paths.push(b"line\nfeed.txt");
    }
    let names = [
        Attribute::Filter,
        Attribute::WorkingTreeEncoding,
        Attribute::Text,
        Attribute::Crlf,
        Attribute::Eol,
        Attribute::Ident,
    ];
    let out = check(&armed, "attributes", || {
        repo.run(Run::Attributes {
            names: &names,
            paths: &paths,
        })
    });
    assert!(String::from_utf8_lossy(&out).contains("-x.txt\0filter\0f\0"));

    let config = check(&armed, "config", || ConversionConfig::read(&repo));
    assert!(config.driver(b"f").is_some());
    let case = check(&armed, "ignore case", || repo.run(Run::IgnoreCase));
    assert!(
        case == b"true\n" || case == b"false\n",
        "{}",
        String::from_utf8_lossy(&case)
    );

    let merge = ObjectId::from_hex(&head).unwrap();
    let main = ObjectId::from_hex(&git_text(&armed.root, &["rev-parse", "HEAD^1"])).unwrap();
    let signed = ObjectId::from_hex(&signed).unwrap();
    let stash = ObjectId::from_hex(&git_text(&armed.root, &["rev-parse", "stash@{0}"])).unwrap();
    // A commit and its first parent, a root commit, and the comparisons of two commits in any
    // order (iteration 6): a merge, a signed commit and a stash commit at either end.
    let pairs = [
        (merge, Some(main)),
        (signed, None),
        (main, Some(merge)),
        (stash, Some(signed)),
        (signed, Some(stash)),
    ];
    for output in [TreeDiffOutput::Raw, TreeDiffOutput::Numstat] {
        for (commit, first_parent) in pairs {
            for rename_limit in [0, 1000, i32::MAX as u32] {
                check(&armed, "changed files", || {
                    repo.run(Run::ChangedFiles {
                        commit,
                        first_parent,
                        output,
                        rename_limit,
                    })
                });
            }
        }
    }
    // Git takes the limit as an `int`: a larger one fails the run, and starts nothing either.
    let too_large = observe(&armed, "changed files", || {
        repo.run(Run::ChangedFiles {
            commit: merge,
            first_parent: Some(main),
            output: TreeDiffOutput::Raw,
            rename_limit: u32::MAX,
        })
    });
    assert!(
        matches!(too_large, Err(crate::Error::GitFailed { .. })),
        "{too_large:?}"
    );
    // The file history runs: a file named like an option, one with an attribute that names a
    // textconv and an external diff, over a merge and a repository armed against signatures.
    for path in [&b"-x.txt"[..], b"a.txt", b"b.md", b"--output=x", b"nothing"] {
        let out = check(&armed, "file log", || {
            repo.run(Run::FileLog { start, path })
        });
        assert_eq!(
            !out.is_empty(),
            path != b"--output=x" && path != b"nothing",
            "{}",
            String::from_utf8_lossy(path)
        );
        check(&armed, "later commits", || {
            repo.run(Run::LaterCommits {
                start: ObjectId::from_hex(&git_text(&armed.root, &["rev-parse", "HEAD~2"]))
                    .unwrap(),
                head: start,
                path,
            })
        });
    }
    let ancestor = ObjectId::from_hex(&git_text(&armed.root, &["rev-parse", "HEAD~1"])).unwrap();
    check(&armed, "is ancestor", || {
        repo.run(Run::IsAncestor {
            ancestor,
            descendant: start,
        })
    });
    let stashes = check(&armed, "stashes", || repo.run(Run::Stashes));
    assert!(
        String::from_utf8_lossy(&stashes).contains("%G? %H %(signature) %x00 --output=x evil"),
        "the message comes out as written"
    );
    let format = check(&armed, "ref format", || repo.run(Run::RefFormat));
    // Git before 2.45 does not know the option and prints it back, as `rev-parse` does with any
    // flag it does not know.
    let format = String::from_utf8_lossy(&format);
    assert!(
        ["files", "--show-ref-format"].contains(&format.trim()),
        "{format:?}"
    );
    history_waiting_for_its_starts(&armed, &repo);

    let status = check(&armed, "status", || {
        repo.run(Run::Status { config: &config })
    });
    assert!(String::from_utf8_lossy(&status).contains("-x.txt"));
    // `status.showUntrackedFiles=all` and the untracked cache are set: the run's own
    // `--untracked-files=normal` wins, so `-dir` stays one entry.
    let ignored = check(&armed, "ignored folders", || {
        repo.run(Run::IgnoredFolders { config: &config })
    });
    let ignored = String::from_utf8_lossy(&ignored);
    assert!(ignored.contains("-x.txt"), "{ignored}");
    assert!(ignored.contains("? -dir/\0"), "{ignored}");
    let sizes = check(&armed, "index sizes", || {
        repo.run(Run::IndexSizes {
            config: &config,
            paths: &paths,
        })
    });
    assert!(String::from_utf8_lossy(&sizes).contains("-x.txt"));
    for folder in [&b"-dir"[..], b"--output=x", b"-x.txt"] {
        check(&armed, "untracked", || {
            repo.run(Run::Untracked {
                config: &config,
                folder,
            })
        });
    }
    // Blame: `diff=t` has a textconv trap and `*.txt` a clean filter, a name starts with `-`.
    // Nothing starts, whether the file is read from a commit or from the work tree.
    let head_id = ObjectId::from_hex(&head).unwrap();
    for name in [&b"a.txt"[..], b"-x.txt"] {
        for (moved, copied) in [(false, false), (true, true)] {
            let out = check(&armed, "blame of a commit", || {
                repo.run(Run::Blame {
                    target: super::BlameTarget::Commit(head_id),
                    path: name,
                    moved,
                    copied,
                })
            });
            assert!(!out.is_empty());
            let out = check(&armed, "blame of the work tree", || {
                repo.run(Run::Blame {
                    target: super::BlameTarget::WorkTree { config: &config },
                    path: name,
                    moved,
                    copied,
                })
            });
            assert!(!out.is_empty());
        }
    }
}

/// The history run started before its starts are known prints what the history run with the
/// same starts prints, once they are sent; dropped unsent, it prints the history without them
/// and does not wait for ever.
fn history_waiting_for_its_starts(armed: &Armed, repo: &Repository) {
    let stash = ObjectId::from_hex(&git_text(&armed.root, &["rev-parse", "stash@{0}"])).unwrap();
    let missing = ObjectId::from_hex(&"1".repeat(40)).unwrap();
    let read = |stream: crate::git::GitStream| -> crate::Result<Vec<u8>> {
        let mut stream = stream;
        let mut out = Vec::new();
        stream
            .read_to_end(&mut out)
            .map_err(|e| crate::Error::git_io("git log", &e))?;
        stream.finish()?;
        Ok(out)
    };
    for with_head in [true, false] {
        let starts = [missing, stash];
        let waited = check(armed, "history waiting for its starts", || {
            let (stream, later) = repo.stream_waiting_for_starts(with_head)?;
            later.send(&starts)?;
            read(stream)
        });
        let given = check(armed, "history with the same starts", || {
            repo.run(Run::History {
                with_head,
                starts: &starts,
            })
        });
        assert_eq!(waited, given);
        assert!(
            String::from_utf8_lossy(&waited).contains(&stash.to_hex().to_string()),
            "the stash is walked"
        );
    }
    let dropped = check(armed, "history whose starts never came", || {
        let (stream, later) = repo.stream_waiting_for_starts(true)?;
        drop(later);
        read(stream)
    });
    let plain = check(armed, "history without starts", || {
        repo.run(Run::History {
            with_head: true,
            starts: &[],
        })
    });
    assert_eq!(dropped, plain);
}

/// Whether this Git can make a repository in the reftable format (Git 2.45 and newer). When it
/// cannot, the test fails, unless `GITMEDUSSA_TEST_NO_REFTABLE=1` says that is expected on this
/// machine: then it prints why it is skipped.
fn reftable_or_skip(what: &str) -> bool {
    let dir = TempDir::new("reftable-probe");
    if git_lenient(dir.path(), ["init", "-q", "--ref-format=reftable", "probe"]).0 {
        return true;
    }
    assert!(
        std::env::var_os("GITMEDUSSA_TEST_NO_REFTABLE").is_some_and(|v| v == "1"),
        "{what}: this Git cannot make a reftable repository; set GITMEDUSSA_TEST_NO_REFTABLE=1 \
         to skip the reftable tests on this machine"
    );
    eprintln!("skipped: {what}: this Git cannot make a reftable repository");
    false
}

/// The runs a reftable repository adds (the format, the stash list, the history that waits for
/// the stash commits) start nothing and write nothing there either.
#[test]
fn the_reftable_runs_start_nothing_in_an_armed_reftable_repository() {
    if !reftable_or_skip("the armed reftable repository") {
        return;
    }
    crate::test_support::within(60, "the reftable runs on hostile data", || {
        let armed = armed_in(Some("reftable"));
        assert_armed(&armed);
        let repo = repository(&armed);
        let format = check(&armed, "ref format", || repo.run(Run::RefFormat));
        assert_eq!(String::from_utf8_lossy(&format).trim(), "reftable");
        let stashes = check(&armed, "stashes", || repo.run(Run::Stashes));
        assert!(
            String::from_utf8_lossy(&stashes).contains("%G? %H %(signature) %x00 --output=x evil"),
            "the message comes out as written"
        );
        history_waiting_for_its_starts(&armed, &repo);
    });
}

fn git_text(root: &Path, args: &[&str]) -> String {
    git(root, args)
}

/// The entry names in `ls-files --debug -z` output. Each name ends with a NUL and is followed by
/// its debug lines, each ending with a line feed, so a later name starts after a line feed.
fn debug_names(out: &[u8]) -> Vec<String> {
    out.split(|&b| b == 0)
        .filter_map(|chunk| chunk.rsplit(|&b| b == b'\n').next())
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

#[test]
fn a_path_is_never_a_pattern() {
    // Without `--literal-pathspecs`, Git reads a path as a pattern: `[a].txt` also matches
    // `a.txt`, and a name that starts with `:` is pathspec magic. `:(glob)x/` then means `x/`,
    // and `:/` and `:!x/` mean the whole work tree. Windows forbids `:` in a file name, so the
    // magic names are tested on unix only; the bracket pattern runs everywhere.
    let dir = TempDir::new("literal-paths");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("[a].txt"), "1").unwrap();
    std::fs::write(root.join("a.txt"), "2").unwrap();
    git(&root, ["add", "[a].txt", "a.txt"]);
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    let config = ConversionConfig::read(&repo).unwrap();
    let paths: [&[u8]; 1] = [b"[a].txt"];
    let out = repo
        .run(Run::IndexSizes {
            config: &config,
            paths: &paths,
        })
        .unwrap();
    assert_eq!(debug_names(&out), ["[a].txt"], "the index sizes");

    #[cfg(unix)]
    {
        for folder in ["x", ":(glob)x", ":", ":!x"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("file"), "3").unwrap();
        }
        for folder in [":(glob)x", ":", ":!x"] {
            let out = repo
                .run(Run::Untracked {
                    config: &config,
                    folder: folder.as_bytes(),
                })
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&out),
                format!("{folder}/file\0"),
                "the untracked files of {folder}"
            );
        }
    }
}

/// The `core.ignoreCase` read gets the value Git itself would use, and a value that tries to
/// name a program, or one set in an included file outside the repository, starts nothing.
/// Git reads included files for every run it makes; reading is not running.
#[test]
fn the_ignore_case_read_runs_nothing_a_value_names() {
    let dir = TempDir::new("hostile-ignore-case");
    let root = dir.path().join("r");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let (program, marker) = marker_program(&dir.path().join("trap"));
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    let read = |repo: &Repository| repo.run(Run::IgnoreCase);

    for value in [
        format!("!{program}"),
        format!("$({program})"),
        program.clone(),
    ] {
        git(&root, ["config", "core.ignorecase", value.as_str()]);
        let out = read(&repo);
        assert!(
            matches!(out, Err(crate::Error::GitFailed { .. })),
            "{value}: {out:?}"
        );
        assert!(!marker.exists(), "{value} started the program");
    }

    git(&root, ["config", "core.ignorecase", "false"]);
    assert_eq!(read(&repo).unwrap(), b"false\n");
    git(&root, ["config", "core.ignorecase", "yes"]);
    assert_eq!(read(&repo).unwrap(), b"true\n", "Git's own boolean parsing");

    // An included file outside the repository: honoured as Git honours it, nothing started.
    let outside = dir.path().join("outside.cfg");
    std::fs::write(&outside, "[core]\n\tignorecase = false\n").unwrap();
    let include = outside.to_string_lossy().replace('\\', "/");
    git(&root, ["config", "include.path", include.as_str()]);
    assert_eq!(read(&repo).unwrap(), b"false\n");

    git(&root, ["config", "--unset-all", "core.ignorecase"]);
    std::fs::write(&outside, "").unwrap();
    let unset = read(&repo);
    assert!(
        matches!(
            unset,
            Err(crate::Error::GitFailed {
                exit_code: Some(1),
                ..
            })
        ),
        "not set: {unset:?}"
    );
    assert!(!marker.exists());
}
