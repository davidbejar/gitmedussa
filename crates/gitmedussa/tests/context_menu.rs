//! The pop-up menu on GPUI's test platform: where it opens, how it closes, what the keys, the
//! pointer and the wheel do, and what reaches what is behind it.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{bind_menu_keys, ContextMenu, Icon, MenuEvent, MenuItem};
use gpui::{
    div, point, px, size, AppContext as _, Context, Entity, Focusable, InteractiveElement,
    IntoElement, Modifiers, MouseButton, ParentElement, Pixels, Point, Render, ScrollHandle,
    StatefulInteractiveElement, Styled, Subscription, TestAppContext, Window,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A window with something clickable and scrollable behind, and a menu that can be opened.
struct Host {
    menu: Option<Entity<ContextMenu>>,
    events: Rc<RefCell<Vec<MenuEvent>>>,
    left_clicks: Rc<Cell<u32>>,
    right_presses: Rc<Cell<u32>>,
    scroll: ScrollHandle,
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
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        rights.set(rights.get() + 1)
                    })
                    .child(div().h(px(5000.))),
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

fn items(enabled: &[bool]) -> Vec<MenuItem> {
    enabled
        .iter()
        .enumerate()
        .map(|(i, on)| MenuItem::new(format!("Item {i}")).enabled(*on))
        .collect()
}

fn window(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(bind_menu_keys);
    let (host, cx) = cx.add_visual_window(|_, _| Host {
        menu: None,
        events: Rc::default(),
        left_clicks: Rc::default(),
        right_presses: Rc::default(),
        scroll: ScrollHandle::new(),
        subscription: None,
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (host, cx)
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    enabled: &[bool],
    at: Point<Pixels>,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    let (host, cx) = window(cx);
    let items = items(enabled);
    host.update_in(cx, |host, window, cx| host.open(items, at, window, cx));
    cx.run_until_parked();
    (host, cx)
}

fn events(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<MenuEvent> {
    host.read_with(cx, |host, _| host.events.borrow().clone())
}

fn is_open(host: &Entity<Host>, cx: &mut VisualTestContext) -> bool {
    host.read_with(cx, |host, _| host.menu.is_some())
}

fn item_selector(n: usize) -> &'static str {
    Box::leak(format!("context-menu-item-{n}").into_boxed_str())
}

fn highlighted(host: &Entity<Host>, cx: &mut VisualTestContext) -> Option<usize> {
    host.read_with(cx, |host, cx| {
        host.menu
            .as_ref()
            .and_then(|m| m.read(cx).state().highlighted())
    })
}

#[gpui::test]
fn the_menu_opens_with_its_top_left_corner_at_the_pointer(cx: &mut TestAppContext) {
    let (_host, cx) = open(cx, &[true, true, true], point(px(200.), px(150.)));
    let panel = cx.debug_bounds("context-menu").expect("the menu is drawn");
    assert_eq!(panel.origin, point(px(200.), px(150.)));
    assert!(panel.size.width >= px(200.), "the mockup's minimum width");
    for n in 0..3 {
        let row = cx.debug_bounds(item_selector(n)).expect("an item is drawn");
        assert_eq!(row.size.height, px(28.), "item {n}");
        assert!(row.left() >= panel.left() && row.right() <= panel.right());
    }
    let first = cx.debug_bounds(item_selector(0)).unwrap();
    let second = cx.debug_bounds(item_selector(1)).unwrap();
    assert!(second.top() >= first.bottom(), "the items run down");
}

#[gpui::test]
fn near_the_right_and_bottom_edges_the_menu_opens_towards_the_inside(cx: &mut TestAppContext) {
    let at = point(px(790.), px(590.));
    let (_host, cx) = open(cx, &[true, true, true], at);
    let panel = cx.debug_bounds("context-menu").expect("the menu is drawn");
    assert!(
        panel.right() <= px(800.) && panel.bottom() <= px(600.),
        "{panel:?}"
    );
    // It flipped: the pointer is on its right and bottom edges, not inside it.
    assert_eq!(panel.right(), at.x, "{panel:?}");
    assert_eq!(panel.bottom(), at.y, "{panel:?}");
}

#[gpui::test]
fn near_one_edge_only_that_side_flips(cx: &mut TestAppContext) {
    let (_host, cx) = open(cx, &[true, true, true], point(px(790.), px(100.)));
    let panel = cx.debug_bounds("context-menu").unwrap();
    assert_eq!((panel.right(), panel.top()), (px(790.), px(100.)));
}

#[gpui::test]
fn escape_closes_the_menu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true, true], point(px(100.), px(100.)));
    cx.simulate_keystrokes("escape");
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    assert!(!is_open(&host, cx));
}

#[gpui::test]
fn the_keys_move_over_enabled_items_and_enter_chooses(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, false, true], point(px(100.), px(100.)));
    cx.simulate_keystrokes("down");
    assert_eq!(highlighted(&host, cx), Some(0));
    cx.simulate_keystrokes("down");
    assert_eq!(
        highlighted(&host, cx),
        Some(2),
        "the disabled item is skipped"
    );
    cx.simulate_keystrokes("up");
    assert_eq!(highlighted(&host, cx), Some(0));
    cx.simulate_keystrokes("down enter");
    assert_eq!(events(&host, cx), [MenuEvent::Chosen(2)]);
    assert!(!is_open(&host, cx));
}

#[gpui::test]
fn enter_with_nothing_highlighted_does_nothing(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    cx.simulate_keystrokes("enter");
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
}

#[gpui::test]
fn the_pointer_highlights_the_item_under_it_but_not_a_disabled_one(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, false, true], point(px(100.), px(100.)));
    let second = cx.debug_bounds(item_selector(2)).unwrap().center();
    cx.simulate_mouse_move(second, None, Modifiers::none());
    assert_eq!(highlighted(&host, cx), Some(2));
    let disabled = cx.debug_bounds(item_selector(1)).unwrap().center();
    cx.simulate_mouse_move(disabled, None, Modifiers::none());
    assert_eq!(highlighted(&host, cx), None, "the highlight left item 2");
}

#[gpui::test]
fn a_click_on_an_item_chooses_it(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true, true], point(px(100.), px(100.)));
    let at = cx.debug_bounds(item_selector(1)).unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(events(&host, cx), [MenuEvent::Chosen(1)]);
    assert!(!is_open(&host, cx));
    assert_eq!(
        host.read_with(cx, |h, _| h.left_clicks.get()),
        0,
        "nothing behind was clicked"
    );
}

#[gpui::test]
fn a_click_on_a_disabled_item_chooses_nothing_and_keeps_the_menu_open(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, false, true], point(px(100.), px(100.)));
    let at = cx.debug_bounds(item_selector(1)).unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
}

#[gpui::test]
fn a_press_on_the_panel_outside_the_items_does_not_close_it(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    let panel = cx.debug_bounds("context-menu").unwrap();
    let edge = point(panel.left() + px(1.), panel.top() + px(1.));
    cx.simulate_click(edge, Modifiers::none());
    assert!(events(&host, cx).is_empty());
    assert!(is_open(&host, cx));
}

#[gpui::test]
fn a_left_press_outside_closes_it_and_is_not_passed_on(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    cx.simulate_click(point(px(500.), px(400.)), Modifiers::none());
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    assert_eq!(
        host.read_with(cx, |h, _| h.left_clicks.get()),
        0,
        "the click that closed the menu is not a click on what is under it"
    );
    // The next one is.
    cx.simulate_click(point(px(500.), px(400.)), Modifiers::none());
    assert_eq!(host.read_with(cx, |h, _| h.left_clicks.get()), 1);
}

#[gpui::test]
fn a_right_press_outside_closes_it_and_is_passed_on(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    cx.simulate_mouse_down(
        point(px(500.), px(400.)),
        MouseButton::Right,
        Modifiers::none(),
    );
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    assert_eq!(host.read_with(cx, |h, _| h.right_presses.get()), 1);
}

#[gpui::test]
fn a_right_press_on_the_menu_itself_does_not_reach_what_is_behind(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    let at = cx.debug_bounds(item_selector(0)).unwrap().center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    assert_eq!(host.read_with(cx, |h, _| h.right_presses.get()), 0);
}

#[gpui::test]
fn the_wheel_closes_the_menu_and_still_scrolls_what_is_behind(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(500.), px(400.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-50.))),
        ..Default::default()
    });
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
    let offset = host.read_with(cx, |h, _| f32::from(h.scroll.offset().y));
    assert!(offset < 0., "the list behind scrolled: {offset}");
}

#[gpui::test]
fn the_window_losing_the_keyboard_closes_the_menu(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    cx.deactivate_window();
    assert_eq!(events(&host, cx), [MenuEvent::Closed]);
}

#[gpui::test]
fn the_menu_takes_the_keyboard_when_it_is_focused(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, &[true, true], point(px(100.), px(100.)));
    let focused = host.read_with(cx, |host, cx| {
        host.menu.as_ref().map(|m| m.focus_handle(cx))
    });
    cx.update(|window, _| {
        assert!(focused.expect("a menu").is_focused(window));
    });
}

#[gpui::test]
fn a_separator_is_drawn_between_the_items_it_divides_and_is_not_an_item(cx: &mut TestAppContext) {
    let (host, cx) = window(cx);
    let list = vec![
        MenuItem::new("One"),
        MenuItem::new("Two"),
        MenuItem::new("Three").separated(),
    ];
    host.update_in(cx, |host, window, cx| {
        host.open(list, point(px(100.), px(100.)), window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("context-menu-separator-0").is_none());
    assert!(cx.debug_bounds("context-menu-separator-1").is_none());
    let line = cx
        .debug_bounds("context-menu-separator-2")
        .expect("a separator above the third item");
    let two = cx.debug_bounds("context-menu-item-1").unwrap();
    let three = cx.debug_bounds("context-menu-item-2").unwrap();
    assert!(line.top() >= two.bottom() && line.bottom() <= three.top());
    assert_eq!(line.size.height, px(1.));
    // The keys go from item 1 to item 2 and back: the line is not in the way.
    cx.simulate_keystrokes("down down down");
    assert_eq!(highlighted(&host, cx), Some(2));
    cx.simulate_keystrokes("up");
    assert_eq!(highlighted(&host, cx), Some(1));
    // The pointer on the line chooses nothing.
    let at = line.center();
    cx.simulate_click(at, Modifiers::none());
    assert!(
        is_open(&host, cx),
        "a click on the separator does not close the menu"
    );
    assert_eq!(events(&host, cx), []);
}

#[gpui::test]
fn an_item_with_an_icon_draws_it_at_the_left_of_its_text(cx: &mut TestAppContext) {
    let (host, cx) = window(cx);
    let items = vec![
        MenuItem::new("Hide").icon(Icon::EyeClosed),
        MenuItem::new("Plain"),
    ];
    host.update_in(cx, |host, window, cx| {
        host.open(items, point(px(100.), px(100.)), window, cx)
    });
    cx.run_until_parked();
    let row = cx.debug_bounds(item_selector(0)).expect("the item");
    let icon = cx
        .debug_bounds("context-menu-item-icon-0")
        .expect("the icon is drawn");
    let text = cx
        .debug_bounds("context-menu-item-text-0")
        .expect("the text is drawn");
    assert!(icon.left() >= row.left() && icon.right() <= text.left());
    assert!(cx.debug_bounds("context-menu-item-icon-1").is_none());
    let plain = cx.debug_bounds("context-menu-item-text-1").expect("text");
    assert!(
        plain.left() <= row.left() + px(12.),
        "an item without an icon keeps its text at the left"
    );
}
