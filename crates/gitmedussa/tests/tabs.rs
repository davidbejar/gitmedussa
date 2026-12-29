//! Repository tabs: several repositories open in one window, switched without loading anything.
//! Each tab is a repository page; what runs for a page stays running while it is in the
//! background, and stops when its tab is closed.

mod common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use common::oid;
use gitmedussa::{ClosedTab, Selection, TabEvent};
use gpui::TestAppContext;
use std::path::PathBuf;
use tabs_common::*;

fn count(counter: &std::sync::atomic::AtomicUsize) -> usize {
    Counts::get(counter)
}

#[gpui::test]
fn a_page_added_beside_another_does_not_close_it(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let two = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(folder("two"), cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.ids(), [one, two]);
    assert_eq!(rig.active(), one, "adding a page does not switch to it");
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 40);
    let started: Vec<bool> = rig.main.read_with(rig.cx, |m, _| {
        m.tabs().iter().map(|tab| tab.started).collect()
    });
    assert_eq!(started, [true, false]);
}

#[gpui::test]
fn the_first_page_added_is_shown(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(folder("one"), cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.active(), one);
    assert_eq!(rig.load_count(), 0, "shown, but not started");
}

#[gpui::test]
fn opening_a_folder_adds_a_tab_after_the_last_and_shows_it(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_and_load(&folder("one"), 40);
    rig.open_and_load(&folder("two"), 25);
    rig.open_and_load(&folder("three"), 10);
    assert_eq!(
        rig.titles(),
        [
            ("one".to_string(), false),
            ("two".to_string(), false),
            ("three".to_string(), true)
        ]
    );
    assert_eq!(rig.load_count(), 3);
    assert_eq!(count(&rig.counts.watchers_started), 3);
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 10);
}

#[gpui::test]
fn selecting_a_tab_shows_its_page_and_runs_no_git(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let first_graph = rig.graph();
    first_graph.update_in(rig.cx, |g, window, cx| {
        assert!(g.select_commit_id(&oid(3), window, cx));
    });
    rig.cx.run_until_parked();
    let scroll = first_graph.read_with(rig.cx, |g, _| g.scroll_top());
    let two = rig.open_and_load(&folder("two"), 25);
    let loads = rig.load_count();
    let reads = count(&rig.counts.status_reads);
    let workers = count(&rig.counts.workers_made);
    let watchers = count(&rig.counts.watchers_started);

    assert!(rig.select(one));
    assert_eq!(rig.active(), one);
    assert_eq!(rig.graph(), first_graph, "the page's own graph view");
    assert!(rig.select(two));
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 25);
    assert!(rig.select(one));

    assert_eq!(rig.graph(), first_graph);
    first_graph.read_with(rig.cx, |g, _| {
        assert_eq!(g.commit_count(), 40, "the same rows");
        assert_eq!(
            g.selection(),
            Some(Selection::Commit(3)),
            "the same selection"
        );
        assert_eq!(g.scroll_top(), scroll, "the same scroll");
    });
    assert_eq!(rig.load_count(), loads, "no history load");
    assert_eq!(count(&rig.counts.status_reads), reads, "no status read");
    assert_eq!(count(&rig.counts.workers_made), workers, "no worker made");
    assert_eq!(
        count(&rig.counts.watchers_started),
        watchers,
        "no watcher started"
    );
}

#[gpui::test]
fn selecting_a_page_that_is_gone_does_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let two = rig.open_and_load(&folder("two"), 25);
    rig.close(two);
    assert!(!rig.select(two));
    assert_eq!(rig.active(), one);
}

#[gpui::test]
fn a_page_added_but_never_selected_starts_on_its_first_selection(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let two = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(folder("two"), cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.load_count(), 1, "not before");
    assert!(rig.select(two));
    assert_eq!(
        rig.load_count(),
        2,
        "its load starts on the first selection"
    );
    rig.feed(&folder("two"), history(&folder("two"), 25));
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 25);
    rig.select(one);
    rig.select(two);
    assert_eq!(rig.load_count(), 2, "and only then");
}

#[gpui::test]
fn opening_a_folder_that_is_open_switches_to_its_tab(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let two = rig.open_and_load(&folder("two"), 25);
    rig.open_folder(&folder("one"));
    assert_eq!(rig.active(), one);
    assert_eq!(rig.ids(), [one, two], "no second tab");
    assert_eq!(rig.load_count(), 2, "no reload");
    rig.open_folder(&folder("two").join("src").join("deep"));
    assert_eq!(rig.active(), two, "a subfolder is the same repository");
    assert_eq!(rig.ids(), [one, two]);
    assert_eq!(rig.load_count(), 2);
}

/// A path that climbs out with `..` is not inside the repository it starts from:
/// `projects/one/../two` is `projects/two`, not a folder of `projects/one`. Nothing is read from
/// the disk to find out where it leads, so it opens a tab of its own.
#[gpui::test]
fn a_folder_that_climbs_out_of_an_open_repository_is_not_its_tab(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    rig.open_folder(&folder("one").join("..").join("two"));
    assert_ne!(rig.active(), one, "another repository");
    assert_eq!(rig.ids().len(), 2);
    assert_eq!(rig.load_count(), 2);
}

/// The very same path, `..` and all, opened twice is the same tab: nothing is loaded twice.
#[gpui::test]
fn the_same_path_with_dot_dot_opened_again_switches_to_its_tab(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let climbed = folder("one").join("..").join("two");
    rig.open_folder(&climbed);
    let first = rig.active();
    rig.open_and_load(&folder("three"), 5);
    rig.open_folder(&climbed);
    assert_eq!(rig.active(), first);
    assert_eq!(rig.ids().len(), 2);
    assert_eq!(rig.load_count(), 2);
}

#[gpui::test]
fn opening_a_folder_that_is_open_but_never_started_switches_and_starts_it(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    let two = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(folder("two"), cx));
    rig.cx.run_until_parked();
    rig.open_folder(&folder("two"));
    assert_eq!(rig.active(), two);
    assert_eq!(rig.ids(), [one, two]);
    assert_eq!(rig.load_count(), 2, "started once");
}

/// A folder made on disk for a test, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("gitmedussa-tabs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn dir(&self, path: &str) -> PathBuf {
        let dir = self.0.join(path);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[gpui::test]
fn a_folder_with_a_dot_git_inside_an_open_repository_gets_its_own_tab(cx: &mut TestAppContext) {
    let scratch = Scratch::new("nested");
    let outer = scratch.dir("outer");
    let sub = scratch.dir("outer/vendor/sub");
    scratch.dir("outer/vendor/sub/.git");
    let deeper = scratch.dir("outer/vendor/sub/src");
    let plain = scratch.dir("outer/docs");
    let mut rig = open(cx);
    let outer_id = rig.open_and_load(&outer, 40);

    rig.open_folder(&plain);
    assert_eq!(
        rig.active(),
        outer_id,
        "a plain subfolder is the same repository"
    );
    assert_eq!(rig.ids().len(), 1);

    rig.open_folder(&sub);
    let sub_id = rig.active();
    assert_ne!(sub_id, outer_id, "a nested repository is another tab");
    assert_eq!(rig.ids(), [outer_id, sub_id]);
    rig.feed(&sub, history(&sub, 7));

    rig.open_folder(&deeper);
    assert_eq!(
        rig.active(),
        sub_id,
        "inside the nested repository: its tab"
    );
    assert_eq!(rig.ids().len(), 2);
    rig.open_folder(&plain);
    assert_eq!(rig.active(), outer_id);
}

#[gpui::test]
fn a_worktree_folder_whose_dot_git_is_a_file_gets_its_own_tab(cx: &mut TestAppContext) {
    let scratch = Scratch::new("worktree");
    let outer = scratch.dir("outer");
    let wt = scratch.dir("outer/wt");
    std::fs::write(wt.join(".git"), "gitdir: ../.git/worktrees/wt\n").unwrap();
    let mut rig = open(cx);
    let outer_id = rig.open_and_load(&outer, 40);
    rig.open_folder(&wt);
    assert_ne!(rig.active(), outer_id);
    assert_eq!(rig.ids().len(), 2);
}

#[gpui::test]
fn closing_the_active_tab_shows_the_one_to_its_right_else_the_one_to_its_left(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx);
    let a = rig.open_and_load(&folder("a"), 10);
    let b = rig.open_and_load(&folder("b"), 11);
    let c = rig.open_and_load(&folder("c"), 12);
    rig.select(b);
    rig.close(b);
    assert_eq!(rig.active(), c, "the tab to the right");
    rig.close(c);
    assert_eq!(rig.active(), a, "none to the right: the one to the left");
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 10);
}

#[gpui::test]
fn closing_the_last_tab_shows_the_welcome_screen(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    let closed = rig.close(one);
    assert_eq!(
        closed,
        Some(ClosedTab {
            id: one,
            path: folder("one"),
            identity: folder("one")
        })
    );
    rig.main.read_with(rig.cx, |m, _| {
        assert_eq!(m.active_page(), None);
        assert_eq!(m.tab_title(), "Welcome");
        assert!(m.tabs().is_empty());
        assert!(m.graph().is_none());
    });
}

#[gpui::test]
fn closing_a_tab_that_is_gone_returns_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    rig.close(one);
    assert_eq!(rig.close(one), None);
}

#[gpui::test]
fn closing_a_background_tab_leaves_the_active_one_alone(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let a = rig.open_and_load(&folder("a"), 10);
    let b = rig.open_and_load(&folder("b"), 11);
    let graph = rig.graph();
    graph.update_in(rig.cx, |g, window, cx| {
        g.select_commit_id(&oid(2), window, cx);
    });
    rig.close(a);
    assert_eq!(rig.active(), b);
    assert_eq!(rig.ids(), [b]);
    assert_eq!(rig.graph(), graph);
    graph.read_with(rig.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(2)));
    });
}

#[gpui::test]
fn closing_a_tab_stops_its_worker_and_its_watcher_and_no_other(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let a = rig.open_and_load(&folder("a"), 10);
    let b = rig.open_and_load(&folder("b"), 11);
    assert_eq!(count(&rig.counts.watchers_started), 2);
    assert_eq!(count(&rig.counts.workers_made), 2);
    assert_eq!(count(&rig.counts.watchers_dropped), 0);
    assert_eq!(count(&rig.counts.workers_dropped), 0);
    rig.close(a);
    assert_eq!(count(&rig.counts.watchers_dropped), 1, "its watcher");
    assert_eq!(count(&rig.counts.workers_dropped), 1, "its worker");
    rig.close(b);
    assert_eq!(count(&rig.counts.watchers_dropped), 2);
    assert_eq!(count(&rig.counts.workers_dropped), 2);
}

#[gpui::test]
fn the_tab_events_say_what_happened_in_order(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let seen = rig.events();
    let a = rig.open_and_load(&folder("a"), 10);
    let b = rig.open_and_load(&folder("b"), 10);
    rig.select(a);
    rig.main.update(rig.cx, |m, cx| m.move_tab(a, 2, cx));
    rig.close(b);
    let closed = |id, path: &str, index| TabEvent::Closed {
        tab: ClosedTab {
            id,
            path: folder(path),
            identity: folder(path),
        },
        index,
    };
    assert_eq!(
        *seen.borrow(),
        [
            TabEvent::Opened { id: a, index: 0 },
            TabEvent::Selected { id: a, index: 0 },
            TabEvent::Opened { id: b, index: 1 },
            TabEvent::Selected { id: b, index: 1 },
            TabEvent::Selected { id: a, index: 0 },
            TabEvent::Moved {
                id: a,
                from: 0,
                to: 1
            },
            closed(b, "b", 0),
        ]
    );
}

#[gpui::test]
fn a_tab_can_be_moved(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let a = rig.open_and_load(&folder("a"), 10);
    let b = rig.open_and_load(&folder("b"), 10);
    let c = rig.open_and_load(&folder("c"), 10);
    assert!(rig.main.update(rig.cx, |m, cx| m.move_tab(c, 0, cx)));
    assert_eq!(rig.ids(), [c, a, b]);
    assert!(
        !rig.main.update(rig.cx, |m, cx| m.move_tab(c, 0, cx)),
        "it does not move"
    );
    assert_eq!(rig.active(), c, "the tab shown stays the one shown");
}

/// The repository of a page may be known only after loading: a folder opened inside another's
/// repository, and then the top itself, name the same repository. One tab remains, the older.
#[gpui::test]
fn a_page_that_learns_the_identity_of_an_older_page_is_closed(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    // The older page: a subfolder, whose load has not said where the top is yet.
    let sub = folder("one").join("src");
    rig.open_folder(&sub);
    let older = rig.active();
    // The newer page: the top. It is not held by the older page (the top is above its folder).
    rig.open_folder(&folder("one"));
    let newer = rig.active();
    assert_ne!(older, newer);
    // The older page's load reports the top, which is the newer page's folder.
    rig.feed(&sub, history(&folder("one"), 10));
    assert_eq!(rig.ids(), [older], "the newer tab is closed");
    assert_eq!(rig.active(), older, "and the older one is shown");
}

#[gpui::test]
fn a_page_that_learns_an_identity_another_page_has_is_closed_when_it_is_the_newer(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    let two = rig.open_and_load(&folder("two"), 10);
    // A page opened on a subfolder of the second repository, then its top found to be the first.
    let sub = folder("elsewhere").join("sub");
    rig.open_folder(&sub);
    rig.feed(&sub, history(&folder("one"), 10));
    assert_eq!(rig.ids(), [one, two], "the newer page is closed");
    assert_eq!(
        rig.active(),
        one,
        "the older page with that identity is shown"
    );
}

// ---- a tab that was in the background when the window or the folder changed --------------------

/// A repository with no working watcher is caught up when its tab is shown again, as a window
/// activation does for it (after the quiet period that follows a refresh).
#[gpui::test]
fn a_tab_shown_again_catches_up_when_its_repository_has_no_watcher(cx: &mut TestAppContext) {
    let mut rig = open_unwatched(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    rig.open_and_load(&folder("two"), 25);
    let loads = rig.load_count();
    rig.cx.advance_clock(gitmedussa::UNWATCHED_CATCH_UP_QUIET);
    rig.cx.run_until_parked();
    assert_eq!(
        rig.load_count(),
        loads,
        "nothing runs for the tab in the background"
    );
    rig.select(one);
    assert_eq!(
        rig.load_count(),
        loads + 1,
        "one refresh when it comes back"
    );
    rig.feed(&folder("one"), history(&folder("one"), 40));
    rig.select(one);
    assert_eq!(rig.load_count(), loads + 1, "and none for staying");
}

/// A repository that has a watcher is not compared again when its tab is shown: the watcher
/// held what it heard, and nothing was heard.
#[gpui::test]
fn a_tab_shown_again_with_a_working_watcher_runs_nothing(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    rig.open_and_load(&folder("two"), 25);
    let loads = rig.load_count();
    let reads = count(&rig.counts.status_reads);
    rig.select(one);
    assert_eq!(rig.load_count(), loads);
    assert_eq!(count(&rig.counts.status_reads), reads);
}

/// The window was activated while a tab was in the background: that tab checks that its folder
/// is still there when it is shown, not before.
#[gpui::test]
fn a_window_activation_in_the_background_is_checked_when_the_tab_is_shown(cx: &mut TestAppContext) {
    use std::sync::atomic::Ordering;
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 40);
    rig.open_and_load(&folder("two"), 25);
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    rig.counts.moved.store(true, Ordering::SeqCst);
    rig.cx.update(|window, _| window.activate_window());
    rig.cx.run_until_parked();
    let dropped = count(&rig.counts.watchers_dropped);
    rig.select(one);
    assert!(
        rig.main.read_with(rig.cx, |m, _| m.automatic_refresh_off()),
        "the tab found out its folder moved"
    );
    assert!(count(&rig.counts.watchers_dropped) > dropped);
}

/// Tabs switched back and forth while both load: each keeps its own load, and each shows its own
/// rows and status once its load is done. Nothing is loaded twice.
#[gpui::test]
fn switching_while_two_tabs_load_keeps_each_load_with_its_tab(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_folder(&folder("one"));
    let one = rig.active();
    rig.open_folder(&folder("two"));
    let two = rig.active();
    let mut events = history(&folder("one"), 30);
    let tail = events.split_off(2);
    rig.feed(&folder("one"), events);
    for _ in 0..3 {
        rig.select(one);
        rig.select(two);
    }
    rig.feed(&folder("two"), history(&folder("two"), 12));
    rig.feed(&folder("one"), tail);
    assert_eq!(rig.load_count(), 2, "one load for each tab");
    assert_eq!(rig.active(), two);
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 12);
    assert_eq!(
        rig.main
            .read_with(rig.cx, |m, _| m.status_text().to_string()),
        "12 commits loaded"
    );
    rig.select(one);
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 30);
    assert_eq!(
        rig.main
            .read_with(rig.cx, |m, _| m.status_text().to_string()),
        "30 commits loaded"
    );
}
