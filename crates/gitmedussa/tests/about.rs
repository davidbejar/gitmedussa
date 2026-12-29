//! The About dialog inside the main window: the ways to reach it (the Mac's application menu and
//! the finder's command), what the card shows, how it closes, where the keyboard goes, what the
//! link asks for, and that nothing of it exists until it is opened.
//!
//! The link is checked through GPUI's test platform, which records the URL `cx.open_url` was
//! given and opens nothing.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, About, MainView, Session, StartLoad, StartState, REPOSITORY_URL,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{point, px, Entity, Focusable, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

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

/// A window at the welcome screen, with every key of the product bound and the real finder
/// source (its command list is what the tests use).
fn open(cx: &mut TestAppContext) -> (Entity<MainView>, Starts, &mut VisualTestContext) {
    let starts = Starts::default();
    let loader = starts.loader();
    let window = open_now(cx, |cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
        gitmedussa::bind_text_input_keys(cx);
        gitmedussa::bind_main_keys(cx);
        gitmedussa::install_app_menus(cx);
        open_main_window_with_loader(StartState::Welcome, None, loader, cx)
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (main, starts, cx)
}

/// The window with a loaded repository.
fn open_loaded(cx: &mut TestAppContext) -> (Entity<MainView>, Starts, &mut VisualTestContext) {
    let (main, starts, cx) = open(cx);
    main.update(cx, |main, cx| {
        main.open_repository(PathBuf::from("projects/one"), cx)
    });
    cx.run_until_parked();
    starts.feed(history());
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    (main, starts, cx)
}

fn about_is_open(main: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    main.read_with(cx, |main, _| main.about_card().is_some())
}

fn finder_is_open(main: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    main.read_with(cx, |main, _| main.finder_view().is_some())
}

/// What the Mac's menu item does: the action, dispatched from the window. The dialog is open
/// after it (the card is drawn), whatever else a test checks.
fn choose_about_in_the_menu(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.dispatch_action(Box::new(About), cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("about-card").is_some(),
        "the dialog is open after the action"
    );
}

// ---- the menu --------------------------------------------------------------------------------

#[gpui::test]
fn the_application_menu_holds_about_a_separator_and_quit_in_that_order(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::install_app_menus(cx);
    });
    let menus = cx
        .update(|cx| cx.get_menus())
        .expect("the platform keeps the menus");
    let first = &menus[0];
    assert_eq!(first.name.as_ref(), "gitMedussa");
    let shape: Vec<String> = first
        .items
        .iter()
        .map(|item| match item {
            gpui::MenuItem::Action { name, action, .. } => {
                if name == "About gitMedussa" {
                    assert!(action.partial_eq(&About), "the item runs the About action");
                }
                name.to_string()
            }
            gpui::MenuItem::Separator => "-".to_string(),
            _ => "other".to_string(),
        })
        .collect();
    assert_eq!(shape, ["About gitMedussa", "-", "Quit gitMedussa"]);
}

#[gpui::test]
fn the_menu_action_opens_the_dialog_on_the_welcome_screen(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    assert!(!about_is_open(&main, cx));
    choose_about_in_the_menu(cx);
    assert!(about_is_open(&main, cx));
    assert!(cx.debug_bounds("about-card").is_some());
}

#[gpui::test]
fn the_menu_action_opens_the_dialog_with_a_repository_open(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    assert!(main.read_with(cx, |main, _| main.graph().is_some()));
    choose_about_in_the_menu(cx);
    assert!(about_is_open(&main, cx));
    assert!(cx.debug_bounds("about-card").is_some());
}

// ---- the finder command ----------------------------------------------------------------------

fn run_the_finder_command(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("secondary-shift-p");
    cx.simulate_input("About gitMedussa");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

#[gpui::test]
fn the_finder_command_opens_the_dialog_on_the_welcome_screen_and_the_finder_closes(
    cx: &mut TestAppContext,
) {
    let (main, _, cx) = open(cx);
    run_the_finder_command(cx);
    assert!(!finder_is_open(&main, cx));
    assert!(about_is_open(&main, cx));
}

#[gpui::test]
fn the_finder_command_opens_the_dialog_with_a_repository_open(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    run_the_finder_command(cx);
    assert!(!finder_is_open(&main, cx));
    assert!(about_is_open(&main, cx));
}

#[gpui::test]
fn the_menu_action_while_the_finder_is_open_replaces_the_finder(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    cx.simulate_keystrokes("secondary-p");
    assert!(finder_is_open(&main, cx));
    choose_about_in_the_menu(cx);
    assert!(!finder_is_open(&main, cx));
    assert!(about_is_open(&main, cx));
}

// ---- the card ----------------------------------------------------------------------------------

#[gpui::test]
fn the_card_shows_the_name_the_version_line_and_the_link(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let card = main
        .read_with(cx, |main, _| main.about_card())
        .expect("the dialog is open");
    assert_eq!(card.name.as_ref(), "gitMedussa");
    assert_eq!(card.version.as_ref(), gitmedussa::version::version_text());
    assert_eq!(card.link.as_ref(), "github.com/davidbejar/gitmedussa");
    // The text is laid out: a part with no text has no width. The widths follow the state the
    // card is drawn from.
    for (part, wider_than) in [
        ("about-name", 100.),
        ("about-version", 60.),
        ("about-link", 120.),
    ] {
        let width = cx.debug_bounds(part).unwrap().size.width;
        assert!(width > px(wider_than), "{part} is {width:?} wide");
    }
    for part in ["about-logo", "about-name", "about-version", "about-link"] {
        assert!(cx.debug_bounds(part).is_some(), "{part} is drawn");
    }
}

#[gpui::test]
fn the_card_is_small_and_in_the_middle_of_the_window(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let card = cx.debug_bounds("about-card").expect("the card is drawn");
    let window = cx.update(|window, _| window.viewport_size());
    assert!(card.size.width <= px(400.) && card.size.width >= px(240.));
    assert!(card.size.height < window.height / 2.);
    assert!((card.center().x - window.width / 2.).abs() < px(1.));
    assert!((card.center().y - window.height / 2.).abs() < px(1.));
}

#[gpui::test]
fn the_logo_is_drawn_inside_the_card(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let card = cx.debug_bounds("about-card").unwrap();
    let logo = cx.debug_bounds("about-logo").unwrap();
    assert!(card.contains(&logo.origin) && card.contains(&logo.bottom_right()));
    assert!(logo.size.width >= px(48.));
    assert_eq!(logo.size.width, logo.size.height);
}

// ---- closing ---------------------------------------------------------------------------------

#[gpui::test]
fn escape_closes_it(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    cx.simulate_keystrokes("escape");
    assert!(!about_is_open(&main, cx));
    assert!(cx.debug_bounds("about-card").is_none());
}

#[gpui::test]
fn a_click_outside_the_card_closes_it(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert!(!about_is_open(&main, cx));
}

#[gpui::test]
fn a_click_inside_the_card_does_not_close_it(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let card = cx.debug_bounds("about-card").unwrap();
    cx.simulate_click(
        point(card.left() + px(4.), card.top() + px(4.)),
        Modifiers::none(),
    );
    assert!(about_is_open(&main, cx));
    let version = cx.debug_bounds("about-version").unwrap();
    cx.simulate_click(version.center(), Modifiers::none());
    assert!(about_is_open(&main, cx));
    cx.simulate_keystrokes("escape");
    assert!(!about_is_open(&main, cx), "and Escape still closes it");
}

#[gpui::test]
fn the_keyboard_goes_into_the_card_and_back_to_the_graph_when_it_closes(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, cx| {
        main.graph().expect("a graph").focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&graph, cx));
    choose_about_in_the_menu(cx);
    assert!(!cx.update(|window, _| graph.is_focused(window)));
    let card = main
        .read_with(cx, |main, _| main.about_focus())
        .expect("the card holds the keyboard");
    assert!(cx.update(|window, cx| card.contains_focused(window, cx)));
    cx.simulate_keystrokes("escape");
    assert!(cx.update(|window, _| graph.is_focused(window)));
}

#[gpui::test]
fn the_keyboard_goes_back_to_the_window_on_the_welcome_screen(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    let root = main.read_with(cx, |main, cx| main.focus_handle(cx));
    cx.update(|window, cx| window.focus(&root, cx));
    choose_about_in_the_menu(cx);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert!(cx.update(|window, _| root.is_focused(window)));
}

#[gpui::test]
fn the_keyboard_comes_back_after_the_finder_command_too(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, cx| {
        main.graph().expect("a graph").focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&graph, cx));
    run_the_finder_command(cx);
    assert!(about_is_open(&main, cx));
    cx.simulate_keystrokes("escape");
    assert!(cx.update(|window, _| graph.is_focused(window)));
}

#[gpui::test]
fn the_keyboard_goes_back_to_the_search_box(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    cx.simulate_keystrokes("secondary-f");
    let search = main.read_with(cx, |main, cx| main.search_input().focus_handle(cx));
    assert!(cx.update(|window, _| search.is_focused(window)), "control");
    choose_about_in_the_menu(cx);
    assert!(!cx.update(|window, _| search.is_focused(window)));
    cx.simulate_keystrokes("escape");
    assert!(!about_is_open(&main, cx));
    assert!(cx.update(|window, _| search.is_focused(window)));
}

#[gpui::test]
fn the_keyboard_goes_back_to_what_had_it_before_the_finder_opened(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, cx| {
        main.graph().expect("a graph").focus_handle(cx)
    });
    cx.update(|window, cx| window.focus(&graph, cx));
    cx.simulate_keystrokes("secondary-p");
    assert!(finder_is_open(&main, cx));
    choose_about_in_the_menu(cx);
    assert!(!finder_is_open(&main, cx));
    cx.simulate_keystrokes("escape");
    assert!(!about_is_open(&main, cx));
    assert!(cx.update(|window, _| graph.is_focused(window)));
}

// ---- the link ----------------------------------------------------------------------------------

#[gpui::test]
fn a_click_on_the_link_asks_to_open_the_repository_and_nothing_else(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    assert_eq!(
        cx.platform().opened_url(),
        None,
        "opening the dialog opens nothing"
    );
    let link = cx.debug_bounds("about-link").expect("the link is drawn");
    cx.simulate_click(link.center(), Modifiers::none());
    assert_eq!(
        cx.platform().opened_url().as_deref(),
        Some("https://github.com/davidbejar/gitmedussa")
    );
    assert_eq!(REPOSITORY_URL, "https://github.com/davidbejar/gitmedussa");
    assert!(about_is_open(&main, cx), "the dialog stays open");
}

#[gpui::test]
fn a_click_elsewhere_on_the_card_opens_no_url(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let name = cx.debug_bounds("about-name").unwrap();
    cx.simulate_click(name.center(), Modifiers::none());
    assert_eq!(cx.platform().opened_url(), None);
}

// ---- while it is open --------------------------------------------------------------------------

#[gpui::test]
fn the_keys_of_the_window_do_nothing_while_it_is_open(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    main.update(cx, |main, cx| {
        main.add_page(PathBuf::from("projects").join("other"), cx);
    });
    let shown = main.read_with(cx, |main, _| main.active_page());
    choose_about_in_the_menu(cx);
    cx.simulate_keystrokes("secondary-p secondary-shift-p secondary-o secondary-w secondary-f");
    cx.simulate_keystrokes("ctrl-tab ctrl-shift-tab secondary-1 secondary-r");
    cx.run_until_parked();
    assert!(about_is_open(&main, cx));
    assert!(!finder_is_open(&main, cx), "the finder keys are quiet");
    assert!(
        !cx.platform().did_prompt_for_paths(),
        "Open Repository is quiet"
    );
    assert_eq!(main.read_with(cx, |main, _| main.tabs().len()), 2);
    assert_eq!(main.read_with(cx, |main, _| main.active_page()), shown);
    let search_has_the_keyboard =
        main.read_with(cx, |main, cx| main.search_input().focus_handle(cx));
    assert!(!cx.update(|window, _| search_has_the_keyboard.is_focused(window)));
}

#[gpui::test]
fn the_keys_work_again_once_it_is_closed(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("secondary-o");
    cx.run_until_parked();
    assert!(cx.platform().did_prompt_for_paths());
    cx.simulate_keystrokes("secondary-p");
    assert!(finder_is_open(&main, cx));
}

#[gpui::test]
fn opening_it_twice_does_not_stack_two(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    choose_about_in_the_menu(cx);
    let first = main
        .read_with(cx, |main, _| main.about_focus())
        .expect("open");
    choose_about_in_the_menu(cx);
    let second = main
        .read_with(cx, |main, _| main.about_focus())
        .expect("still open");
    assert_eq!(first, second, "the second request changed nothing");
    cx.simulate_keystrokes("escape");
    assert!(!about_is_open(&main, cx), "one Escape closes the only one");
    assert!(cx.debug_bounds("about-card").is_none());
}

#[gpui::test]
fn the_wheel_and_a_press_behind_the_card_reach_nothing(cx: &mut TestAppContext) {
    let (main, _, cx) = open_loaded(cx);
    let graph = main.read_with(cx, |main, _| main.graph().expect("a graph"));
    let before = graph.read_with(cx, |graph, _| graph.selection());
    choose_about_in_the_menu(cx);
    let at = point(px(500.), px(650.));
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-300.))),
        ..Default::default()
    });
    assert_eq!(graph.read_with(cx, |graph, _| graph.scroll_top()), 0.);
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(graph.read_with(cx, |graph, _| graph.selection()), before);
}

// ---- nothing before it is opened ---------------------------------------------------------------

#[gpui::test]
fn nothing_of_the_dialog_exists_until_it_is_opened_and_none_of_it_stays_after(
    cx: &mut TestAppContext,
) {
    let (main, _, cx) = open(cx);
    assert!(main.read_with(cx, |main, _| main.about_card().is_none()));
    assert!(main.read_with(cx, |main, _| main.about_focus().is_none()));
    assert!(cx.debug_bounds("about-card").is_none());
    assert!(cx.debug_bounds("about-logo").is_none());
    choose_about_in_the_menu(cx);
    assert!(main.read_with(cx, |main, _| main.about_focus().is_some()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(main.read_with(cx, |main, _| main.about_card().is_none()));
    assert!(main.read_with(cx, |main, _| main.about_focus().is_none()));
    assert!(cx.debug_bounds("about-logo").is_none());
}

#[gpui::test]
fn the_finder_lists_the_about_command_on_every_screen(cx: &mut TestAppContext) {
    let (main, _, cx) = open(cx);
    cx.simulate_keystrokes("secondary-shift-p");
    let finder = main.read_with(cx, |main, _| main.finder_view().expect("open"));
    let labels = finder.read_with(cx, |finder, _| finder.row_labels());
    assert!(labels.iter().any(|label| label == "About gitMedussa"));
}
