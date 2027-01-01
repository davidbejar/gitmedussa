//! Opening another repository in the window, and closing the repository: the actions, the tab's
//! "+" and "x", and the teardown of everything that belongs to the repository before.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    CloseTab, GraphView, MainView, OpenRepository, Session, StartLoad, StartState,
    open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, Error, LoadEvent};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// A loader that makes injected sessions and keeps their senders, with the folder each was for.
#[derive(Clone, Default)]
struct Starts(Rc<RefCell<Vec<(PathBuf, Tx)>>>);

impl Starts {
    fn loader(&self) -> StartLoad {
        let starts = self.0.clone();
        Rc::new(move |folder, _| {
            let (tx, session) = Session::injected();
            starts.borrow_mut().push((folder.to_path_buf(), tx));
            session
        })
    }
    fn folders(&self) -> Vec<PathBuf> {
        self.0.borrow().iter().map(|(f, _)| f.clone()).collect()
    }
    fn tx(&self, n: usize) -> Tx {
        self.0.borrow()[n].1.clone()
    }
}

fn repo(name: &str) -> PathBuf {
    PathBuf::from("projects").join(name)
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    start: StartState,
    starts: &Starts,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let loader = starts.loader();
    let window = open_now(cx, |cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_graph_keys(cx);
        let first = match &start {
            StartState::Repository(_) => Some(Session::injected()),
            StartState::Welcome | StartState::Restored(_) => None,
        };
        let (tx, first) = match first {
            Some((tx, session)) => (Some(tx), Some(session)),
            None => (None, None),
        };
        if let (Some(tx), StartState::Repository(path)) = (tx, &start) {
            starts.0.borrow_mut().push((path.clone(), tx));
        }
        open_main_window_with_loader(start, first, loader, cx)
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (view, cx)
}

fn graph(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Entity<GraphView> {
    view.read_with(cx, |main, _| main.graph().expect("a graph view"))
}

/// The rows of the graph shown; none when no repository is open (each repository has a graph
/// view of its own).
fn rows(view: &Entity<MainView>, cx: &mut VisualTestContext) -> u32 {
    let Some(graph) = view.read_with(cx, |main, _| main.graph()) else {
        return 0;
    };
    graph.read_with(cx, |graph, _| graph.row_count())
}

fn send_rows(tx: &Tx, count: u32) {
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut builder,
        0,
        count,
        count,
    )))
    .unwrap();
}

/// Answers the folder picker with `folder`.
fn choose(cx: &mut VisualTestContext, folder: PathBuf) {
    assert!(
        cx.platform().did_prompt_for_paths(),
        "the picker was asked for"
    );
    cx.platform().simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files && !options.multiple);
        Some(vec![folder.clone()])
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

/// Closes the first tab of the window, as its close button does.
fn close_first_tab(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    let first = view.read_with(cx, |main, _| main.tabs()[0].id);
    view.update(cx, |main, cx| main.close_tab(first, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_open_action_asks_for_a_folder_and_opens_it_in_a_new_tab(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    send_rows(&starts.tx(0), 40);
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 40);
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("new"));
    assert_eq!(starts.folders(), vec![repo("old"), repo("new")]);
    assert!(
        !starts.tx(0).is_closed(),
        "the old repository stays open in its tab"
    );
    view.read_with(cx, |main, _| {
        assert_eq!(main.tabs().len(), 2);
        assert_eq!(main.repository_path(), Some(repo("new").as_path()));
        assert_eq!(main.tab_title(), "new");
        assert_eq!(main.status_text(), "Loading commits\u{2026}");
        assert!(main.has_centre());
    });
    assert_eq!(rows(&view, cx), 0, "the graph is the new repository's");
    send_rows(&starts.tx(1), 7);
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 7);
    view.read_with(cx, |main, _| assert_eq!(main.commits_loaded(), 7));
}

#[gpui::test]
fn the_open_action_works_from_the_welcome_screen_too(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("a"));
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("a").as_path()))
    });
    assert!(!present(cx, "welcome"));
}

#[gpui::test]
fn cancelling_the_picker_changes_nothing(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    send_rows(&starts.tx(0), 10);
    cx.run_until_parked();
    cx.dispatch_action(OpenRepository);
    assert!(cx.platform().did_prompt_for_paths());
    cx.platform().simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(starts.folders(), vec![repo("old")]);
    assert_eq!(rows(&view, cx), 10);
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("old").as_path()))
    });
}

#[gpui::test]
fn a_late_event_of_the_old_load_is_ignored(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    let old = starts.tx(0);
    send_rows(&old, 30);
    cx.run_until_parked();
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("new"));
    assert!(!old.is_closed(), "the old tab goes on in the background");
    close_first_tab(&view, cx);
    // The old loader is stopped: its channel is closed, and what it still sends goes nowhere.
    assert!(old.is_closed(), "the old loader's channel is closed");
    let _ = old.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)));
    let _ = old.unbounded_send(LoadEvent::Failed(Error::GitNotFound));
    let mut builder = CommitBatchBuilder::new();
    let n = gitmedussa::COMMIT_GRAPH_HINT_MIN_COMMITS;
    let _ = old.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, n, n)));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx), 0);
    view.read_with(cx, |main, _| {
        assert_eq!(main.commits_loaded(), 0);
        assert!(main.error().is_none());
        assert!(!main.commit_graph_hint_visible());
    });
}

#[gpui::test]
fn the_new_repository_forgets_the_old_ones_hint_error_and_status(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    let old = starts.tx(0);
    old.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Missing)))
        .unwrap();
    send_rows(&old, gitmedussa::COMMIT_GRAPH_HINT_MIN_COMMITS);
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert!(main.commit_graph_hint_visible()));
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("new"));
    view.read_with(cx, |main, _| {
        assert!(!main.commit_graph_hint_visible());
        assert_eq!(main.commits_loaded(), 0);
        assert_eq!(main.branch_text(), "No branch");
    });
}

#[gpui::test]
fn closing_shows_the_welcome_screen_and_stops_the_load(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    let old = starts.tx(0);
    send_rows(&old, 20);
    cx.run_until_parked();
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(present(cx, "welcome"));
    assert!(old.is_closed(), "the loader's channel is closed");
    assert_eq!(rows(&view, cx), 0);
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), None);
        assert_eq!(main.tab_title(), "Welcome");
        assert_eq!(main.status_text(), "No repository open");
        assert_eq!(main.branch_text(), "No branch");
        assert!(!main.has_centre());
    });
    // A late event changes nothing.
    let _ = old.unbounded_send(LoadEvent::Failed(Error::GitNotFound));
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert!(main.error().is_none()));
    assert!(present(cx, "welcome"));
}

#[gpui::test]
fn closing_on_the_welcome_screen_does_nothing(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(present(cx, "welcome"));
    view.read_with(cx, |main, _| assert_eq!(main.repository_path(), None));
}

#[gpui::test]
fn open_close_open_works_repeatedly_and_leaves_one_live_session(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    for n in 0..4 {
        cx.dispatch_action(OpenRepository);
        choose(cx, repo(&format!("r{n}")));
        send_rows(&starts.tx(n), 3 + n as u32);
        cx.run_until_parked();
        assert_eq!(rows(&view, cx), 3 + n as u32);
        cx.dispatch_action(CloseTab);
        cx.run_until_parked();
        assert!(present(cx, "welcome"));
    }
    // Opening again without closing adds a tab: both sessions are open, and closing the tabs
    // closes them.
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("x"));
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("y"));
    let open_sessions = |starts: &Starts| {
        starts
            .0
            .borrow()
            .iter()
            .filter(|(_, tx)| !tx.is_closed())
            .count()
    };
    assert_eq!(open_sessions(&starts), 2);
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("y").as_path()));
        assert_eq!(main.tabs().len(), 2);
    });
    close_first_tab(&view, cx);
    assert_eq!(
        open_sessions(&starts),
        1,
        "exactly the latest session is open"
    );
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert_eq!(open_sessions(&starts), 0);
}

#[gpui::test]
fn opening_the_folder_that_is_already_open_switches_to_its_tab_and_loads_nothing(
    cx: &mut TestAppContext,
) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("same")), &starts);
    send_rows(&starts.tx(0), 12);
    cx.run_until_parked();
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("same"));
    assert_eq!(starts.folders().len(), 1, "no second load");
    assert!(!starts.tx(0).is_closed());
    assert_eq!(rows(&view, cx), 12);
    view.read_with(cx, |main, _| assert_eq!(main.tabs().len(), 1));
}

#[gpui::test]
fn a_failed_open_shows_the_error_and_open_another_still_works(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("not-a-repo"));
    starts
        .tx(0)
        .unbounded_send(LoadEvent::Failed(Error::NotARepository {
            path: repo("not-a-repo"),
        }))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| assert!(main.error().is_some()));
    assert!(present(cx, "error-message"));
    click(cx, "open-another-folder");
    choose(cx, repo("good"));
    assert!(!present(cx, "error-message"));
    view.read_with(cx, |main, _| {
        assert!(main.error().is_none());
        assert_eq!(main.repository_path(), Some(repo("good").as_path()));
        assert_eq!(main.tabs().len(), 2, "the folder opens in a tab of its own");
    });
    // The tab that failed is still there, with its error; closing the good one shows it.
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(present(cx, "error-message"));
    // And the error can be closed away too.
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(present(cx, "welcome"));
    assert!(
        starts.tx(0).is_closed(),
        "nothing of the failed load is kept"
    );
    assert!(starts.tx(1).is_closed());
}

#[gpui::test]
fn the_plus_button_opens_the_picker(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    click(cx, "tab-new");
    choose(cx, repo("new"));
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("new").as_path()))
    });
}

#[gpui::test]
fn the_plus_button_also_works_on_the_welcome_screen(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    click(cx, "tab-new");
    choose(cx, repo("new"));
    view.read_with(cx, |main, _| assert!(main.repository_path().is_some()));
}

#[gpui::test]
fn the_tab_close_button_closes_the_repository(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    click(cx, "tab-close-0");
    assert!(present(cx, "welcome"));
    assert!(starts.tx(0).is_closed());
    view.read_with(cx, |main, _| assert_eq!(main.repository_path(), None));
}

#[gpui::test]
fn the_tab_close_button_does_nothing_on_the_welcome_screen(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (_view, cx) = open(cx, StartState::Welcome, &starts);
    click(cx, "tab-close-0");
    assert!(present(cx, "welcome"));
    assert!(!cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn the_open_key_is_bound_for_the_platform_and_opens_the_picker(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (_view, cx) = open(cx, StartState::Welcome, &starts);
    let key = if cfg!(target_os = "macos") {
        "cmd-o"
    } else {
        "ctrl-o"
    };
    let bound = cx.update(|window, _| window.bindings_for_action(&OpenRepository));
    assert_eq!(bound.len(), 1);
    let keystrokes = bound[0].keystrokes();
    assert_eq!(keystrokes.len(), 1);
    let mac = cfg!(target_os = "macos");
    assert_eq!(keystrokes[0].key(), "o");
    assert_eq!(keystrokes[0].modifiers().platform, mac);
    assert_eq!(keystrokes[0].modifiers().control, !mac);
    cx.simulate_keystrokes(key);
    assert!(cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn the_file_menu_has_open_repository_and_close_tab(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::install_app_menus(cx);
        let menus = cx.get_menus().expect("the platform keeps the menus");
        let file = menus.iter().find(|m| m.name == "File").expect("File menu");
        let names: Vec<String> = file
            .items
            .iter()
            .filter_map(|item| match item {
                gpui::MenuItem::Action { name, .. } => Some(name.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["Open Repository\u{2026}", "Close Tab"]);
    });
}

// ---- the open key, pressed for real ---------------------------------------------------------

const KEY: &str = if cfg!(target_os = "macos") {
    "cmd-o"
} else {
    "ctrl-o"
};

fn selection(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<gitmedussa::Selection> {
    graph(view, cx).read_with(cx, |graph, _| graph.selection())
}

#[gpui::test]
fn the_open_key_works_while_the_graph_has_the_focus_and_cancelling_keeps_the_keyboard(
    cx: &mut TestAppContext,
) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    send_rows(&starts.tx(0), 20);
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    let before = selection(&view, cx);
    assert!(before.is_some(), "control: down works before the key");
    cx.simulate_keystrokes(KEY);
    assert!(
        cx.platform().did_prompt_for_paths(),
        "the key opened the picker"
    );
    cx.platform().simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(selection(&view, cx), before, "cancelling changes nothing");
    cx.simulate_keystrokes("down");
    let second = selection(&view, cx);
    assert_ne!(second, before, "the graph still has the keys");
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&view, cx), before);
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("old").as_path()))
    });
}

#[gpui::test]
fn the_open_key_works_after_a_failed_open(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Welcome, &starts);
    cx.simulate_keystrokes(KEY);
    choose(cx, repo("bad"));
    starts
        .tx(0)
        .unbounded_send(LoadEvent::Failed(Error::NotARepository {
            path: repo("bad"),
        }))
        .unwrap();
    cx.run_until_parked();
    assert!(present(cx, "error-message"));
    cx.simulate_keystrokes(KEY);
    choose(cx, repo("good"));
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("good").as_path()));
        assert!(main.error().is_none());
    });
}

#[gpui::test]
fn the_open_key_works_after_closing_the_repository(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(present(cx, "welcome"));
    cx.simulate_keystrokes(KEY);
    choose(cx, repo("next"));
    view.read_with(cx, |main, _| {
        assert_eq!(main.repository_path(), Some(repo("next").as_path()))
    });
    send_rows(&starts.tx(1), 5);
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    assert!(selection(&view, cx).is_some());
}

fn opened(work_tree: &str) -> LoadEvent<CommitBatch> {
    let mut info = info(true, CommitGraph::Single);
    info.work_tree = Some(PathBuf::from(work_tree));
    LoadEvent::Opened(info)
}

#[gpui::test]
fn a_subfolder_shows_the_top_of_the_work_tree(cx: &mut TestAppContext) {
    let top = std::path::absolute("projects/top").unwrap();
    let starts = Starts::default();
    let (view, cx) = open(
        cx,
        StartState::Repository(repo("top").join("docs")),
        &starts,
    );
    view.read_with(cx, |main, _| assert_eq!(main.tab_title(), "docs"));
    starts
        .tx(0)
        .unbounded_send(opened(top.to_str().unwrap()))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab_title(), "top");
        assert_eq!(main.repository_label(), top.display().to_string());
    });
}

#[gpui::test]
fn the_top_of_the_work_tree_shows_as_it_is(cx: &mut TestAppContext) {
    let top = std::path::absolute("projects/top").unwrap();
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(top.clone()), &starts);
    starts
        .tx(0)
        .unbounded_send(opened(top.to_str().unwrap()))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab_title(), "top");
        assert_eq!(main.repository_label(), top.display().to_string());
    });
}

#[gpui::test]
fn a_repository_opened_from_a_subfolder_with_the_picker_shows_the_top(cx: &mut TestAppContext) {
    let top = std::path::absolute("projects/top").unwrap();
    let starts = Starts::default();
    let (view, cx) = open(cx, StartState::Repository(repo("old")), &starts);
    cx.dispatch_action(OpenRepository);
    choose(cx, repo("top").join("docs"));
    starts
        .tx(1)
        .unbounded_send(opened(top.to_str().unwrap()))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab_title(), "top");
        assert_eq!(main.repository_label(), top.display().to_string());
    });
}
