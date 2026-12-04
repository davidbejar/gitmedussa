//! The commit loader against a scripted `git`: logs that are cut short, die or hang, runs that
//! fail, and every way to stop a load. The fake passes everything else to the real `git`, so
//! opening works on a small real repository.
mod load_support;
mod support;

use std::sync::mpsc;
use std::time::Duration;

use gitmedussa_core::*;
use load_support::*;
use support::*;

const NOW: &str = "1700000000 +0000";

/// A real repository with one commit, and a fake `git` beside it.
fn setup(label: &str, mode: &str, log: &[u8]) -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = TempDir::new(label);
    let repo = make_repo(&dir.path().join("repo"), 1);
    let fake = install_fake(&dir.path().join("bin"), mode, log);
    (dir, repo, fake)
}

fn three_records() -> Vec<u8> {
    let mut log = Vec::new();
    log.extend(record(
        &id('a'),
        &id('b'),
        NOW,
        b"Ada",
        b"ada@example.com",
        b"first",
    ));
    log.extend(record(
        &id('b'),
        &id('c'),
        NOW,
        b"Ada",
        b"ada@example.com",
        b"second",
    ));
    log.extend(record(
        &id('c'),
        "",
        NOW,
        b"Bob",
        b"bob@example.com",
        b"third",
    ));
    log
}

fn without_refs(shape: Vec<&'static str>) -> Vec<&'static str> {
    shape.into_iter().filter(|s| *s != "refs").collect()
}

fn heartbeat(fake: &std::path::Path) -> std::path::PathBuf {
    fake.parent().unwrap().join("heartbeat")
}

fn runs(fake: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(fake.parent().unwrap().join("runs.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

// ---- what the loader asks Git -------------------------------------------------------------

#[test]
fn the_log_command_line_is_the_documented_one() {
    let (_d, repo, fake) = setup("cmdline", "replay\n0", &three_records());
    load(&repo, options_with(&fake));
    let all = runs(&fake);
    let log: Vec<_> = all.iter().filter(|l| l.contains(" log ")).collect();
    assert_eq!(log.len(), 1, "{all:?}");
    assert!(log[0].ends_with(
        " log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags HEAD --"
    ), "{}", log[0]);
    assert!(!log[0].contains("--all"));
    let refs: Vec<_> = all.iter().filter(|l| l.contains("for-each-ref")).collect();
    assert_eq!(refs.len(), 1, "{all:?}");
    assert!(refs[0].ends_with(" refs/heads refs/remotes refs/tags"));
}

/// Every run on the repository goes through `Repository::command()`, after the checks: it names
/// the git dir that opening found, so the repository's own config cannot send it elsewhere.
#[test]
fn every_run_on_the_repository_pins_the_opened_git_dir() {
    let (_d, repo, fake) = setup("pinned", "pass", b"");
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.total(), Some(1));
    let git_dir = l.opened().expect("opened").git_dir.clone();
    let pin = format!("--git-dir={}", git_dir.display());
    let all = runs(&fake);
    assert_eq!(all.len(), 2, "one log and one ref listing: {all:?}");
    for run in &all {
        assert!(run.contains(&pin), "{run}");
    }
}

#[test]
fn nothing_runs_on_a_folder_that_fails_to_open() {
    let (_d, repo, fake) = setup(
        "nothingrun",
        "open-fail\nfatal: detected dubious ownership in repository at '/srv/repo'",
        b"",
    );
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.shape(), ["failed"]);
    assert_eq!(runs(&fake), Vec::<String>::new(), "no log, no ref listing");
}

#[test]
fn nothing_runs_on_the_folder_with_a_git_that_is_too_old() {
    let (_d, repo, fake) = setup("tooold", "too-old", b"");
    let l = load(&repo, options_with(&fake));
    assert!(
        matches!(l.failure(), Some(Error::GitTooOld { .. })),
        "{:?}",
        l.failure()
    );
    assert_eq!(l.shape(), ["failed"]);
    assert_eq!(runs(&fake), Vec::<String>::new(), "no log, no ref listing");
}

// ---- the log goes wrong ----------------------------------------------------------------------

#[test]
fn a_log_cut_inside_a_record_keeps_the_rows_before_it_and_fails() {
    let mut log = three_records();
    log.extend_from_slice(format!("{}\0\0{NOW}\0Zed\0", id('d')).as_bytes());
    let (_d, repo, fake) = setup("cut", "replay\n0", &log);
    let l = load(&repo, options_with(&fake));
    assert_eq!(without_refs(l.shape()), ["opened", "commits", "failed"]);
    assert_eq!(l.store.row_count(), 3);
    assert!(
        matches!(l.failure(), Some(Error::MalformedOutput { .. })),
        "{:?}",
        l.failure()
    );
}

#[test]
fn git_dying_mid_stream_fails_with_its_exit_code_after_the_rows_it_sent() {
    let mut log = three_records();
    log.extend_from_slice(format!("{}\0\0{NOW}\0Zed\0", id('d')).as_bytes());
    let (_d, repo, fake) = setup("dies", "replay\n5", &log);
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.store.row_count(), 3);
    match l.failure() {
        Some(Error::GitFailed {
            exit_code, command, ..
        }) => {
            assert_eq!(*exit_code, Some(5));
            assert_eq!(command, "git log");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn garbage_is_unreadable_output() {
    let (_d, repo, fake) = setup("garbage", "replay\n0", b"hello world\nthis is not a log\n");
    let l = load(&repo, options_with(&fake));
    assert!(
        matches!(l.failure(), Some(Error::MalformedOutput { .. })),
        "{:?}",
        l.failure()
    );
    assert_eq!(l.store.row_count(), 0);
}

#[test]
fn a_record_with_a_bad_parent_fails_after_the_good_rows_before_it() {
    let mut log = three_records();
    log.extend(record(&id('d'), "xyz", NOW, b"n", b"e", b"s"));
    let (_d, repo, fake) = setup("badparent", "replay\n0", &log);
    let l = load(&repo, options_with(&fake));
    assert!(matches!(l.failure(), Some(Error::MalformedOutput { .. })));
    assert_eq!(l.store.row_count(), 3);
}

#[test]
fn a_sha256_id_in_the_log_is_an_unsupported_repository() {
    let log = record(&"a".repeat(64), "", NOW, b"n", b"e", b"s");
    let (_d, repo, fake) = setup("sha", "replay\n0", &log);
    let l = load(&repo, options_with(&fake));
    assert_eq!(
        l.failure(),
        Some(&Error::UnsupportedRepository(UnsupportedReason::Sha256))
    );
}

#[test]
fn a_failing_exit_beats_a_cut_record() {
    let (_d, repo, fake) = setup("exitwins", "replay\n128", b"aaaa\0bb");
    let l = load(&repo, options_with(&fake));
    assert!(
        matches!(
            l.failure(),
            Some(Error::GitFailed {
                exit_code: Some(128),
                ..
            })
        ),
        "{:?}",
        l.failure()
    );
}

#[test]
fn an_empty_log_that_exits_zero_is_an_empty_history() {
    let (_d, repo, fake) = setup("emptylog", "replay\n0", b"");
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.total(), Some(0));
}

#[test]
fn an_unborn_head_is_retried_once_without_head() {
    let (_d, repo, fake) = setup("nohead", "log-fail-no-head", b"");
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.total(), Some(1), "{:?}", l.failure());
    let all = runs(&fake);
    let logs: Vec<_> = all.iter().filter(|l| l.contains(" log ")).collect();
    assert_eq!(logs.len(), 2, "{all:?}");
    assert!(logs[0].ends_with(" HEAD --"));
    assert!(
        !logs[1].contains("HEAD --") && logs[1].ends_with("--tags --"),
        "{}",
        logs[1]
    );
}

#[test]
fn a_log_that_fails_for_another_reason_is_not_retried() {
    let (_d, repo, fake) = setup("failonce", "replay\n128", b"");
    let l = load(&repo, options_with(&fake));
    assert!(matches!(
        l.failure(),
        Some(Error::GitFailed {
            exit_code: Some(128),
            ..
        })
    ));
    let logs = runs(&fake)
        .into_iter()
        .filter(|l| l.contains(" log "))
        .count();
    assert_eq!(logs, 1, "only an unknown HEAD is worth a second run");
}

#[test]
fn a_log_that_refuses_head_and_then_fails_again_is_reported_after_one_retry() {
    let (_d, repo, fake) = setup("failtwice", "log-fail-always", b"");
    let l = load(&repo, options_with(&fake));
    assert!(matches!(
        l.failure(),
        Some(Error::GitFailed {
            exit_code: Some(128),
            ..
        })
    ));
    let logs = runs(&fake)
        .into_iter()
        .filter(|l| l.contains(" log "))
        .count();
    assert_eq!(logs, 2);
}

#[test]
fn a_normal_load_runs_the_log_once() {
    let (_d, repo, fake) = setup("once", "pass", b"");
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.total(), Some(1));
    let logs = runs(&fake)
        .into_iter()
        .filter(|l| l.contains(" log "))
        .count();
    assert_eq!(logs, 1, "no retry: HEAD was accepted");
}

// ---- other runs go wrong --------------------------------------------------------------------

#[test]
fn a_failing_ref_listing_fails_the_load() {
    let (_d, repo, fake) = setup("refsfail", "refs-fail", b"");
    let l = load(&repo, options_with(&fake));
    match l.failure() {
        Some(Error::GitFailed {
            command,
            exit_code: Some(3),
            ..
        }) => assert_eq!(command, "git for-each-ref"),
        other => panic!("{other:?}"),
    }
    assert!(l.refs().is_empty());
}

#[test]
fn dubious_ownership_is_reported_with_the_path() {
    let (_d, repo, fake) = setup(
        "dubious",
        "open-fail\nfatal: detected dubious ownership in repository at '/srv/repo'\nTo add an exception for this directory, call:\n\n\tgit config --global --add safe.directory /srv/repo",
        b"",
    );
    let l = load(&repo, options_with(&fake));
    assert_eq!(l.shape(), ["failed"]);
    assert_eq!(
        l.failure(),
        Some(&Error::DubiousOwnership {
            path: "/srv/repo".into()
        })
    );
}

// ---- first rows come at once ----------------------------------------------------------------

#[test]
fn the_first_rows_are_sent_while_git_is_still_running() {
    let (_d, repo, fake) = setup("firstrows", "replay-hang", &three_records());
    let (handle, rx) = start(&repo, options_with(&fake));
    let mut seen = Vec::new();
    let first_batch = loop {
        match rx.recv_timeout(WAIT).expect("the first batch arrives") {
            LoadEvent::Commits(b) => break b,
            other => seen.push(other),
        }
    };
    assert_eq!(first_batch.len(), 3, "everything Git had written so far");
    assert!(matches!(seen.first(), Some(LoadEvent::Opened(_))));
    // Git has not finished: it is still beating.
    wait_for_file(&heartbeat(&fake));
    assert!(!handle.is_finished());
    handle.cancel();
    handle.join();
}

#[test]
fn a_full_first_batch_is_sent_without_waiting_for_the_rest() {
    let mut log = Vec::new();
    for i in 0..30u32 {
        log.extend(record(&format!("{i:040x}"), "", NOW, b"n", b"e", b"s"));
    }
    let (_d, repo, fake) = setup("fullfirst", "replay-hang", &log);
    let (handle, rx) = start(
        &repo,
        LoadOptions {
            first_batch: 10,
            ..options_with(&fake)
        },
    );
    let first = loop {
        if let LoadEvent::Commits(b) = rx.recv_timeout(WAIT).unwrap() {
            break b.len();
        }
    };
    assert_eq!(first, 10);
    handle.cancel();
    handle.join();
}

// ---- stopping -------------------------------------------------------------------------------

#[test]
fn cancelling_kills_a_git_that_has_written_nothing() {
    let (_d, repo, fake) = setup("cancelsilent", "log-hang", b"");
    let (handle, rx) = start(&repo, options_with(&fake));
    loop {
        if let LoadEvent::Opened(_) = rx.recv_timeout(WAIT).unwrap() {
            break;
        }
    }
    wait_for_file(&heartbeat(&fake));
    handle.cancel();
    within(20, "the loader thread ends after cancel", move || {
        handle.join()
    });
    assert!(heartbeat_stops(&heartbeat(&fake)), "git was killed");
    // The thread is gone, so the sink is dropped and the channel is closed, with no final event.
    let rest: Vec<_> = rx.try_iter().collect();
    assert!(
        rest.iter()
            .all(|e| !matches!(e, LoadEvent::Finished { .. } | LoadEvent::Failed(_))),
        "{rest:?}"
    );
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
}

#[test]
fn a_sink_that_says_stop_stops_the_load_and_kills_git() {
    let (_d, repo, fake) = setup("sinkstop", "replay-hang", &three_records());
    let (tx, rx) = mpsc::channel();
    let beat = heartbeat(&fake);
    let handle = start_load(&repo, options_with(&fake), move |ev| {
        let stop = matches!(ev, LoadEvent::Commits(_));
        if stop {
            // Git must be running and beating before the stop, or a kill that lands before its
            // first beat would leave no heartbeat to watch.
            wait_for_file(&beat);
        }
        let _ = tx.send(stop);
        !stop
    })
    .unwrap();
    while !rx.recv_timeout(WAIT).unwrap() {}
    within(
        20,
        "the loader thread ends when the sink says stop",
        move || handle.join(),
    );
    assert!(heartbeat_stops(&heartbeat(&fake)));
    // After the false, the sink was not called again.
    assert_eq!(rx.try_iter().count(), 0);
}

#[test]
fn dropping_the_handle_cancels_the_load() {
    let (_d, repo, fake) = setup("dropped", "replay-hang", &three_records());
    let (handle, rx) = start(&repo, options_with(&fake));
    loop {
        if let LoadEvent::Commits(_) = rx.recv_timeout(WAIT).unwrap() {
            break;
        }
    }
    wait_for_file(&heartbeat(&fake));
    drop(handle);
    assert!(heartbeat_stops(&heartbeat(&fake)));
    // The thread ends and drops its sink: the channel closes.
    loop {
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(_) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => panic!("the thread did not end: {e:?}"),
        }
    }
}

#[test]
fn cancelling_while_the_ref_listing_hangs_ends_the_load() {
    let (_d, repo, fake) = setup("refshang", "refs-hang", &[]);
    let (handle, rx) = start(&repo, options_with(&fake));
    // The log passes through to the real git and ends; the refs run never does.
    loop {
        if let LoadEvent::Commits(_) = rx.recv_timeout(WAIT).unwrap() {
            break;
        }
    }
    wait_for_file(&heartbeat(&fake));
    assert!(
        rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "no Finished while the refs are missing"
    );
    handle.cancel();
    within(20, "the loader thread ends", move || handle.join());
    assert!(heartbeat_stops(&heartbeat(&fake)));
}

#[test]
fn cancelling_at_once_leaves_nothing_running() {
    let (_d, repo, fake) = setup("instant", "log-hang", b"");
    let handle = start_load(&repo, options_with(&fake), |_| true).unwrap();
    handle.cancel();
    within(20, "the loader thread ends", move || handle.join());
    let hb = heartbeat(&fake);
    if hb.exists() {
        assert!(heartbeat_stops(&hb));
    }
}

#[test]
fn a_cancel_after_the_end_does_nothing() {
    let (_d, repo, _fake) = setup("late", "x", b"");
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(1));
    let handle = start_load(&repo, LoadOptions::default(), |_| true).unwrap();
    within(30, "the load ends", {
        let h = handle;
        move || {
            while !h.is_finished() {
                std::thread::sleep(Duration::from_millis(10));
            }
            h.cancel();
            h.cancel();
            h.join();
        }
    });
}
