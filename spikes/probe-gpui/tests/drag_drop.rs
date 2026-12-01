//! The probe's one test-first behaviour: dragging a commit row onto another row.
//!
//! Runs on GPUI's headless `TestPlatform` (`gpui` feature `test-support`): real GPUI element tree,
//! layout, hit-testing and event dispatch, with simulated platform input and no GPU rendering.

use gpui::{point, px, Modifiers, MouseButton, TestAppContext};
use probe_core::history::{CommitRecord, ObjectId, RefKind, RefName};
use probe_core::snapshot::Snapshot;
use probe_gpui::app::ProbeView;

/// A linear history of 30 commits; row 2 carries the branch `topic`, row 5 the branch `main`.
fn snapshot() -> &'static Snapshot {
    let id = |n: u8| ObjectId::from_bytes(&[n + 1; 20]).unwrap();
    let records = (0..30u8).map(|n| CommitRecord {
        id: id(n),
        parents: if n < 29 { vec![id(n + 1)] } else { vec![] },
        author_name: "Ada Okafor".into(),
        author_email: "ada@example.com".into(),
        author_time: 1_700_000_000 - n as i64 * 3600,
        author_tz_minutes: 60,
        subject: format!("Commit {n}"),
        refs: match n {
            2 => vec![RefName {
                kind: RefKind::LocalBranch,
                name: "topic".into(),
                is_head: false,
            }],
            5 => vec![RefName {
                kind: RefKind::LocalBranch,
                name: "main".into(),
                is_head: true,
            }],
            _ => vec![],
        },
    });
    Snapshot::from_records(records).into_static()
}

#[gpui::test]
fn dragging_a_row_onto_another_opens_the_drop_menu_and_escape_closes_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        probe_gpui::text_input::bind_keys(cx);
        probe_gpui::app::bind_keys(cx);
    });
    let snap = snapshot();
    let (view, cx) = cx.add_window_view(|window, cx| ProbeView::new(snap, window, cx));
    cx.run_until_parked();

    let a = cx
        .debug_bounds("row-2")
        .expect("row 2 was laid out")
        .center();
    let b = cx
        .debug_bounds("row-5")
        .expect("row 5 was laid out")
        .center();
    let none = Modifiers::none();

    // Press on row A, move past GPUI's 2 px drag threshold, drag to row B and release.
    cx.simulate_mouse_down(a, MouseButton::Left, none);
    cx.simulate_mouse_move(a + point(px(0.), px(6.)), MouseButton::Left, none);
    cx.simulate_mouse_move(b, MouseButton::Left, none);
    cx.simulate_mouse_up(b, MouseButton::Left, none);

    view.read_with(cx, |v, _| {
        assert_eq!(
            v.drop_menu_rows(),
            Some((2, 5)),
            "drop menu opens with source A and target B"
        );
        assert_eq!(
            v.drop_menu_labels(),
            Some(("topic".to_string(), "main".to_string()))
        );
        assert_eq!(
            v.last_action(),
            None,
            "nothing is recorded before a menu entry is chosen"
        );
    });

    cx.simulate_keystrokes("escape");

    view.read_with(cx, |v, _| {
        assert_eq!(v.drop_menu_rows(), None, "Escape closes the drop menu");
        assert_eq!(v.last_action(), None, "Escape records no action");
    });
}
