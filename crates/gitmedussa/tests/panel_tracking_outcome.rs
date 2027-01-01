//! What the left panel says about its ahead and behind step: waiting, counted (the result may hold
//! no branch at all), or failed. The bench reads it to time the counts. A stand-in for Git answers
//! the step at once, with an error, or is held back and answered by hand.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use common::oid;
use gitmedussa::{PanelBackend, PanelView, TrackingOutcome, TrackingSink, bind_filter_keys};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{Error, GitRef, RefKind};
use gpui::{Entity, TestAppContext};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
enum Answer {
    Counts,
    Error,
    Held,
}

struct Fake {
    answer: Mutex<Answer>,
    held: Mutex<Vec<TrackingSink>>,
}

impl PanelBackend for Fake {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _folder: &Path,
        _checked_out: Option<String>,
        _policy: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        match *self.answer.lock().unwrap() {
            Answer::Counts => sink(Ok(Tracking::empty())),
            Answer::Error => sink(Err(Error::GitIo {
                command: "git for-each-ref".to_string(),
                detail: "fatal".to_string(),
            })),
            Answer::Held => self.held.lock().unwrap().push(sink),
        }
        Some(Box::new(()))
    }
}

fn refs() -> Vec<GitRef> {
    vec![GitRef {
        kind: RefKind::LocalBranch,
        name: "main".to_string(),
        target: oid(0),
        is_checked_out: true,
    }]
}

fn open(
    cx: &mut TestAppContext,
    answer: Answer,
) -> (Entity<PanelView>, Arc<Fake>, &mut VisualTestContext) {
    cx.update(bind_filter_keys);
    let fake = Arc::new(Fake {
        answer: Mutex::new(answer),
        held: Mutex::new(Vec::new()),
    });
    let backend = Arc::clone(&fake);
    let (view, cx) = cx.add_visual_window(move |_window, cx| {
        let mut view = PanelView::new(cx);
        view.set_backend(backend);
        view
    });
    (view, fake, cx)
}

fn outcome(view: &Entity<PanelView>, cx: &mut VisualTestContext) -> TrackingOutcome {
    view.read_with(cx, |v, _| v.tracking_outcome())
}

fn show(view: &Entity<PanelView>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_panel_with_no_step_yet_is_waiting(cx: &mut TestAppContext) {
    let (view, _fake, cx) = open(cx, Answer::Counts);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
    view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx)
    });
    cx.run_until_parked();
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
}

#[gpui::test]
fn a_step_that_ended_with_a_result_is_counted_even_when_no_branch_has_an_upstream(
    cx: &mut TestAppContext,
) {
    let (view, _fake, cx) = open(cx, Answer::Counts);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
    assert!(view.read_with(cx, |v, _| v.tracking().is_empty()));
}

#[gpui::test]
fn a_step_that_failed_is_failed_and_the_view_is_told_so(cx: &mut TestAppContext) {
    let (view, _fake, cx) = open(cx, Answer::Error);
    let notified = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let count = notified.clone();
    cx.update(|_, app| {
        app.observe(&view, move |_, _| count.set(count.get() + 1))
            .detach();
    });
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Failed);
    // The last notification is the failure's: an observer that waits for the outcome hears it.
    let heard = notified.get();
    assert!(heard > 0);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(notified.get(), heard + 1);
}

#[gpui::test]
fn a_step_still_running_is_waiting_until_it_is_answered(cx: &mut TestAppContext) {
    let (view, fake, cx) = open(cx, Answer::Held);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
    let sink = fake.held.lock().unwrap().remove(0);
    sink(Ok(Tracking::empty()));
    cx.run_until_parked();
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
}

#[gpui::test]
fn new_refs_and_a_new_repository_start_the_wait_again(cx: &mut TestAppContext) {
    let (view, fake, cx) = open(cx, Answer::Counts);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
    *fake.answer.lock().unwrap() = Answer::Held;
    view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
    view.update(cx, |v, cx| v.set_repository(None, cx));
    cx.run_until_parked();
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
}

#[gpui::test]
fn a_new_model_is_waiting_at_once_not_only_after_the_next_draw(cx: &mut TestAppContext) {
    let (view, fake, cx) = open(cx, Answer::Counts);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
    *fake.answer.lock().unwrap() = Answer::Held;
    view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    // No frame was drawn since: the old count must not be read as the new model's.
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
}

#[gpui::test]
fn clearing_the_repository_forgets_the_outcome_at_once(cx: &mut TestAppContext) {
    let (view, _fake, cx) = open(cx, Answer::Counts);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
    view.update(cx, |v, cx| v.set_repository(None, cx));
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
}

#[gpui::test]
fn reopening_another_repository_forgets_the_outcome_at_once(cx: &mut TestAppContext) {
    let (view, _fake, cx) = open(cx, Answer::Error);
    show(&view, cx);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Failed);
    view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/two")), cx)
    });
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
}
