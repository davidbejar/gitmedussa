//! Headless tests of the window shell (frame, panels, welcome screen, picker, messages), on
//! GPUI's test platform: no window and no GPU. Element positions are read through debug selectors,
//! which exist only in debug builds, so these tests run with plain `cargo test`.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::Platform as _;

use gitmedussa::{MainView, OpenRequested, Refresh, StartState};
use gitmedussa_core::Error;
use gpui::{
    AnyView, App, AppContext, Bounds, Context, Entity, Hsla, InteractiveElement, IntoElement,
    Modifiers, MouseButton, ParentElement, Pixels, Render, Styled, Subscription, TestAppContext,
    Window, div, point, px, rgb,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

fn repo() -> PathBuf {
    PathBuf::from("projects").join("lumen-notes")
}

/// Opens the main window with `start`, without letting it run: only the open's task has run, so
/// only the window's own first draw has happened.
fn open_raw(
    cx: &mut TestAppContext,
    start: StartState,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let window = common::open_now(cx, |cx| gitmedussa::open_main_window(start, cx));
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    (view, cx)
}

/// Opens the main window with `start` and lets it settle, with the right panel opened as a click
/// on its strip opens it: these tests are about the frame with the panel open. (The window starts
/// with the panel collapsed, nothing being selected: see `tests/right_panel_collapse.rs`.)
fn open(cx: &mut TestAppContext, start: StartState) -> (Entity<MainView>, &mut VisualTestContext) {
    let (view, cx) = open_raw(cx, start);
    view.update(cx, |view, cx| view.set_right_panel_open(true, cx));
    cx.run_until_parked();
    (view, cx)
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

/// Collects the open requests the view emits.
fn watch_requests(
    cx: &mut VisualTestContext,
    view: &Entity<MainView>,
) -> (Rc<RefCell<Vec<PathBuf>>>, Subscription) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let subscription = cx.update(|_, cx: &mut App| {
        cx.subscribe(view, move |_view, event: &OpenRequested, _cx| {
            sink.borrow_mut().push(event.0.clone())
        })
    });
    (seen, subscription)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// A view that stands in for the graph view of package 8.
struct Probe;

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .debug_selector(|| "probe".into())
            .child("probe")
    }
}

// ---- the frame ------------------------------------------------------------------------------

const FRAME: &[&str] = &[
    "tab-bar",
    "toolbar",
    "toolbar-undo",
    "toolbar-redo",
    "toolbar-pull",
    "toolbar-push",
    "toolbar-branch",
    "toolbar-stash",
    "toolbar-pop",
    "toolbar-refresh",
    "left-panel",
    "left-panel-resize",
    "centre-slot",
    "right-panel",
    "right-panel-resize",
    "staging-form",
    "status-bar",
    "status-commits",
];

#[gpui::test]
fn the_welcome_state_draws_the_frame_and_the_welcome_screen(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    for selector in FRAME
        .iter()
        .chain(&["welcome", "open-repository", "product-name"])
    {
        assert!(present(cx, selector), "`{selector}` is missing");
    }
    for selector in ["error-message", "open-another-folder", "commit-graph-hint"] {
        assert!(!present(cx, selector), "`{selector}` should not be drawn");
    }
}

#[gpui::test]
fn the_welcome_screen_starts_with_the_right_panel_collapsed_to_its_strip(cx: &mut TestAppContext) {
    let (view, cx) = open_raw(cx, StartState::Welcome);
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.right_panel_open()));
    assert!(present(cx, "right-panel-strip"));
    assert!(!present(cx, "right-panel"));
    assert!(!present(cx, "right-panel-resize"));
    // A click on the strip opens the panel of no selection.
    click(cx, "right-panel-strip");
    assert!(present(cx, "staging-form"));
}

#[gpui::test]
fn a_repository_state_draws_the_frame_and_no_welcome_screen(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Repository(repo()));
    for selector in FRAME {
        assert!(present(cx, selector), "`{selector}` is missing");
    }
    for selector in [
        "welcome",
        "open-repository",
        "error-message",
        "open-another-folder",
        "commit-graph-hint",
    ] {
        assert!(!present(cx, selector), "`{selector}` should not be drawn");
    }
}

#[gpui::test]
fn an_error_replaces_the_centre_content_and_offers_another_folder(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        view.show_error(Error::NotARepository { path: repo() }, cx)
    });
    cx.run_until_parked();
    assert!(present(cx, "error-message"));
    assert!(present(cx, "open-another-folder"));
    assert!(!present(cx, "welcome"));
    // The message sits inside the centre slot.
    let slot = bounds(cx, "centre-slot");
    let message = bounds(cx, "error-message");
    assert!(slot.contains(&message.center()));
    for selector in FRAME {
        assert!(present(cx, selector), "`{selector}` is missing");
    }
}

#[gpui::test]
fn the_hint_is_shown_above_the_centre_slot_without_blocking_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    let before = bounds(cx, "centre-slot");
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    let hint = bounds(cx, "commit-graph-hint");
    let after = bounds(cx, "centre-slot");
    assert!(hint.bottom() <= after.top() + px(1.), "{hint:?} {after:?}");
    assert!(after.size.height < before.size.height);
    assert_eq!(after.size.width, before.size.width);
    assert!(!present(cx, "error-message"));
    assert!(present(cx, "centre-slot"));
}

#[gpui::test]
fn the_hint_can_be_hidden_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    assert!(present(cx, "commit-graph-hint"));
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(false, cx));
    cx.run_until_parked();
    assert!(!present(cx, "commit-graph-hint"));
    assert!(!view.read_with(cx, |view, _| view.commit_graph_hint_visible()));
}

#[gpui::test]
fn the_user_can_dismiss_the_hint_and_it_stays_dismissed_for_this_repository(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    click(cx, "commit-graph-hint-dismiss");
    assert!(!present(cx, "commit-graph-hint"));
    // The loader asking again for the same repository does not bring it back.
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    assert!(!present(cx, "commit-graph-hint"));
    // Another repository starts afresh.
    view.update(cx, |view, cx| {
        view.open_repository(repo().with_file_name("other"), cx)
    });
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    assert!(present(cx, "commit-graph-hint"));
}

// ---- the start state --------------------------------------------------------------------------

#[gpui::test]
fn a_repository_given_at_start_is_in_the_very_first_drawn_frame(cx: &mut TestAppContext) {
    // Nothing has run after the open's task: only the window's own draw has happened.
    let (view, cx) = open_raw(cx, StartState::Repository(repo()));
    assert!(present(cx, "tab-bar"));
    assert!(present(cx, "centre-slot"));
    assert!(!present(cx, "welcome"));
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), Some(repo().as_path()));
        assert_eq!(view.tab_title(), "lumen-notes");
        assert_eq!(view.status_text(), "Loading commits\u{2026}");
        assert!(!view.load_finished());
        assert!(view.error().is_none());
    });
}

#[gpui::test]
fn without_a_repository_the_tab_says_welcome(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), None);
        assert_eq!(view.tab_title(), "Welcome");
        assert_eq!(view.status_text(), "No repository open");
    });
}

#[gpui::test]
fn opening_a_repository_switches_to_the_loading_frame_and_emits_the_request(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open(cx, StartState::Welcome);
    let (requests, _subscription) = watch_requests(cx, &view);
    view.update(cx, |view, cx| view.open_repository(repo(), cx));
    cx.run_until_parked();
    assert_eq!(*requests.borrow(), vec![repo()]);
    assert!(!present(cx, "welcome"));
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), Some(repo().as_path()));
        assert_eq!(view.tab_title(), "lumen-notes");
        assert_eq!(view.status_text(), "Loading commits\u{2026}");
    });
}

#[gpui::test]
fn opening_a_repository_forgets_everything_of_the_one_before(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        view.set_centre(AnyView::from(cx.new(|_| Probe)), cx);
        view.set_commits_loaded(500, cx);
        view.set_load_finished(true, cx);
        view.set_commit_graph_hint_visible(true, cx);
        view.show_error(Error::GitNotFound, cx);
    });
    view.update(cx, |view, cx| {
        view.open_repository(repo().with_file_name("other"), cx)
    });
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.repository_path(),
            Some(repo().with_file_name("other").as_path())
        );
        assert!(view.error().is_none());
        assert_eq!(view.commits_loaded(), 0);
        assert!(!view.load_finished());
        assert!(!view.commit_graph_hint_visible());
        assert!(!view.has_centre());
        assert_eq!(view.status_text(), "Loading commits\u{2026}");
    });
    assert!(!present(cx, "probe"));
    assert!(!present(cx, "error-message"));
    assert!(!present(cx, "commit-graph-hint"));
}

#[gpui::test]
fn going_back_to_the_welcome_screen_forgets_the_repository(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        view.show_error(Error::GitNotFound, cx);
        view.set_commit_graph_hint_visible(true, cx);
        view.set_commits_loaded(9, cx);
    });
    view.update(cx, |view, cx| view.show_welcome(cx));
    cx.run_until_parked();
    assert!(present(cx, "welcome"));
    assert!(!present(cx, "error-message"));
    assert!(!present(cx, "commit-graph-hint"));
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), None);
        assert_eq!(view.commits_loaded(), 0);
        assert_eq!(view.tab_title(), "Welcome");
    });
}

// ---- the status bar ---------------------------------------------------------------------------

#[gpui::test]
fn the_status_bar_counts_the_commits_and_says_when_it_is_still_loading(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    let status =
        |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.status_text().to_string());
    assert_eq!(status(cx), "Loading commits\u{2026}");
    view.update(cx, |view, cx| view.set_commits_loaded(1000, cx));
    assert_eq!(status(cx), "1000 commits loaded\u{2026}");
    view.update(cx, |view, cx| view.set_load_finished(true, cx));
    assert_eq!(status(cx), "1000 commits loaded");
    view.update(cx, |view, cx| view.set_commits_loaded(1, cx));
    assert_eq!(status(cx), "1 commit loaded");
    view.update(cx, |view, cx| view.set_commits_loaded(0, cx));
    assert_eq!(status(cx), "0 commits loaded");
    view.update(cx, |view, cx| view.set_load_finished(false, cx));
    assert_eq!(status(cx), "Loading commits\u{2026}");
}

#[gpui::test]
fn a_failed_load_is_not_shown_as_loading_for_ever(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        view.set_commits_loaded(12, cx);
        view.show_error(Error::git_failed("git log", Some(128), "fatal"), cx);
    });
    let status = view.read_with(cx, |view, _| view.status_text().to_string());
    assert_eq!(status, "12 commits loaded");
}

#[gpui::test]
fn the_status_bar_shows_the_count_where_the_selector_says(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| view.set_commits_loaded(3, cx));
    cx.run_until_parked();
    let bar = bounds(cx, "status-bar");
    let commits = bounds(cx, "status-commits");
    assert!(bar.contains(&commits.center()));
    assert!(commits.size.width > px(0.));
    // The text is the one the view reports.
    let text = view.read_with(cx, |view, _| view.status_text().to_string());
    let shaped = cx.update(|window, _| {
        let run = window.text_style().to_run(text.len());
        window
            .text_system()
            .shape_line(text.clone().into(), px(11.5), &[run], None)
            .width
    });
    assert!(
        (commits.size.width - shaped).abs() < px(2.),
        "{commits:?} {shaped:?}"
    );
}

// ---- the centre slot --------------------------------------------------------------------------

#[gpui::test]
fn a_view_set_in_the_centre_fills_the_centre_slot(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        let probe = cx.new(|_| Probe);
        view.set_centre(probe, cx)
    });
    cx.run_until_parked();
    let slot = bounds(cx, "centre-slot");
    let probe = bounds(cx, "probe");
    assert_eq!(probe.size, slot.size);
    assert_eq!(probe.origin, slot.origin);
}

#[gpui::test]
fn an_error_hides_the_centre_view_and_clearing_the_centre_removes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        let probe = cx.new(|_| Probe);
        view.set_centre(probe, cx);
        view.show_error(Error::GitNotFound, cx);
    });
    cx.run_until_parked();
    assert!(!present(cx, "probe"));
    assert!(present(cx, "error-message"));
    view.update(cx, |view, cx| view.clear_error(cx));
    cx.run_until_parked();
    assert!(present(cx, "probe"), "the centre view comes back");
    view.update(cx, |view, cx| view.clear_centre(cx));
    cx.run_until_parked();
    assert!(!present(cx, "probe"));
}

// ---- the panels ---------------------------------------------------------------------------------

fn window_width(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.viewport_size().width)
}

/// Drags from `from` to `to`: a press, a small move to start the drag, the move, the release.
fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) {
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(5.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    cx.run_until_parked();
}

#[gpui::test]
fn the_panels_start_at_the_mockup_widths(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    view.read_with(cx, |view, cx| {
        assert_eq!(view.left_panel_width(cx), px(210.));
        assert_eq!(view.right_panel_width(cx), px(330.));
    });
    assert_eq!(bounds(cx, "left-panel").size.width, px(210.));
    assert_eq!(bounds(cx, "right-panel").size.width, px(330.));
    // The centre takes the rest.
    let total = window_width(cx);
    assert_eq!(
        bounds(cx, "centre-slot").size.width,
        total - px(210.) - px(330.)
    );
}

#[gpui::test]
fn the_resize_handles_lie_wholly_on_their_panels_and_never_on_the_centre(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    let centre = bounds(cx, "centre-slot");
    let left = bounds(cx, "left-panel");
    let handle = bounds(cx, "left-panel-resize");
    assert_eq!(handle.right(), left.right(), "{handle:?} {left:?}");
    assert_eq!(handle.size.height, left.size.height);
    assert!(!handle.intersects(&centre), "{handle:?} {centre:?}");
    let right = bounds(cx, "right-panel");
    let handle = bounds(cx, "right-panel-resize");
    assert_eq!(handle.left(), right.left(), "{handle:?} {right:?}");
    assert!(!handle.intersects(&centre), "{handle:?} {centre:?}");
    assert!(handle.size.width >= px(4.) && handle.size.width <= px(12.));
}

#[gpui::test]
fn dragging_the_left_handle_resizes_the_left_panel(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(px(300.), handle.y));
    view.read_with(cx, |view, cx| {
        assert!((view.left_panel_width(cx) - px(300.)).abs() < px(1.5));
    });
    assert!((bounds(cx, "left-panel").size.width - px(300.)).abs() < px(1.5));
    // The right panel did not move in size, and the centre took the difference.
    assert_eq!(bounds(cx, "right-panel").size.width, px(330.));
    let total = window_width(cx);
    let centre = bounds(cx, "centre-slot").size.width;
    assert!((centre - (total - px(300.) - px(330.))).abs() < px(1.5));
}

#[gpui::test]
fn dragging_the_right_handle_resizes_the_right_panel(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let total = window_width(cx);
    let handle = bounds(cx, "right-panel-resize").center();
    drag(cx, handle, point(total - px(450.), handle.y));
    view.read_with(cx, |view, cx| {
        assert!((view.right_panel_width(cx) - px(450.)).abs() < px(1.5));
    });
    assert!((bounds(cx, "right-panel").size.width - px(450.)).abs() < px(1.5));
    assert_eq!(bounds(cx, "left-panel").size.width, px(210.));
}

#[gpui::test]
fn a_panel_cannot_be_dragged_narrower_than_its_minimum_or_wider_than_its_maximum(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open(cx, StartState::Welcome);
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(px(5.), handle.y));
    assert_eq!(view.read_with(cx, |v, cx| v.left_panel_width(cx)), px(180.));
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(px(900.), handle.y));
    assert_eq!(view.read_with(cx, |v, cx| v.left_panel_width(cx)), px(480.));

    let total = window_width(cx);
    let handle = bounds(cx, "right-panel-resize").center();
    drag(cx, handle, point(total - px(5.), handle.y));
    assert_eq!(
        view.read_with(cx, |v, cx| v.right_panel_width(cx)),
        px(280.)
    );
}

#[gpui::test]
fn the_centre_keeps_its_minimum_when_both_panels_are_dragged_wide(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let total = window_width(cx);
    let handle = bounds(cx, "right-panel-resize").center();
    drag(cx, handle, point(px(0.), handle.y));
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(total, handle.y));
    let (left, right) = view.read_with(cx, |v, cx| {
        (v.left_panel_width(cx), v.right_panel_width(cx))
    });
    assert!(
        total - left - right >= px(360.) - px(0.5),
        "{left:?} {right:?} of {total:?}"
    );
    assert!(bounds(cx, "centre-slot").size.width >= px(360.) - px(0.5));
}

#[gpui::test]
fn shrinking_the_window_after_a_resize_keeps_the_panels_inside_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    // Both panels as wide as the 1280 px window allows: 480 and 440.
    let handle = bounds(cx, "right-panel-resize").center();
    drag(cx, handle, point(px(0.), handle.y));
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(px(1280.), handle.y));
    let stored = view.read_with(cx, |v, cx| {
        (v.left_panel_width(cx), v.right_panel_width(cx))
    });
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    cx.run_until_parked();
    let right = bounds(cx, "right-panel");
    assert!(right.right() <= px(1000.), "{right:?}");
    assert!(bounds(cx, "centre-slot").size.width >= px(360.) - px(0.5));
    assert!(bounds(cx, "left-panel").size.width >= px(180.));
    assert!(right.size.width >= px(280.));
    // What the user chose is kept: a wide window gives it back.
    assert_eq!(
        view.read_with(cx, |v, cx| (
            v.left_panel_width(cx),
            v.right_panel_width(cx)
        )),
        stored
    );
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    cx.run_until_parked();
    assert_eq!(bounds(cx, "left-panel").size.width, stored.0);
    assert_eq!(bounds(cx, "right-panel").size.width, stored.1);
}

#[gpui::test]
fn the_resized_widths_stay_when_a_repository_is_opened(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let handle = bounds(cx, "left-panel-resize").center();
    drag(cx, handle, point(px(320.), handle.y));
    view.update(cx, |view, cx| view.open_repository(repo(), cx));
    cx.run_until_parked();
    assert!((view.read_with(cx, |v, cx| v.left_panel_width(cx)) - px(320.)).abs() < px(1.5));
}

// ---- painted regions ------------------------------------------------------------------------

/// Whether the last frame painted a quad of `colour` over the element `selector`.
fn region_is_painted(cx: &mut VisualTestContext, selector: &'static str, colour: u32) -> bool {
    let element = bounds(cx, selector);
    let expected = Hsla::from(rgb(colour));
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let want = element.scale(scale);
        window.painted_quads().iter().any(|quad| {
            quad.background.as_solid() == Some(expected)
                && (quad.bounds.origin.x - want.origin.x).0.abs() <= 1.
                && (quad.bounds.origin.y - want.origin.y).0.abs() <= 1.
                && (quad.bounds.size.width - want.size.width).0.abs() <= 1.
                && (quad.bounds.size.height - want.size.height).0.abs() <= 1.
        })
    })
}

#[gpui::test]
fn each_region_is_painted_in_its_design_colour(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Repository(repo()));
    for (selector, colour) in [
        ("tab-bar", 0x16181d),
        ("toolbar", 0x20242b),
        ("left-panel", 0x1e2128),
        ("centre-slot", 0x1a1d23),
        ("right-panel", 0x262a32),
        ("status-bar", 0x16181d),
    ] {
        assert!(
            region_is_painted(cx, selector, colour),
            "`{selector}` is not painted in #{colour:06x}"
        );
    }
}

#[gpui::test]
fn the_regions_stack_in_the_order_of_the_mockup(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    let tabs = bounds(cx, "tab-bar");
    let toolbar = bounds(cx, "toolbar");
    let left = bounds(cx, "left-panel");
    let centre = bounds(cx, "centre-slot");
    let right = bounds(cx, "right-panel");
    let status = bounds(cx, "status-bar");
    assert_eq!(tabs.size.height, px(40.));
    assert!(toolbar.size.height >= px(60.));
    assert_eq!(status.size.height, px(26.));
    assert_eq!(tabs.bottom(), toolbar.top());
    assert_eq!(toolbar.bottom(), left.top());
    assert_eq!(left.top(), centre.top());
    assert_eq!(centre.top(), right.top());
    assert_eq!(left.bottom(), status.top());
    assert_eq!(left.right(), centre.left());
    assert_eq!(centre.right(), right.left());
    assert_eq!(
        status.bottom(),
        cx.update(|window, _| window.viewport_size().height)
    );
}

#[gpui::test]
fn the_toolbar_buttons_are_in_the_order_of_the_mockup(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    let mut previous = px(-1.);
    for selector in [
        "toolbar-undo",
        "toolbar-redo",
        "toolbar-pull",
        "toolbar-push",
        "toolbar-branch",
        "toolbar-stash",
        "toolbar-pop",
    ] {
        let button = bounds(cx, selector);
        assert!(button.left() > previous, "`{selector}` is out of order");
        previous = button.right();
        assert!(bounds(cx, "toolbar").contains(&button.center()));
    }
}

#[gpui::test]
fn the_staging_form_is_inside_the_right_panel(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    let panel = bounds(cx, "right-panel");
    let form = bounds(cx, "staging-form");
    assert!(form.left() >= panel.left() && form.right() <= panel.right());
    assert!(form.top() >= panel.top() && form.bottom() <= panel.bottom());
    assert!(form.size.height > px(200.), "{form:?}");
}

/// Whether the last frame painted a quad of `colour` inside `selector`, with this alpha.
fn quad_with_alpha(
    cx: &mut VisualTestContext,
    selector: &'static str,
    colour: u32,
    alpha: f32,
) -> bool {
    let region = bounds(cx, selector);
    let colour = Hsla::from(rgb(colour));
    cx.update(|window, _| {
        let region = region.scale(window.scale_factor());
        window.painted_quads().iter().any(|quad| {
            let Some(fill) = quad.background.as_solid() else {
                return false;
            };
            (fill.h - colour.h).abs() < 0.001
                && (fill.s - colour.s).abs() < 0.001
                && (fill.l - colour.l).abs() < 0.001
                && (fill.a - alpha).abs() < 0.01
                && quad.bounds.origin.x >= region.origin.x
                && quad.bounds.right() <= region.right()
                && quad.bounds.origin.y >= region.origin.y
                && quad.bounds.bottom() <= region.bottom()
        })
    })
}

#[gpui::test]
fn the_staging_form_is_painted_dimmed_and_a_working_part_is_not(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    // The disabled Commit button: the chip colour at the disabled opacity.
    assert!(quad_with_alpha(cx, "staging-form", 0x2c313a, 0.42));
    assert!(!quad_with_alpha(cx, "staging-form", 0x2c313a, 1.0));
    // The Open repository button is the accent colour at full strength.
    assert!(quad_with_alpha(cx, "open-repository", 0x35d39a, 1.0));
}

// ---- the folder picker --------------------------------------------------------------------------

#[gpui::test]
fn the_welcome_button_asks_for_one_folder_and_opens_the_choice(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let (requests, _subscription) = watch_requests(cx, &view);
    assert!(!cx.platform().did_prompt_for_paths());
    click(cx, "open-repository");
    assert!(cx.platform().did_prompt_for_paths());
    let chosen = repo();
    let answer = chosen.clone();
    cx.platform().simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files && !options.multiple);
        Some(vec![answer.clone()])
    });
    cx.run_until_parked();
    assert_eq!(*requests.borrow(), vec![chosen.clone()]);
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), Some(chosen.as_path()))
    });
    assert!(!present(cx, "welcome"));
}

#[gpui::test]
fn cancelling_the_picker_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let (requests, _subscription) = watch_requests(cx, &view);
    click(cx, "open-repository");
    assert!(cx.platform().did_prompt_for_paths());
    cx.platform().simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert!(requests.borrow().is_empty());
    assert!(present(cx, "welcome"));
    assert!(view.read_with(cx, |v, _| v.repository_path().is_none()));
}

#[gpui::test]
fn the_picker_can_be_used_again_after_cancelling(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let (requests, _subscription) = watch_requests(cx, &view);
    click(cx, "open-repository");
    cx.platform().simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    click(cx, "open-repository");
    assert!(cx.platform().did_prompt_for_paths());
    cx.platform()
        .simulate_path_prompt_response(|_| Some(vec![PathBuf::from("a")]));
    cx.run_until_parked();
    assert_eq!(*requests.borrow(), vec![PathBuf::from("a")]);
}

#[gpui::test]
fn a_second_click_while_the_picker_is_open_does_not_open_another(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Welcome);
    let (requests, _subscription) = watch_requests(cx, &view);
    click(cx, "open-repository");
    assert!(cx.platform().did_prompt_for_paths());
    click(cx, "open-repository");
    cx.platform()
        .simulate_path_prompt_response(|_| Some(vec![PathBuf::from("a")]));
    cx.run_until_parked();
    // Answering once is enough: there was one prompt, so there is no second one to answer.
    assert!(!cx.platform().did_prompt_for_paths());
    assert_eq!(*requests.borrow(), vec![PathBuf::from("a")]);
}

#[gpui::test]
fn open_another_folder_in_an_error_asks_for_a_folder_too(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| {
        view.show_error(Error::NotARepository { path: repo() }, cx)
    });
    cx.run_until_parked();
    let (requests, _subscription) = watch_requests(cx, &view);
    click(cx, "open-another-folder");
    assert!(cx.platform().did_prompt_for_paths());
    cx.platform()
        .simulate_path_prompt_response(|_| Some(vec![PathBuf::from("b")]));
    cx.run_until_parked();
    assert_eq!(*requests.borrow(), vec![PathBuf::from("b")]);
    assert!(!present(cx, "error-message"), "the old error is gone");
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), Some(PathBuf::from("b").as_path()))
    });
}

// ---- disabled controls ------------------------------------------------------------------------

const DISABLED: &[&str] = &[
    "toolbar-undo",
    "toolbar-redo",
    "toolbar-pull",
    "toolbar-push",
    "toolbar-branch",
    "toolbar-stash",
    "toolbar-pop",
    "toolbar-refresh",
    "staging-form",
];

#[gpui::test]
fn disabled_controls_do_nothing_when_clicked(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    let (requests, _subscription) = watch_requests(cx, &view);
    for selector in DISABLED {
        click(cx, selector);
    }
    assert!(!cx.platform().did_prompt_for_paths());
    assert!(requests.borrow().is_empty());
    view.read_with(cx, |view, _| {
        assert_eq!(view.repository_path(), Some(repo().as_path()));
        assert!(view.error().is_none());
    });
}

#[gpui::test]
fn disabled_controls_do_not_react_to_the_pointer(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Repository(repo()));
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .map(|quad| (quad.bounds, quad.background.as_solid()))
                .collect::<Vec<_>>()
        })
    };
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
    cx.run_until_parked();
    let resting = painted(cx);
    for selector in DISABLED {
        let at = bounds(cx, selector).center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            painted(cx),
            resting,
            "hovering `{selector}` changed what is painted"
        );
    }
}

#[gpui::test]
fn the_working_buttons_do_react_to_the_pointer(cx: &mut TestAppContext) {
    // The counterpart of the test above: it would pass vacuously if hover never painted anything.
    let (_, cx) = open(cx, StartState::Welcome);
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .map(|quad| (quad.bounds, quad.background.as_solid()))
                .collect::<Vec<_>>()
        })
    };
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
    cx.run_until_parked();
    let resting = painted(cx);
    let at = bounds(cx, "open-repository").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    assert_ne!(painted(cx), resting);
}

// ---- the Refresh menu item ------------------------------------------------------------------

#[gpui::test]
fn the_view_menu_has_the_refresh_item(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::install_app_menus(cx);
    });
    let menus = cx
        .update(|cx| cx.get_menus())
        .expect("the platform keeps the menus");
    let view = menus
        .iter()
        .find(|menu| menu.name.as_ref() == "View")
        .expect("a View menu");
    let found = view.items.iter().any(|item| match item {
        gpui::MenuItem::Action { name, action, .. } => {
            name == "Refresh" && action.partial_eq(&Refresh)
        }
        _ => false,
    });
    assert!(found, "View > Refresh");
}

#[gpui::test]
fn the_refresh_action_is_not_available_without_a_repository(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, StartState::Welcome);
    let available = cx.update(|window, cx| window.is_action_available(&Refresh, cx));
    assert!(!available, "the menu item is greyed out");
}

#[test]
fn the_refresh_keys_are_cmd_r_on_macos_and_ctrl_r_and_f5_elsewhere() {
    assert_eq!(gitmedussa::refresh_keys(true), ["cmd-r"]);
    assert_eq!(gitmedussa::refresh_keys(false), ["ctrl-r", "f5"]);
}

// ---- the window ---------------------------------------------------------------------------------

#[gpui::test]
fn the_window_has_a_minimum_size_that_keeps_the_layout_readable(cx: &mut TestAppContext) {
    let options = cx.update(|cx| gitmedussa::main_window_options(cx));
    let min = options.window_min_size.expect("a minimum size");
    assert!(min.width >= px(960.) && min.height >= px(560.));
    // The default panels and the centre's minimum fit in it.
    assert!(min.width >= px(240. + 380. + 360.));
}

#[gpui::test]
fn at_the_minimum_width_the_refresh_button_fits_between_the_tools_and_the_search_box(
    cx: &mut TestAppContext,
) {
    let min = cx
        .update(|cx| gitmedussa::main_window_options(cx))
        .window_min_size
        .expect("a minimum size");
    let (_, cx) = open(cx, StartState::Repository(repo()));
    cx.simulate_resize(gpui::size(min.width, min.height));
    cx.run_until_parked();
    let toolbar = bounds(cx, "toolbar");
    let refresh = bounds(cx, "toolbar-refresh");
    let search = bounds(cx, "toolbar-search");
    let pop = bounds(cx, "toolbar-pop");
    assert_eq!(refresh.size.width, px(54.));
    assert!(toolbar.contains(&refresh.origin) && refresh.right() <= toolbar.right());
    assert!(pop.right() <= refresh.left(), "after the tools");
    assert!(refresh.right() <= search.left(), "before the search box");
    assert!(search.right() <= toolbar.right());
    assert!(search.size.width >= px(120.), "{search:?}");
}

#[gpui::test]
fn the_copy_button_on_the_hint_copies_exactly_the_command_and_keeps_the_hint(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open(cx, StartState::Repository(repo()));
    view.update(cx, |view, cx| view.set_commit_graph_hint_visible(true, cx));
    cx.run_until_parked();
    assert!(present(cx, "commit-graph-hint-copy"));
    click(cx, "commit-graph-hint-copy");
    let copied = cx
        .platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("git commit-graph write --reachable")
    );
    assert!(present(cx, "commit-graph-hint"));
    click(cx, "commit-graph-hint-dismiss");
    assert!(!present(cx, "commit-graph-hint"));
}

#[gpui::test]
fn stage_all_and_discard_all_stay_inside_the_right_panel_at_its_default_and_minimum_width(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open(cx, StartState::Welcome);
    for minimum in [false, true] {
        if minimum {
            let total = window_width(cx);
            let handle = bounds(cx, "right-panel-resize").center();
            drag(cx, handle, point(total - px(5.), handle.y));
            assert_eq!(bounds(cx, "right-panel").size.width, px(280.));
        }
        let panel = bounds(cx, "right-panel");
        for selector in ["stage-all", "discard-all"] {
            let b = bounds(cx, selector);
            assert!(
                b.left() >= panel.left() && b.right() <= panel.right(),
                "`{selector}` {b:?} is outside the panel {panel:?} (minimum: {minimum})"
            );
        }
    }
}

#[gpui::test]
fn the_right_panels_count_chip_is_20_wide_as_in_the_mockup(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx, StartState::Repository(repo()));
    let width = cx.debug_bounds("right-count").map(|b| b.size.width);
    assert_eq!(width, Some(px(20.)));
}
