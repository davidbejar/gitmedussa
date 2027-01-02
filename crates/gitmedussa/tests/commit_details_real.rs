//! The commit details panel against a real repository: the real loader, the real worker and the
//! installed `git`, in the window. The panel is polled while the threads work.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    Counts, Files, MainView, Part, StartState, open_main_window_with_options, real_loader,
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

fn repository(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("gitmedussa-details-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "one\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "First commit"]);
    std::fs::write(dir.join("README.md"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.join("src/lib.rs"), "fn main() {}\n").unwrap();
    git(&dir, &["add", "."]);
    git(
        &dir,
        &[
            "commit",
            "-q",
            "-m",
            "Second commit\n\nThe body of the second commit,\nin two lines.",
        ],
    );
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
            start.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn the_details_of_a_real_commit_arrive_in_the_panel(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.executor().allow_parking();
    let folder = repository("arrive");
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
    let at = cx.debug_bounds("graph-row-0").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    let panel = main.read_with(cx, |m: &MainView, _| m.details().unwrap());
    poll(cx, "the final file list", |cx| {
        panel.read_with(cx, |p, _| {
            matches!(
                p.shown().map(|s| &s.files),
                Some(Files::Listed {
                    counts: Counts::Known,
                    ..
                })
            )
        })
    });
    let (body, count) = panel.read_with(cx, |p, _| {
        let shown = p.shown().unwrap();
        let Part::Ready(object) = &shown.commit else {
            panic!("the commit object")
        };
        let Files::Listed { listing, .. } = &shown.files else {
            panic!()
        };
        (object.body.clone(), listing.files().len())
    });
    assert_eq!(body, "The body of the second commit,\nin two lines.");
    assert_eq!(count, 2);
    assert!(cx.debug_bounds("details-body").is_some());
    assert!(cx.debug_bounds("details-badge-lines-0").is_some());
    // The first commit: a root, compared with the empty tree.
    let at = cx.debug_bounds("graph-row-1").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    poll(cx, "the root commit's files", |cx| {
        panel.read_with(cx, |p, _| {
            p.shown().is_some_and(|s| {
                s.summary.parents.is_empty()
                    && matches!(&s.files, Files::Listed { counts: Counts::Known, listing } if listing.files().len() == 1)
            })
        })
    });
    main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&folder);
}
