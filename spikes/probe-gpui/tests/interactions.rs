//! Headless checks of the other interactions (not test-first; added because the real window could
//! not be driven by input from this session). Same harness as `drag_drop.rs`.

use gpui::{point, px, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use probe_core::history::{CommitRecord, ObjectId, RefKind, RefName};
use probe_core::snapshot::Snapshot;
use probe_gpui::app::ProbeView;

fn snapshot() -> &'static Snapshot {
    let id = |n: u8| ObjectId::from_bytes(&[n + 1; 20]).unwrap();
    let branch = |name: &str| RefName {
        kind: RefKind::LocalBranch,
        name: name.into(),
        is_head: false,
    };
    let records = (0..200u32).map(|n| CommitRecord {
        id: id((n % 250) as u8),
        parents: if n < 199 {
            vec![id(((n + 1) % 250) as u8)]
        } else {
            vec![]
        },
        author_name: "Ada Okafor".into(),
        author_email: "ada@example.com".into(),
        author_time: 1_700_000_000 - n as i64 * 3600,
        author_tz_minutes: 60,
        subject: format!("Commit {n}"),
        refs: match n {
            1 => vec![branch("feature/alpha")],
            3 => vec![branch("feature/beta")],
            7 => vec![branch("bugfix/gamma")],
            _ => vec![],
        },
    });
    Snapshot::from_records(records).into_static()
}

fn open(cx: &mut TestAppContext) -> (gpui::Entity<ProbeView>, &mut VisualTestContext) {
    cx.update(|cx| {
        probe_gpui::text_input::bind_keys(cx);
        probe_gpui::app::bind_keys(cx);
    });
    let snap = snapshot();
    let (view, cx) = cx.add_window_view(|window, cx| ProbeView::new(snap, window, cx));
    cx.run_until_parked();
    (view, cx)
}

#[gpui::test]
fn click_selects_and_keys_move_the_selection(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let r = cx.debug_bounds("row-4").expect("row 4").center();
    cx.simulate_click(r, Modifiers::none());
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(4));
    cx.simulate_keystrokes("down down up");
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(5));
    cx.simulate_keystrokes("end");
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(199));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("row-199").is_some(),
        "End scrolls the last row into view"
    );
    cx.simulate_keystrokes("home pagedown");
    let s = view.read_with(cx, |v, _| v.selected()).unwrap();
    assert!(s > 5, "PageDown moves by a page, got {s}");
}

#[gpui::test]
fn right_click_opens_the_menu_and_the_reset_submenu_records_a_choice(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let r = cx.debug_bounds("row-3").expect("row 3").center();
    cx.simulate_mouse_down(r, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(r, MouseButton::Right, Modifiers::none());
    assert!(view.read_with(cx, |v, _| v.context_menu_open()));

    let reset = cx.debug_bounds("cm-reset").expect("menu drawn").center();
    cx.simulate_mouse_move(reset, None, Modifiers::none());
    assert!(
        view.read_with(cx, |v, _| v.submenu_open()),
        "hovering Reset opens the submenu"
    );
    let hard = cx
        .debug_bounds("cm-reset-hard")
        .expect("submenu opens on hover")
        .center();
    cx.simulate_mouse_move(hard, None, Modifiers::none());
    assert!(
        view.read_with(cx, |v, _| v.submenu_open()),
        "the submenu stays open while hovered"
    );
    cx.simulate_click(hard, Modifiers::none());
    view.read_with(cx, |v, _| {
        assert!(!v.context_menu_open());
        let action = v.last_action().expect("choice recorded");
        assert!(action.starts_with("Reset (hard) to "), "{action}");
    });
}

#[gpui::test]
fn escape_closes_the_context_menu_without_an_action(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let r = cx.debug_bounds("row-2").expect("row 2").center();
    cx.simulate_mouse_down(r, MouseButton::Right, Modifiers::none());
    cx.simulate_keystrokes("escape");
    view.read_with(cx, |v, _| {
        assert!(!v.context_menu_open());
        assert_eq!(v.last_action(), None);
    });
}

#[gpui::test]
fn typing_in_the_filter_narrows_the_branch_list(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert_eq!(view.read_with(cx, |v, _| v.branches_shown()), 3);
    let f = cx.debug_bounds("filter").expect("filter input").center();
    cx.simulate_click(f, Modifiers::none());
    cx.simulate_input("feat");
    assert_eq!(view.read_with(cx, |v, _| v.branches_shown()), 2);
    cx.simulate_input("ure/b");
    assert_eq!(view.read_with(cx, |v, _| v.branches_shown()), 1);
    cx.simulate_keystrokes(
        "backspace backspace backspace backspace backspace backspace backspace backspace backspace",
    );
    assert_eq!(view.read_with(cx, |v, _| v.branches_shown()), 3);
}

#[gpui::test]
fn drop_menu_choice_is_recorded(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let a = cx.debug_bounds("row-1").expect("row 1").center();
    let b = cx.debug_bounds("row-7").expect("row 7").center();
    let none = Modifiers::none();
    cx.simulate_mouse_down(a, MouseButton::Left, none);
    cx.simulate_mouse_move(a + point(px(0.), px(6.)), MouseButton::Left, none);
    cx.simulate_mouse_move(b, MouseButton::Left, none);
    cx.simulate_mouse_up(b, MouseButton::Left, none);
    let merge = cx
        .debug_bounds("dm-merge")
        .expect("drop menu drawn")
        .center();
    cx.simulate_click(merge, none);
    view.read_with(cx, |v, _| {
        assert_eq!(v.drop_menu_rows(), None);
        assert_eq!(
            v.last_action(),
            Some("Merge feature/alpha into bugfix/gamma")
        );
    });
}

#[gpui::test]
fn escape_during_a_drag_cancels_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let a = cx.debug_bounds("row-1").expect("row 1").center();
    let b = cx.debug_bounds("row-7").expect("row 7").center();
    let none = Modifiers::none();
    cx.simulate_mouse_down(a, MouseButton::Left, none);
    cx.simulate_mouse_move(a + point(px(0.), px(6.)), MouseButton::Left, none);
    cx.simulate_mouse_move(b, MouseButton::Left, none);
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_up(b, MouseButton::Left, none);
    view.read_with(cx, |v, _| {
        assert_eq!(v.drop_menu_rows(), None, "no menu after a cancelled drag");
        assert_eq!(v.last_action(), None);
    });
}

#[gpui::test]
fn d_opens_the_diff_view_and_escape_returns(cx: &mut TestAppContext) {
    let path = std::env::temp_dir().join(format!("probe-gpui-test-{}.diff", std::process::id()));
    std::fs::write(&path, probe_core::diff::generate_diff(1, 2_000)).unwrap();
    let (view, cx) = open(cx);
    view.update(cx, |v, _| v.set_diff_path(Some(path.display().to_string())));
    let r = cx.debug_bounds("row-0").expect("row 0").center();
    cx.simulate_click(r, Modifiers::none());
    cx.simulate_keystrokes("d");
    assert!(view.read_with(cx, |v, _| v.diff_mode()));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.diff_mode()));
    std::fs::remove_file(&path).ok();
}

#[gpui::test]
fn dragging_the_divider_resizes_the_graph_column(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let before = view.read_with(cx, |v, _| v.graph_width());
    let d = cx.debug_bounds("graph-divider").expect("divider").center();
    let none = Modifiers::none();
    cx.simulate_mouse_down(d, MouseButton::Left, none);
    cx.simulate_mouse_move(d + point(px(5.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(d + point(px(-100.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_up(d + point(px(-100.), px(0.)), MouseButton::Left, none);
    let after = view.read_with(cx, |v, _| v.graph_width());
    assert!(
        (before - after - 100.).abs() < 2.,
        "graph column {before} -> {after}"
    );
}

#[gpui::test]
fn dropping_a_file_from_the_os_shows_its_path(cx: &mut TestAppContext) {
    use gpui::{ExternalPaths, FileDropEvent};
    let (view, cx) = open(cx);
    let at = cx.debug_bounds("row-2").expect("row 2").center();
    let paths = ExternalPaths(vec![std::path::PathBuf::from("/tmp/example.patch")].into());
    cx.simulate_event(FileDropEvent::Entered {
        position: at,
        paths,
    });
    cx.simulate_event(FileDropEvent::Pending { position: at });
    cx.simulate_event(FileDropEvent::Submit { position: at });
    let status = view.read_with(cx, |v, _| v.status().to_string());
    assert_eq!(status, "File dropped: /tmp/example.patch");
}
