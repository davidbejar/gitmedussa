//! The finder inside the main window: the keys that open it, the layer over the window, the
//! keyboard going in and coming back, and the keys behind it staying quiet.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    DiffView, Entry, EntryId, FinderMode, FinderSource, Group, MainView, Session, StartLoad,
    StartState, open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{
    AppContext as _, Context, Entity, Focusable, Modifiers, TestAppContext, Window, px, size,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

const COMMANDS: Group = Group::new(1, "COMMANDS");
const BRANCHES: Group = Group::new(0, "BRANCHES");

/// A source that records what it was asked and what was run.
#[derive(Clone, Default)]
struct Recorder {
    asked: Rc<RefCell<Vec<FinderMode>>>,
    ran: Rc<RefCell<Vec<EntryId>>>,
}

impl FinderSource for Recorder {
    fn entries(&self, mode: FinderMode, _: &MainView, _: &gpui::App) -> Vec<Entry> {
        self.asked.borrow_mut().push(mode);
        let mut entries = vec![
            Entry::new("cmd:one", "Command one", COMMANDS),
            Entry::new("cmd:two", "Command two", COMMANDS),
            Entry::new("cmd:write", "Write something", COMMANDS).disabled(),
        ];
        if mode == FinderMode::Everything {
            entries.push(Entry::new("branch:main", "main", BRANCHES));
        }
        entries
    }

    fn run(&self, id: &EntryId, _: &mut MainView, _: &mut Window, _: &mut Context<MainView>) {
        self.ran.borrow_mut().push(id.clone());
    }
}

#[derive(Clone, Default)]
struct Starts(Rc<RefCell<Vec<Tx>>>);

impl Starts {
    fn loader(&self) -> StartLoad {
        let starts = self.0.clone();
        Rc::new(move |_, _| {
            let (tx, session) = Session::injected();
            starts.borrow_mut().push(tx);
            session
        })
    }

    fn feed(&self, events: Vec<LoadEvent<CommitBatch>>) {
        let tx = self.0.borrow().last().expect("a load was started").clone();
        for event in events {
            tx.unbounded_send(event).unwrap();
        }
    }
}

fn history() -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 40, 40)),
        LoadEvent::RefsKnown(vec![GitRef {
            kind: RefKind::LocalBranch,
            name: "main".to_string(),
            target: oid(0),
            is_checked_out: true,
        }]),
    ]
}

/// A window at the welcome screen with a recording source.
fn open(cx: &mut TestAppContext) -> (Entity<MainView>, Recorder, Starts, &mut VisualTestContext) {
    let starts = Starts::default();
    let loader = starts.loader();
    let window = open_now(cx, |cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
        gitmedussa::bind_text_input_keys(cx);
        gitmedussa::bind_main_keys(cx);
        open_main_window_with_loader(StartState::Welcome, None, loader, cx)
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let source = Recorder::default();
    main.update(cx, |main, _| {
        main.set_finder_source(Rc::new(source.clone()))
    });
    cx.run_until_parked();
    (main, source, starts, cx)
}

/// The window with a loaded repository, the graph holding the keyboard.
fn open_loaded(
    cx: &mut TestAppContext,
) -> (Entity<MainView>, Recorder, Starts, &mut VisualTestContext) {
    let (main, source, starts, cx) = open(cx);
    main.update(cx, |main, cx| {
        main.open_repository(PathBuf::from("projects/one"), cx)
    });
    cx.run_until_parked();
    starts.feed(history());
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    (main, source, starts, cx)
}

fn is_open(main: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    main.read_with(cx, |main, _| main.finder_view().is_some())
}

fn labels(main: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<String> {
    let finder = main.read_with(cx, |main, _| {
        main.finder_view().expect("the finder is open")
    });
    finder.read_with(cx, |finder, _| finder.row_labels())
}

fn focused_is(cx: &mut VisualTestContext, handle: &gpui::FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}

fn root_focus(main: &Entity<MainView>, cx: &mut VisualTestContext) -> gpui::FocusHandle {
    main.read_with(cx, |main, cx| main.focus_handle(cx))
}

#[gpui::test]
fn nothing_of_the_finder_exists_while_it_is_closed(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    assert!(!is_open(&main, cx));
    assert!(
        source.asked.borrow().is_empty(),
        "the source is asked on open only"
    );
    assert!(cx.debug_bounds("finder-panel").is_none());
}

#[gpui::test]
fn the_open_key_shows_everything_and_asks_the_source_once(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx));
    assert_eq!(
        labels(&main, cx),
        ["main", "Command one", "Command two", "Write something"]
    );
    cx.simulate_input("c");
    cx.simulate_input("o");
    assert_eq!(*source.asked.borrow(), [FinderMode::Everything]);
}

#[gpui::test]
fn the_commands_key_shows_commands_only(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-shift-p");
    assert_eq!(
        labels(&main, cx),
        ["Command one", "Command two", "Write something"]
    );
    assert_eq!(*source.asked.borrow(), [FinderMode::Commands]);
}

#[gpui::test]
fn the_finder_is_drawn_in_the_middle_near_the_top_over_a_dimmed_window(cx: &mut TestAppContext) {
    let (_, _, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p");
    let panel = cx.debug_bounds("finder-panel").expect("the panel is drawn");
    let window = cx.update(|window, _| window.viewport_size());
    assert_eq!(panel.top(), px(64.));
    assert_eq!(panel.size.width, px(640.));
    assert!((panel.center().x - window.width / 2.).abs() < px(1.));
    let scrim = gpui::Hsla::from(gpui::rgba(0x080a0e9e));
    let dimmed = cx
        .update(|window, _| window.painted_quads())
        .iter()
        .any(|quad| quad.background.as_solid() == Some(scrim));
    assert!(dimmed);
}

#[gpui::test]
fn the_keyboard_goes_into_the_query_box_and_typing_filters(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p");
    cx.simulate_input("two");
    assert_eq!(labels(&main, cx), ["Command two"]);
}

#[gpui::test]
fn escape_closes_and_the_keyboard_goes_back_to_the_window(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    let root = root_focus(&main, cx);
    cx.update(|window, cx| window.focus(&root, cx));
    cx.simulate_keystrokes("secondary-p");
    assert!(!focused_is(cx, &root));
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&main, cx));
    assert!(focused_is(cx, &root));
    assert!(cx.debug_bounds("finder-panel").is_none());
}

#[gpui::test]
fn a_press_on_the_dimmed_window_closes_it(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx));
    cx.simulate_click(gpui::point(px(20.), px(400.)), Modifiers::none());
    assert!(!is_open(&main, cx));
}

#[gpui::test]
fn the_open_key_again_closes_it_and_the_other_key_switches_the_mode(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p secondary-p");
    assert!(!is_open(&main, cx));
    cx.simulate_keystrokes("secondary-p secondary-shift-p");
    assert!(is_open(&main, cx));
    assert_eq!(labels(&main, cx).len(), 3, "commands only now");
    cx.simulate_keystrokes("secondary-shift-p");
    assert!(!is_open(&main, cx));
    assert_eq!(
        *source.asked.borrow(),
        [
            FinderMode::Everything,
            FinderMode::Everything,
            FinderMode::Commands
        ]
    );
}

#[gpui::test]
fn running_an_entry_closes_the_finder_and_tells_the_source(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    let root = root_focus(&main, cx);
    cx.update(|window, cx| window.focus(&root, cx));
    cx.simulate_keystrokes("secondary-p down enter");
    assert!(!is_open(&main, cx));
    assert_eq!(*source.ran.borrow(), [EntryId::new("cmd:one")]);
    assert!(
        focused_is(cx, &root),
        "the keyboard is back before the source acts"
    );
}

#[gpui::test]
fn a_disabled_entry_runs_nothing_and_leaves_the_finder_open(cx: &mut TestAppContext) {
    let (main, source, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p up enter");
    assert!(is_open(&main, cx));
    assert!(source.ran.borrow().is_empty());
}

#[gpui::test]
fn the_keys_of_the_window_do_nothing_while_the_finder_is_open(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-p secondary-o");
    cx.run_until_parked();
    assert!(
        !cx.platform().did_prompt_for_paths(),
        "Open Repository must not act behind the finder"
    );
    assert!(is_open(&main, cx));
}

#[gpui::test]
fn the_actions_of_the_window_do_nothing_while_the_finder_is_open(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    // A second tab, so that switching could be seen.
    main.update(cx, |main, cx| {
        main.add_page(std::path::PathBuf::from("projects").join("other"), cx);
    });
    let shown = main.read_with(cx, |main, _| main.active_page());
    cx.simulate_keystrokes("secondary-p");
    cx.update(|window, cx| window.dispatch_action(Box::new(gitmedussa::CloseTab), cx));
    cx.update(|window, cx| window.dispatch_action(Box::new(gitmedussa::NextTab), cx));
    cx.update(|window, cx| window.dispatch_action(Box::new(gitmedussa::SelectTab(1)), cx));
    cx.run_until_parked();
    assert_eq!(main.read_with(cx, |main, _| main.tabs().len()), 2);
    assert_eq!(main.read_with(cx, |main, _| main.active_page()), shown);
    assert!(is_open(&main, cx));
}

#[gpui::test]
fn the_tab_keys_do_nothing_while_the_finder_is_open(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    main.update(cx, |main, cx| {
        main.add_page(std::path::PathBuf::from("projects").join("other"), cx);
    });
    let shown = main.read_with(cx, |main, _| main.active_page());
    // The keys work while the finder is closed: there and back.
    cx.simulate_keystrokes("ctrl-tab");
    assert_ne!(main.read_with(cx, |main, _| main.active_page()), shown);
    cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(main.read_with(cx, |main, _| main.active_page()), shown);
    cx.simulate_keystrokes("secondary-p secondary-w ctrl-tab ctrl-shift-tab secondary-2");
    cx.run_until_parked();
    assert_eq!(main.read_with(cx, |main, _| main.tabs().len()), 2);
    assert_eq!(main.read_with(cx, |main, _| main.active_page()), shown);
    assert!(is_open(&main, cx));
}

#[gpui::test]
fn the_arrows_move_the_finders_list_and_not_the_graph_behind(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, _| main.graph().expect("a graph"));
    let before = graph.read_with(cx, |graph, _| graph.selection());
    cx.simulate_keystrokes("secondary-p down down up");
    let after = graph.read_with(cx, |graph, _| graph.selection());
    assert_eq!(before, after);
}

#[gpui::test]
fn the_graph_gets_the_keyboard_back_when_the_finder_closes(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, cx| {
        main.graph().expect("a graph").focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&graph, cx));
    cx.simulate_keystrokes("secondary-p");
    assert!(!focused_is(cx, &graph));
    cx.simulate_keystrokes("escape");
    assert!(focused_is(cx, &graph));
}

#[gpui::test]
fn a_diff_stays_open_behind_the_finder_and_gets_the_keyboard_back(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    let diff = main.update_in(cx, |main, window, cx| {
        let choices = main.diff_choices();
        let view = cx.new(|cx| DiffView::new(choices, cx));
        main.set_diff(view.clone(), window, cx);
        view
    });
    let handle = diff.read_with(cx, |diff, cx| diff.focus_handle(cx));
    cx.run_until_parked();
    assert!(focused_is(cx, &handle));
    cx.simulate_keystrokes("secondary-p escape");
    assert!(
        main.read_with(cx, |main, _| main.has_diff()),
        "Escape closed the finder, not the diff"
    );
    assert!(focused_is(cx, &handle));
}

#[gpui::test]
fn a_page_change_behind_the_finder_does_not_take_the_keyboard(cx: &mut TestAppContext) {
    // An error on the page makes the window take the keyboard for itself (the graph is not
    // drawn any more); while the finder is open it must keep the keyboard.
    let (main, _, _, cx) = open_loaded(cx);
    cx.simulate_keystrokes("secondary-p");
    main.update(cx, |main, cx| {
        main.show_error(gitmedussa_core::Error::GitNotFound, cx)
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.simulate_input("two");
    assert_eq!(
        labels(&main, cx),
        ["Command two"],
        "the typing went into the finder"
    );
}

#[gpui::test]
fn the_window_keys_work_after_the_finder_closes_over_a_page_that_changed(cx: &mut TestAppContext) {
    // The graph had the keyboard; behind the finder it is replaced by the error page. Closing the
    // finder must not hand the keyboard to the graph that is no longer drawn.
    let (main, _, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, cx| {
        main.graph().expect("a graph").focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&graph, cx));
    cx.simulate_keystrokes("secondary-p");
    main.update(cx, |main, cx| {
        main.show_error(gitmedussa_core::Error::GitNotFound, cx)
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&main, cx));
    cx.simulate_keystrokes("secondary-o");
    cx.run_until_parked();
    assert!(
        cx.platform().did_prompt_for_paths(),
        "Open Repository works again"
    );
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx), "and so does the finder's key");
}

#[gpui::test]
fn the_keyboard_goes_back_to_the_filter_box_of_the_left_panel(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    let filter = main.read_with(cx, |main, cx| {
        let panel = main.left_panel().expect("a left panel");
        let input = panel.read(cx).input();
        input.read(cx).focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&filter, cx));
    cx.simulate_keystrokes("secondary-p");
    assert!(!focused_is(cx, &filter));
    cx.simulate_input("one");
    cx.simulate_keystrokes("escape");
    assert!(focused_is(cx, &filter));
    let text = main.read_with(cx, |main, cx| {
        main.left_panel()
            .unwrap()
            .read(cx)
            .filter_text()
            .to_string()
    });
    assert_eq!(
        text, "",
        "what was typed in the finder did not go into the filter"
    );
}

#[gpui::test]
fn the_open_key_of_the_window_works_without_the_finder(cx: &mut TestAppContext) {
    // The control of the tests that say a key does nothing while the finder is open.
    let (_, _, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-o");
    cx.run_until_parked();
    assert!(cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn a_press_or_the_wheel_over_the_graph_does_nothing_while_it_is_open(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, _| main.graph().expect("a graph"));
    let before = graph.read_with(cx, |graph, _| graph.selection());
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx));
    // Over the middle of the window, behind the dimming: the wheel does not scroll the graph and
    // the press closes the finder without selecting a commit.
    let at = gpui::point(px(500.), px(500.));
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-300.))),
        ..Default::default()
    });
    assert_eq!(graph.read_with(cx, |graph, _| graph.scroll_top()), 0.);
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(graph.read_with(cx, |graph, _| graph.selection()), before);
    assert!(!is_open(&main, cx));
}

#[gpui::test]
fn a_small_window_keeps_the_panel_inside_it(cx: &mut TestAppContext) {
    let (_, _, _, cx) = open(cx);
    cx.simulate_resize(size(px(420.), px(300.)));
    cx.simulate_keystrokes("secondary-p");
    let panel = cx.debug_bounds("finder-panel").expect("the panel is drawn");
    assert!(
        panel.left() >= px(0.) && panel.right() <= px(420.),
        "{panel:?}"
    );
    assert!(panel.bottom() <= px(300.), "{panel:?}");
    cx.simulate_resize(size(px(1280.), px(800.)));
    let panel = cx.debug_bounds("finder-panel").expect("the panel is drawn");
    assert_eq!(panel.size.width, px(640.));
}

#[gpui::test]
fn the_built_in_source_offers_open_repository_and_a_refresh_that_needs_a_repository(
    cx: &mut TestAppContext,
) {
    let (main, _, _, cx) = open(cx);
    main.update(cx, |main, _| main.use_built_in_finder_source());
    cx.simulate_keystrokes("secondary-p");
    assert_eq!(labels(&main, cx), ["Open repository\u{2026}", "Refresh"]);
    let finder = main.read_with(cx, |main, _| main.finder_view().unwrap());
    // With no repository Refresh is greyed out: Enter on it runs nothing.
    cx.simulate_keystrokes("down enter");
    assert!(finder.read_with(cx, |f, _| f.selected_label()).as_deref() == Some("Refresh"));
    assert!(is_open(&main, cx));
}

#[gpui::test]
fn running_open_repository_from_the_built_in_source_asks_for_a_folder(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    main.update(cx, |main, _| main.use_built_in_finder_source());
    cx.simulate_keystrokes("secondary-p enter");
    cx.run_until_parked();
    assert!(!is_open(&main, cx));
    assert!(cx.platform().did_prompt_for_paths());
}

/// Nothing has the keyboard: dispatch starts at the root of the tree.
fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_finder_key_opens_the_finder_when_nothing_has_the_keyboard(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    blur(cx);
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx), "Cmd/Ctrl+P works with nothing focused");
}

#[gpui::test]
fn the_commands_key_opens_the_finder_when_nothing_has_the_keyboard(cx: &mut TestAppContext) {
    let (main, _, _, cx) = open(cx);
    blur(cx);
    cx.simulate_keystrokes("secondary-shift-p");
    assert!(is_open(&main, cx));
}

#[gpui::test]
fn the_open_key_of_the_window_works_when_nothing_has_the_keyboard(cx: &mut TestAppContext) {
    let (_, _, _, cx) = open(cx);
    blur(cx);
    cx.simulate_keystrokes("secondary-o");
    cx.run_until_parked();
    assert!(cx.platform().did_prompt_for_paths());
}

#[gpui::test]
fn the_search_key_does_nothing_behind_the_finder_and_the_box_gets_the_keyboard_back(
    cx: &mut TestAppContext,
) {
    let (main, _, _, cx) = open_loaded(cx);
    let search = main.read_with(cx, |main, cx| main.search_input().read(cx).focus_handle(cx));
    // The control: with the finder closed the key puts the caret in the box.
    cx.simulate_keystrokes("secondary-f");
    assert!(focused_is(cx, &search));
    cx.simulate_keystrokes("secondary-p");
    assert!(is_open(&main, cx));
    assert!(!focused_is(cx, &search));
    cx.simulate_keystrokes("secondary-f");
    assert!(is_open(&main, cx));
    assert!(!focused_is(cx, &search), "the key acted behind the finder");
    let finder = main.read_with(cx, |main, _| main.finder_view().unwrap());
    let query = finder.read_with(cx, gpui::Focusable::focus_handle);
    assert!(focused_is(cx, &query));
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&main, cx));
    assert!(
        focused_is(cx, &search),
        "the search box has the keyboard back"
    );
}
