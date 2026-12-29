//! Submenus and note lines of the pop-up menu on GPUI's test platform: how a submenu opens and
//! closes with the pointer and the keys, where it is placed, what choosing in it tells the owner,
//! and that a note is text, not an item.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{bind_menu_keys, ContextMenu, Icon, MenuEvent, MenuItem};
use gpui::{
    div, point, px, size, AppContext as _, Bounds, Context, Entity, Focusable, InteractiveElement,
    IntoElement, Modifiers, MouseButton, ParentElement, Pixels, Point, Render,
    StatefulInteractiveElement, Styled, Subscription, TestAppContext, Window,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// A window with something clickable behind, and a menu that can be opened.
struct Host {
    menu: Option<Entity<ContextMenu>>,
    events: Rc<RefCell<Vec<MenuEvent>>>,
    left_clicks: Rc<Cell<u32>>,
    right_presses: Rc<Cell<u32>>,
    subscription: Option<Subscription>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = Rc::clone(&self.left_clicks);
        let rights = Rc::clone(&self.right_presses);
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("behind")
                    .size_full()
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        rights.set(rights.get() + 1)
                    }),
            )
            .children(self.menu.clone())
    }
}

impl Host {
    fn open(
        &mut self,
        items: Vec<MenuItem>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = cx.new(|cx| ContextMenu::new(items, at, window, cx));
        let events = Rc::clone(&self.events);
        self.subscription = Some(cx.subscribe(&menu, move |this, _, event: &MenuEvent, cx| {
            events.borrow_mut().push(*event);
            // The owner closes the menu on any event, as the window does.
            this.menu = None;
            cx.notify();
        }));
        window.focus(&menu.focus_handle(cx), cx);
        self.menu = Some(menu);
        cx.notify();
    }
}

/// Item 0 plain, item 1 with a submenu of three (the middle one disabled), item 2 plain, item 3
/// with a submenu of two.
fn items() -> Vec<MenuItem> {
    vec![
        MenuItem::new("Plain"),
        MenuItem::new("main").submenu(vec![
            MenuItem::new("Hide main").icon(Icon::EyeClosed),
            MenuItem::new("Off").enabled(false),
            MenuItem::new("Solo main").icon(Icon::Solo),
        ]),
        MenuItem::new("Other"),
        MenuItem::new("dev").submenu(vec![MenuItem::new("Hide dev"), MenuItem::new("Solo dev")]),
    ]
}

fn open_with(
    cx: &mut TestAppContext,
    items: Vec<MenuItem>,
    at: Point<Pixels>,
) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(bind_menu_keys);
    let (host, cx) = cx.add_visual_window(|_, _| Host {
        menu: None,
        events: Rc::default(),
        left_clicks: Rc::default(),
        right_presses: Rc::default(),
        subscription: None,
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    host.update_in(cx, |host, window, cx| host.open(items, at, window, cx));
    cx.run_until_parked();
    (host, cx)
}

fn open(cx: &mut TestAppContext, at: Point<Pixels>) -> (Entity<Host>, &mut VisualTestContext) {
    open_with(cx, items(), at)
}

fn events(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<MenuEvent> {
    host.read_with(cx, |host, _| host.events.borrow().clone())
}

fn is_open(host: &Entity<Host>, cx: &mut VisualTestContext) -> bool {
    host.read_with(cx, |host, _| host.menu.is_some())
}

/// The item whose submenu is shown.
fn shown(host: &Entity<Host>, cx: &mut VisualTestContext) -> Option<usize> {
    host.read_with(cx, |host, cx| {
        host.menu
            .as_ref()
            .and_then(|m| m.read(cx).state().submenu())
    })
}

fn child_highlighted(host: &Entity<Host>, cx: &mut VisualTestContext) -> Option<usize> {
    host.read_with(cx, |host, cx| {
        host.menu
            .as_ref()
            .and_then(|m| m.read(cx).state().child_highlighted())
    })
}

fn highlighted(host: &Entity<Host>, cx: &mut VisualTestContext) -> Option<usize> {
    host.read_with(cx, |host, cx| {
        host.menu
            .as_ref()
            .and_then(|m| m.read(cx).state().highlighted())
    })
}

fn bounds(cx: &mut VisualTestContext, selector: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(selector.to_owned().into_boxed_str()))
}

fn item(cx: &mut VisualTestContext, n: usize) -> Bounds<Pixels> {
    bounds(cx, &format!("context-menu-item-{n}")).expect("the item is drawn")
}

fn child(cx: &mut VisualTestContext, n: usize) -> Bounds<Pixels> {
    bounds(cx, &format!("context-menu-subitem-{n}")).expect("the submenu item is drawn")
}

fn submenu(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    bounds(cx, "context-menu-submenu")
}

/// Lets the hover delay pass.
fn rest(cx: &mut VisualTestContext) {
    cx.advance_clock(ContextMenu::SUBMENU_DELAY + Duration::from_millis(1));
    cx.run_until_parked();
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
}

fn click_item(cx: &mut VisualTestContext, n: usize) {
    let at = item(cx, n).center();
    cx.simulate_click(at, Modifiers::none());
}

fn click_child(cx: &mut VisualTestContext, n: usize) {
    let at = child(cx, n).center();
    cx.simulate_click(at, Modifiers::none());
}

fn hover_item(cx: &mut VisualTestContext, n: usize) {
    let at = item(cx, n).center();
    hover(cx, at);
}

fn hover_child(cx: &mut VisualTestContext, n: usize) {
    let at = child(cx, n).center();
    hover(cx, at);
}

/// Opens item 1's submenu with the keys: down to it, then Right.
fn open_by_keys(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("down down right");
}

fn close(a: Pixels, b: Pixels) -> bool {
    (f32::from(a) - f32::from(b)).abs() <= 1.
}

#[gpui::test]
fn an_item_with_a_submenu_shows_a_marker_at_its_right_and_a_plain_one_none(
    cx: &mut TestAppContext,
) {
    let (_host, cx) = open(cx, point(px(100.), px(100.)));
    let row = item(cx, 1);
    let text = bounds(cx, "context-menu-item-text-1").expect("the text");
    let marker = bounds(cx, "context-menu-item-marker-1").expect("the marker is drawn");
    assert!(marker.left() >= text.right(), "{marker:?} after {text:?}");
    assert!(marker.right() <= row.right() && marker.left() > row.center().x);
    assert!(bounds(cx, "context-menu-item-marker-0").is_none());
    assert!(bounds(cx, "context-menu-item-marker-2").is_none());
    assert!(submenu(cx).is_none(), "no submenu is shown at first");
}

#[gpui::test]
fn the_pointer_resting_on_an_item_opens_its_submenu_after_the_delay(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    assert_eq!(highlighted(&host, cx), Some(1));
    assert!(submenu(cx).is_none(), "not before the delay");
    cx.advance_clock(ContextMenu::SUBMENU_DELAY - Duration::from_millis(20));
    cx.run_until_parked();
    assert!(submenu(cx).is_none(), "still not");
    rest(cx);
    assert_eq!(shown(&host, cx), Some(1));
    assert!(submenu(cx).is_some(), "the submenu is drawn");
    assert_eq!(
        child_highlighted(&host, cx),
        None,
        "the keys stay on the top level"
    );
    assert!(events(&host, cx).is_empty());
}

#[gpui::test]
fn passing_over_an_item_without_resting_opens_nothing(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    hover_item(cx, 2);
    rest(cx);
    assert_eq!(shown(&host, cx), None);
    assert!(submenu(cx).is_none());
}

#[gpui::test]
fn a_click_on_an_item_with_a_submenu_opens_it_at_once_and_keeps_the_menu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    assert_eq!(shown(&host, cx), Some(1));
    assert!(submenu(cx).is_some());
    assert!(events(&host, cx).is_empty(), "the parent is not chosen");
    assert!(is_open(&host, cx));
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 0);
}

#[gpui::test]
fn the_submenu_sits_to_the_right_of_its_item_with_its_first_line_level_with_it(
    cx: &mut TestAppContext,
) {
    let (_host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    let panel = bounds(cx, "context-menu").unwrap();
    let sub = submenu(cx).expect("the submenu is drawn");
    assert!(close(sub.left(), panel.right()), "{sub:?} beside {panel:?}");
    let (first, second, parent) = (child(cx, 0), child(cx, 1), item(cx, 1));
    assert!(
        close(first.top(), parent.top()),
        "{first:?} level with {parent:?}"
    );
    assert_eq!(first.size.height, px(28.));
    assert!(second.top() >= first.bottom(), "its items run down");
}

#[gpui::test]
fn near_the_right_edge_the_submenu_opens_to_the_left_of_the_menu(cx: &mut TestAppContext) {
    let (_host, cx) = open(cx, point(px(550.), px(100.)));
    let panel = bounds(cx, "context-menu").unwrap();
    assert!(
        panel.right() + px(150.) > px(800.),
        "the test needs a menu near the edge"
    );
    click_item(cx, 1);
    let sub = submenu(cx).expect("the submenu is drawn");
    assert!(
        close(sub.right(), panel.left()),
        "{sub:?} left of {panel:?}"
    );
    assert!(sub.left() >= px(0.));
}

#[gpui::test]
fn near_the_bottom_edge_the_submenu_is_kept_inside_the_window(cx: &mut TestAppContext) {
    let many: Vec<MenuItem> = (0..12)
        .map(|n| MenuItem::new(format!("Child {n}")))
        .collect();
    let list = vec![MenuItem::new("Plain"), MenuItem::new("Long").submenu(many)];
    let (_host, cx) = open_with(cx, list, point(px(100.), px(500.)));
    let panel = bounds(cx, "context-menu").unwrap();
    assert!(panel.bottom() <= px(600.));
    click_item(cx, 1);
    let sub = submenu(cx).expect("the submenu is drawn");
    assert!(sub.bottom() <= px(600.) && sub.top() >= px(0.), "{sub:?}");
    let parent = item(cx, 1);
    assert!(sub.top() < parent.top(), "it moved up to fit");
    assert!(close(sub.left(), panel.right()), "still to the right");
}

#[gpui::test]
fn right_opens_the_submenu_on_its_first_enabled_item_and_the_keys_move_inside_it(
    cx: &mut TestAppContext,
) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    cx.simulate_keystrokes("down right");
    assert_eq!(shown(&host, cx), None, "item 0 has no submenu");
    cx.simulate_keystrokes("down right");
    assert_eq!(shown(&host, cx), Some(1));
    assert!(submenu(cx).is_some());
    assert_eq!(child_highlighted(&host, cx), Some(0));
    cx.simulate_keystrokes("down");
    assert_eq!(
        child_highlighted(&host, cx),
        Some(2),
        "the disabled one is skipped"
    );
    cx.simulate_keystrokes("down");
    assert_eq!(
        child_highlighted(&host, cx),
        Some(0),
        "wraps inside the submenu"
    );
    cx.simulate_keystrokes("up");
    assert_eq!(child_highlighted(&host, cx), Some(2));
    assert_eq!(
        highlighted(&host, cx),
        Some(1),
        "the parent stays highlighted"
    );
}

#[gpui::test]
fn left_closes_the_submenu_and_the_keys_are_back_on_its_parent(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    open_by_keys(cx);
    assert_eq!(shown(&host, cx), Some(1));
    cx.simulate_keystrokes("left");
    assert_eq!(shown(&host, cx), None);
    assert!(submenu(cx).is_none());
    assert_eq!(highlighted(&host, cx), Some(1));
    assert!(is_open(&host, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(highlighted(&host, cx), Some(2));
}

#[gpui::test]
fn escape_closes_the_submenu_first_and_then_the_menu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    open_by_keys(cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(shown(&host, cx), None);
    assert!(is_open(&host, cx));
    assert!(events(&host, cx).is_empty());
    cx.simulate_keystrokes("escape");
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    assert!(!is_open(&host, cx));
}

#[gpui::test]
fn enter_on_an_item_with_a_submenu_opens_it_and_enter_inside_chooses(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    cx.simulate_keystrokes("down down enter");
    assert_eq!(shown(&host, cx), Some(1));
    assert_eq!(child_highlighted(&host, cx), Some(0));
    assert!(events(&host, cx).is_empty());
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        events(&host, cx),
        [MenuEvent::ChosenInSubmenu { item: 1, child: 2 }]
    );
    assert!(!is_open(&host, cx));
}

#[gpui::test]
fn a_click_on_a_submenu_item_chooses_it_and_nothing_else_happens(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 3);
    click_child(cx, 1);
    assert_eq!(
        events(&host, cx),
        [MenuEvent::ChosenInSubmenu { item: 3, child: 1 }],
        "one choice, and no Closed from a press outside the main panel"
    );
    assert!(!is_open(&host, cx));
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 0);
}

#[gpui::test]
fn a_click_on_a_disabled_submenu_item_does_nothing_and_keeps_the_menu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    click_child(cx, 1);
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
    assert_eq!(shown(&host, cx), Some(1), "the submenu stays");
}

#[gpui::test]
fn a_press_on_the_submenu_outside_its_items_keeps_everything_and_reaches_nothing_behind(
    cx: &mut TestAppContext,
) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    let sub = submenu(cx).unwrap();
    let edge = point(sub.left() + px(1.), sub.top() + px(1.));
    cx.simulate_click(edge, Modifiers::none());
    cx.simulate_mouse_down(edge, MouseButton::Right, Modifiers::none());
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
    assert_eq!(shown(&host, cx), Some(1));
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 0);
    assert_eq!(host.read_with(cx, |h, _| h.right_presses.get()), 0);
}

#[gpui::test]
fn a_press_outside_both_closes_everything(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    cx.simulate_click(point(px(700.), px(500.)), Modifiers::none());
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 0);
}

#[gpui::test]
fn the_pointer_on_a_submenu_item_highlights_it_and_keeps_the_parent_highlighted(
    cx: &mut TestAppContext,
) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    rest(cx);
    // Straight across to the submenu: through the panel's padding, then onto its first item.
    let target = child(cx, 2).center();
    let parent = item(cx, 1);
    hover(cx, point(parent.right() + px(2.), parent.center().y));
    hover(cx, target);
    rest(cx);
    assert_eq!(shown(&host, cx), Some(1), "the submenu stayed open");
    assert_eq!(highlighted(&host, cx), Some(1));
    assert_eq!(child_highlighted(&host, cx), Some(2));
    hover_child(cx, 1);
    assert_eq!(
        child_highlighted(&host, cx),
        None,
        "the disabled one is not highlighted"
    );
}

#[gpui::test]
fn resting_on_another_item_closes_the_submenu_and_shows_only_one_at_a_time(
    cx: &mut TestAppContext,
) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    rest(cx);
    hover_item(cx, 3);
    assert_eq!(shown(&host, cx), Some(1), "not before the delay");
    rest(cx);
    assert_eq!(shown(&host, cx), Some(3), "the other one replaced it");
    hover_item(cx, 0);
    rest(cx);
    assert_eq!(shown(&host, cx), None, "a plain item closes it");
    assert!(submenu(cx).is_none());
}

#[gpui::test]
fn crossing_another_item_on_the_way_to_the_submenu_keeps_it_open(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    rest(cx);
    hover_item(cx, 2);
    hover_child(cx, 0);
    rest(cx);
    assert_eq!(shown(&host, cx), Some(1));
    assert_eq!(child_highlighted(&host, cx), Some(0));
}

#[gpui::test]
fn a_note_is_muted_text_that_the_keys_and_the_pointer_never_reach(cx: &mut TestAppContext) {
    let list = vec![
        MenuItem::new("Hide").icon(Icon::EyeClosed).enabled(false),
        MenuItem::note("This commit has no branch"),
        MenuItem::new("Show all").separated(),
    ];
    let (host, cx) = open_with(cx, list, point(px(100.), px(100.)));
    let note = bounds(cx, "context-menu-note-1").expect("the note is drawn");
    assert!(
        bounds(cx, "context-menu-item-1").is_none(),
        "the note is not an item"
    );
    let (above, below) = (item(cx, 0), item(cx, 2));
    assert!(note.top() >= above.bottom() && note.bottom() <= below.top());
    cx.simulate_keystrokes("down");
    assert_eq!(highlighted(&host, cx), Some(2));
    cx.simulate_keystrokes("up");
    assert_eq!(
        highlighted(&host, cx),
        Some(2),
        "nothing else can be reached"
    );
    hover(cx, note.center());
    assert_eq!(
        highlighted(&host, cx),
        Some(2),
        "the pointer on the note changes nothing"
    );
    cx.simulate_click(note.center(), Modifiers::none());
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
}

#[gpui::test]
fn touching_an_item_and_leaving_the_menu_opens_nothing(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    hover(cx, point(px(700.), px(500.)));
    rest(cx);
    assert_eq!(shown(&host, cx), None);
    assert!(submenu(cx).is_none());
}

#[gpui::test]
fn right_opens_the_submenu_under_a_resting_pointer_before_the_delay(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    cx.simulate_keystrokes("right");
    assert_eq!(shown(&host, cx), Some(1));
    assert_eq!(child_highlighted(&host, cx), Some(0));
    rest(cx);
    assert_eq!(
        shown(&host, cx),
        Some(1),
        "the pointer's wait changes nothing"
    );
    assert_eq!(child_highlighted(&host, cx), Some(0));
}

#[gpui::test]
fn the_keys_work_on_from_where_the_pointer_rests_in_the_submenu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 3);
    hover_child(cx, 0);
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        events(&host, cx),
        [MenuEvent::ChosenInSubmenu { item: 3, child: 1 }]
    );
}

#[gpui::test]
fn a_key_before_the_delay_cancels_the_pointer_s_wait(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    hover_item(cx, 1);
    cx.simulate_keystrokes("down");
    rest(cx);
    assert_eq!(shown(&host, cx), None);
    assert_eq!(highlighted(&host, cx), Some(2));
}

#[gpui::test]
fn resting_on_a_disabled_item_closes_the_submenu(cx: &mut TestAppContext) {
    let list = vec![
        MenuItem::new("main").submenu(vec![MenuItem::new("Hide main")]),
        MenuItem::new("Off").enabled(false),
    ];
    let (host, cx) = open_with(cx, list, point(px(100.), px(100.)));
    click_item(cx, 0);
    assert_eq!(shown(&host, cx), Some(0));
    hover_item(cx, 1);
    rest(cx);
    assert_eq!(shown(&host, cx), None);
}

#[gpui::test]
fn a_submenu_draws_its_notes_and_separators_and_its_items_open_nothing_further(
    cx: &mut TestAppContext,
) {
    let list = vec![MenuItem::new("main").submenu(vec![
        MenuItem::new("Deeper").submenu(vec![MenuItem::new("Never shown")]),
        MenuItem::note("A note"),
        MenuItem::new("Last").separated(),
    ])];
    let (host, cx) = open_with(cx, list, point(px(100.), px(100.)));
    click_item(cx, 0);
    assert!(bounds(cx, "context-menu-subnote-1").is_some(), "the note");
    assert!(
        bounds(cx, "context-menu-subitem-1").is_none(),
        "is not an item"
    );
    let line = bounds(cx, "context-menu-subseparator-2").expect("the separator");
    let (note, last) = (bounds(cx, "context-menu-subnote-1").unwrap(), child(cx, 2));
    assert!(line.top() >= note.bottom() && line.bottom() <= last.top());
    assert!(
        bounds(cx, "context-menu-subitem-marker-0").is_none(),
        "one level only: no marker"
    );
    click_child(cx, 0);
    assert_eq!(
        events(&host, cx),
        [MenuEvent::ChosenInSubmenu { item: 0, child: 0 }],
        "its children are ignored: it is chosen"
    );
}

/// The menu closed while the pointer's wait runs (Escape, a press outside, the window losing the
/// keyboard): the wait ends with it and opens nothing; the owner has dropped the menu.
#[gpui::test]
fn the_menu_closed_during_the_wait_opens_nothing_when_the_time_is_up(cx: &mut TestAppContext) {
    let how: [fn(&mut VisualTestContext); 3] = [
        |cx| cx.simulate_keystrokes("escape"),
        |cx| cx.simulate_click(point(px(700.), px(500.)), Modifiers::none()),
        |cx| cx.deactivate_window(),
    ];
    for (n, close_it) in how.into_iter().enumerate() {
        let (host, cx) = open(cx, point(px(100.), px(100.)));
        let menu = host.read_with(cx, |h, _| h.menu.clone().unwrap().downgrade());
        hover_item(cx, 1);
        close_it(cx);
        assert_eq!(events(&host, cx), [MenuEvent::Closed], "way {n}");
        rest(cx);
        assert!(!is_open(&host, cx), "way {n}");
        assert!(
            menu.upgrade().is_none(),
            "way {n}: the menu and its wait are gone"
        );
        assert!(submenu(cx).is_none(), "way {n}");
        assert_eq!(events(&host, cx), [MenuEvent::Closed], "way {n}");
    }
}

/// A parent whose children are all disabled opens its submenu, and nothing in it can be chosen.
#[gpui::test]
fn a_submenu_with_every_line_disabled_opens_and_chooses_nothing(cx: &mut TestAppContext) {
    let list = vec![
        MenuItem::new("Plain"),
        MenuItem::new("Off").submenu(vec![
            MenuItem::new("a").enabled(false),
            MenuItem::note("a note"),
        ]),
    ];
    let (host, cx) = open_with(cx, list, point(px(100.), px(100.)));
    cx.simulate_keystrokes("down down right");
    assert_eq!(shown(&host, cx), Some(1));
    assert_eq!(child_highlighted(&host, cx), None, "no line to land on");
    cx.simulate_keystrokes("down up enter");
    assert!(events(&host, cx).is_empty());
    click_child(cx, 0);
    let note = bounds(cx, "context-menu-subnote-1").expect("the note is drawn");
    cx.simulate_click(note.center(), Modifiers::none());
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
    cx.simulate_keystrokes("left");
    assert_eq!(shown(&host, cx), None);
    assert_eq!(highlighted(&host, cx), Some(1));
}

/// A click on the parent while its submenu is shown keeps it shown and chooses nothing.
#[gpui::test]
fn a_second_click_on_the_parent_keeps_its_submenu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    click_item(cx, 1);
    click_item(cx, 1);
    assert_eq!(shown(&host, cx), Some(1));
    assert!(events(&host, cx).is_empty());
    rest(cx);
    assert_eq!(shown(&host, cx), Some(1));
}

/// In a window narrower than the menu and its submenu side by side, the submenu is kept inside
/// the window over part of the menu, and its lines can still be chosen.
#[gpui::test]
fn in_a_window_narrower_than_two_menus_the_submenu_stays_inside_and_works(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, point(px(100.), px(100.)));
    cx.simulate_resize(size(px(380.), px(600.)));
    cx.run_until_parked();
    click_item(cx, 3);
    let sub = submenu(cx).expect("the submenu is drawn");
    assert!(sub.left() >= px(0.) && sub.right() <= px(380.), "{sub:?}");
    let panel = bounds(cx, "context-menu").unwrap();
    assert!(
        sub.intersects(&panel),
        "it overlaps the menu: {sub:?} {panel:?}"
    );
    click_child(cx, 1);
    assert_eq!(
        events(&host, cx),
        [MenuEvent::ChosenInSubmenu { item: 3, child: 1 }]
    );
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 0);
}

/// Five lines that all have a submenu: the first, a middle and the last parent, like the row
/// menu's branch lines.
fn branch_lines() -> Vec<MenuItem> {
    (0..5)
        .map(|n| {
            MenuItem::new(format!("branch-{n}"))
                .icon(Icon::EyeClosed)
                .submenu(vec![
                    MenuItem::new(format!("Hide {n}")).icon(Icon::EyeClosed),
                    MenuItem::new(format!("Solo {n}")).icon(Icon::Solo),
                ])
        })
        .collect()
}

/// The submenu's first line has the same top as the line that opened it, for the first, a
/// middle and the last parent, when there is room (within half a point), at whole and at
/// fractional click positions and display scales.
#[gpui::test]
fn the_first_line_of_the_submenu_has_the_same_top_as_its_parent_line(cx: &mut TestAppContext) {
    for (scale, at) in [
        (2.0, point(px(100.), px(100.))),
        (2.0, point(px(100.37), px(100.61))),
        (1.5, point(px(133.25), px(97.4))),
        (1.25, point(px(90.1), px(120.9))),
        (1.75, point(px(140.3), px(110.2))),
        (2.25, point(px(120.7), px(90.4))),
        (1.0, point(px(210.5), px(80.5))),
    ] {
        let (_host, cx) = open_with(cx, branch_lines(), at);
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        for parent in [0, 2, 4] {
            click_item(cx, parent);
            let (first, line) = (child(cx, 0), item(cx, parent));
            let sub = submenu(cx).expect("the submenu is drawn");
            let panel = bounds(cx, "context-menu").unwrap();
            let gap = f32::from(sub.left() - panel.right());
            assert!(
                (-0.5..=0.5).contains(&gap),
                "scale {scale} at {at:?}: gap {gap} between {panel:?} and {sub:?}"
            );
            assert!(
                (f32::from(first.top()) - f32::from(line.top())).abs() <= 0.5,
                "scale {scale} at {at:?}, parent {parent}: first line {first:?}, parent line {line:?}, panel {sub:?}"
            );
        }
    }
}
