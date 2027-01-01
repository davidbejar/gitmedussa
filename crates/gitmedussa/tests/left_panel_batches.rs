//! The left panel while the ahead and behind counts arrive batch by batch: a branch shows its
//! counts as soon as its batch is in, a branch still waiting shows what a branch not counted
//! shows (nothing), the outcome waits for the last result, a failure keeps what arrived, a
//! result of an older model is not used, and the step is told which branches are in view, again
//! when the list scrolls, without being started again.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use common::oid;
use gitmedussa::{PanelBackend, PanelView, TrackingOutcome, TrackingSink, bind_filter_keys};
use gitmedussa_core::panel::{
    AheadBehind, PanelRow, Tracking, TrackingMode, TrackingPolicy, UpstreamState,
};
use gitmedussa_core::{Error, GitRef, RefKind};
use gpui::{Entity, TestAppContext, px};
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A stand-in for Git that keeps every sink, so the test answers by hand, and records what the
/// panel tells it about the branches in view.
#[derive(Default)]
struct Held {
    sinks: Mutex<Vec<TrackingSink>>,
    focus: Mutex<Vec<Vec<String>>>,
}

impl PanelBackend for Held {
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
        self.sinks.lock().unwrap().push(sink);
        Some(Box::new(()))
    }

    fn focus_tracking(&self, _folder: &Path, branches: Vec<String>) {
        self.focus.lock().unwrap().push(branches);
    }
}

impl Held {
    /// Sends `result` through the sink of step `n` (0 is the first).
    fn send(&self, n: usize, result: gitmedussa_core::Result<Tracking>) {
        let sinks = self.sinks.lock().unwrap();
        (sinks[n])(result);
    }

    fn steps(&self) -> usize {
        self.sinks.lock().unwrap().len()
    }

    fn last_focus(&self) -> Vec<String> {
        self.focus
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default()
    }
}

/// `main` (checked out) and `b000` .. `b{n-1}`.
fn refs(n: u32) -> Vec<GitRef> {
    let mut refs = vec![GitRef {
        kind: RefKind::LocalBranch,
        name: "main".to_string(),
        target: oid(0),
        is_checked_out: true,
    }];
    refs.extend((0..n).map(|b| GitRef {
        kind: RefKind::LocalBranch,
        name: format!("b{b:03}"),
        target: oid(b + 1),
        is_checked_out: false,
    }));
    refs
}

fn open(cx: &mut TestAppContext) -> (Entity<PanelView>, Arc<Held>, &mut VisualTestContext) {
    cx.update(bind_filter_keys);
    let held = Arc::new(Held::default());
    let backend = Arc::clone(&held);
    let (view, cx) = cx.add_visual_window(move |_window, cx| {
        let mut view = PanelView::new(cx);
        view.set_backend(backend);
        view
    });
    (view, held, cx)
}

fn show(view: &Entity<PanelView>, n: u32, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(n), cx);
    });
    cx.run_until_parked();
}

fn counts(ahead: u32, behind: u32) -> UpstreamState {
    UpstreamState::Counts(AheadBehind { ahead, behind })
}

fn tracking(states: &[(&str, UpstreamState)], complete: bool) -> Tracking {
    let states: HashMap<String, UpstreamState> =
        states.iter().map(|(b, s)| (b.to_string(), *s)).collect();
    Tracking::from_states(TrackingMode::All, states, complete)
}

fn row(view: &Entity<PanelView>, name: &str, cx: &mut VisualTestContext) -> PanelRow {
    view.read_with(cx, |v, _| {
        v.rows()
            .iter()
            .find(|r| r.full_name.as_deref() == Some(name))
            .cloned()
            .expect("a row")
    })
}

fn outcome(view: &Entity<PanelView>, cx: &mut VisualTestContext) -> TrackingOutcome {
    view.read_with(cx, |v, _| v.tracking_outcome())
}

#[gpui::test]
fn counts_show_as_their_batch_arrives_and_the_outcome_waits_for_the_last(cx: &mut TestAppContext) {
    let (view, held, cx) = open(cx);
    show(&view, 3, cx);
    assert_eq!(held.steps(), 1);
    // The listing settled main; b000 and b001 wait for their batch.
    held.send(
        0,
        Ok(tracking(
            &[
                ("main", counts(0, 0)),
                ("b000", UpstreamState::NotCounted),
                ("b001", UpstreamState::NotCounted),
            ],
            false,
        )),
    );
    cx.run_until_parked();
    assert_eq!(
        row(&view, "main", cx).ahead_behind,
        Some(AheadBehind {
            ahead: 0,
            behind: 0
        })
    );
    assert_eq!(
        row(&view, "b000", cx).ahead_behind,
        None,
        "waiting shows nothing"
    );
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
    // The first batch.
    held.send(
        0,
        Ok(tracking(
            &[
                ("main", counts(0, 0)),
                ("b000", counts(2, 1)),
                ("b001", UpstreamState::NotCounted),
            ],
            false,
        )),
    );
    cx.run_until_parked();
    assert_eq!(
        row(&view, "b000", cx).ahead_behind,
        Some(AheadBehind {
            ahead: 2,
            behind: 1
        })
    );
    assert_eq!(row(&view, "b001", cx).ahead_behind, None);
    assert_eq!(outcome(&view, cx), TrackingOutcome::Waiting);
    // The last.
    held.send(
        0,
        Ok(tracking(
            &[
                ("main", counts(0, 0)),
                ("b000", counts(2, 1)),
                ("b001", counts(0, 4)),
            ],
            true,
        )),
    );
    cx.run_until_parked();
    assert_eq!(
        row(&view, "b001", cx).ahead_behind,
        Some(AheadBehind {
            ahead: 0,
            behind: 4
        })
    );
    assert_eq!(outcome(&view, cx), TrackingOutcome::Counted);
}

#[gpui::test]
fn a_failure_after_some_batches_keeps_their_counts_and_says_failed(cx: &mut TestAppContext) {
    let (view, held, cx) = open(cx);
    show(&view, 3, cx);
    held.send(
        0,
        Ok(tracking(
            &[("b000", counts(1, 0)), ("b001", UpstreamState::NotCounted)],
            false,
        )),
    );
    held.send(
        0,
        Err(Error::GitIo {
            command: "git for-each-ref".to_string(),
            detail: "fatal".to_string(),
        }),
    );
    cx.run_until_parked();
    assert_eq!(outcome(&view, cx), TrackingOutcome::Failed);
    assert_eq!(
        row(&view, "b000", cx).ahead_behind,
        Some(AheadBehind {
            ahead: 1,
            behind: 0
        })
    );
    assert_eq!(row(&view, "b001", cx).ahead_behind, None);
}

#[gpui::test]
fn a_batch_of_an_older_model_is_not_used(cx: &mut TestAppContext) {
    let (view, held, cx) = open(cx);
    show(&view, 3, cx);
    // A refresh: new refs, a new model, a new step.
    view.update(cx, |v, cx| v.set_refs(&refs(4), cx));
    cx.run_until_parked();
    assert_eq!(held.steps(), 2);
    held.send(0, Ok(tracking(&[("b000", counts(9, 9))], false)));
    cx.run_until_parked();
    assert_eq!(row(&view, "b000", cx).ahead_behind, None);
    held.send(1, Ok(tracking(&[("b000", counts(1, 1))], false)));
    cx.run_until_parked();
    assert_eq!(
        row(&view, "b000", cx).ahead_behind,
        Some(AheadBehind {
            ahead: 1,
            behind: 1
        })
    );
}

#[gpui::test]
fn the_step_hears_the_branches_in_view_and_again_after_a_scroll_without_a_restart(
    cx: &mut TestAppContext,
) {
    let (view, held, cx) = open(cx);
    show(&view, 200, cx);
    assert_eq!(held.steps(), 1);
    let first = held.last_focus();
    // The branches sort by name: main is far below (it is counted first anyway).
    assert!(first.contains(&"b000".to_string()), "{first:?}");
    assert!(!first.contains(&"b150".to_string()), "{first:?}");
    assert!(first.len() < 60, "only the rows in view: {}", first.len());
    // Scroll down to about row 150.
    view.update(cx, |v, cx| {
        let base = v.scroll_handle().0.borrow().base_handle.clone();
        base.set_offset(gpui::point(px(0.), px(-28. * 150.)));
        cx.notify();
    });
    cx.run_until_parked();
    let after = held.last_focus();
    assert!(after.contains(&"b150".to_string()), "{after:?}");
    assert!(!after.contains(&"b000".to_string()), "{after:?}");
    assert_eq!(held.steps(), 1, "a scroll does not start the step again");
    // Nothing moved: no new word to the step.
    let told = held.focus.lock().unwrap().len();
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(held.focus.lock().unwrap().len(), told);
}
