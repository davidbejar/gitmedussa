//! The diff of a changed file against a real repository: the product's window
//! (`open_main_window_with_options`), the real loader, the real details worker and the installed
//! `git`. The window is polled while the threads work. Alone in its test binary, so that the `git`
//! children counted at the end are this test's.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    DiffBody, Files, MainView, Md5State, Side, StartState, open_main_window_with_options,
    real_loader,
};
use gpui::{Modifiers, TestAppContext};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn git(folder: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .current_dir(folder)
        .env("GIT_AUTHOR_DATE", "2023-11-14T22:13:20+01:00")
        .env("GIT_COMMITTER_DATE", "2023-11-14T22:13:20+01:00")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// The new content of the binary file.
fn logo() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend((0..2000u32).map(|i| (i * 7 % 256) as u8));
    bytes
}

fn repository() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gitmedussa-diff-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let readme: String = (1..=40).map(|i| format!("line {i}\n")).collect();
    std::fs::write(dir.join("README.md"), &readme).unwrap();
    std::fs::write(dir.join("logo.png"), b"\x89PNG\r\n\x1a\n\0\0\0old").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "First commit"]);
    std::fs::write(
        dir.join("README.md"),
        readme.replace("line 20\n", "line twenty\n"),
    )
    .unwrap();
    std::fs::write(dir.join("logo.png"), logo()).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "Second commit"]);
    dir
}

fn poll(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn click(cx: &mut VisualTestContext, selector: &str) {
    let at = cx
        .debug_bounds(gitmedussa_leak(selector))
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn gitmedussa_leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

/// The `git` processes this test process has started and that are still there, with their
/// arguments.
#[cfg(unix)]
fn git_children() -> Vec<String> {
    let out = std::process::Command::new("ps")
        // `-ww`: the whole command line, whatever the terminal's width (it is cut to the width
        // when a terminal is attached, and `cat-file` comes at its end).
        .args(["-A", "-ww", "-o", "pid=,ppid=,args="])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("ps runs");
    let me = std::process::id().to_string();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| {
            let mut fields = line.split_whitespace();
            let (_pid, ppid) = (fields.next(), fields.next());
            ppid == Some(me.as_str()) && line.contains("git")
        })
        .map(str::to_string)
        .collect()
}

/// How many of [`git_children`] are `git cat-file` readers.
#[cfg(unix)]
fn cat_files() -> usize {
    git_children()
        .iter()
        .filter(|line| line.contains("cat-file"))
        .count()
}

/// Waits until `count` readers are left, or fails after a few seconds.
#[cfg(unix)]
fn wait_for_cat_files(count: usize, what: &str) {
    let start = Instant::now();
    while cat_files() != count {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "{what}: {:?}",
            git_children()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[gpui::test]
fn a_real_file_diff_opens_shows_its_lines_computes_an_md5_and_leaves_nothing_behind(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
    });
    cx.executor().allow_parking();
    let folder = repository();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Repository(folder.clone()),
            Some(gitmedussa::Session::start(
                &folder,
                gitmedussa_core::LoadOptions::default(),
            )),
            real_loader(),
            |_, _| {},
            |_, _| {},
            cx,
        )
    });
    let main = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    poll(cx, "the history", |cx| {
        cx.debug_bounds("graph-row-1").is_some()
    });
    click(cx, "graph-row-0");
    let panel = main.read_with(cx, |m: &MainView, _| m.details().unwrap());
    poll(cx, "the file list", |cx| {
        panel.read_with(cx, |p, _| {
            matches!(p.shown().map(|s| &s.files), Some(Files::Listed { .. }))
        })
    });
    let index_of = |cx: &mut VisualTestContext, path: &[u8]| {
        panel.read_with(cx, |p, _| {
            let Files::Listed { listing, .. } = &p.shown().unwrap().files else {
                panic!()
            };
            listing
                .files()
                .iter()
                .position(|file| file.path() == path)
                .expect("the file is listed")
        })
    };

    // What runs for the commit details alone, before any file is opened.
    #[cfg(unix)]
    let commit_readers = cat_files();

    // The text file: its lines are drawn.
    let readme = index_of(cx, b"README.md");
    click(cx, &format!("details-row-{readme}"));
    assert!(main.read_with(cx, |m, _| m.has_diff()));
    let view = main.read_with(cx, |m, _| m.diff_view()).unwrap();
    poll(cx, "the text rows", |cx| {
        view.read_with(cx, |v, _| {
            matches!(v.document().map(|d| &d.body), Some(DiffBody::Text(_))) && v.row_count() > 0
        }) && cx.debug_bounds("diff-body").is_some()
    });
    let stats = view.read_with(cx, |v, _| v.document().unwrap().header.stats);
    let stats = stats.expect("line counts");
    assert_eq!((stats.added, stats.removed), (1, 1));

    // The binary file: sizes, then its MD5 on a click.
    let logo_index = index_of(cx, b"logo.png");
    click(cx, &format!("details-row-{logo_index}"));
    poll(cx, "the binary panel", |cx| {
        view.read_with(cx, |v, _| {
            matches!(v.document().map(|d| &d.body), Some(DiffBody::Binary(_)))
        })
    });
    click(cx, "diff-md5-new");
    let expected = gitmedussa_core::diff::md5_of_reader(&logo()[..]).unwrap();
    poll(cx, "the MD5", |cx| {
        view.read_with(cx, |v, _| match &v.document().unwrap().body {
            DiffBody::Binary(binary) => binary.side(Side::New).unwrap().md5 != Md5State::Computing,
            _ => false,
        })
    });
    let md5 = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Binary(binary) => binary.side(Side::New).unwrap().md5.clone(),
        _ => unreachable!(),
    });
    assert_eq!(md5, Md5State::Digest(expected));

    // Close the diff: the file reader goes, the commit reader stays. Then close the repository:
    // no `git` is left.
    #[cfg(unix)]
    assert!(
        cat_files() > commit_readers,
        "the file reader runs while a diff is shown (the check sees it): {:?}",
        git_children()
    );
    click(cx, "diff-close");
    assert!(!main.read_with(cx, |m, _| m.has_diff()));
    #[cfg(unix)]
    wait_for_cat_files(
        commit_readers,
        "the file reader is left after the diff closed",
    );
    #[cfg(unix)]
    assert!(
        !git_children().is_empty(),
        "the commit reader's git runs while the repository is open (the check sees it)"
    );
    main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    #[cfg(unix)]
    {
        let start = Instant::now();
        loop {
            let left = git_children();
            if left.is_empty() {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "git processes left after closing: {left:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}
