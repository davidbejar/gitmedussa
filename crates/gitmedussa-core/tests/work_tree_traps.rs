//! Every read of iteration 3 against a repository armed with every trap at once: the status, the
//! staged, unstaged and untracked diffs, the listing of an untracked folder and the stash reads
//! must start none of the programs its config names, and must leave every file under `.git`
//! (the submodule's own Git folder included) byte for byte as it was.
//!
//! The traps: `filter.<driver>.clean`, `.smudge` and `.process`, `diff.<driver>.textconv`,
//! `diff.external`, `core.fsmonitor`, `core.hooksPath` with hooks, and `core.pager`. The
//! attributes that select the filters and the textconv come from a tracked `.gitattributes`,
//! from `.git/info/attributes` and from a `core.attributesFile` set in a file reached through
//! `include.path`. A submodule carries the same traps in its own config. The first test shows
//! that plain `git` falls into each trap (except the pager, which needs a terminal), so the
//! second one proves something.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{
    list_stashes, read_status, stash_file_diff, stash_files, untracked_files, work_tree_diff,
    DiffOutcome, FileRequest, Git, ObjectId, ObjectReader, Repository, WorkTreeDiff,
    WorkTreeFileRequest, WorkTreeSide,
};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

/// One trap program, by what it was set as.
struct Trap {
    name: &'static str,
    marker: PathBuf,
}

struct Armed {
    _dir: TempDir,
    root: PathBuf,
    sub: PathBuf,
    traps: Vec<Trap>,
    /// The index blob of `a.txt`, taken before the traps were armed.
    a_blob: ObjectId,
}

impl Armed {
    fn ran(&self) -> Vec<&'static str> {
        self.traps
            .iter()
            .filter(|t| t.marker.exists())
            .map(|t| t.name)
            .collect()
    }
}

fn write(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A trap program in a folder of its own, named by its number: a config value is read by a
/// shell, so the path holds no space.
fn trap(dir: &Path, name: &'static str, traps: &mut Vec<Trap>) -> String {
    let (program, marker) = marker_program(&dir.join(format!("t{}", traps.len())));
    traps.push(Trap { name, marker });
    program
}

/// A submodule repository `inner` with `x.txt` (`filter=x` in its tracked `.gitattributes`),
/// `y.txt` and `z.txt`.
fn inner_repo(inner: &Path) {
    std::fs::create_dir_all(inner).unwrap();
    git(inner, ["init", "-q"]);
    write(&inner.join(".gitattributes"), "x.txt filter=x\n");
    for name in ["x.txt", "y.txt", "z.txt"] {
        write(&inner.join(name), &format!("{name}\n"));
    }
    git(inner, ["add", "."]);
    git(inner, ["commit", "-q", "-m", "inner one"]);
}

/// The repository, built and stashed first, then armed.
fn armed() -> Armed {
    let dir = TempDir::new("wt-all-traps");
    let inner = dir.path().join("inner");
    inner_repo(&inner);

    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    write(
        &root.join(".gitattributes"),
        "a.txt filter=x\nu/** filter=x\n*.t diff=t\n",
    );
    for name in ["a.txt", "b.txt", "c.txt", "d.t", "e.txt", "s.txt"] {
        write(&root.join(name), &format!("{name} one\n"));
    }
    git(&root, ["add", "."]);
    git(
        &root,
        [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            slashes(&inner).as_str(),
            "sub",
        ],
    );
    git(&root, ["commit", "-q", "-m", "one"]);

    // A stash with an untracked file, made before anything is armed.
    write(&root.join("e.txt"), "e.txt stashed\n");
    write(&root.join("loose.txt"), "loose\n");
    git(&root, ["stash", "push", "-q", "-u", "-m", "trapped"]);

    // The uncommitted state: an unstaged edit, an edit of a textconv file, a staged edit, an
    // untracked folder whose files have a filter, an untracked file.
    write(&root.join("e.txt"), "e.txt two\n");
    write(&root.join("d.t"), "d.t two\n");
    write(&root.join("s.txt"), "s.txt two\n");
    git(&root, ["add", "s.txt"]);
    write(&root.join("u").join("x.txt"), "untracked x\n");
    write(&root.join("u").join("deep").join("y.txt"), "untracked y\n");
    write(&root.join("top.txt"), "untracked top\n");
    let a_blob = ObjectId::from_hex(&git(&root, ["rev-parse", ":a.txt"])).unwrap();

    // Arm the superproject.
    let traps_dir = dir.path().join("traps");
    let mut traps = Vec::new();
    let clean = trap(&traps_dir, "filter.x.clean", &mut traps);
    let smudge = trap(&traps_dir, "filter.x.smudge", &mut traps);
    let process = trap(&traps_dir, "filter.p.process", &mut traps);
    let included = trap(&traps_dir, "included filter.y.clean", &mut traps);
    let textconv = trap(&traps_dir, "diff.t.textconv", &mut traps);
    let external = trap(&traps_dir, "diff.external", &mut traps);
    let fsmonitor = trap(&traps_dir, "core.fsmonitor", &mut traps);
    let pager = trap(&traps_dir, "core.pager", &mut traps);
    let git_dir = root.join(".git");
    write(&git_dir.join("info").join("attributes"), "b.txt filter=p\n");
    let extra_attributes = dir.path().join("extra.attributes");
    write(&extra_attributes, "c.txt filter=y\n");
    let include = dir.path().join("included.gitconfig");
    write(
        &include,
        &format!(
            "[core]\n\tattributesFile = {}\n[filter \"y\"]\n\tclean = {included}\n\
             \trequired = true\n",
            slashes(&extra_attributes)
        ),
    );
    for (key, value) in [
        ("include.path", slashes(&include)),
        ("filter.x.clean", clean),
        // Git runs the smudge filter too, for the files it hands to an external diff.
        ("filter.x.smudge", smudge),
        ("filter.x.required", "true".to_string()),
        ("filter.p.process", process),
        ("filter.p.required", "true".to_string()),
        ("diff.t.textconv", textconv),
        ("diff.external", external),
        ("core.fsmonitor", fsmonitor),
        ("core.pager", pager),
        ("core.hooksPath", slashes(&dir.path().join("hooks"))),
    ] {
        git(&root, ["config", key, value.as_str()]);
    }
    let hooks = dir.path().join("hooks");
    let mut hook_marker = PathBuf::new();
    for hook in [
        "post-index-change",
        "reference-transaction",
        "post-checkout",
    ] {
        hook_marker = marker_hook(&hooks, hook);
    }
    traps.push(Trap {
        name: "core.hooksPath",
        marker: hook_marker,
    });

    // Arm the submodule, through its own config, its own `info/attributes` and an include.
    let sub = root.join("sub");
    let sub_git_dir = PathBuf::from(git(&sub, ["rev-parse", "--absolute-git-dir"]));
    let sub_clean = trap(&traps_dir, "submodule filter.x.clean", &mut traps);
    let sub_process = trap(&traps_dir, "submodule filter.p.process", &mut traps);
    let sub_included = trap(&traps_dir, "submodule included filter.y.clean", &mut traps);
    let sub_fsmonitor = trap(&traps_dir, "submodule core.fsmonitor", &mut traps);
    write(
        &sub_git_dir.join("info").join("attributes"),
        "y.txt filter=p\n",
    );
    let sub_include = dir.path().join("sub-included.gitconfig");
    write(
        &sub_include,
        &format!("[filter \"y\"]\n\tclean = {sub_included}\n"),
    );
    write(
        &sub.join(".gitattributes"),
        "x.txt filter=x\nz.txt filter=y\n",
    );
    let sub_hooks = dir.path().join("sub-hooks");
    for (key, value) in [
        ("include.path", slashes(&sub_include)),
        ("filter.x.clean", sub_clean),
        ("filter.p.process", sub_process),
        ("filter.p.required", "true".to_string()),
        ("core.fsmonitor", sub_fsmonitor),
        ("core.hooksPath", slashes(&sub_hooks)),
    ] {
        git(&sub, ["config", key, value.as_str()]);
    }
    let sub_hook = marker_hook(&sub_hooks, "post-index-change");
    traps.push(Trap {
        name: "submodule core.hooksPath",
        marker: sub_hook,
    });

    // Same size, old time: Git has to compare the content, through the filter.
    for path in [
        root.join("a.txt"),
        root.join("b.txt"),
        root.join("c.txt"),
        sub.join("x.txt"),
        sub.join("y.txt"),
        sub.join("z.txt"),
    ] {
        age_file(&path);
    }
    Armed {
        _dir: dir,
        root,
        sub,
        traps,
        a_blob,
    }
}

#[test]
fn every_trap_is_armed_plain_git_falls_into_each() {
    let t = armed();
    // A required process filter that does not speak the protocol stops the run, so the later
    // runs switch the proven one off to reach the other traps.
    let past_p = ["-c", "filter.p.process=", "-c", "filter.p.required=false"];
    // The submodule first: a run in the superproject refreshes its index, after which its
    // files no longer need their content compared.
    for (at, args) in [
        (&t.sub, vec!["status", "--porcelain=v2"]),
        (&t.root, vec!["status", "--porcelain=v2"]),
        (
            &t.root,
            [&past_p[..], &["status", "--porcelain=v2"]].concat(),
        ),
        // `diff.external`, when set, is used instead of the textconv: one run for each.
        (
            &t.root,
            [&past_p[..], &["diff", "--ignore-submodules"]].concat(),
        ),
        (
            &t.root,
            [
                &past_p[..],
                &["diff", "--ignore-submodules", "--no-ext-diff"],
            ]
            .concat(),
        ),
        (
            &t.sub,
            [&past_p[..], &["status", "--porcelain=v2"]].concat(),
        ),
    ] {
        git_lenient(at, args);
    }
    // `core.pager` only runs when the output is a terminal, which a test does not have: it has
    // no control here. The builder's `--no-pager` stops it in every run.
    let missing: Vec<&str> = t
        .traps
        .iter()
        .filter(|trap| trap.name != "core.pager" && !trap.marker.exists())
        .map(|trap| trap.name)
        .collect();
    assert_eq!(
        missing,
        Vec::<&str>::new(),
        "plain git did not run these, so the test below proves nothing for them"
    );
}

#[test]
fn no_read_starts_a_program_or_changes_anything_under_git() {
    let t = armed();
    let before = snapshot(&t.root.join(".git"));
    let repo = repository(&t.root);
    let mut reader = ObjectReader::new(&repo);

    let status = read_status(&repo).unwrap().expect("a work tree");
    let mut diffs = Vec::new();
    for entry in status.staged() {
        diffs.push((
            entry.path().to_vec(),
            work_tree_diff(&repo, &mut reader, &WorkTreeFileRequest::staged(&entry)),
        ));
    }
    for entry in status.unstaged() {
        diffs.push((
            entry.path().to_vec(),
            work_tree_diff(&repo, &mut reader, &WorkTreeFileRequest::unstaged(&entry)),
        ));
    }
    for entry in status.untracked() {
        if entry.is_folder {
            let folder = untracked_files(&repo, entry.path, 100)
                .unwrap()
                .expect("a work tree");
            assert_eq!(folder.total(), 2);
            for file in folder.files() {
                diffs.push((
                    file.path.to_vec(),
                    work_tree_diff(
                        &repo,
                        &mut reader,
                        &WorkTreeFileRequest::untracked(file.path),
                    ),
                ));
            }
        } else {
            diffs.push((
                entry.path.to_vec(),
                work_tree_diff(
                    &repo,
                    &mut reader,
                    &WorkTreeFileRequest::untracked(entry.path),
                ),
            ));
        }
    }
    // Files the status leaves alone, asked for anyway: each filtered one is not compared.
    for (path, blob) in [("a.txt", Some(t.a_blob)), ("b.txt", None), ("c.txt", None)] {
        let request = WorkTreeFileRequest {
            side: WorkTreeSide::Unstaged,
            path: path.as_bytes().into(),
            old_blob: blob,
            old_mode: 0o100644,
            new_blob: None,
            new_mode: 0o100644,
            ignore_whitespace: false,
            force: false,
        };
        diffs.push((
            path.as_bytes().to_vec(),
            work_tree_diff(&repo, &mut reader, &request),
        ));
    }

    let stashes = list_stashes(&repo).unwrap();
    assert_eq!(stashes.len(), 1);
    let files = stash_files(&repo, &stashes[0]).unwrap();
    let mut stash_diffs = 0;
    for list in std::iter::once(&files.tracked).chain(files.untracked.as_ref()) {
        for file in list.iter() {
            let outcome = stash_file_diff(&mut reader, &FileRequest::new(stashes[0].id, &file));
            assert!(matches!(outcome, DiffOutcome::Text(_)), "{outcome:?}");
            stash_diffs += 1;
        }
    }
    assert_eq!(stash_diffs, 2);
    drop(reader);

    assert_eq!(t.ran(), Vec::<&str>::new(), "these programs ran");
    let after = snapshot(&t.root.join(".git"));
    let changed: Vec<&PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .collect();
    assert_eq!(changed, Vec::<&PathBuf>::new(), "files under .git changed");

    // What the reads saw, so the test is known to have exercised each path.
    let outcome = |path: &str| {
        &diffs
            .iter()
            .find(|(p, _)| p == path.as_bytes())
            .unwrap_or_else(|| panic!("{path} was not diffed"))
            .1
    };
    assert!(matches!(
        outcome("s.txt"),
        WorkTreeDiff::Diff(DiffOutcome::Text(_))
    ));
    assert!(matches!(
        outcome("e.txt"),
        WorkTreeDiff::Diff(DiffOutcome::Text(_))
    ));
    // The textconv driver is never used: the raw lines are compared.
    let WorkTreeDiff::Diff(DiffOutcome::Text(d)) = outcome("d.t") else {
        panic!("d.t: {:?}", outcome("d.t"));
    };
    assert_eq!(d.new, b"d.t two\n");
    assert!(matches!(
        outcome("top.txt"),
        WorkTreeDiff::Diff(DiffOutcome::Text(_))
    ));
    for filtered in ["u/x.txt", "u/deep/y.txt", "a.txt", "b.txt", "c.txt"] {
        assert!(
            matches!(outcome(filtered), WorkTreeDiff::UsesFilter),
            "{filtered}: {:?}",
            outcome(filtered)
        );
    }
}
