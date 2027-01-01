//! The question "Git is not answering. Keep waiting or stop?" in the main window, and the status
//! bar note of a refresh that was stopped. The watchdog's events are fed in by hand: no clock and
//! no Git are needed.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{MainView, REFRESH_STOPPED_NOTE, StartState, open_main_window};
use gitmedussa_core::{SilenceAnswer, SilenceEvent};
use gpui::{TestAppContext, WindowHandle};
use std::cell::RefCell;
use std::rc::Rc;

fn silent(commands: &[&str]) -> SilenceEvent {
    SilenceEvent::Silent {
        commands: commands.iter().map(|c| c.to_string()).collect(),
    }
}

/// The answers the window sent, each with the commands it named.
type Answers = Rc<RefCell<Vec<(SilenceAnswer, Vec<String>)>>>;

struct Window {
    handle: WindowHandle<MainView>,
    answers: Answers,
}

fn open(cx: &mut TestAppContext) -> (Window, &mut VisualTestContext) {
    let handle = common::open_now(cx, |cx| open_main_window(StartState::Welcome, cx));
    let answers = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&answers);
    handle
        .update(cx, |main, _, _| {
            main.set_silence_answer(Rc::new(move |answer, shown| {
                sink.borrow_mut().push((answer, shown.to_vec()))
            }))
        })
        .unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.run_until_parked();
    (Window { handle, answers }, cx)
}

fn say(window: &Window, cx: &mut VisualTestContext, event: SilenceEvent) {
    window
        .handle
        .update(cx, |main, _, cx| main.apply_silence(event, cx))
        .unwrap();
    cx.run_until_parked();
}

fn question(window: &Window, cx: &mut VisualTestContext) -> Vec<String> {
    window
        .handle
        .read_with(cx, |main, _| main.git_question().to_vec())
        .unwrap()
}

#[gpui::test]
fn nothing_is_asked_while_git_answers(cx: &mut TestAppContext) {
    let (_window, cx) = open(cx);
    assert!(cx.debug_bounds("git-prompt").is_none());
}

#[gpui::test]
fn the_question_appears_with_both_choices_when_a_command_is_silent(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    say(&window, cx, silent(&["git log"]));
    assert_eq!(question(&window, cx), ["git log"]);
    let strip = cx
        .debug_bounds("git-prompt")
        .expect("the question is drawn");
    assert!(strip.size.width > gpui::px(0.));
    assert!(cx.debug_bounds("git-prompt-keep").is_some(), "Keep waiting");
    assert!(cx.debug_bounds("git-prompt-stop").is_some(), "Stop");
    assert!(cx.debug_bounds("git-prompt-text").is_some());
}

#[gpui::test]
fn keep_waiting_answers_and_takes_the_question_away(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    say(&window, cx, silent(&["git log"]));
    let keep = cx.debug_bounds("git-prompt-keep").unwrap();
    cx.simulate_click(keep.center(), gpui::Modifiers::none());
    assert_eq!(
        *window.answers.borrow(),
        [(SilenceAnswer::KeepWaiting, vec!["git log".to_string()])],
        "the answer names the command the strip named"
    );
    assert!(question(&window, cx).is_empty());
    assert!(cx.debug_bounds("git-prompt").is_none());
}

#[gpui::test]
fn stop_answers_and_takes_the_question_away(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    say(&window, cx, silent(&["git log", "git for-each-ref"]));
    let stop = cx.debug_bounds("git-prompt-stop").unwrap();
    cx.simulate_click(stop.center(), gpui::Modifiers::none());
    assert_eq!(
        *window.answers.borrow(),
        [(
            SilenceAnswer::Stop,
            vec!["git log".to_string(), "git for-each-ref".to_string()]
        )],
        "the answer names what the strip named"
    );
    assert!(cx.debug_bounds("git-prompt").is_none());
}

#[gpui::test]
fn the_question_goes_by_itself_when_git_answers(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    say(&window, cx, silent(&["git log"]));
    assert!(cx.debug_bounds("git-prompt").is_some());
    say(&window, cx, silent(&[]));
    assert!(question(&window, cx).is_empty());
    assert!(cx.debug_bounds("git-prompt").is_none());
    assert!(window.answers.borrow().is_empty(), "nobody answered");
}

#[gpui::test]
fn a_stopped_refresh_puts_a_note_in_the_status_bar_until_it_is_cleared(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    assert!(cx.debug_bounds("status-note").is_none());
    say(
        &window,
        cx,
        SilenceEvent::RefreshStopped {
            command: "git status".into(),
        },
    );
    let note = window
        .handle
        .read_with(cx, |main, _| main.status_note().map(str::to_string))
        .unwrap();
    assert_eq!(note.as_deref(), Some(REFRESH_STOPPED_NOTE));
    assert!(cx.debug_bounds("status-note").is_some());
    assert!(
        cx.debug_bounds("git-prompt").is_none(),
        "no question for a refresh"
    );
    window
        .handle
        .update(cx, |main, _, cx| main.clear_status_note(cx))
        .unwrap();
    cx.run_until_parked();
    assert!(cx.debug_bounds("status-note").is_none());
}

#[gpui::test]
fn events_that_arrive_on_the_channel_reach_the_window(cx: &mut TestAppContext) {
    let (window, cx) = open(cx);
    let (tx, rx) = futures::channel::mpsc::unbounded();
    window
        .handle
        .update(cx, |main, _, cx| main.watch_git_silence(rx, cx))
        .unwrap();
    tx.unbounded_send(silent(&["git log"])).unwrap();
    cx.run_until_parked();
    assert_eq!(question(&window, cx), ["git log"]);
    tx.unbounded_send(silent(&[])).unwrap();
    cx.run_until_parked();
    assert!(question(&window, cx).is_empty());
}
