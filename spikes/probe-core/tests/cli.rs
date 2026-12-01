//! The `probe-fixture` command line, end to end on a small generated repository.

mod common;

use std::process::{Command, Output};

use common::{hermetic_env, TempDir};
use probe_core::diff::Diff;
use probe_core::snapshot::Snapshot;

fn run(args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_probe-fixture"))
        .args(args)
        .envs(hermetic_env())
        .output()
        .expect("cannot start probe-fixture");
    assert!(
        out.status.success(),
        "probe-fixture {args:?} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn generate_snapshot_inspect_bench_and_diff() {
    let tmp = TempDir::new("cli");
    let repo = tmp.path().join("repo");
    let snap = tmp.path().join("fixture.snap");
    let diff = tmp.path().join("fixture.diff");
    let (repo_s, snap_s, diff_s) = (
        repo.to_str().unwrap(),
        snap.to_str().unwrap(),
        diff.to_str().unwrap(),
    );

    let g = stdout(&run(&[
        "gen-repo",
        repo_s,
        "--commits",
        "800",
        "--branches",
        "20",
        "--seed",
        "9",
    ]));
    assert!(g.contains("commits: 800"), "{g}");

    let s = stdout(&run(&["snapshot", repo_s, "-o", snap_s]));
    for key in [
        "first row",
        "total walk",
        "layout",
        "bytes per commit",
        "file size",
    ] {
        assert!(s.contains(key), "missing {key:?} in:\n{s}");
    }
    let loaded = Snapshot::load(&snap).unwrap();
    assert_eq!(loaded.row_count(), 800);

    let d = stdout(&run(&["snapshot", repo_s, "-o", snap_s, "--date-order"]));
    assert!(d.contains("date"), "{d}");

    let i = stdout(&run(&["inspect", snap_s, "--rows", "0..12"]));
    assert!(
        i.lines()
            .filter(|l| l.contains('*') || l.contains('M'))
            .count()
            >= 12,
        "{i}"
    );
    assert!(i.contains(&loaded.sha_hex(0)[..7]), "{i}");

    let b = stdout(&run(&["bench", repo_s]));
    let json = b.trim();
    assert!(json.starts_with('{') && json.ends_with('}'), "{json}");
    for key in [
        "\"commits\":800",
        "\"first_row_ms\":",
        "\"walk_ms\":",
        "\"layout_ms\":",
        "\"load_ms\":",
        "\"rows60_median_us\":",
        "\"max_lanes\":",
    ] {
        assert!(json.contains(key), "missing {key} in {json}");
    }

    let gd = stdout(&run(&["gen-diff", "-o", diff_s, "--lines", "2000"]));
    assert!(gd.contains("lines"), "{gd}");
    let text = std::fs::read_to_string(&diff).unwrap();
    let parsed = Diff::parse(text).unwrap();
    assert!(parsed.len() >= 1_800);
}

#[test]
fn bad_usage_fails_with_a_message() {
    let out = Command::new(env!("CARGO_BIN_EXE_probe-fixture"))
        .arg("frobnicate")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage"));
}
