//! The left panel on its own: sections and counts, folding, the filter box, what a click says,
//! the ahead and behind step (with a stand-in for Git), and a list of 3,000 refs. The panel is the
//! root view of a test window; refs are handed to it with `set_refs`, the way the window does.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gpui::Platform as _;

use common::oid;
use gitmedussa::{
    FilterInput, PanelBackend, PanelEvent, PanelView, TrackingOutcome, TrackingSink,
    bind_filter_keys,
};
use gitmedussa_core::panel::{PanelEntry, PanelRow, RowKind, Section, Tracking, TrackingPolicy};
use gitmedussa_core::{GitRef, RefKind};
use gpui::{
    ClipboardItem, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
};
use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

/// main (checked out), feature/a, feature/b, origin/main, origin/dev, v1.0, v2.0.
fn refs() -> Vec<GitRef> {
    vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 1, false),
        git_ref(RefKind::LocalBranch, "feature/b", 2, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 3, false),
        git_ref(RefKind::RemoteBranch, "origin/dev", 4, false),
        git_ref(RefKind::Tag, "v1.0", 5, false),
        git_ref(RefKind::Tag, "v2.0", 6, false),
    ]
}

/// A stand-in for Git: no remotes beyond `origin`, and a tracking step that is answered at once
/// with a result that fell back to the checked-out branch (or held back, to be answered by hand).
#[derive(Default)]
struct Fake {
    opened: AtomicUsize,
    hold: Mutex<bool>,
    held: Mutex<Vec<TrackingSink>>,
    /// The folders opened and not closed since, as the real backend's cache of handles.
    cached: Mutex<Vec<PathBuf>>,
    /// The remotes `git remote` lists; `origin` when not set.
    remotes: Mutex<Option<Vec<String>>>,
}

impl Fake {
    /// Answers the step that was held first, with a result that fell back.
    fn answer_first_held(&self) {
        let sink = self.held.lock().unwrap().remove(0);
        sink(Ok(Tracking::empty()));
    }
}

impl PanelBackend for Fake {
    fn open(&self, folder: &Path) -> Option<Vec<String>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.cached.lock().unwrap().push(folder.to_path_buf());
        let set = self.remotes.lock().unwrap().clone();
        Some(set.unwrap_or_else(|| vec!["origin".to_string()]))
    }

    fn close(&self, folder: &Path) {
        self.cached.lock().unwrap().retain(|f| f != folder);
    }

    fn start_tracking(
        &self,
        _folder: &Path,
        _checked_out: Option<String>,
        _policy: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        if *self.hold.lock().unwrap() {
            self.held.lock().unwrap().push(sink);
        } else {
            sink(Ok(Tracking::empty()));
        }
        Some(Box::new(()))
    }
}

struct Rig {
    view: Entity<PanelView>,
    fake: Arc<Fake>,
    events: Rc<RefCell<Vec<PanelEvent>>>,
}

fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(bind_filter_keys);
    let fake = Arc::new(Fake::default());
    let backend = Arc::clone(&fake);
    let (view, cx) = cx.add_visual_window(move |_window, cx| {
        let mut view = PanelView::new(cx);
        view.set_backend(backend);
        view
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    cx.update(|_, app| {
        app.subscribe(&view, move |_, event: &PanelEvent, _| {
            sink.borrow_mut().push(*event)
        })
        .detach();
    });
    (Rig { view, fake, events }, cx)
}

/// A panel for the repository `/work/one` that has been given `refs()` and has settled.
fn loaded(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = open(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    (rig, cx)
}

fn rows(rig: &Rig, cx: &mut VisualTestContext) -> Vec<PanelRow> {
    rig.view.read_with(cx, |v, _| v.rows().to_vec())
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rows(rig, cx).into_iter().map(|r| r.label).collect()
}

fn index_of(rig: &Rig, cx: &mut VisualTestContext, label: &str) -> usize {
    rows(rig, cx)
        .iter()
        .position(|r| r.label == label)
        .unwrap_or_else(|| panic!("no row {label}"))
}

fn click_row(rig: &Rig, cx: &mut VisualTestContext, label: &str) {
    let ix = index_of(rig, cx, label);
    let at = cx
        .debug_bounds(Box::leak(format!("lp-row-{ix}").into_boxed_str()))
        .unwrap_or_else(|| panic!("row {label} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn section(rows: &[PanelRow], which: Section) -> PanelRow {
    rows.iter()
        .find(|r| r.kind == RowKind::Section(which))
        .cloned()
        .expect("a section row")
}

#[gpui::test]
fn the_four_sections_show_their_real_counts(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    let rows = rows(&rig, cx);
    let sections: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.kind, RowKind::Section(_)))
        .map(|r| (r.label.as_str(), r.count))
        .collect();
    assert_eq!(
        sections,
        [
            ("LOCAL", Some(3)),
            ("REMOTE", Some(2)),
            ("STASHES", Some(0)),
            ("TAGS", Some(2))
        ]
    );
    let counts = rig.view.read_with(cx, |v, _| v.counts());
    assert_eq!((counts.local, counts.remote, counts.tags), (3, 2, 2));
    // The chips are drawn: the first row is the Local section.
    assert!(cx.debug_bounds("lp-row-0").is_some());
}

#[gpui::test]
fn on_first_open_local_is_open_with_its_folders_and_the_rest_is_folded(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "a", "b", "main", "REMOTE", "STASHES", "TAGS"
        ]
    );
    let rows = rows(&rig, cx);
    assert_eq!(section(&rows, Section::Local).open, Some(true));
    for folded in [Section::Remote, Section::Stashes, Section::Tags] {
        assert_eq!(section(&rows, folded).open, Some(false));
    }
}

#[gpui::test]
fn a_click_on_a_section_header_folds_and_opens_it(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "TAGS");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "a", "b", "main", "REMOTE", "STASHES", "TAGS", "v2.0", "v1.0"
        ]
    );
    click_row(&rig, cx, "LOCAL");
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "REMOTE", "STASHES", "TAGS", "v2.0", "v1.0"]
    );
    click_row(&rig, cx, "TAGS");
    click_row(&rig, cx, "LOCAL");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "a", "b", "main", "REMOTE", "STASHES", "TAGS"
        ]
    );
}

#[gpui::test]
fn a_click_on_a_folder_or_a_remote_group_folds_or_opens_it_and_jumps_nowhere(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "feature");
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "feature", "main", "REMOTE", "STASHES", "TAGS"]
    );
    click_row(&rig, cx, "REMOTE");
    click_row(&rig, cx, "origin");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "main", "REMOTE", "origin", "STASHES", "TAGS"
        ]
    );
    assert!(rig.events.borrow().is_empty(), "folding is not a jump");
}

#[gpui::test]
fn a_double_click_folds_once_only(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    let ix = index_of(&rig, cx, "feature");
    let at = cx
        .debug_bounds(Box::leak(format!("lp-row-{ix}").into_boxed_str()))
        .unwrap()
        .center();
    let press = |click_count: usize| MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count,
        first_mouse: false,
    };
    let release = |click_count: usize| MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count,
    };
    cx.simulate_event(press(1));
    cx.simulate_event(release(1));
    cx.simulate_event(press(2));
    cx.simulate_event(release(2));
    cx.run_until_parked();
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "feature", "main", "REMOTE", "STASHES", "TAGS"]
    );
}

#[gpui::test]
fn what_the_user_folded_survives_a_change_of_refs(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "feature");
    click_row(&rig, cx, "TAGS");
    let mut more = refs();
    more.push(git_ref(RefKind::LocalBranch, "feature/c", 7, false));
    more.push(git_ref(RefKind::Tag, "v3.0", 8, false));
    rig.view.update(cx, |v, cx| v.set_refs(&more, cx));
    cx.run_until_parked();
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "main", "REMOTE", "STASHES", "TAGS", "v3.0", "v2.0", "v1.0"
        ]
    );
}

#[gpui::test]
fn folding_is_remembered_per_repository_while_the_program_runs(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "LOCAL");
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/two")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert_eq!(
        labels(&rig, cx)[1],
        "feature",
        "the other repository starts as new"
    );
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert_eq!(labels(&rig, cx), ["LOCAL", "REMOTE", "STASHES", "TAGS"]);
}

#[gpui::test]
fn the_checked_out_branch_has_the_tick_and_no_other_row_has(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    let main = index_of(&rig, cx, "main");
    for ix in 0..rows(&rig, cx).len() {
        let selector: &'static str = Box::leak(format!("lp-tick-{ix}").into_boxed_str());
        assert_eq!(cx.debug_bounds(selector).is_some(), ix == main, "row {ix}");
    }
    assert!(rows(&rig, cx)[main].is_checked_out);
}

#[gpui::test]
fn a_detached_head_is_the_first_row_of_local_with_the_tick(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let detached = vec![
        git_ref(RefKind::Head, "HEAD", 9, false),
        git_ref(RefKind::LocalBranch, "main", 0, false),
    ];
    rig.view.update(cx, |v, cx| v.set_refs(&detached, cx));
    cx.run_until_parked();
    let rows = rows(&rig, cx);
    assert_eq!(rows[1].kind, RowKind::DetachedHead);
    assert!(rows[1].label.starts_with("HEAD (detached at "));
    assert!(cx.debug_bounds("lp-tick-1").is_some());
    assert_eq!(rows[0].count, Some(1), "the detached HEAD is not counted");
    click_row(&rig, cx, &rows[1].label);
    assert_eq!(*rig.events.borrow(), [PanelEvent::Jump(oid(9))]);
}

#[gpui::test]
fn a_click_on_a_branch_a_remote_branch_and_a_tag_says_which_commit(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "REMOTE");
    click_row(&rig, cx, "TAGS");
    rig.events.borrow_mut().clear();
    click_row(&rig, cx, "main");
    click_row(&rig, cx, "a");
    click_row(&rig, cx, "dev");
    click_row(&rig, cx, "v2.0");
    assert_eq!(
        *rig.events.borrow(),
        [
            PanelEvent::Jump(oid(0)),
            PanelEvent::Jump(oid(1)),
            PanelEvent::Jump(oid(4)),
            PanelEvent::Jump(oid(6)),
        ]
    );
}

#[gpui::test]
fn a_stash_row_draws_and_clicks_like_the_others(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    rig.view.update(cx, |v, cx| {
        v.set_stashes(
            vec![
                PanelEntry::stash("stash@{0}".into(), "WIP on main".into(), oid(8)),
                PanelEntry::stash("stash@{1}".into(), "On feature: try".into(), oid(1)),
            ],
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(section(&rows(&rig, cx), Section::Stashes).count, Some(2));
    click_row(&rig, cx, "STASHES");
    rig.events.borrow_mut().clear();
    click_row(&rig, cx, "WIP on main");
    assert_eq!(*rig.events.borrow(), [PanelEvent::Jump(oid(8))]);
    // A refresh of the refs keeps the stashes.
    rig.view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    assert_eq!(section(&rows(&rig, cx), Section::Stashes).count, Some(2));
}

fn focus_filter(cx: &mut VisualTestContext) {
    let at = cx
        .debug_bounds("lp-filter")
        .expect("the filter box")
        .center();
    cx.simulate_click(at, Modifiers::none());
}

#[gpui::test]
fn typing_in_the_filter_keeps_the_matches_forces_folders_open_and_keeps_the_totals(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = loaded(cx);
    click_row(&rig, cx, "feature");
    focus_filter(cx);
    cx.simulate_input("FEAT");
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.filter_text().to_string()),
        "FEAT"
    );
    // The folder that was folded is open again, since it holds the matches.
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL",
            "feature",
            "a",
            "b",
            "REMOTE",
            "No matches",
            "STASHES",
            "No matches",
            "TAGS",
            "No matches"
        ]
    );
    let rows = rows(&rig, cx);
    assert_eq!(section(&rows, Section::Local).count, Some(3), "totals stay");
    assert_eq!(section(&rows, Section::Tags).count, Some(2));
}

#[gpui::test]
fn the_filter_and_the_scroll_survive_a_change_of_refs(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let mut many = refs();
    for i in 0..80 {
        many.push(git_ref(
            RefKind::LocalBranch,
            &format!("topic-{i:02}"),
            1,
            false,
        ));
    }
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&many, cx);
    });
    cx.run_until_parked();
    let offset = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.view.read_with(cx, |v, _| {
            f32::from(v.scroll_handle().0.borrow().base_handle.offset().y)
        })
    };
    rig.view.read_with(cx, |v, _| {
        v.scroll_handle()
            .0
            .borrow()
            .base_handle
            .set_offset(gpui::point(gpui::px(0.), gpui::px(-100.)));
    });
    // A refresh brings one more branch.
    many.push(git_ref(RefKind::LocalBranch, "topic-99", 2, false));
    rig.view.update(cx, |v, cx| v.set_refs(&many, cx));
    cx.run_until_parked();
    assert_eq!(offset(&rig, cx), -100., "the scroll stays");
    focus_filter(cx);
    cx.simulate_input("topic-9");
    many.push(git_ref(RefKind::LocalBranch, "topic-98", 2, false));
    rig.view.update(cx, |v, cx| v.set_refs(&many, cx));
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.filter_text().to_string()),
        "topic-9"
    );
    let shown = labels(&rig, cx);
    assert!(shown.iter().any(|l| l == "topic-98"), "{shown:?}");
    assert!(!shown.iter().any(|l| l == "topic-00"), "{shown:?}");
}

#[gpui::test]
fn the_filter_looks_across_all_sections(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    focus_filter(cx);
    cx.simulate_input("v1");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL",
            "No matches",
            "REMOTE",
            "No matches",
            "STASHES",
            "No matches",
            "TAGS",
            "v1.0"
        ]
    );
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("origin");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL",
            "No matches",
            "REMOTE",
            "origin",
            "dev",
            "main",
            "STASHES",
            "No matches",
            "TAGS",
            "No matches"
        ]
    );
}

#[gpui::test]
fn escape_clears_the_text_first_and_gives_the_keyboard_back_second(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    focus_filter(cx);
    cx.simulate_input("feat");
    cx.simulate_keystrokes("escape");
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.filter_text().to_string()),
        ""
    );
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "a", "b", "main", "REMOTE", "STASHES", "TAGS"
        ]
    );
    assert!(
        rig.events.borrow().is_empty(),
        "the first Escape only clears"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(*rig.events.borrow(), [PanelEvent::ReleaseFocus]);
}

#[gpui::test]
fn the_filter_box_edits_like_a_text_field(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let input: Entity<FilterInput> = rig.view.read_with(cx, |v, _| v.input());
    let text = |cx: &mut VisualTestContext| input.read_with(cx, |i, _| i.text().to_string());
    focus_filter(cx);
    cx.simulate_input("abc");
    assert_eq!(text(cx), "abc");
    cx.simulate_keystrokes("left backspace");
    assert_eq!(text(cx), "ac");
    cx.simulate_keystrokes("home delete");
    assert_eq!(text(cx), "c");
    cx.simulate_keystrokes("end");
    cx.simulate_input("de");
    cx.simulate_keystrokes("shift-left shift-left");
    cx.simulate_input("X");
    assert_eq!(text(cx), "cX");
    cx.simulate_keystrokes("right");
    cx.simulate_keystrokes("shift-home");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(cx), "");
    cx.platform().write_clipboard(
        gpui::ClipboardKind::Standard,
        ClipboardItem::new_string("pasted".to_string()),
    );
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(text(cx), "pasted");
    cx.simulate_keystrokes("secondary-a secondary-c");
    assert_eq!(
        cx.platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|c| c.text())
            .as_deref(),
        Some("pasted")
    );
    cx.simulate_keystrokes("secondary-x");
    assert_eq!(text(cx), "");
    assert_eq!(
        cx.platform()
            .read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|c| c.text())
            .as_deref(),
        Some("pasted")
    );
}

#[gpui::test]
fn the_ahead_and_behind_step_starts_after_the_refs_were_drawn(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
        assert!(v.tracking_log().is_empty(), "not before the first draw");
    });
    cx.run_until_parked();
    let log = rig.view.read_with(cx, |v, _| v.tracking_log().to_vec());
    assert_eq!(log.len(), 1);
    assert!(log[0].1, "the panel had been drawn with the refs");
    assert!(matches!(log[0].0, TrackingPolicy::Auto { .. }));
}

/// A step that fell back to the checked-out branch is not remembered: the next refresh tries the
/// batched count again (the session's cached counts make each try go further).
#[gpui::test]
fn a_step_that_fell_back_is_tried_in_batches_again_on_the_next_refresh(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    let policies = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.view.read_with(cx, |v, _| {
            v.tracking_log().iter().map(|l| l.0).collect::<Vec<_>>()
        })
    };
    // Every step of the stand-in falls back.
    assert!(matches!(
        policies(&rig, cx)[..],
        [TrackingPolicy::Auto { .. }]
    ));
    rig.view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    rig.view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    assert!(matches!(
        policies(&rig, cx)[..],
        [
            TrackingPolicy::Auto { .. },
            TrackingPolicy::Auto { .. },
            TrackingPolicy::Auto { .. }
        ]
    ));
    // Opening it again after another repository, the same.
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/two")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert!(matches!(policies(&rig, cx)[4], TrackingPolicy::Auto { .. }));
}

#[gpui::test]
fn a_result_that_arrives_after_a_newer_model_is_dropped(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    *rig.fake.hold.lock().unwrap() = true;
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    rig.view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    // The first step answers late: its result is not the newer model's.
    rig.fake.answer_first_held();
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.tracking_outcome()),
        TrackingOutcome::Waiting
    );
    // The newer model's own answer is used.
    rig.fake.answer_first_held();
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.tracking_outcome()),
        TrackingOutcome::Counted
    );
}

#[gpui::test]
fn three_thousand_refs_cost_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let many: Vec<GitRef> = (0..3000)
        .map(|n| git_ref(RefKind::LocalBranch, &format!("branch-{n:04}"), n, n == 7))
        .collect();
    rig.view.update(cx, |v, cx| v.set_refs(&many, cx));
    cx.run_until_parked();
    assert_eq!(rows(&rig, cx).len(), 3000 + 4);
    assert!(cx.debug_bounds("lp-row-5").is_some());
    assert!(
        cx.debug_bounds("lp-row-200").is_none(),
        "only visible rows are built"
    );
    let drawn = (0..3004)
        .filter(|ix| {
            let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
            cx.debug_bounds(selector).is_some()
        })
        .count();
    assert!((10..=60).contains(&drawn), "{drawn} rows drawn");
}

/// Branches with accents, CJK and an emoji in their names, and one plain one.
fn multibyte_refs() -> Vec<GitRef> {
    vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "café-menu", 1, false),
        git_ref(RefKind::LocalBranch, "日本語-docs", 2, false),
        git_ref(RefKind::LocalBranch, "🚀launch", 3, false),
    ]
}

#[gpui::test]
fn the_filter_matches_accented_letters_cjk_and_an_emoji_and_edits_them_whole(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&multibyte_refs(), cx);
    });
    cx.run_until_parked();
    let local = |rig: &Rig, cx: &mut VisualTestContext| -> Vec<String> {
        let all = labels(rig, cx);
        let from = all.iter().position(|l| l == "LOCAL").unwrap() + 1;
        let to = all.iter().position(|l| l == "REMOTE").unwrap();
        all[from..to].to_vec()
    };
    let input: Entity<FilterInput> = rig.view.read_with(cx, |v, _| v.input());
    let text = |cx: &mut VisualTestContext| input.read_with(cx, |i, _| i.text().to_string());
    focus_filter(cx);
    // Accented letters, also in capitals.
    cx.simulate_input("CAFÉ");
    assert_eq!(text(cx), "CAFÉ");
    assert_eq!(local(&rig, cx), ["café-menu"]);
    cx.simulate_keystrokes("secondary-a backspace");
    // Chinese and Japanese characters (three bytes each).
    cx.simulate_input("本語");
    assert_eq!(local(&rig, cx), ["日本語-docs"]);
    // One backspace removes one character, not one byte.
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(cx), "本");
    assert_eq!(local(&rig, cx), ["日本語-docs"]);
    cx.simulate_keystrokes("secondary-a backspace");
    // An emoji (four bytes, two UTF-16 units), then more text after it.
    cx.simulate_input("🚀");
    assert_eq!(local(&rig, cx), ["🚀launch"]);
    cx.simulate_input("lau");
    cx.simulate_keystrokes("left left left");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(cx), "lau");
    assert_eq!(local(&rig, cx), ["🚀launch"]);
}

#[gpui::test]
fn a_huge_paste_into_the_filter_is_cut_to_256_characters(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    focus_filter(cx);
    cx.platform().write_clipboard(
        gpui::ClipboardKind::Standard,
        ClipboardItem::new_string("é".repeat(100_000)),
    );
    cx.simulate_keystrokes("secondary-v");
    let text = rig.view.read_with(cx, |v, _| v.filter_text().to_string());
    assert_eq!(text.chars().count(), 256);
    let input: Entity<FilterInput> = rig.view.read_with(cx, |v, _| v.input());
    assert_eq!(input.read_with(cx, |i, _| i.text().chars().count()), 256);
}

#[gpui::test]
fn the_section_count_chips_are_22_wide_as_in_the_mockup(cx: &mut TestAppContext) {
    let (_rig, cx) = loaded(cx);
    let width = cx.debug_bounds("lp-count-0").map(|b| b.size.width);
    assert_eq!(width, Some(gpui::px(22.)));
}

fn cached(rig: &Rig) -> Vec<PathBuf> {
    rig.fake.cached.lock().unwrap().clone()
}

#[gpui::test]
fn the_repository_handle_is_let_go_when_the_repository_closes(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    assert_eq!(cached(&rig), [PathBuf::from("/work/one")]);
    rig.view.update(cx, |v, cx| v.set_repository(None, cx));
    cx.run_until_parked();
    assert_eq!(cached(&rig), Vec::<PathBuf>::new());
}

#[gpui::test]
fn the_handle_is_let_go_when_another_repository_replaces_it(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/two")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert_eq!(cached(&rig), [PathBuf::from("/work/two")]);
}

#[gpui::test]
fn a_repository_that_finished_opening_after_it_was_replaced_is_let_go_at_once(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = open(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
        // The opening is still running on its thread when the user moves on.
        v.set_repository(Some(PathBuf::from("/work/two")), cx);
    });
    cx.run_until_parked();
    assert_eq!(cached(&rig), Vec::<PathBuf>::new());
}

#[gpui::test]
fn closing_and_opening_the_same_folder_keeps_one_handle(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert_eq!(cached(&rig), [PathBuf::from("/work/one")]);
}

#[gpui::test]
fn remote_names_that_change_nothing_do_not_build_the_model_again(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    // The refs have origin/main and origin/dev, and `origin` is the one remote.
    assert_eq!(rig.view.read_with(cx, |v, _| v.model_builds()), 1);
    // The step that needs the opened repository still starts, after a drawn frame.
    assert_eq!(rig.view.read_with(cx, |v, _| v.tracking_log().len()), 1);
    click_row(&rig, cx, "REMOTE");
    assert!(rows(&rig, cx).iter().any(|r| r.label == "origin"));
}

#[gpui::test]
fn remote_names_that_change_the_groups_build_the_model_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    // A remote without branches gets a group, so the first model was not the final one.
    *rig.fake.remotes.lock().unwrap() = Some(vec!["origin".to_string(), "spare".to_string()]);
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs(), cx);
    });
    cx.run_until_parked();
    assert_eq!(rig.view.read_with(cx, |v, _| v.model_builds()), 2);
    click_row(&rig, cx, "REMOTE");
    assert!(rows(&rig, cx).iter().any(|r| r.label == "spare"));
    assert_eq!(rig.view.read_with(cx, |v, _| v.tracking_log().len()), 1);
}

#[gpui::test]
fn a_remote_with_a_slash_in_its_name_builds_the_model_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    *rig.fake.remotes.lock().unwrap() = Some(vec!["my/fork".to_string()]);
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::RemoteBranch, "my/fork/dev", 1, false),
    ];
    rig.view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(&refs, cx);
    });
    cx.run_until_parked();
    assert_eq!(rig.view.read_with(cx, |v, _| v.model_builds()), 2);
    click_row(&rig, cx, "REMOTE");
    let labels = labels(&rig, cx);
    assert!(labels.iter().any(|l| l == "my/fork"), "{labels:?}");
}
