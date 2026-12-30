//! What the tabs show and what a tab in the background costs: the tab bar, the keys, what a
//! page in the background does not redraw, and what is shared by all the tabs of a window.

mod common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{
    CloseTab, FileLayout, NextTab, PanelChoices, PreviousTab, SelectTab, TabEvent, UncommittedPanel,
};
use gpui::AppContext as _;
use gpui::{Modifiers, MouseButton, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;
use tabs_common::*;

fn click(rig: &mut Rig<'_>, selector: &'static str) {
    let at = rig
        .cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
        .center();
    rig.cx.simulate_click(at, Modifiers::none());
    rig.cx.run_until_parked();
}

/// A window with the repositories `one`, `two` and `three` open, `three` shown.
fn three(cx: &mut TestAppContext) -> Rig<'_> {
    let mut rig = open(cx);
    for name in ["one", "two", "three"] {
        rig.open_and_load(&folder(name), 30);
    }
    rig
}

/// How many times the window's view told the window to redraw, from now on.
fn redraws(rig: &mut Rig<'_>) -> Rc<Cell<usize>> {
    let seen = Rc::new(Cell::new(0));
    let count = Rc::clone(&seen);
    let subscription = rig
        .cx
        .update(|_, cx| cx.observe(&rig.main, move |_, _| count.set(count.get() + 1)));
    std::mem::forget(subscription);
    seen
}

// ---- the tab bar --------------------------------------------------------------------------------

#[gpui::test]
fn the_tab_bar_draws_a_tab_for_each_repository_and_the_plus_after_the_last(
    cx: &mut TestAppContext,
) {
    let rig = three(cx);
    for selector in [
        "tab-0",
        "tab-1",
        "tab-2",
        "tab-close-0",
        "tab-close-2",
        "tab-new",
    ] {
        assert!(rig.cx.debug_bounds(selector).is_some(), "{selector}");
    }
    let last = rig.cx.debug_bounds("tab-2").unwrap();
    let plus = rig.cx.debug_bounds("tab-new").unwrap();
    assert!(
        plus.left() >= last.right(),
        "the plus comes after the last tab"
    );
    let (first, second) = (
        rig.cx.debug_bounds("tab-0").unwrap(),
        rig.cx.debug_bounds("tab-1").unwrap(),
    );
    assert!(second.left() >= first.right(), "in the order of the list");
}

#[gpui::test]
fn a_click_on_a_tab_shows_it_and_a_click_on_its_cross_closes_it(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    click(&mut rig, "tab-0");
    assert_eq!(rig.active(), ids[0]);
    click(&mut rig, "tab-close-1");
    assert_eq!(rig.ids(), [ids[0], ids[2]], "the middle tab went");
    assert_eq!(
        rig.active(),
        ids[0],
        "a tab in the background closed: the shown one stays"
    );
}

#[gpui::test]
fn a_middle_click_closes_the_tab_under_it(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    let at = rig.cx.debug_bounds("tab-1").unwrap().center();
    rig.cx
        .simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
    rig.cx
        .simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
    rig.cx.run_until_parked();
    assert_eq!(rig.ids(), [ids[0], ids[2]]);
}

#[gpui::test]
fn many_tabs_shrink_to_the_minimum_and_the_shown_one_is_in_view(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    for n in 0..30 {
        rig.open_and_load(&folder(&format!("repository-with-a-long-name-{n}")), 5);
    }
    let bar = rig.cx.debug_bounds("tab-bar").unwrap();
    let shown = rig
        .cx
        .debug_bounds("tab-29")
        .expect("the shown tab is drawn");
    assert!(shown.size.width >= gpui::px(gitmedussa::TAB_MIN_W - 1.));
    assert!(
        shown.right() <= bar.right() && shown.left() >= bar.left(),
        "the strip scrolled the shown tab into view: {shown:?} in {bar:?}"
    );
    let first = rig.ids()[0];
    rig.select(first);
    let shown = rig
        .cx
        .debug_bounds("tab-0")
        .expect("the first tab is drawn");
    assert!(shown.left() >= bar.left() && shown.right() <= bar.right());
    let plus = rig.cx.debug_bounds("tab-new").expect("the plus is drawn");
    assert!(
        plus.left() >= bar.left() && plus.right() <= bar.right(),
        "the plus stays inside the bar, after the strip: {plus:?} in {bar:?}"
    );
}

#[gpui::test]
fn the_welcome_screen_has_one_tab_that_cannot_be_closed(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    assert!(rig.cx.debug_bounds("tab-0").is_some());
    assert!(rig.cx.debug_bounds("tab-1").is_none());
    click(&mut rig, "tab-close-0");
    assert!(rig.main.read_with(rig.cx, |m, _| m.tabs().is_empty()));
}

// ---- the keys -----------------------------------------------------------------------------------

const NUMBER_KEYS: [&str; 3] = if cfg!(target_os = "macos") {
    ["cmd-1", "cmd-2", "cmd-3"]
} else {
    ["ctrl-1", "ctrl-2", "ctrl-3"]
};

#[gpui::test]
fn the_number_keys_select_the_tab_of_that_number(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes(NUMBER_KEYS[0]);
    assert_eq!(rig.active(), ids[0]);
    rig.cx.simulate_keystrokes(NUMBER_KEYS[1]);
    assert_eq!(rig.active(), ids[1]);
    rig.cx.simulate_keystrokes(NUMBER_KEYS[2]);
    assert_eq!(rig.active(), ids[2]);
    // A number with no tab does nothing.
    rig.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-9"
    } else {
        "ctrl-9"
    });
    assert_eq!(rig.active(), ids[2]);
}

#[gpui::test]
fn control_tab_goes_to_the_next_tab_and_around_and_shift_goes_back(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(rig.active(), ids[0], "after the last comes the first");
    rig.cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(rig.active(), ids[1]);
    rig.cx.simulate_keystrokes("ctrl-shift-tab");
    assert_eq!(rig.active(), ids[0]);
    rig.cx.simulate_keystrokes("ctrl-shift-tab");
    assert_eq!(rig.active(), ids[2], "before the first comes the last");
}

#[gpui::test]
fn the_close_key_closes_the_tab_shown(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
    assert_eq!(rig.ids(), [ids[0], ids[1]]);
    rig.cx.dispatch_action(CloseTab);
    rig.cx.run_until_parked();
    assert_eq!(rig.ids(), [ids[0]]);
}

#[gpui::test]
fn the_actions_of_the_tabs_work_when_dispatched(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.dispatch_action(SelectTab(0));
    assert_eq!(rig.active(), ids[0]);
    rig.cx.dispatch_action(NextTab);
    assert_eq!(rig.active(), ids[1]);
    rig.cx.dispatch_action(PreviousTab);
    assert_eq!(rig.active(), ids[0]);
}

// ---- a page in the background redraws nothing ------------------------------------------------

#[gpui::test]
fn what_a_page_in_the_background_loads_does_not_redraw_the_window(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_folder(&folder("one"));
    rig.open_and_load(&folder("two"), 20);
    let redraws = redraws(&mut rig);
    let history = history(&folder("one"), 200);
    rig.feed(&folder("one"), history);
    assert_eq!(redraws.get(), 0, "the page shown was not touched");
    let one = rig.ids()[0];
    rig.select(one);
    assert!(redraws.get() > 0);
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 200);
}

/// A view that counts the frames it is drawn in. Put in the centre of the page shown, it is
/// rendered by every draw of the window: a real count of draws, not of notifications.
struct DrawProbe(Rc<Cell<usize>>);

impl gpui::Render for DrawProbe {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        self.0.set(self.0.get() + 1);
        gpui::Styled::size_full(gpui::div())
    }
}

/// Puts a [`DrawProbe`] in the centre of the page shown and returns its count, zero after the
/// draws the probe itself caused.
fn draw_probe(rig: &mut Rig<'_>) -> Rc<Cell<usize>> {
    let draws = Rc::new(Cell::new(0));
    let probe = rig
        .cx
        .update(|_, cx| cx.new(|_| DrawProbe(Rc::clone(&draws))));
    rig.main.update(rig.cx, |m, cx| m.set_centre(probe, cx));
    rig.cx.run_until_parked();
    assert!(draws.get() > 0, "the probe is drawn");
    draws.set(0);
    draws
}

/// The window is not drawn for anything a page in the background does: many load batches, the
/// end of its load, and its watcher's signals (a change, and a lost watch). Counted as real
/// draws of the window, not as notifications of its view.
#[gpui::test]
fn a_page_in_the_background_draws_no_frame_for_its_batches_or_its_watcher(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_folder(&folder("one"));
    rig.open_and_load(&folder("two"), 20);
    let draws = draw_probe(&mut rig);
    let tx = rig
        .loads
        .borrow()
        .iter()
        .find(|(f, _)| *f == folder("one"))
        .map(|(_, tx)| tx.clone())
        .unwrap();
    let mut events = history(&folder("one"), 0);
    events.truncate(1); // Opened
    let mut builder = gitmedussa_core::CommitBatchBuilder::new();
    for n in 0..20 {
        events.push(gitmedussa_core::LoadEvent::Commits(common::chain_batch(
            &mut builder,
            n * 10,
            10,
            200,
        )));
    }
    events.push(gitmedussa_core::LoadEvent::RefsKnown(vec![common::branch(
        "main", 0, true,
    )]));
    events.push(gitmedussa_core::LoadEvent::Finished {
        total: 200,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
        rig.cx.run_until_parked();
    }
    assert_eq!(
        draws.get(),
        0,
        "no frame for the loading tab in the background"
    );
    // Its watcher hears a change, then loses its watch.
    let signal = |rig: &mut Rig<'_>, signal: gitmedussa_core::WatchSignal| {
        {
            let sinks = rig.counts.sinks.lock().unwrap();
            assert_eq!(sinks.len(), 2, "both repositories are watched");
            sinks[1].1(signal);
        }
        rig.cx.run_until_parked();
    };
    signal(
        &mut rig,
        gitmedussa_core::WatchSignal::Changed(gitmedussa_core::Changes::WORK_FILES),
    );
    signal(
        &mut rig,
        gitmedussa_core::WatchSignal::Lost(gitmedussa_core::CannotWatch::Internal),
    );
    assert_eq!(
        draws.get(),
        0,
        "no frame for the watcher of the tab in the background"
    );
    let one = rig.ids()[0];
    rig.select(one);
    assert_eq!(rig.graph().read_with(rig.cx, |g, _| g.commit_count()), 200);
}

#[gpui::test]
fn the_page_shown_still_redraws_for_what_it_loads(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_folder(&folder("one"));
    let redraws = redraws(&mut rig);
    rig.feed(&folder("one"), history(&folder("one"), 50));
    assert!(redraws.get() > 0);
}

#[gpui::test]
fn an_error_of_a_page_in_the_background_waits_for_its_tab(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_folder(&folder("one"));
    let two = rig.open_and_load(&folder("two"), 20);
    let redraws = redraws(&mut rig);
    rig.feed(&folder("one"), vec![failed()]);
    assert_eq!(redraws.get(), 0);
    assert_eq!(rig.active(), two);
    assert!(
        rig.main.read_with(rig.cx, |m, _| m.error().is_none()),
        "not the shown page's"
    );
    let one = rig.ids()[0];
    rig.select(one);
    assert!(rig.main.read_with(rig.cx, |m, _| m.error().is_some()));
    assert!(rig.cx.debug_bounds("error-message").is_some());
}

#[gpui::test]
fn a_selection_in_a_page_in_the_background_leaves_the_right_panel_of_the_page_shown(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx);
    rig.open_and_load(&folder("one"), 30);
    let graph_one = rig.graph();
    rig.open_and_load(&folder("two"), 30);
    assert!(!rig.main.read_with(rig.cx, |m, _| m.right_panel_open()));
    rig.cx.update(|window, cx| {
        graph_one.update(cx, |g, cx| g.select_commit_id(&common::oid(3), window, cx));
    });
    rig.cx.run_until_parked();
    assert!(
        !rig.main.read_with(rig.cx, |m, _| m.right_panel_open()),
        "nothing is selected in the page shown"
    );
    let one = rig.ids()[0];
    rig.select(one);
    assert!(
        rig.main.read_with(rig.cx, |m, _| m.right_panel_open()),
        "the panel follows the selection of the page that comes back"
    );
    let two = rig.ids()[1];
    rig.select(two);
    assert!(!rig.main.read_with(rig.cx, |m, _| m.right_panel_open()));
}

#[gpui::test]
fn a_repository_that_moved_while_its_tab_was_in_the_background_opens_again_when_shown(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 30);
    // The watcher of the tab shown is lost: everything is read again, and the tab goes to the
    // background while that runs.
    {
        let sinks = rig.counts.sinks.lock().unwrap();
        sinks[0].1(gitmedussa_core::WatchSignal::Lost(
            gitmedussa_core::CannotWatch::Internal,
        ));
    }
    rig.cx.run_until_parked();
    assert_eq!(rig.load_count(), 2, "the refresh loads the history again");
    let two = rig.open_and_load(&folder("two"), 20);
    let events = rig.events();
    // The refresh finds the repository's folders somewhere else.
    rig.feed(&folder("one"), history(&folder("one-moved"), 30));
    assert_eq!(rig.ids(), [one, two], "nothing happens to the tabs");
    assert_eq!(rig.active(), two);
    assert_eq!(rig.load_count(), 3);
    assert!(events.borrow().is_empty());
    rig.select(one);
    let ids = rig.ids();
    assert_ne!(ids[0], one, "the page is made again, in its place");
    assert_eq!(rig.active(), ids[0]);
    assert_eq!(rig.load_count(), 4, "and loads again");
    assert_eq!(
        *events.borrow(),
        [
            TabEvent::Reloaded {
                old: one,
                new: ids[0],
                index: 0
            },
            TabEvent::Selected {
                id: ids[0],
                index: 0
            },
        ]
    );
}

// ---- what all the tabs share ------------------------------------------------------------------

fn uncommitted(rig: &mut Rig<'_>) -> gpui::Entity<UncommittedPanel> {
    rig.main.read_with(rig.cx, |m, _| m.uncommitted().unwrap())
}

#[gpui::test]
fn the_path_or_tree_choice_follows_the_window_from_tab_to_tab(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let (ids, panel) = (rig.ids(), uncommitted(&mut rig));
    panel.update(rig.cx, |p, cx| p.set_layout(FileLayout::Tree, cx));
    rig.select(ids[0]);
    let panel = uncommitted(&mut rig);
    assert_eq!(panel.read_with(rig.cx, |p, _| p.layout()), FileLayout::Tree);
    let choices: PanelChoices = rig.main.read_with(rig.cx, |m, cx| m.panel_choices(cx));
    assert_eq!(choices.uncommitted, FileLayout::Tree);
    // And back: a change made in this tab goes to the tab left.
    panel.update(rig.cx, |p, cx| p.set_layout(FileLayout::Path, cx));
    rig.select(ids[1]);
    let panel = uncommitted(&mut rig);
    assert_eq!(panel.read_with(rig.cx, |p, _| p.layout()), FileLayout::Path);
}

#[gpui::test]
fn a_tab_opened_later_starts_with_the_choice_of_the_window(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_and_load(&folder("one"), 30);
    let panel = uncommitted(&mut rig);
    panel.update(rig.cx, |p, cx| p.set_layout(FileLayout::Tree, cx));
    rig.open_and_load(&folder("two"), 30);
    let panel = uncommitted(&mut rig);
    assert_eq!(panel.read_with(rig.cx, |p, _| p.layout()), FileLayout::Tree);
}

// ---- what was folded, for every repository --------------------------------------------------------

fn click_panel_row(rig: &mut Rig<'_>, label: &str) {
    let panel = rig.main.read_with(rig.cx, |m, _| m.left_panel().unwrap());
    let ix = panel.read_with(rig.cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    });
    let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
    click(rig, selector);
}

#[gpui::test]
fn the_folds_of_every_tab_open_and_closed_can_be_read_for_the_settings(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_and_load(&folder("one"), 30);
    click_panel_row(&mut rig, "LOCAL");
    rig.open_and_load(&folder("two"), 30);
    click_panel_row(&mut rig, "TAGS");
    rig.open_and_load(&folder("three"), 30);
    let two = rig.ids()[1];
    rig.close(two);
    let folds = rig.main.read_with(rig.cx, |m, cx| m.remembered_folds(cx));
    let mut folders: Vec<_> = folds.iter().map(|(folder, _)| folder.clone()).collect();
    folders.sort();
    assert_eq!(
        folders,
        [folder("one"), folder("two")],
        "the live tab and the closed one; `three` has nothing folded"
    );
    let local = gitmedussa_core::panel::FoldKey::Section(gitmedussa_core::panel::Section::Local);
    let of = |name: &str| {
        folds
            .iter()
            .find(|(folder_of, _)| *folder_of == folder(name))
            .map(|(_, folds)| folds.clone())
            .unwrap()
    };
    assert!(
        !of("one").is_open(&local),
        "a fold of a tab in the background"
    );
    assert!(of("two").is_open(&local));
}

// ---- the events package 10 stores, in their exact order -----------------------------------------

/// A tab that turns out to be the repository of an older tab, while it is shown: the newer is
/// closed, then the older is selected. No other event, and no id that is gone afterwards.
#[gpui::test]
fn a_duplicate_closed_while_shown_is_closed_then_the_older_is_selected(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    rig.open_and_load(&folder("two"), 10);
    let sub = folder("elsewhere").join("sub");
    rig.open_folder(&sub);
    let newer = rig.active();
    let seen = rig.events();
    rig.feed(&sub, history(&folder("one"), 10));
    assert_eq!(
        *seen.borrow(),
        [
            TabEvent::Closed {
                tab: gitmedussa::ClosedTab {
                    id: newer,
                    path: sub.clone(),
                    identity: folder("one"),
                },
                index: 2,
            },
            TabEvent::Selected { id: one, index: 0 },
        ]
    );
}

/// Retry on the tab shown makes its page again in place: `Reloaded`, and no `Selected` after it
/// (the tab shown did not change, only its id).
#[gpui::test]
fn retry_on_the_tab_shown_is_one_reloaded_event(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    rig.open_and_load(&folder("one"), 10);
    rig.open_folder(&folder("two"));
    let two = rig.active();
    rig.feed(&folder("two"), vec![failed()]);
    let seen = rig.events();
    click(&mut rig, "retry-load");
    let new = rig.active();
    assert_ne!(new, two);
    assert_eq!(
        *seen.borrow(),
        [TabEvent::Reloaded {
            old: two,
            new,
            index: 1
        }]
    );
    assert_eq!(rig.load_count(), 3, "it loads again");
}

/// Closing every tab (the welcome screen) closes them from the last to the first.
#[gpui::test]
fn showing_the_welcome_screen_closes_the_tabs_from_the_last(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    let seen = rig.events();
    rig.main.update(rig.cx, |m, cx| m.show_welcome(cx));
    rig.cx.run_until_parked();
    let closed: Vec<(gitmedussa::PageId, usize)> = seen
        .borrow()
        .iter()
        .map(|event| match event {
            TabEvent::Closed { tab, index } => (tab.id, *index),
            other => panic!("only closes: {other:?}"),
        })
        .collect();
    assert_eq!(closed, [(ids[2], 2), (ids[1], 1), (ids[0], 0)]);
}

/// The tab shown is closed and its neighbour was only added (a restored tab): the neighbour is
/// shown and starts loading at the next frame.
#[gpui::test]
fn a_neighbour_that_was_never_started_starts_when_it_takes_the_place(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    let two = rig
        .main
        .update(rig.cx, |m, cx| m.add_page(folder("two"), cx));
    rig.cx.run_until_parked();
    assert_eq!(rig.load_count(), 1);
    rig.close(one);
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    assert_eq!(rig.active(), two);
    assert_eq!(rig.load_count(), 2, "the neighbour loads");
}

// ---- switching: the keyboard and the search box follow the tab ----------------------------------

const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};

fn graph_focused(rig: &mut Rig<'_>) -> bool {
    let graph = rig.graph();
    let handle = graph.read_with(rig.cx, gpui::Focusable::focus_handle);
    rig.cx.update(|window, _| handle.is_focused(window))
}

fn box_text(rig: &mut Rig<'_>) -> String {
    let input = rig.main.read_with(rig.cx, |m, _| m.search_input());
    input.read_with(rig.cx, |input, _| input.text().to_string())
}

/// The keyboard goes to the graph of the tab shown, also when the search box had it, and the box
/// shows the query of the tab shown.
#[gpui::test]
fn the_keyboard_and_the_search_box_follow_the_tab_shown(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes(FIND);
    rig.cx.simulate_input("number 1");
    rig.cx.run_until_parked();
    assert_eq!(box_text(&mut rig), "number 1");
    assert!(!graph_focused(&mut rig));
    rig.cx.simulate_keystrokes(NUMBER_KEYS[0]);
    assert_eq!(rig.active(), ids[0]);
    assert!(
        graph_focused(&mut rig),
        "the graph of the tab shown has the keys"
    );
    assert_eq!(box_text(&mut rig), "", "the first tab has no query");
    rig.cx.simulate_keystrokes(NUMBER_KEYS[2]);
    assert_eq!(
        box_text(&mut rig),
        "number 1",
        "the third tab's query comes back"
    );
    assert!(graph_focused(&mut rig));
}

/// Closing the tab that has the keyboard leaves the window's keys working: the next tab's graph
/// takes them, and with no tab left the window does.
#[gpui::test]
fn closing_the_focused_tab_leaves_the_keys_working(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    rig.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
    assert_eq!(rig.active(), ids[1]);
    assert!(graph_focused(&mut rig));
    rig.cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(rig.active(), ids[0], "the keys still work");
    for _ in 0..2 {
        rig.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-w"
        } else {
            "ctrl-w"
        });
    }
    assert!(rig.main.read_with(rig.cx, |m, _| m.tabs().is_empty()));
    rig.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-o"
    } else {
        "ctrl-o"
    });
    assert!(
        rig.cx.platform().did_prompt_for_paths(),
        "Open still works on the welcome screen"
    );
}

/// A search that has not caught up in a tab that goes to the background stops: no slice of it
/// runs and the window asks for no frame for it; it goes on when the tab is shown again.
#[gpui::test]
fn the_search_of_a_tab_in_the_background_runs_nothing_and_asks_for_no_frame(
    cx: &mut TestAppContext,
) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 2_000);
    let graph = rig.graph();
    graph.update(rig.cx, |g, cx| {
        g.set_search_slice_rows(Some(10));
        g.set_search_query("Ada", cx);
    });
    // One frame: one slice of the search runs, and the next frame is asked for.
    rig.cx.update(|window, _| window.refresh());
    rig.cx.run_until_parked();
    assert!(!graph.read_with(rig.cx, |g, _| g.search_caught_up()));
    rig.open_and_load(&folder("two"), 10);
    let advances = graph.read_with(rig.cx, |g, _| g.search_advances());
    for _ in 0..5 {
        rig.cx
            .update(|window, app| window.run_next_frame_callbacks(app));
        rig.cx.run_until_parked();
    }
    assert_eq!(
        rig.cx
            .update(|window, app| window.run_next_frame_callbacks(app)),
        0,
        "no frame is asked for the search of the tab in the background"
    );
    assert_eq!(
        graph.read_with(rig.cx, |g, _| g.search_advances()),
        advances,
        "and none of it runs"
    );
    rig.select(one);
    rig.cx
        .update(|window, app| window.run_next_frame_callbacks(app));
    rig.cx.run_until_parked();
    assert!(
        graph.read_with(rig.cx, |g, _| g.search_advances()) > advances,
        "shown again, it goes on"
    );
}

/// The tab shown turns out to be a duplicate and is closed while the finder is open over it: the
/// finder keeps the keyboard, and once it is closed the window's keys still work.
#[gpui::test]
fn a_duplicate_closed_behind_the_open_finder_leaves_the_keys_working(cx: &mut TestAppContext) {
    let mut rig = open(cx);
    let one = rig.open_and_load(&folder("one"), 10);
    let two = rig.open_and_load(&folder("two"), 10);
    let sub = folder("elsewhere").join("sub");
    rig.open_folder(&sub);
    rig.cx.simulate_keystrokes("secondary-p");
    let finder = rig
        .main
        .read_with(rig.cx, |m, _| m.finder_view())
        .expect("the finder is open");
    rig.feed(&sub, history(&folder("one"), 10));
    assert_eq!(rig.ids(), [one, two], "the newer tab is closed");
    assert_eq!(rig.active(), one);
    assert!(
        rig.main.read_with(rig.cx, |m, _| m.finder_view()).is_some(),
        "the finder stays open"
    );
    let handle = finder.read_with(rig.cx, gpui::Focusable::focus_handle);
    assert!(
        rig.cx
            .update(|window, cx| handle.contains_focused(window, cx)),
        "and keeps the keyboard"
    );
    rig.cx.simulate_keystrokes("escape");
    assert!(rig.main.read_with(rig.cx, |m, _| m.finder_view()).is_none());
    rig.cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(rig.active(), two, "the window's keys work after the finder");
}

/// Closing the tab shown with a neighbour is `Closed` then `Selected` of the neighbour; opening a
/// folder that is open in another tab is one `Selected`, and none when it is the tab shown.
#[gpui::test]
fn closing_the_shown_tab_and_opening_an_open_folder_announce_these_events(cx: &mut TestAppContext) {
    let mut rig = three(cx);
    let ids = rig.ids();
    let seen = rig.events();
    rig.select(ids[1]);
    rig.close(ids[1]);
    rig.open_folder(&folder("one"));
    rig.open_folder(&folder("one").join("src"));
    assert_eq!(
        *seen.borrow(),
        [
            TabEvent::Selected {
                id: ids[1],
                index: 1
            },
            TabEvent::Closed {
                tab: gitmedussa::ClosedTab {
                    id: ids[1],
                    path: folder("two"),
                    identity: folder("two"),
                },
                index: 1,
            },
            TabEvent::Selected {
                id: ids[2],
                index: 1
            },
            TabEvent::Selected {
                id: ids[0],
                index: 0
            },
        ]
    );
}
