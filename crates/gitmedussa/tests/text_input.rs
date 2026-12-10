//! The shared single-line text input: its events, its options, and several boxes alive in one
//! window at once, each getting only its own keys.

use gitmedussa::{bind_text_input_keys, Icon, TextInput, TextInputEvent};
use gpui::{
    div, point, px, AppContext, Context, Entity, Focusable, IntoElement, Modifiers, ParentElement,
    Render, Styled, TestAppContext, VisualTestContext, Window,
};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<(usize, TextInputEvent)>>>;

/// Two boxes side by side: `a` asks for the submit and arrow keys, `b` asks for nothing.
struct Host {
    a: Entity<TextInput>,
    b: Entity<TextInput>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(200.)).h(px(30.)).child(self.a.clone()))
            .child(div().w(px(200.)).h(px(30.)).child(self.b.clone()))
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Host>, Log, &mut VisualTestContext) {
    cx.update(bind_text_input_keys);
    let log: Log = Rc::default();
    let sink = Rc::clone(&log);
    let (host, cx) = cx.add_window_view(move |_window: &mut Window, cx: &mut Context<Host>| {
        let a = cx.new(|cx| {
            TextInput::new(cx)
                .placeholder("Search commits")
                .icon(Icon::Filter)
                .submit_keys(true)
                .vertical_keys(true)
        });
        let b = cx.new(TextInput::new);
        for (which, input, sink) in [(0, &a, sink.clone()), (1, &b, sink)] {
            cx.subscribe(input, move |_, _, event: &TextInputEvent, _| {
                sink.borrow_mut().push((which, event.clone()))
            })
            .detach();
        }
        Host { a, b }
    });
    (host, log, cx)
}

fn focus(host: &Entity<Host>, which: usize, cx: &mut VisualTestContext) {
    let handle = host.read_with(cx, |h, cx| [&h.a, &h.b][which].read(cx).focus_handle(cx));
    cx.update(|window, cx| window.focus(&handle, cx));
}

fn text(host: &Entity<Host>, which: usize, cx: &mut VisualTestContext) -> String {
    host.read_with(cx, |h, cx| [&h.a, &h.b][which].read(cx).text().to_string())
}

#[gpui::test]
fn the_changed_event_carries_the_new_text(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("ab");
    let last = log.borrow().last().cloned();
    assert_eq!(last, Some((0, TextInputEvent::Changed("ab".into()))));
}

#[gpui::test]
fn enter_and_shift_enter_are_told_apart(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_keystrokes("enter shift-enter");
    assert_eq!(
        *log.borrow(),
        vec![
            (0, TextInputEvent::Submitted { back: false }),
            (0, TextInputEvent::Submitted { back: true }),
        ]
    );
}

#[gpui::test]
fn a_box_that_did_not_ask_for_enter_or_the_arrows_says_nothing(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 1, cx);
    cx.simulate_keystrokes("enter shift-enter up down");
    assert!(log.borrow().is_empty());
}

#[gpui::test]
fn the_arrows_go_to_the_owner_and_the_caret_stays(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("abc");
    log.borrow_mut().clear();
    cx.simulate_keystrokes("up down up");
    assert_eq!(
        *log.borrow(),
        vec![
            (0, TextInputEvent::Up),
            (0, TextInputEvent::Down),
            (0, TextInputEvent::Up),
        ]
    );
    cx.simulate_input("d");
    assert_eq!(text(&host, 0, cx), "abcd", "the caret is still at the end");
}

#[gpui::test]
fn escape_clears_then_releases(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("x");
    log.borrow_mut().clear();
    cx.simulate_keystrokes("escape escape");
    assert_eq!(
        *log.borrow(),
        vec![
            (0, TextInputEvent::Changed("".into())),
            (0, TextInputEvent::Released),
        ]
    );
}

#[gpui::test]
fn the_owner_sets_the_text_silently_and_the_caret_goes_to_the_end(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    let a = host.read_with(cx, |h, _| h.a.clone());
    a.update(cx, |a, cx| a.set_text("hello", cx));
    assert_eq!(text(&host, 0, cx), "hello");
    assert!(log.borrow().is_empty(), "the owner knows what it set");
    focus(&host, 0, cx);
    cx.simulate_input("!");
    assert_eq!(text(&host, 0, cx), "hello!");
    a.update(cx, |a, cx| a.clear(cx));
    assert_eq!(text(&host, 0, cx), "");
    assert_eq!(
        log.borrow().last(),
        Some(&(0, TextInputEvent::Changed("".into())))
    );
}

#[gpui::test]
fn select_all_on_focus_is_an_option(cx: &mut TestAppContext) {
    cx.update(bind_text_input_keys);
    let (inputs, cx) = cx.add_window_view(|_: &mut Window, cx: &mut Context<Pair>| {
        let on = cx.new(|cx| TextInput::new(cx).select_all_on_focus(true));
        let off = cx.new(TextInput::new);
        Pair { on, off }
    });
    for pick in [true, false] {
        let input = inputs.read_with(cx, |p, _| if pick { p.on.clone() } else { p.off.clone() });
        input.update(cx, |i, cx| i.set_text("query", cx));
        cx.run_until_parked();
        let handle = input.read_with(cx, |i, cx| i.focus_handle(cx));
        cx.update(|window, cx| window.focus(&handle, cx));
        // The focus change is delivered with the next frame; a mouse move draws one.
        cx.simulate_mouse_move(point(px(300.), px(300.)), None, Modifiers::none());
        cx.run_until_parked();
        let selected = input.read_with(cx, |i, _| i.selected_text().to_string());
        assert_eq!(selected, if pick { "query" } else { "" });
    }
}

struct Pair {
    on: Entity<TextInput>,
    off: Entity<TextInput>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(200.)).h(px(30.)).child(self.on.clone()))
            .child(div().w(px(200.)).h(px(30.)).child(self.off.clone()))
    }
}

#[gpui::test]
fn two_boxes_alive_each_get_only_their_own_keys(cx: &mut TestAppContext) {
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("one");
    focus(&host, 1, cx);
    cx.simulate_input("two");
    cx.simulate_keystrokes("enter up backspace");
    assert_eq!(text(&host, 0, cx), "one");
    assert_eq!(text(&host, 1, cx), "tw");
    let from_a: Vec<_> = log
        .borrow()
        .iter()
        .filter(|(w, _)| *w == 0)
        .cloned()
        .collect();
    assert!(from_a
        .iter()
        .all(|(_, e)| matches!(e, TextInputEvent::Changed(_))));
    assert!(
        log.borrow()
            .iter()
            .all(|(w, e)| *w == 0 || matches!(e, TextInputEvent::Changed(_))),
        "the second box asked for no Enter or arrows"
    );
    focus(&host, 0, cx);
    log.borrow_mut().clear();
    cx.simulate_keystrokes("enter");
    assert_eq!(
        *log.borrow(),
        vec![(0, TextInputEvent::Submitted { back: false })]
    );
}

#[gpui::test]
fn the_placeholder_and_the_icon_are_options(cx: &mut TestAppContext) {
    let (host, _, cx) = open(cx);
    let (a, b) = host.read_with(cx, |h, _| (h.a.clone(), h.b.clone()));
    assert_eq!(
        a.read_with(cx, |i, _| i.placeholder_text()),
        "Search commits"
    );
    assert!(a.read_with(cx, |i, _| i.has_icon()));
    assert_eq!(b.read_with(cx, |i, _| i.placeholder_text()), "");
    assert!(!b.read_with(cx, |i, _| i.has_icon()));
}
