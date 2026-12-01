//! The one test-first behaviour of the probe: "pressing on row A, dragging to row B and
//! releasing opens the drop menu with source A and target B; Escape closes it without recording
//! an action".
//!
//! Runs on Slint's headless testing backend (`i-slint-backend-testing`, mock time, no event
//! loop, no pixels). Input goes through `slint::Window::dispatch_event` with
//! `slint::platform::WindowEvent`s at window coordinates, so it exercises Slint's real pointer
//! and key routing (hit testing, the TouchArea grab, the popup, the Escape handling), but not the
//! OS input path, the winit backend or any renderer.

use probe_core::history::{CommitRecord, ObjectId, RefKind, RefName};
use probe_core::rows::GEOMETRY;
use probe_core::snapshot::Snapshot;
use probe_slint::{AppState, Probe};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};

/// Eight commits in a line, newest first; row 1 carries the branch `feature/a`, row 4 none.
fn snapshot() -> &'static Snapshot {
    let id = |i: u8| ObjectId::from_hex(format!("{:02x}", i + 0x10).repeat(20).as_bytes()).unwrap();
    let records = (0..8u8).map(|i| CommitRecord {
        id: id(i),
        parents: if i < 7 { vec![id(i + 1)] } else { vec![] },
        author_name: "Ada Okafor".into(),
        author_email: "ada@example.com".into(),
        author_time: 1_700_000_000 - i as i64 * 600,
        author_tz_minutes: 60,
        subject: format!("Commit number {i}"),
        refs: match i {
            0 => vec![RefName {
                kind: RefKind::LocalBranch,
                name: "main".into(),
                is_head: true,
            }],
            1 => vec![RefName::new(RefKind::LocalBranch, "feature/a")],
            _ => vec![],
        },
    });
    Snapshot::from_records(records).into_static()
}

/// Centre of row `i` in the subject column, in window coordinates. The graph list starts below
/// the 44 px toolbar; the subject column starts at 220 (left panel) + 130 (chips) + 360 (graph).
fn row_point(i: u32) -> LogicalPosition {
    let h = GEOMETRY.row_height as f32;
    LogicalPosition::new(800.0, 44.0 + i as f32 * h + h / 2.0)
}

#[test]
fn drag_row_onto_row_opens_drop_menu_and_escape_cancels() {
    i_slint_backend_testing::init_no_event_loop();
    let snap = snapshot();
    let probe = Probe::new(snap).expect("window");
    let app = &probe.app;
    app.window().set_size(LogicalSize::new(1440.0, 900.0));
    app.show().unwrap();
    let w = app.window();
    let status_before: SharedString = app.global::<AppState>().get_status();

    // Press on row 1 and drag, in small steps, to row 4.
    let (a, b) = (row_point(1), row_point(4));
    w.dispatch_event(WindowEvent::PointerMoved { position: a });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: a,
        button: PointerEventButton::Left,
    });
    let steps = 12;
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let p = LogicalPosition::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        w.dispatch_event(WindowEvent::PointerMoved { position: p });
    }

    // While dragging, the row under the pointer is the highlighted drop target.
    assert!(app.get_dragging(), "a drag should be in progress");
    assert_eq!(app.get_drag_source(), 1, "drag source");
    assert_eq!(app.get_drag_target(), 4, "highlighted drop target");

    w.dispatch_event(WindowEvent::PointerReleased {
        position: b,
        button: PointerEventButton::Left,
    });

    // The drop menu is open with source A and target B.
    assert!(
        app.get_drop_open(),
        "drop menu should be open after the release"
    );
    assert!(!app.get_dragging(), "the drag ends on release");
    assert_eq!(app.get_drop_source(), 1);
    assert_eq!(app.get_drop_target(), 4);
    assert_eq!(
        app.get_drop_source_label(),
        "feature/a",
        "source is named by its ref chip"
    );
    let target_sha = &snap.sha_hex(4)[..7];
    assert_eq!(
        app.get_drop_target_label(),
        target_sha,
        "target without a chip is its short SHA"
    );

    // Escape closes the menu and records nothing.
    w.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    w.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    assert!(!app.get_drop_open(), "Escape should close the drop menu");
    assert_eq!(
        app.global::<AppState>().get_status(),
        status_before,
        "no action recorded"
    );
}
