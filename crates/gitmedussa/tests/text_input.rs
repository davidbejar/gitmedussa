//! The shared single-line text input: its events, its options, and several boxes alive in one
//! window at once, each getting only its own keys.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{Icon, TextInput, TextInputEvent, bind_text_input_keys};
use gpui::Platform as _;
use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, Modifiers,
    ParentElement, Render, Styled, TestAppContext, Window, div, point, px,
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
    let (host, cx) = cx.add_visual_window(move |_window: &mut Window, cx: &mut Context<Host>| {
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
    let (inputs, cx) = cx.add_visual_window(|_: &mut Window, cx: &mut Context<Pair>| {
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
    assert!(
        from_a
            .iter()
            .all(|(_, e)| matches!(e, TextInputEvent::Changed(_)))
    );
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

// ---- Review additions -------------------------------------------------------------------

gpui::actions!(review, [OuterEnter, OuterUp]);

/// A parent with its own bindings for Enter and Up, around one box.
struct Outer {
    input: Entity<TextInput>,
    seen: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Outer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .key_context("Outer")
            .on_action(
                cx.listener(|this, _: &OuterEnter, _, _| this.seen.borrow_mut().push("enter")),
            )
            .on_action(cx.listener(|this, _: &OuterUp, _, _| this.seen.borrow_mut().push("up")))
            .child(div().w(px(200.)).h(px(30.)).child(self.input.clone()))
    }
}

fn open_outer(
    cx: &mut TestAppContext,
    asked: bool,
) -> (
    Entity<Outer>,
    Rc<RefCell<Vec<&'static str>>>,
    &mut VisualTestContext,
) {
    cx.update(|cx| {
        bind_text_input_keys(cx);
        cx.bind_keys([
            gpui::KeyBinding::new("enter", OuterEnter, Some("Outer")),
            gpui::KeyBinding::new("up", OuterUp, Some("Outer")),
        ]);
    });
    let seen: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let sink = Rc::clone(&seen);
    let (outer, cx) = cx.add_visual_window(move |_: &mut Window, cx: &mut Context<Outer>| {
        let input = cx.new(|cx| TextInput::new(cx).submit_keys(asked).vertical_keys(asked));
        Outer { input, seen: sink }
    });
    let handle = outer.read_with(cx, |o, cx| o.input.read(cx).focus_handle(cx));
    cx.update(|window, cx| window.focus(&handle, cx));
    (outer, seen, cx)
}

#[gpui::test]
fn keys_a_box_did_not_ask_for_reach_the_parents_bindings(cx: &mut TestAppContext) {
    let (_, seen, cx) = open_outer(cx, false);
    cx.simulate_keystrokes("enter up");
    assert_eq!(*seen.borrow(), vec!["enter", "up"]);
}

#[gpui::test]
fn keys_a_box_asked_for_do_not_reach_the_parents_bindings(cx: &mut TestAppContext) {
    let (_, seen, cx) = open_outer(cx, true);
    cx.simulate_keystrokes("enter up");
    assert!(seen.borrow().is_empty());
}

#[gpui::test]
fn up_and_down_say_nothing_without_vertical_keys_even_with_submit_keys(cx: &mut TestAppContext) {
    cx.update(bind_text_input_keys);
    let log: Log = Rc::default();
    let sink = Rc::clone(&log);
    let (input, cx) = cx.add_visual_window(move |_: &mut Window, cx: &mut Context<One>| {
        let input = cx.new(|cx| TextInput::new(cx).submit_keys(true));
        cx.subscribe(&input, move |_, _, e: &TextInputEvent, _| {
            sink.borrow_mut().push((0, e.clone()))
        })
        .detach();
        One(input)
    });
    let handle = input.read_with(cx, |o, cx| o.0.read(cx).focus_handle(cx));
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_keystrokes("up down enter");
    assert_eq!(
        *log.borrow(),
        vec![(0, TextInputEvent::Submitted { back: false })]
    );
}

struct One(Entity<TextInput>);

impl Render for One {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(200.)).h(px(30.)).child(self.0.clone()))
    }
}

#[gpui::test]
fn enter_during_a_composition_does_not_submit(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (host, log, cx) = open(cx);
    focus(&host, 0, cx);
    let a = host.read_with(cx, |h, _| h.a.clone());
    a.update_in(cx, |a, window, cx| {
        a.replace_and_mark_text_in_range(None, "ni", None, window, cx)
    });
    log.borrow_mut().clear();
    cx.simulate_keystrokes("enter");
    assert!(
        !log.borrow()
            .iter()
            .any(|(_, e)| matches!(e, TextInputEvent::Submitted { .. })),
        "Enter belongs to the composition"
    );
    assert!(
        a.update_in(cx, |a, w, cx| a.marked_text_range(w, cx))
            .is_none()
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        log.borrow().last(),
        Some(&(0, TextInputEvent::Submitted { back: false }))
    );
}

#[gpui::test]
fn pasted_lines_become_one_line(cx: &mut TestAppContext) {
    let (host, _, cx) = open(cx);
    focus(&host, 0, cx);
    cx.platform().write_clipboard(
        gpui::ClipboardKind::Standard,
        gpui::ClipboardItem::new_string("one\r\ntwo\nthree".into()),
    );
    cx.simulate_keystrokes("secondary-v");
    let t = text(&host, 0, cx);
    assert!(!t.contains('\n') && !t.contains('\r'), "got {t:?}");
    assert_eq!(t, "onetwothree");
}

#[gpui::test]
fn set_text_replaces_a_selection_and_cuts_a_long_text(cx: &mut TestAppContext) {
    let (host, _, cx) = open(cx);
    let a = host.read_with(cx, |h, _| h.a.clone());
    a.update(cx, |a, cx| a.set_text("hello", cx));
    focus(&host, 0, cx);
    cx.simulate_keystrokes("secondary-a");
    a.update(cx, |a, cx| a.set_text("new", cx));
    assert_eq!(text(&host, 0, cx), "new");
    a.update(cx, |a, cx| a.set_text(&"x".repeat(300), cx));
    assert_eq!(text(&host, 0, cx).chars().count(), 256);
    a.update(cx, |a, cx| a.set_text("a\nb", cx));
    assert_eq!(text(&host, 0, cx), "ab");
}

#[gpui::test]
fn clipboard_and_select_all_go_to_the_focused_box_only(cx: &mut TestAppContext) {
    let (host, _, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("alpha");
    focus(&host, 1, cx);
    cx.simulate_input("beta");
    cx.simulate_keystrokes("secondary-a secondary-c");
    assert_eq!(
        cx.platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|c| c.text())
            .as_deref(),
        Some("beta")
    );
    focus(&host, 0, cx);
    cx.simulate_keystrokes("secondary-a secondary-v");
    assert_eq!(text(&host, 0, cx), "beta");
    assert_eq!(text(&host, 1, cx), "beta");
}

/// One bare box in a box of its own: the finder's query field draws the border and the
/// background itself.
struct BareHost(Entity<TextInput>);

impl Render for BareHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().w(px(200.)).child(self.0.clone()))
    }
}

#[gpui::test]
fn a_bare_box_has_the_height_it_was_asked_for_and_no_border_or_background(cx: &mut TestAppContext) {
    cx.update(bind_text_input_keys);
    let (_, cx) = cx.add_visual_window(|_: &mut Window, cx: &mut Context<BareHost>| {
        BareHost(cx.new(|cx| TextInput::new(cx).bare(36., 15.)))
    });
    let bounds = cx.debug_bounds("text-input").expect("the box is drawn");
    assert_eq!(bounds.size.height, px(36.));
    // The default box paints a border and a background quad; a bare one paints neither.
    let border = gpui::Hsla::from(gpui::rgb(0x2e333c));
    let painted = cx.update(|window, _| window.painted_quads());
    assert!(painted.iter().all(|quad| quad.border_color != border));
}

#[gpui::test]
fn a_plain_box_is_30_high_with_a_border(cx: &mut TestAppContext) {
    cx.update(bind_text_input_keys);
    let (_, cx) = cx.add_visual_window(|_: &mut Window, cx: &mut Context<BareHost>| {
        BareHost(cx.new(TextInput::new))
    });
    let bounds = cx.debug_bounds("text-input").expect("the box is drawn");
    assert_eq!(bounds.size.height, px(30.));
    let border = gpui::Hsla::from(gpui::rgb(0x2e333c));
    let painted = cx.update(|window, _| window.painted_quads());
    assert!(painted.iter().any(|quad| quad.border_color == border));
}

/// Which index a click `offset` pixels right of the box's text edge puts the caret at: it types a
/// marker and reads where the marker landed, then removes it.
fn click_index(
    host: &Entity<Host>,
    left: gpui::Pixels,
    offset: f32,
    cx: &mut VisualTestContext,
) -> usize {
    cx.simulate_click(point(left + px(offset), px(15.)), Modifiers::none());
    cx.simulate_input("#");
    let text = text(host, 0, cx);
    let index = text.find('#').expect("the marker was typed");
    cx.simulate_keystrokes("backspace");
    index
}

#[gpui::test]
fn a_click_is_placed_by_the_glyph_middles_measured_from_the_text_start(cx: &mut TestAppContext) {
    let (host, _, cx) = open(cx);
    focus(&host, 0, cx);
    cx.simulate_input("mmmm");
    let left = host.read_with(cx, |h, cx| {
        h.a.read(cx).text_bounds().expect("drawn").left()
    });
    // The first offset at which the click lands after the first, and after the second, glyph.
    let first_change = |from: usize, at_least: usize, cx: &mut VisualTestContext| {
        (from..80)
            .find(|d| click_index(&host, left, *d as f32, cx) >= at_least)
            .expect("a change within 80 px") as f32
    };
    let t1 = first_change(0, 1, cx);
    let t2 = first_change(1, 2, cx);
    let glyph = t2 - t1;
    // The text starts 3 px in: the first glyph's middle is 3 px plus half a glyph from the edge.
    let expected = 3. + glyph / 2.;
    assert!(
        (t1 - expected).abs() <= 1.5,
        "first change at {t1}, expected about {expected} (glyph {glyph})"
    );
    assert_eq!(click_index(&host, left, 3., cx), 0);
}
