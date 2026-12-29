//! The eye on the left panel's rows: it shows on the hovered row of a local or remote branch,
//! stays on a hidden row, and a click on it hides or shows the branch without jumping to its
//! commit. A remote's own row hides or shows all its branches. Tags and stashes get no eye.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use common::oid;
use gitmedussa::{BranchCommand, PanelEvent, PanelView};
use gitmedussa_core::panel::PanelEntry;
use gitmedussa_core::{GitRef, RefKind};
use gpui::{Entity, Modifiers, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

fn refs() -> Vec<GitRef> {
    vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 1, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 3, false),
        git_ref(RefKind::RemoteBranch, "origin/dev", 4, false),
        git_ref(RefKind::Tag, "v1.0", 5, false),
    ]
}

struct Rig {
    view: Entity<PanelView>,
    commands: Rc<RefCell<Vec<BranchCommand>>>,
    events: Rc<RefCell<Vec<PanelEvent>>>,
}

/// A panel with `refs()` and one stash, every section open.
fn loaded(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (view, cx) = cx.add_visual_window(|_, cx| PanelView::new(cx));
    let commands = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let (c, e) = (commands.clone(), events.clone());
    cx.update(|_, app| {
        app.subscribe(&view, move |_, event: &BranchCommand, _| {
            c.borrow_mut().push(event.clone())
        })
        .detach();
        app.subscribe(&view, move |_, event: &PanelEvent, _| {
            e.borrow_mut().push(*event)
        })
        .detach();
    });
    view.update(cx, |v, cx| {
        v.set_refs(&refs(), cx);
        v.set_stashes(
            vec![PanelEntry::stash("stash@{0}".into(), "WIP".into(), oid(7))],
            cx,
        );
    });
    cx.run_until_parked();
    for label in ["REMOTE", "STASHES", "TAGS"] {
        click_label(&view, cx, label);
    }
    (
        Rig {
            view,
            commands,
            events,
        },
        cx,
    )
}

fn index_of(view: &Entity<PanelView>, cx: &mut VisualTestContext, label: &str) -> usize {
    view.read_with(cx, |v, _| {
        v.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    })
}

fn click_label(view: &Entity<PanelView>, cx: &mut VisualTestContext, label: &str) {
    let ix = index_of(view, cx, label);
    let at = cx
        .debug_bounds(Box::leak(format!("lp-row-{ix}").into_boxed_str()))
        .unwrap_or_else(|| panic!("row {label} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn hover(rig: &Rig, cx: &mut VisualTestContext, label: &str) {
    let ix = index_of(&rig.view, cx, label);
    let at = cx
        .debug_bounds(Box::leak(format!("lp-row-{ix}").into_boxed_str()))
        .unwrap_or_else(|| panic!("row {label} is not drawn"))
        .center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

fn eye(rig: &Rig, cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    let ix = index_of(&rig.view, cx, label);
    cx.debug_bounds(Box::leak(format!("lp-eye-{ix}").into_boxed_str()))
}

fn click_eye(rig: &Rig, cx: &mut VisualTestContext, label: &str) {
    let at = eye(rig, cx, label).expect("an eye").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn hidden(names: &[(RefKind, &str)]) -> Vec<(RefKind, String)> {
    names.iter().map(|(k, n)| (*k, n.to_string())).collect()
}

#[gpui::test]
fn the_eye_shows_on_the_hovered_branch_row_only(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    assert!(
        eye(&rig, cx, "main").is_none(),
        "no eye while nothing is hovered"
    );
    hover(&rig, cx, "main");
    assert!(eye(&rig, cx, "main").is_some());
    assert!(eye(&rig, cx, "a").is_none(), "only the hovered row has it");
    hover(&rig, cx, "origin");
    assert!(
        eye(&rig, cx, "origin").is_some(),
        "a remote's own row has one"
    );
    hover(&rig, cx, "dev");
    assert!(
        eye(&rig, cx, "dev").is_some(),
        "a remote branch row has one"
    );
}

#[gpui::test]
fn the_eye_stays_under_a_still_pointer_while_the_rows_are_made_again(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    hover(&rig, cx, "main");
    assert!(eye(&rig, cx, "main").is_some());
    // A refresh with the same refs, and a refresh with one more tag: the rows are flattened
    // again, the row under the pointer is the same row, and the pointer has not moved.
    rig.view.update(cx, |v, cx| v.set_refs(&refs(), cx));
    cx.run_until_parked();
    assert!(
        eye(&rig, cx, "main").is_some(),
        "the eye does not vanish under the pointer"
    );
    let mut more = refs();
    more.push(git_ref(RefKind::Tag, "v2.0", 6, false));
    rig.view.update(cx, |v, cx| v.set_refs(&more, cx));
    cx.run_until_parked();
    assert!(eye(&rig, cx, "main").is_some());
}

#[gpui::test]
fn tags_stashes_and_sections_get_no_eye(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    for label in ["v1.0", "WIP", "LOCAL", "feature"] {
        hover(&rig, cx, label);
        assert!(eye(&rig, cx, label).is_none(), "{label}");
    }
}

#[gpui::test]
fn a_click_on_the_eye_hides_the_branch_and_does_not_jump(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    hover(&rig, cx, "main");
    click_eye(&rig, cx, "main");
    assert_eq!(
        *rig.commands.borrow(),
        [BranchCommand::Hide(git_ref(
            RefKind::LocalBranch,
            "main",
            0,
            true
        ))]
    );
    assert!(
        !rig.events
            .borrow()
            .iter()
            .any(|e| matches!(e, PanelEvent::Jump(_))),
        "the click on the eye is not a click on the row"
    );
}

#[gpui::test]
fn a_hidden_row_is_dimmed_keeps_its_closed_eye_and_a_click_on_it_shows_the_branch(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = loaded(cx);
    rig.view.update(cx, |v, cx| {
        v.set_hidden(&hidden(&[(RefKind::LocalBranch, "feature/a")]), cx)
    });
    cx.run_until_parked();
    let a = index_of(&rig.view, cx, "a");
    assert_eq!(rig.view.read_with(cx, |v, _| v.hidden_count()), 1);
    assert!(rig.view.read_with(cx, |v, _| v.row_hidden(a)));
    assert!(!rig.view.read_with(cx, |v, _| v.row_hidden(a + 1)));
    // The closed eye is there with no pointer over the row.
    assert!(eye(&rig, cx, "a").is_some());
    assert!(eye(&rig, cx, "main").is_none());
    click_eye(&rig, cx, "a");
    assert_eq!(
        *rig.commands.borrow(),
        [BranchCommand::Show(git_ref(
            RefKind::LocalBranch,
            "feature/a",
            1,
            false
        ))]
    );
}

#[gpui::test]
fn a_click_on_a_hidden_branch_row_jumps_nowhere(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    click_label(&rig.view, cx, "main");
    assert_eq!(rig.events.borrow().len(), 1, "a shown branch jumps");
    rig.events.borrow_mut().clear();
    rig.view.update(cx, |v, cx| {
        v.set_hidden(&hidden(&[(RefKind::LocalBranch, "main")]), cx)
    });
    cx.run_until_parked();
    click_label(&rig.view, cx, "main");
    assert!(rig.events.borrow().is_empty());
    assert!(rig.commands.borrow().is_empty());
}

#[gpui::test]
fn a_remote_row_hides_all_its_branches_and_shows_them_when_all_are_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = loaded(cx);
    hover(&rig, cx, "origin");
    click_eye(&rig, cx, "origin");
    let mut want = vec![
        git_ref(RefKind::RemoteBranch, "origin/dev", 4, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 3, false),
    ];
    let got = match rig.commands.borrow().first() {
        Some(BranchCommand::HideAll(all)) => all.clone(),
        other => panic!("{other:?}"),
    };
    let mut got_sorted = got.clone();
    got_sorted.sort_by(|a, b| a.name.cmp(&b.name));
    want.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(got_sorted, want);
    rig.commands.borrow_mut().clear();
    rig.view.update(cx, |v, cx| {
        v.set_hidden(
            &hidden(&[
                (RefKind::RemoteBranch, "origin/dev"),
                (RefKind::RemoteBranch, "origin/main"),
            ]),
            cx,
        )
    });
    cx.run_until_parked();
    let origin = index_of(&rig.view, cx, "origin");
    assert!(rig.view.read_with(cx, |v, _| v.row_hidden(origin)));
    click_eye(&rig, cx, "origin");
    assert!(matches!(
        rig.commands.borrow().first(),
        Some(BranchCommand::ShowAllOf(all)) if all.len() == 2
    ));
}

#[gpui::test]
fn a_row_under_the_filter_box_counts_the_hidden_branches_and_offers_show_all(
    cx: &mut TestAppContext,
) {
    let (rig, cx) = loaded(cx);
    assert!(
        cx.debug_bounds("lp-hidden-note").is_none(),
        "nothing is hidden"
    );
    assert_eq!(rig.view.read_with(cx, |v, _| v.hidden_note()), None);
    let filter = cx.debug_bounds("lp-filter").expect("the filter box");
    rig.view.update(cx, |v, cx| {
        v.set_hidden(&hidden(&[(RefKind::LocalBranch, "main")]), cx)
    });
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.hidden_note()).as_deref(),
        Some("1 branch hidden")
    );
    let note = cx.debug_bounds("lp-hidden-note").expect("the row is drawn");
    assert_eq!(
        cx.debug_bounds("lp-filter"),
        Some(filter),
        "the box keeps its place"
    );
    let show_all = cx.debug_bounds("lp-show-all").expect("the link");
    assert!(show_all.right() <= note.right() && show_all.left() > note.center().x);
    assert!(note.top() >= filter.bottom());
    rig.view.update(cx, |v, cx| {
        v.set_hidden(
            &hidden(&[
                (RefKind::LocalBranch, "main"),
                (RefKind::RemoteBranch, "origin/dev"),
            ]),
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.hidden_note()).as_deref(),
        Some("2 branches hidden")
    );
    let at = cx.debug_bounds("lp-show-all").expect("the link").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(*rig.commands.borrow(), [BranchCommand::ShowAll]);
    rig.view.update(cx, |v, cx| v.set_hidden(&[], cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("lp-hidden-note").is_none());
    assert_eq!(cx.debug_bounds("lp-filter"), Some(filter));
}
