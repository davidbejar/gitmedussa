//! The reading position across a change of context, of whitespace option and of layout, the
//! layouts built in the background for a large diff, and the smaller review items of the body
//! (hover after a scroll, the room under the last row, long paths, the cache bound, recording).

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use diff_common::*;
use gitmedussa::{
    CACHE_SLACK, CACHES, ChangeStatus, DiffBody, DiffChoices, DiffDocument, DiffEvent, DiffHeader,
    DiffMode, DiffView, FOREGROUND_BUILD_HUNKS, FOREGROUND_BUILD_LINES, Layout, PaintedKind,
    PaintedRow, SharedChoices,
};
use gitmedussa_core::diff::{Context, DiffOptions};
use gpui::{Entity, ScrollDelta, ScrollEvent, TestAppContext, point, px};
use std::sync::Arc;

fn rows(view: &Entity<DiffView>, cx: &mut VisualTestContext) -> Vec<PaintedRow> {
    view.read_with(cx, |v, _| v.painted().rows.clone())
}

fn code(n: usize) -> (String, String) {
    let old: String = (1..=n)
        .map(|i| format!("let value_{i} = compute({i}, 1);\n"))
        .collect();
    let new: String = (1..=n)
        .map(|i| {
            if i % 40 == 0 {
                format!("let value_{i} = compute({i}, 2);\n")
            } else {
                format!("let value_{i} = compute({i}, 1);\n")
            }
        })
        .collect();
    (old, new)
}

fn options(context: Context, ignore_whitespace: bool) -> DiffOptions {
    DiffOptions {
        context,
        ignore_whitespace,
    }
}

// ---- Whole file: the mockup's form, without a new diff ------------------------------------------------

#[gpui::test]
fn whole_file_shows_every_line_with_the_hunk_headers_where_they_are_and_needs_no_new_diff(
    cx: &mut TestAppContext,
) {
    let (old, new) = code(200);
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    let rows_before_toggle = view.read_with(cx, |v, _| v.row_count());
    let diff_before = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => t.old_shared(),
        _ => unreachable!(),
    });
    let hunks_rows = view.read_with(cx, |v, _| v.row_count());
    click(cx, "diff-span-whole");
    assert_eq!(*events.borrow(), [DiffEvent::WholeFileChanged(true)]);
    let whole_rows = view.read_with(cx, |v, _| v.row_count());
    assert!(whole_rows > hunks_rows);
    assert!(
        whole_rows > rows_before_toggle + 100,
        "{rows_before_toggle} -> {whole_rows}"
    );
    // Every line of the file: 200 context or changed lines, and a header for each hunk.
    let headers = (1..=200).filter(|i| i % 40 == 0).count() as u32;
    assert!(whole_rows >= 200 + headers);
    // The header that was at the top is still at the top: the position is kept.
    assert_eq!(rows(&view, cx)[0].kind, PaintedKind::Header);
    // The first row of the file is its first line, above the first header.
    view.update(cx, |v, cx| v.scroll_to_row(0, cx));
    cx.run_until_parked();
    let first = rows(&view, cx)[0].clone();
    assert_eq!((first.kind, first.new), (PaintedKind::Context, Some(1)));
    // The text is the same buffers, not a new computation.
    let (same, context) = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => (
            Arc::ptr_eq(&diff_before, &t.old_shared()),
            t.options().context,
        ),
        _ => unreachable!(),
    });
    assert!(same);
    assert_eq!(context, Context::WholeFileWithHeaders);
    // No gap above the headers in the whole-file form.
    view.update(cx, |v, cx| v.scroll_to_row(35, cx));
    cx.run_until_parked();
    let shown = rows(&view, cx);
    let header = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Header)
        .unwrap();
    assert_eq!(header.height, 34.);
    click(cx, "diff-span-hunks");
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), hunks_rows);
    assert_eq!(
        events.borrow()[1],
        DiffEvent::WholeFileChanged(false),
        "{:?}",
        events.borrow()
    );
}

#[gpui::test]
fn whole_file_and_back_keep_the_line_at_the_top(cx: &mut TestAppContext) {
    let (old, new) = code(400);
    for mode in [DiffMode::Unified, DiffMode::Split, DiffMode::Inline] {
        let choices = DiffChoices {
            mode,
            ..DiffChoices::default()
        };
        let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
        // Scroll into the second hunk, to a line that has a number whatever the layout.
        view.update(cx, |v, cx| v.scroll_to_row(12, cx));
        view.update(cx, |v, cx| v.scroll_by(0., 7., cx));
        cx.run_until_parked();
        let before = rows(&view, cx)[0].clone();
        let line = before.new.or(before.old).expect("a line at the top");
        assert_eq!(before.top, -7.);
        let rows_before = view.read_with(cx, |v, _| v.row_count());
        click(cx, "diff-span-whole");
        assert!(
            view.read_with(cx, |v, _| v.row_count()) > rows_before + 100,
            "{mode:?}"
        );
        let after = rows(&view, cx)[0].clone();
        assert!(
            after.new == Some(line) || after.old == Some(line),
            "{mode:?}: line {line} at the top, then {after:?}"
        );
        assert_eq!(after.top, -7., "{mode:?}");
        click(cx, "diff-span-hunks");
        let back = rows(&view, cx)[0].clone();
        assert!(
            back.new == Some(line) || back.old == Some(line),
            "{mode:?}: {back:?}"
        );
    }
}

// ---- A new document of the same file keeps the line at the top ---------------------------------------

#[gpui::test]
fn a_new_document_of_the_same_file_keeps_the_line_at_the_top_and_another_file_starts_over(
    cx: &mut TestAppContext,
) {
    let (old, new) = code(2000);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    view.update(cx, |v, cx| v.scroll_to_row(900, cx));
    view.update(cx, |v, cx| v.scroll_by(0., 5., cx));
    cx.run_until_parked();
    let before = rows(&view, cx)[0].clone();
    assert_eq!(before.top, -5.);
    // "Ignore whitespace" arrives as a new document of the same file.
    let again = DiffDocument::text(
        DiffHeader::new("src/sync/socket.ts", ChangeStatus::Modified),
        gitmedussa::TextDiff::compute(
            Some(old.as_bytes().to_vec()),
            Some(new.as_bytes().to_vec()),
            options(Context::WholeFile, true),
        )
        .unwrap(),
    );
    view.update(cx, |v, cx| v.set_document(again, cx));
    cx.run_until_parked();
    let after = rows(&view, cx)[0].clone();
    assert_eq!((after.old, after.new), (before.old, before.new));
    assert_eq!(after.top, -5.);
    // A "loading" state in between does not lose the place.
    view.update(cx, |v, cx| {
        v.set_document(
            DiffDocument::loading(DiffHeader::new(
                "src/sync/socket.ts",
                ChangeStatus::Modified,
            )),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(present(cx, "diff-state-loading"));
    let third = DiffDocument::text(
        DiffHeader::new("src/sync/socket.ts", ChangeStatus::Modified),
        gitmedussa::TextDiff::compute(
            Some(old.as_bytes().to_vec()),
            Some(new.as_bytes().to_vec()),
            options(Context::WholeFile, false),
        )
        .unwrap(),
    );
    view.update(cx, |v, cx| v.set_document(third, cx));
    cx.run_until_parked();
    let resumed = rows(&view, cx)[0].clone();
    assert_eq!((resumed.old, resumed.new), (before.old, before.new));
    // Another file starts at the top, also after a loading state.
    let other = DiffDocument::text(
        DiffHeader::new("src/other.ts", ChangeStatus::Modified),
        gitmedussa::TextDiff::compute(
            Some(old.as_bytes().to_vec()),
            Some(new.as_bytes().to_vec()),
            options(Context::WholeFile, false),
        )
        .unwrap(),
    );
    view.update(cx, |v, cx| v.set_document(other, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
    assert_eq!(rows(&view, cx)[0].row, 0);
}

// ---- Layouts of a large diff are built in the background ----------------------------------------------

fn large() -> (String, String) {
    let lines = FOREGROUND_BUILD_LINES as usize;
    code(lines)
}

#[gpui::test]
fn a_large_layout_is_built_in_the_background_and_the_position_is_carried_over(
    cx: &mut TestAppContext,
) {
    let (old, new) = large();
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    view.update(cx, |v, cx| v.scroll_to_row(20_001, cx));
    cx.run_until_parked();
    let before = rows(&view, cx)[0].clone();
    // The switch is asked for: the unified rows stay until the split layout arrives.
    view.update(cx, |v, cx| v.set_mode(DiffMode::Split, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    assert_eq!(
        view.read_with(cx, |v, _| v.painted().layout),
        Some(Layout::Unified)
    );
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.is_building()));
    assert_eq!(
        view.read_with(cx, |v, _| v.painted().layout),
        Some(Layout::Split)
    );
    let after = rows(&view, cx)[0].clone();
    assert!(
        after.new == before.new || after.old == before.old,
        "{before:?} -> {after:?}"
    );
    // Back to a layout that is kept: at once.
    view.update(cx, |v, cx| v.set_mode(DiffMode::Unified, cx));
    assert!(!view.read_with(cx, |v, _| v.is_building()));
}

#[gpui::test]
fn a_layout_that_arrives_after_the_document_was_replaced_is_dropped(cx: &mut TestAppContext) {
    let (old, new) = large();
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    view.update(cx, |v, cx| v.set_mode(DiffMode::Inline, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    // Another file is shown before the build is done.
    let small_old = numbered(30);
    let small_new = small_old.replace("line 5\n", "five\n");
    let mut other = document(&small_old, &small_new, hunks());
    other.header = DiffHeader::new("other.txt", ChangeStatus::Modified);
    view.update(cx, |v, cx| v.set_document(other, cx));
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.is_building()));
    let shown = view.read_with(cx, |v, _| v.painted().clone());
    assert_eq!(shown.layout, Some(Layout::Inline));
    assert!(
        shown.rows.len() < 20,
        "the rows of the small file: {}",
        shown.rows.len()
    );
    assert!(
        shown
            .rows
            .iter()
            .any(|r| r.texts[0].as_deref() == Some("line 4"))
    );
}

// ---- Smaller review items ------------------------------------------------------------------------------

fn wheel(cx: &mut VisualTestContext, dy: f32) {
    let at = bounds(cx, "diff-body").center();
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-dy))),
        ..Default::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_row_under_a_still_pointer_is_found_again_after_a_wheel_or_a_key_scroll(
    cx: &mut TestAppContext,
) {
    let (old, new) = code(500);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    let body = bounds(cx, "diff-body");
    cx.simulate_mouse_move(
        point(body.left() + px(300.), body.top() + px(110.)),
        None,
        gpui::Modifiers::none(),
    );
    cx.run_until_parked();
    // The whole-file diff of this file has one header (34 px), then lines of 20 px: 110 px down is
    // row 4 (34 + 3 * 20 = 94 .. 114), and a changed row is one with a "+" box: row 40 has one.
    wheel(cx, 20. * 38.);
    let hovered = view.read_with(cx, |v, _| v.hovered_row());
    assert_eq!(hovered.map(|(row, _)| row), Some(4 + 38));
    // The wheel on its own moved the rows under the pointer: the same for a key.
    view.update(cx, |v, cx| v.scroll_by(0., 20., cx));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.hovered_row())
            .map(|(row, _)| row),
        Some(4 + 39)
    );
}

#[gpui::test]
fn there_is_room_under_the_last_row_for_the_horizontal_scrollbar(cx: &mut TestAppContext) {
    let (old, new) = code(300);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    view.update(cx, |v, cx| v.scroll_by(0., 1e12, cx));
    cx.run_until_parked();
    let body = bounds(cx, "diff-body");
    let shown = rows(&view, cx);
    let last = shown.last().unwrap();
    let room = f32::from(body.size.height) - (last.top + last.height);
    assert!((room - 24.).abs() < 0.5, "{room} px under the last row");
}

#[gpui::test]
fn a_long_path_and_a_long_old_path_never_run_under_the_buttons(cx: &mut TestAppContext) {
    let long = "very/long/folder/names/".repeat(12);
    let header = DiffHeader::new(
        format!("{long}file_with_a_long_name.rs"),
        ChangeStatus::Renamed,
    )
    .with_old_path(format!("{long}old_file_with_a_long_name.rs"))
    .uncommitted();
    let mut doc = document("a\n", "b\n", hunks());
    doc.header = header;
    for width in [1000., 700., 480.] {
        let (_view, cx) = open(cx, doc.clone());
        resize(cx, width, 600.);
        let buttons: Vec<_> = ["diff-discard", "diff-stage", "diff-close"]
            .into_iter()
            .map(|s| bounds(cx, s))
            .collect();
        // Each path is one line, cut short: it does not wrap into a tall column.
        assert!(
            bounds(cx, "diff-path").size.height <= px(30.),
            "path at {width} px"
        );
        assert!(
            bounds(cx, "diff-old-path").size.height <= px(30.),
            "old path at {width} px"
        );
        assert!(
            bounds(cx, "diff-header").size.height <= px(110.),
            "header at {width} px"
        );
        for name in ["diff-path", "diff-old-path"] {
            let text = bounds(cx, name);
            for button in &buttons {
                assert!(
                    !text.intersects(button),
                    "{name} {text:?} runs under a button {button:?} at {width} px"
                );
            }
            assert!(
                text.right() <= bounds(cx, "diff-header").right(),
                "{name} at {width}"
            );
        }
    }
}

#[gpui::test]
fn the_cache_stays_within_twice_what_a_frame_uses_plus_its_slack(cx: &mut TestAppContext) {
    let (old, new) = code(20_000);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    for mode in [DiffMode::Unified, DiffMode::Split, DiffMode::Inline] {
        click(
            cx,
            match mode {
                DiffMode::Unified => "diff-mode-unified",
                DiffMode::Split => "diff-mode-split",
                DiffMode::Inline => "diff-mode-inline",
            },
        );
        for step in 0..120 {
            view.update(cx, |v, cx| v.scroll_by(0., 37. * 20. + step as f64, cx));
            cx.run_until_parked();
            let painted = view.read_with(cx, |v, _| v.painted().clone());
            assert!(
                painted.cache_len <= 2 * painted.cache_used + CACHE_SLACK * CACHES,
                "{mode:?}: {} entries after a frame that used {}",
                painted.cache_len,
                painted.cache_used
            );
        }
        view.update(cx, |v, cx| v.scroll_by(0., -1e12, cx));
    }
}

#[gpui::test]
fn a_frame_that_shows_the_same_rows_again_shapes_nothing(cx: &mut TestAppContext) {
    let (old, new) = code(500);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    assert!(view.read_with(cx, |v, _| v.painted().shaped) > 0);
    view.update(cx, |v, cx| v.scroll_by(0., 0.5, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.painted().shaped), 0);
}

#[gpui::test]
fn what_was_painted_is_recorded_only_when_asked(cx: &mut TestAppContext) {
    let (old, new) = code(50);
    let shared = SharedChoices::new();
    let (view, cx) = cx.add_visual_window(|_, cx| DiffView::new(shared, cx));
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, hunks()), cx)
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.painted().rows.is_empty()));
    assert!(
        view.read_with(cx, |v, _| v.row_count()) > 0,
        "the rows are painted all the same"
    );
    view.update(cx, |v, cx| {
        v.record_painted(true);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.painted().rows.is_empty()));
    view.update(cx, |v, cx| {
        v.record_painted(false);
        v.scroll_by(0., 20., cx);
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.painted().rows.is_empty()));
}

// ---- A document that arrives takes the choice of the view -----------------------------------------------

#[gpui::test]
fn a_document_that_arrives_is_shown_in_the_form_the_whole_file_choice_asks_for(
    cx: &mut TestAppContext,
) {
    let (old, new) = code(200);
    let choices = DiffChoices {
        whole_file: true,
        ..DiffChoices::default()
    };
    // The owner computed it with the usual context: the view brings it to the chosen form.
    let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
    let whole_rows = view.read_with(cx, |v, _| v.row_count());
    assert!(whole_rows >= 200);
    // A document of another file, still with the usual context.
    let mut other = document(&old, &new, hunks());
    other.header = DiffHeader::new("other.rs", ChangeStatus::Modified);
    view.update(cx, |v, cx| v.set_document(other, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), whole_rows);
    // Whole file was switched off while "loading" was shown: the document that arrives is hunks.
    view.update(cx, |v, cx| {
        v.set_document(
            DiffDocument::loading(DiffHeader::new("other.rs", ChangeStatus::Modified)),
            cx,
        )
    });
    view.update(cx, |v, cx| v.set_whole_file(false, cx));
    let mut again = DiffDocument::text(
        DiffHeader::new("other.rs", ChangeStatus::Modified),
        gitmedussa::TextDiff::compute(
            Some(old.as_bytes().to_vec()),
            Some(new.as_bytes().to_vec()),
            options(Context::WholeFileWithHeaders, false),
        )
        .unwrap(),
    );
    again.header = DiffHeader::new("other.rs", ChangeStatus::Modified);
    view.update(cx, |v, cx| v.set_document(again, cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.row_count()) < whole_rows);
    let context = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => t.options().context,
        _ => unreachable!(),
    });
    assert_eq!(context, Context::Lines(3));
}

/// Delivers the frames the view asked for, until it asks for no more.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..400 {
        cx.run_until_parked();
        let asked = cx.update(|window, app| window.run_next_frame_callbacks(app));
        if asked == 0 {
            return;
        }
    }
    panic!("the view keeps asking for frames");
}

fn with_wide_line(n: usize, at: usize) -> (String, String) {
    let (old, new) = code(n);
    let wide = format!("let wide = \"{}\";\n", "w".repeat(3000));
    let put = |text: &str| {
        let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
        lines[at - 1] = &wide;
        lines.concat()
    };
    (put(&old), put(&new).replace("compute(1,", "compute(2,"))
}

#[gpui::test]
fn the_horizontal_extent_counts_the_wide_lines_the_scan_reaches_and_not_those_past_its_cap(
    cx: &mut TestAppContext,
) {
    // 100,000 lines a side; the scan reads at most 50,000, old side first.
    let (old, new) = with_wide_line(100_000, 30_000);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    resize(cx, 1000., 700.);
    settle(cx);
    view.update(cx, |v, cx| v.scroll_by(1e12, 0., cx));
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.scroll_left()) > 3000.,
        "a wide line the scan reaches"
    );
    let (old, new) = with_wide_line(100_000, 70_000);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    resize(cx, 1000., 700.);
    settle(cx);
    view.update(cx, |v, cx| v.scroll_by(1e12, 0., cx));
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.scroll_left()) < 1000.,
        "a wide line past the cap"
    );
    // It widens the content when it is shown.
    view.update(cx, |v, cx| v.scroll_to_row(71_740, cx));
    settle(cx);
    view.update(cx, |v, cx| v.scroll_by(1e12, 0., cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.scroll_left()) > 3000.);
}

// ---- Where a layout is built ----------------------------------------------------------------------------

fn many_hunks(count: usize) -> DiffDocument {
    // One change in every other line, no context: `count` hunks in `4 * count` lines.
    let old: String = (0..2 * count).map(|i| format!("line {i}\n")).collect();
    let new: String = (0..2 * count)
        .map(|i| {
            if i % 2 == 0 {
                format!("changed {i}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    DiffDocument::text(
        DiffHeader::new("many.txt", ChangeStatus::Modified),
        gitmedussa::TextDiff::compute(
            Some(old.into_bytes()),
            Some(new.into_bytes()),
            options(Context::Lines(0), false),
        )
        .unwrap(),
    )
}

#[gpui::test]
fn a_diff_with_many_hunks_builds_its_layouts_in_the_background_and_one_with_fewer_does_not(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open(cx, many_hunks(FOREGROUND_BUILD_HUNKS));
    view.update(cx, |v, cx| v.set_mode(DiffMode::Split, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    cx.run_until_parked();
    let (view, cx) = open(cx, many_hunks(FOREGROUND_BUILD_HUNKS - 1));
    view.update(cx, |v, cx| v.set_mode(DiffMode::Split, cx));
    assert!(!view.read_with(cx, |v, _| v.is_building()));
    assert_eq!(
        view.read_with(cx, |v, _| v.painted().layout),
        Some(Layout::Split)
    );
}

#[gpui::test]
fn the_unified_rows_of_a_large_diff_need_no_build_but_the_others_do(cx: &mut TestAppContext) {
    let (old, new) = large();
    let shared = SharedChoices::new();
    let (view, cx) = cx.add_visual_window(|_, cx| DiffView::new(shared, cx));
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, whole_file()), cx)
    });
    assert!(!view.read_with(cx, |v, _| v.is_building()));
    assert!(view.read_with(cx, |v, _| v.row_count()) > 0, "rows at once");
    view.update(cx, |v, cx| v.set_mode(DiffMode::Inline, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    cx.run_until_parked();
}

// ---- A new document that is not ready yet, and an idle view ---------------------------------------------

#[gpui::test]
fn while_the_first_layout_of_a_large_document_is_built_the_view_says_it_is_preparing(
    cx: &mut TestAppContext,
) {
    let (old, new) = large();
    let choices = DiffChoices {
        mode: DiffMode::Split,
        ..DiffChoices::default()
    };
    let shared = SharedChoices::new();
    shared.set(choices);
    let (view, cx) = cx.add_visual_window(|_, cx| DiffView::new(shared, cx));
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, whole_file()), cx)
    });
    assert!(view.read_with(cx, |v, _| v.is_building()));
    assert!(
        present(cx, "diff-state-preparing"),
        "the build is under way"
    );
    assert!(!present(cx, "diff-body"));
    cx.run_until_parked();
    assert!(!present(cx, "diff-state-preparing"));
    assert!(present(cx, "diff-body"));
    // A layout switch of the same document keeps the rows: no panel.
    view.update(cx, |v, cx| v.set_mode(DiffMode::Inline, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    assert!(!present(cx, "diff-state-preparing"));
    assert!(present(cx, "diff-body"));
    cx.run_until_parked();
}

#[gpui::test]
fn a_view_that_has_finished_its_work_asks_for_no_more_frames(cx: &mut TestAppContext) {
    // 100,000 lines: the width scan takes several frames, then it is done.
    let (old, new) = code(100_000);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    settle(cx);
    for _ in 0..3 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let asked = cx.update(|window, app| window.run_next_frame_callbacks(app));
        assert_eq!(asked, 0, "an idle view asked for another frame");
    }
    // A scroll to the very end draws lines nobody has seen, and then it is quiet again.
    view.update(cx, |v, cx| v.scroll_by(0., 1e12, cx));
    settle(cx);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(
        cx.update(|window, app| window.run_next_frame_callbacks(app)),
        0
    );
}

#[gpui::test]
fn a_whole_file_toggle_on_a_large_diff_is_prepared_away_from_the_ui_thread(
    cx: &mut TestAppContext,
) {
    let (old, new) = large();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    view.update(cx, |v, cx| v.scroll_to_row(300, cx));
    cx.run_until_parked();
    let before_rows = view.read_with(cx, |v, _| v.row_count());
    let first = rows(&view, cx)[0].clone();
    let line = first.new.or(first.old).expect("a line at the top");
    view.update(cx, |v, cx| v.set_whole_file(true, cx));
    // Nothing was computed on the UI thread: the rows painted are still the old ones.
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), before_rows);
    assert!(present(cx, "diff-body"));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.row_count()) > before_rows + 1000);
    let after = rows(&view, cx)[0].clone();
    assert!(
        after.new == Some(line) || after.old == Some(line),
        "{first:?} -> {after:?}"
    );
    // Back, and then forth again before the first answer: the last choice wins.
    view.update(cx, |v, cx| {
        v.set_whole_file(false, cx);
        v.set_whole_file(true, cx);
    });
    cx.run_until_parked();
    let context = view.read_with(cx, |v, _| match &v.document().unwrap().body {
        DiffBody::Text(t) => t.options().context,
        _ => unreachable!(),
    });
    assert_eq!(context, Context::WholeFileWithHeaders);
    view.update(cx, |v, cx| {
        v.set_whole_file(false, cx);
        v.set_whole_file(true, cx);
        v.set_whole_file(false, cx);
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), before_rows);
}

#[gpui::test]
fn a_large_document_that_arrives_with_whole_file_chosen_is_prepared_away_from_the_ui_thread(
    cx: &mut TestAppContext,
) {
    let (old, new) = large();
    let choices = DiffChoices {
        whole_file: true,
        ..DiffChoices::default()
    };
    let shared = SharedChoices::new();
    shared.set(choices);
    let (view, cx) = cx.add_visual_window(|_, cx| DiffView::new(shared, cx));
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, hunks()), cx)
    });
    assert!(present(cx, "diff-state-preparing"));
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), 0);
    cx.run_until_parked();
    assert!(present(cx, "diff-body"));
    assert!(view.read_with(cx, |v, _| v.row_count()) > 40_000);
}

#[gpui::test]
fn a_layout_that_was_building_for_the_old_context_never_shows_up_for_the_new_one(
    cx: &mut TestAppContext,
) {
    let (old, new) = large();
    let whole = DiffChoices {
        mode: DiffMode::Split,
        whole_file: true,
        ..DiffChoices::default()
    };
    let (reference, cx) = open_with(cx, whole, document(&old, &new, hunks()));
    let expected = reference.read_with(cx, |v, _| v.row_count());
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    // The split layout of the hunks is asked for, then left for the unified one, and "whole file"
    // is toggled before the split build is back.
    view.update(cx, |v, cx| v.set_mode(DiffMode::Split, cx));
    assert!(view.read_with(cx, |v, _| v.is_building()));
    view.update(cx, |v, cx| {
        v.set_mode(DiffMode::Unified, cx);
        v.set_whole_file(true, cx);
    });
    cx.run_until_parked();
    view.update(cx, |v, cx| v.set_mode(DiffMode::Split, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.row_count()), expected);
}
