//! Headless tests of the diff view on GPUI's test platform: what is laid out and painted for a
//! document, in both layouts, and how the view reacts to scrolling and to its controls. Element
//! positions come from debug selectors (debug builds only: run with plain `cargo test`).
//!
//! On this platform every character is 0.6 em wide, so horizontal arithmetic is deterministic;
//! nothing here asserts a real font's metrics.

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use diff_common::*;
use gitmedussa::{
    DiffChoices, DiffEvent, DiffMode, HEADER_H, HUNK_GAP, LINE_H, Layout, MAX_LINE_BYTES,
    PaintedKind, PaintedRow,
};
use gpui::{Hsla, ScrollEvent, TestAppContext, point, px, rgb};

fn one_change() -> (String, String) {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    (old, new)
}

fn kinds(rows: &[PaintedRow]) -> Vec<PaintedKind> {
    rows.iter().map(|r| r.kind).collect()
}

fn text_of(row: &PaintedRow, side: usize) -> Option<&str> {
    row.texts[side].as_deref()
}

#[gpui::test]
fn the_unified_layout_shows_the_hunk_header_context_removed_and_added_rows(
    cx: &mut TestAppContext,
) {
    use PaintedKind::*;
    let (old, new) = one_change();
    let (view, _cx) = open(cx, document(&old, &new, hunks()));
    let painted = view.read_with(_cx, |v, _| v.painted().clone());
    assert_eq!(painted.layout, Some(Layout::Unified));
    assert_eq!(
        kinds(&painted.rows),
        [
            Header, Context, Context, Context, Removed, Added, Context, Context, Context
        ]
    );
    let removed = &painted.rows[4];
    assert_eq!((removed.old, removed.new), (Some(5), None));
    assert_eq!(text_of(removed, 0), Some("line 5"));
    let added = &painted.rows[5];
    assert_eq!((added.old, added.new), (None, Some(5)));
    assert_eq!(text_of(added, 0), Some("five"));
    let context = &painted.rows[1];
    assert_eq!((context.old, context.new), (Some(2), Some(2)));
}

#[gpui::test]
fn the_split_layout_puts_the_removed_and_the_added_line_in_one_row(cx: &mut TestAppContext) {
    use PaintedKind::*;
    let (old, new) = one_change();
    let choices = DiffChoices {
        mode: DiffMode::Split,
        ..DiffChoices::default()
    };
    let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    assert_eq!(painted.layout, Some(Layout::Split));
    assert_eq!(
        kinds(&painted.rows),
        [
            Header, Context, Context, Context, Changed, Context, Context, Context
        ]
    );
    let changed = &painted.rows[4];
    assert_eq!((changed.old, changed.new), (Some(5), Some(5)));
    assert_eq!(text_of(changed, 0), Some("line 5"));
    assert_eq!(text_of(changed, 1), Some("five"));
}

#[gpui::test]
fn a_view_starts_from_the_choices_it_is_given(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let choices = DiffChoices {
        mode: DiffMode::Split,
        ignore_whitespace: true,
        ..DiffChoices::default()
    };
    let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
    assert_eq!(view.read_with(cx, |v, _| v.choices()), choices);
}

fn has_quad(cx: &mut crate::visual::VisualTestContext, colour: u32) -> bool {
    let wanted = Hsla::from(rgb(colour));
    cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .any(|quad| quad.background.as_solid() == Some(wanted))
    })
}

#[gpui::test]
fn removed_and_added_lines_have_the_mockups_backgrounds_in_both_layouts(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let choices = DiffChoices {
            mode,
            ..DiffChoices::default()
        };
        let (_view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
        assert!(has_quad(cx, 0x2b1a1e), "{mode:?}: removed background");
        assert!(has_quad(cx, 0x17281e), "{mode:?}: added background");
        assert!(has_quad(cx, 0x361e24), "{mode:?}: removed gutter");
        assert!(has_quad(cx, 0x1b3123), "{mode:?}: added gutter");
        assert!(has_quad(cx, 0x20242b), "{mode:?}: hunk header strip");
    }
}

#[gpui::test]
fn a_hunk_header_is_taller_and_the_second_one_has_a_gap_above_it(cx: &mut TestAppContext) {
    let old = numbered(60);
    let new = old
        .replace("line 5\n", "five\n")
        .replace("line 50\n", "fifty\n");
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    let headers: Vec<_> = painted
        .rows
        .iter()
        .filter(|r| r.kind == PaintedKind::Header)
        .collect();
    assert_eq!(headers.len(), 2);
    assert_eq!(headers[0].height, HEADER_H as f32);
    assert_eq!(headers[1].height, (HEADER_H + HUNK_GAP) as f32);
    assert_eq!(painted.rows[1].height, LINE_H as f32);
}

#[gpui::test]
fn the_whole_file_form_has_no_gap_above_headers(cx: &mut TestAppContext) {
    let old = numbered(60);
    let new = old
        .replace("line 5\n", "five\n")
        .replace("line 50\n", "fifty\n");
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    assert_eq!(painted.rows[0].height, HEADER_H as f32);
    assert!(
        painted
            .rows
            .iter()
            .all(|r| r.kind != PaintedKind::Header || r.height == HEADER_H as f32)
    );
}

// ---- Only visible rows -------------------------------------------------------------------

/// 100,000 lines with a change here and there, the whole file as one hunk.
fn huge() -> diff_common_huge::Huge {
    diff_common_huge::make()
}

mod diff_common_huge {
    use super::*;

    pub struct Huge {
        pub old: String,
        pub new: String,
    }

    pub fn make() -> Huge {
        let old = numbered(100_000);
        let mut new = String::with_capacity(old.len());
        for i in 1..=100_000 {
            match i % 5000 {
                0 => new.push_str(&format!("changed {i}\n")),
                1 => {} // removed
                _ => new.push_str(&format!("line {i}\n")),
            }
        }
        Huge { old, new }
    }
}

#[gpui::test]
fn a_huge_diff_lays_out_only_the_rows_in_view_at_the_top_the_middle_and_the_bottom(
    cx: &mut TestAppContext,
) {
    let huge = huge();
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let choices = DiffChoices {
            mode,
            ..DiffChoices::default()
        };
        let (view, cx) = open_with(cx, choices, document(&huge.old, &huge.new, whole_file()));
        let body = bounds(cx, "diff-body");
        let most = (f32::from(body.size.height) / LINE_H as f32).ceil() as usize + 2;
        let fewest = (f32::from(body.size.height) / (HEADER_H as f32 + LINE_H as f32)) as usize;
        let total = view.read_with(cx, |v, _| v.row_count());
        assert!(total > 99_000, "{mode:?}: {total} rows");
        for target in [0, total / 2, total - 1] {
            view.update(cx, |v, cx| v.scroll_to_row(target, cx));
            cx.run_until_parked();
            let painted = view.read_with(cx, |v, _| v.painted().clone());
            assert!(
                painted.rows.len() >= fewest && painted.rows.len() <= most,
                "{mode:?} at row {target}: {} rows laid out, {fewest} to {most} expected",
                painted.rows.len()
            );
            if target == total - 1 {
                assert_eq!(painted.rows.last().unwrap().row, total - 1);
            } else {
                assert_eq!(painted.rows.first().unwrap().row, target);
            }
        }
    }
}

#[gpui::test]
fn the_shaped_text_cache_stays_near_the_visible_rows_and_goes_with_the_document(
    cx: &mut TestAppContext,
) {
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    let body = bounds(cx, "diff-body");
    let visible = (f32::from(body.size.height) / LINE_H as f32).ceil() as usize + 2;
    let mut most = 0;
    for step in 0..300 {
        view.update(cx, |v, cx| v.scroll_by(0., 300. * 20. + step as f64, cx));
        cx.run_until_parked();
        most = most.max(view.read_with(cx, |v, _| v.painted().cache_len));
    }
    assert!(
        most <= 8 * visible + 256,
        "the cache grew to {most} entries for {visible} visible rows"
    );
    assert!(view.read_with(cx, |v, _| v.scroll_top()) > 1_000_000.);
    // A new document starts with an empty cache.
    let (old, new) = one_change();
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, hunks()), cx)
    });
    cx.run_until_parked();
    let after = view.read_with(cx, |v, _| v.painted().clone());
    assert!(
        after.cache_len < 60,
        "{} entries after a new document",
        after.cache_len
    );
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
}

// ---- Long lines and odd bytes ---------------------------------------------------------------

#[gpui::test]
fn a_megabyte_line_never_reaches_the_text_system_whole(cx: &mut TestAppContext) {
    let long = "x".repeat(1_000_000);
    let (view, cx) = open(cx, document("a\n", &format!("a\n{long}\n"), hunks()));
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    assert!(
        painted.longest_shaped_bytes < MAX_LINE_BYTES + 200,
        "{} bytes shaped",
        painted.longest_shaped_bytes
    );
    let row = painted
        .rows
        .iter()
        .find(|r| text_of(r, 0).is_some_and(|t| t.starts_with("xxx")))
        .expect("the long line is shown");
    let shown = text_of(row, 0).unwrap();
    assert!(
        shown.ends_with("more bytes not shown"),
        "{}",
        &shown[shown.len() - 40..]
    );
    assert!(shown.contains("995,904"));
}

#[gpui::test]
fn crlf_tabs_invalid_bytes_and_a_missing_final_newline_are_shown_sensibly(cx: &mut TestAppContext) {
    let old = b"keep\r\nold\r\n".as_slice();
    let new = b"keep\r\n\ttabbed\r\nbad \xff byte\r\nlast".as_slice();
    let (view, cx) = open(cx, bytes_document(old, new, hunks()));
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    let texts: Vec<_> = painted.rows.iter().filter_map(|r| text_of(r, 0)).collect();
    assert!(
        texts.contains(&"keep"),
        "CRLF leaves no carriage return: {texts:?}"
    );
    assert!(
        texts.contains(&"    tabbed"),
        "a tab is four columns: {texts:?}"
    );
    assert!(texts.contains(&"bad \u{FFFD} byte"), "{texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("last") && t.ends_with("No newline at end of file")),
        "{texts:?}"
    );
    assert!(texts.iter().all(|t| !t.contains('\r') && !t.contains('\t')));
}

// ---- Scrolling ---------------------------------------------------------------------------------

fn wide_document() -> gitmedussa::DiffDocument {
    let wide = "w".repeat(600);
    document("a\n", &format!("a\n{wide}\n"), hunks())
}

#[gpui::test]
fn a_line_wider_than_the_pane_scrolls_sideways_in_both_layouts(cx: &mut TestAppContext) {
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let choices = DiffChoices {
            mode,
            ..DiffChoices::default()
        };
        let (view, cx) = open_with(cx, choices, wide_document());
        resize(cx, 1000., 700.);
        assert_eq!(view.read_with(cx, |v, _| v.scroll_left()), 0.);
        view.update(cx, |v, cx| v.scroll_by(150., 0., cx));
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.scroll_left()), 150., "{mode:?}");
        view.update(cx, |v, cx| v.scroll_by(1_000_000., 0., cx));
        cx.run_until_parked();
        let left = view.read_with(cx, |v, _| v.scroll_left());
        // 600 characters of 7.5 px, 8 px of padding, and the part of the pane that shows text.
        assert!(left > 3000. && left < 4600., "{mode:?}: scrolled to {left}");
        // Both sides of a split row scroll together: there is one position.
        let painted = view.read_with(cx, |v, _| v.painted().clone());
        assert_eq!(painted.text_scroll_left, left as f32);
    }
}

#[gpui::test]
fn a_short_diff_does_not_scroll(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    view.update(cx, |v, cx| v.scroll_by(500., 500., cx));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| (v.scroll_top(), v.scroll_left())),
        (0., 0.)
    );
}

fn wheel(cx: &mut crate::visual::VisualTestContext, dx: f32, dy: f32) {
    wheel_by(cx, gpui::ScrollDelta::Pixels(point(px(dx), px(dy))));
}

fn wheel_by(cx: &mut crate::visual::VisualTestContext, delta: gpui::ScrollDelta) {
    let at = bounds(cx, "diff-body").center();
    cx.simulate_event(ScrollEvent {
        position: at,
        delta,
        ..Default::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_wheel_scrolls_and_stops_at_the_ends(cx: &mut TestAppContext) {
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    wheel(cx, 0., -100.);
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 100.);
    wheel(cx, 0., 40.);
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 60.);
    wheel(cx, 0., 10_000.);
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
}

/// A wheel with notches reports lines, or whole pages where Windows is set to scroll "one screen at
/// a time".
#[gpui::test]
fn a_wheel_that_reports_lines_or_pages_scrolls_by_lines_and_by_the_height_of_the_body(
    cx: &mut TestAppContext,
) {
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    let page = f64::from(f32::from(bounds(cx, "diff-body").size.height));
    assert!(page > 10. * LINE_H, "{page}");
    wheel_by(cx, gpui::ScrollDelta::Lines(point(0., -3.)));
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 3. * LINE_H);
    wheel_by(cx, gpui::ScrollDelta::Pages(point(0., -2.)));
    assert_eq!(
        view.read_with(cx, |v, _| v.scroll_top()),
        3. * LINE_H + 2. * page
    );
    wheel_by(cx, gpui::ScrollDelta::Pages(point(0., 1.)));
    assert_eq!(
        view.read_with(cx, |v, _| v.scroll_top()),
        3. * LINE_H + page
    );
}

#[gpui::test]
fn the_keys_scroll_a_line_a_page_and_to_the_ends(cx: &mut TestAppContext) {
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    focus(cx, &view);
    cx.simulate_keystrokes("down");
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), LINE_H);
    cx.simulate_keystrokes("up");
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
    let page = f64::from(f32::from(bounds(cx, "diff-body").size.height));
    cx.simulate_keystrokes("pagedown");
    let moved = view.read_with(cx, |v, _| v.scroll_top());
    assert!(
        moved > page - 2. * LINE_H && moved <= page,
        "{moved} for a page of {page}"
    );
    cx.simulate_keystrokes("end");
    let end = view.read_with(cx, |v, _| v.painted().rows.last().map(|r| r.row));
    assert_eq!(end, Some(view.read_with(cx, |v, _| v.row_count()) - 1));
    cx.simulate_keystrokes("home");
    assert_eq!(view.read_with(cx, |v, _| v.scroll_top()), 0.);
}

// ---- Changing layout keeps the reading position ----------------------------------------------

fn same_file_line(a: &PaintedRow, b: &PaintedRow) -> bool {
    match (a.old, a.new) {
        (Some(o), _) => b.old == Some(o),
        (None, Some(n)) => b.new == Some(n),
        _ => false,
    }
}

#[gpui::test]
fn switching_between_unified_and_split_keeps_the_same_line_at_the_top(cx: &mut TestAppContext) {
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    let (events, _subscription) = record(cx, &view);
    // 25 rows into the third change block, so that a removed line is likely at the top.
    for target in [10_000, 25_001, 49_999, 77_777] {
        view.update(cx, |v, cx| v.scroll_to_row(target, cx));
        cx.run_until_parked();
        let before = view.read_with(cx, |v, _| v.painted().rows[0].clone());
        click(cx, "diff-mode-split");
        assert_eq!(view.read_with(cx, |v, _| v.choices().mode), DiffMode::Split);
        let after = view.read_with(cx, |v, _| v.painted().rows[0].clone());
        assert!(
            same_file_line(&before, &after),
            "{before:?} became {after:?}"
        );
        click(cx, "diff-mode-unified");
        let back = view.read_with(cx, |v, _| v.painted().rows[0].clone());
        assert!(same_file_line(&after, &back), "{after:?} became {back:?}");
        assert_eq!(back.row, before.row);
    }
    assert_eq!(
        events.borrow()[..2],
        [
            DiffEvent::ModeChanged(DiffMode::Split),
            DiffEvent::ModeChanged(DiffMode::Unified)
        ]
    );
}

#[gpui::test]
fn switching_the_layout_needs_no_new_document(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let before = view.read_with(cx, |v, _| v.document().map(|d| d.header.clone()));
    click(cx, "diff-mode-split");
    assert_eq!(
        view.read_with(cx, |v, _| v.painted().layout),
        Some(Layout::Split)
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.document().map(|d| d.header.clone())),
        before
    );
}

// ---- The header and its switches ------------------------------------------------------------

#[gpui::test]
fn the_header_has_every_control_of_the_mockup(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (_view, cx) = open(cx, document(&old, &new, hunks()));
    for selector in [
        "diff-header",
        "diff-path",
        "diff-stats",
        "diff-status",
        "diff-discard",
        "diff-stage",
        "diff-close",
        "diff-mode-unified",
        "diff-mode-split",
        "diff-mode-inline",
        "diff-word-diff",
        "diff-ignore-whitespace",
        "diff-span-hunks",
        "diff-span-whole",
        "diff-body",
    ] {
        assert!(present(cx, selector), "`{selector}` is not drawn");
    }
}

#[gpui::test]
fn ignore_whitespace_and_the_whole_file_switch_emit_events_and_are_remembered(
    cx: &mut TestAppContext,
) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    click(cx, "diff-ignore-whitespace");
    assert!(view.read_with(cx, |v, _| v.choices().ignore_whitespace));
    click(cx, "diff-ignore-whitespace");
    assert!(!view.read_with(cx, |v, _| v.choices().ignore_whitespace));
    click(cx, "diff-span-whole");
    assert!(view.read_with(cx, |v, _| v.choices().whole_file));
    click(cx, "diff-span-hunks");
    assert!(!view.read_with(cx, |v, _| v.choices().whole_file));
    assert_eq!(
        *events.borrow(),
        [
            DiffEvent::IgnoreWhitespaceChanged(true),
            DiffEvent::IgnoreWhitespaceChanged(false),
            DiffEvent::WholeFileChanged(true),
            DiffEvent::WholeFileChanged(false),
        ]
    );
}

#[gpui::test]
fn the_close_button_and_escape_ask_for_the_diff_to_be_closed(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    click(cx, "diff-close");
    focus(cx, &view);
    cx.simulate_keystrokes("escape");
    assert_eq!(
        *events.borrow(),
        [DiffEvent::CloseRequested, DiffEvent::CloseRequested]
    );
}

#[gpui::test]
fn what_is_not_built_yet_is_drawn_but_does_nothing(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    let before = view.read_with(cx, |v, _| v.choices());
    for selector in ["diff-stage", "diff-discard"] {
        click(cx, selector);
    }
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
    assert_eq!(view.read_with(cx, |v, _| v.choices()), before);
}

#[gpui::test]
fn the_header_names_the_file_and_what_happened_to_it(cx: &mut TestAppContext) {
    use gitmedussa::{ChangeStatus, DiffDocument, DiffHeader};
    let (old, new) = one_change();
    let mut doc = document(&old, &new, hunks());
    doc.header =
        DiffHeader::new("src/new/name.rs", ChangeStatus::Renamed).with_old_path("src/old.rs");
    let doc = DiffDocument::new(doc.header, doc.body);
    let (_view, cx) = open(cx, doc);
    assert!(present(cx, "diff-old-path"));
}

// ---- Hover and the scrollbars -------------------------------------------------------------------

#[gpui::test]
fn the_row_under_the_pointer_is_tracked_and_forgotten_when_it_leaves(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let body = bounds(cx, "diff-body");
    // Rows: header (34 px), then three context lines, then the removed line.
    let removed_row = point(
        body.left() + px(200.),
        body.top() + px(34. + 3. * 20. + 10.),
    );
    cx.simulate_mouse_move(removed_row, None, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.hovered_row()), Some((4, false)));
    let header = bounds(cx, "diff-header").center();
    cx.simulate_mouse_move(header, None, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.hovered_row()), None);
}

#[gpui::test]
fn in_the_split_layout_the_pointer_tells_the_side(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let choices = DiffChoices {
        mode: DiffMode::Split,
        ..DiffChoices::default()
    };
    let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
    let body = bounds(cx, "diff-body");
    let y = body.top() + px(34. + 3. * 20. + 10.);
    cx.simulate_mouse_move(
        point(body.left() + px(100.), y),
        None,
        gpui::Modifiers::none(),
    );
    assert_eq!(view.read_with(cx, |v, _| v.hovered_row()), Some((4, false)));
    cx.simulate_mouse_move(
        point(body.right() - px(100.), y),
        None,
        gpui::Modifiers::none(),
    );
    assert_eq!(view.read_with(cx, |v, _| v.hovered_row()), Some((4, true)));
}

#[gpui::test]
fn a_click_on_the_scrollbar_track_jumps_there_and_the_thumb_can_be_dragged(
    cx: &mut TestAppContext,
) {
    use gpui::{Modifiers, MouseButton};
    let huge = huge();
    let (view, cx) = open(cx, document(&huge.old, &huge.new, whole_file()));
    view.update(cx, |v, cx| v.scroll_by(0., 1e12, cx));
    cx.run_until_parked();
    let end = view.read_with(cx, |v, _| v.scroll_top());
    view.update(cx, |v, cx| v.scroll_by(0., -1e12, cx));
    cx.run_until_parked();
    let track = bounds(cx, "diff-scrollbar-vertical");
    assert!(end > 1_000_000.);

    // A click near the bottom of the track.
    cx.simulate_click(
        point(track.center().x, track.bottom() - px(2.)),
        Modifiers::none(),
    );
    cx.run_until_parked();
    let jumped = view.read_with(cx, |v, _| v.scroll_top());
    assert!(jumped > 0.95 * end, "{jumped} of {end}");

    // Drag the thumb from the top to the middle of the track.
    view.update(cx, |v, cx| v.scroll_by(0., -1e12, cx));
    cx.run_until_parked();
    cx.simulate_mouse_down(
        point(track.center().x, track.top() + px(4.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        point(track.center().x, track.center().y),
        Some(MouseButton::Left),
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(track.center().x, track.center().y),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();
    let dragged = view.read_with(cx, |v, _| v.scroll_top());
    assert!(
        dragged > 0.4 * end && dragged < 0.6 * end,
        "{dragged} of {end}"
    );
}

#[gpui::test]
fn the_horizontal_scrollbar_scrolls_a_wide_diff(cx: &mut TestAppContext) {
    use gpui::Modifiers;
    let (view, cx) = open(cx, wide_document());
    resize(cx, 1000., 700.);
    view.update(cx, |v, cx| v.scroll_by(1e12, 0., cx));
    cx.run_until_parked();
    let max = view.read_with(cx, |v, _| v.scroll_left());
    assert!(max > 3000.);
    view.update(cx, |v, cx| v.scroll_by(-1e12, 0., cx));
    cx.run_until_parked();
    let track = bounds(cx, "diff-scrollbar-horizontal");
    cx.simulate_click(
        point(track.right() - px(2.), track.center().y),
        Modifiers::none(),
    );
    cx.run_until_parked();
    let jumped = view.read_with(cx, |v, _| v.scroll_left());
    assert!(jumped > 0.95 * max, "{jumped} of {max}");
}

// ---- Review: what a replaced document, a layout switch and a disabled control must do ---------

fn lettered(prefix: &str, n: usize) -> String {
    (1..=n).map(|i| format!("{prefix} {i}\n")).collect()
}

#[gpui::test]
fn a_replaced_document_paints_its_own_text_not_the_cached_text_of_the_one_before(
    cx: &mut TestAppContext,
) {
    // The cache is keyed by (side, line index): without a clear, B would paint A's lines.
    let a_old = lettered("alpha", 10);
    let a_new = a_old.replace("alpha 5\n", "alpha five\n");
    let (view, cx) = open(cx, document(&a_old, &a_new, hunks()));
    let shown = |view: &gpui::Entity<gitmedussa::DiffView>,
                 cx: &mut crate::visual::VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.painted()
                .rows
                .iter()
                .flat_map(|r| r.texts.iter().flatten().map(|t| t.to_string()))
                .collect::<Vec<_>>()
        })
    };
    assert!(shown(&view, cx).iter().any(|t| t.starts_with("alpha")));
    let b_old = lettered("bravo", 10);
    let b_new = b_old.replace("bravo 5\n", "bravo five\n");
    view.update(cx, |v, cx| {
        v.set_document(document(&b_old, &b_new, hunks()), cx)
    });
    cx.run_until_parked();
    let texts = shown(&view, cx);
    assert!(!texts.is_empty());
    assert!(
        texts.iter().all(|t| t.starts_with("bravo")),
        "painted {texts:?} after the new document"
    );
}

#[gpui::test]
fn switching_the_layout_keeps_the_offset_inside_a_row_in_a_long_change_block(
    cx: &mut TestAppContext,
) {
    // 39 context lines, then 30 removed lines followed by 30 added ones: in the split layout the
    // two halves of the block share 30 rows.
    let old = lettered("same", 39) + &lettered("old", 30) + &lettered("tail", 30);
    let new = lettered("same", 39) + &lettered("new", 30) + &lettered("tail", 30);
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    for (target, expected) in [(39 + 6, 45), (39 + 30 + 6, 45)] {
        click(cx, "diff-mode-unified");
        view.update(cx, |v, cx| {
            v.scroll_to_row(target, cx);
            v.scroll_by(0., 7., cx);
        });
        cx.run_until_parked();
        let before = view.read_with(cx, |v, _| v.painted().rows[0].clone());
        assert_eq!(before.top, -7.);
        click(cx, "diff-mode-split");
        let after = view.read_with(cx, |v, _| v.painted().rows[0].clone());
        assert_eq!(after.row, expected, "{before:?} -> {after:?}");
        assert_eq!(
            after.top, -7.,
            "the 7 px inside the row are kept: {after:?}"
        );
    }
}

#[gpui::test]
fn the_inline_layout_can_be_chosen_like_the_others(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    click(cx, "diff-mode-inline");
    assert_eq!(
        view.read_with(cx, |v, _| v.choices().mode),
        DiffMode::Inline
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.painted().layout),
        Some(Layout::Inline)
    );
    assert_eq!(*events.borrow(), [DiffEvent::ModeChanged(DiffMode::Inline)]);
}

fn pointer_cursor_over(cx: &mut crate::visual::VisualTestContext, selector: &'static str) -> bool {
    let at = bounds(cx, selector).center();
    cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
    cx.run_until_parked();
    let state = TestAppContext::update(&cx.cx, |app| app.debug_state());
    state
        .to_string()
        .contains("\"cursor_style\":\"PointingHand\"")
}

#[gpui::test]
fn a_disabled_control_shows_no_pointer_cursor_and_a_working_one_does(cx: &mut TestAppContext) {
    let (old, new) = one_change();
    let (_view, cx) = open(cx, document(&old, &new, hunks()));
    // The check can see a pointer when there is one.
    assert!(pointer_cursor_over(cx, "diff-mode-split"));
    assert!(pointer_cursor_over(cx, "diff-close"));
    for selector in ["diff-stage", "diff-discard"] {
        assert!(
            !pointer_cursor_over(cx, selector),
            "`{selector}` is disabled and must not show a pointer"
        );
    }
}

// ---- The write controls belong to uncommitted changes only ---------------------------------------

fn two_hunks() -> (String, String) {
    let old = numbered(60);
    let new = old
        .replace("line 5\n", "five\n")
        .replace("line 50\n", "fifty\n");
    (old, new)
}

#[gpui::test]
fn a_committed_diff_has_no_stage_or_discard_and_no_gap(cx: &mut TestAppContext) {
    let (old, new) = two_hunks();
    let (_view, cx) = open(cx, committed_document(&old, &new, hunks()));
    for selector in ["diff-stage", "diff-discard"] {
        assert!(cx.debug_bounds(selector).is_none(), "{selector} is drawn");
    }
    assert!(cx.debug_bounds("diff-close").is_some());
}

#[gpui::test]
fn a_committed_diff_draws_no_hunk_controls(cx: &mut TestAppContext) {
    let (old, new) = two_hunks();
    let (view, cx) = open(cx, committed_document(&old, &new, hunks()));
    assert_eq!(view.read_with(cx, |v, _| v.painted().write_controls), 0);
    assert!(view.read_with(cx, |v, _| !v.painted().rows.is_empty()));
}

#[gpui::test]
fn an_uncommitted_diff_has_all_its_write_controls(cx: &mut TestAppContext) {
    let (old, new) = two_hunks();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    for selector in ["diff-stage", "diff-discard"] {
        assert!(cx.debug_bounds(selector).is_some(), "{selector} is missing");
    }
    assert!(view.read_with(cx, |v, _| v.painted().write_controls) > 0);
}

#[gpui::test]
fn the_controls_follow_the_document_that_is_set(cx: &mut TestAppContext) {
    let (old, new) = two_hunks();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    view.update(cx, |v, cx| {
        v.set_document(committed_document(&old, &new, hunks()), cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("diff-stage").is_none());
    assert_eq!(view.read_with(cx, |v, _| v.painted().write_controls), 0);
}

/// Hovers the removed row of a one-change diff in `mode` and returns what the frame drew.
fn hover_removed_row(cx: &mut TestAppContext, mode: DiffMode, committed: bool) -> (bool, usize) {
    let (old, new) = one_change();
    let doc = if committed {
        committed_document(&old, &new, hunks())
    } else {
        document(&old, &new, hunks())
    };
    let choices = DiffChoices {
        mode,
        ..DiffChoices::default()
    };
    let (view, cx) = open_with(cx, choices, doc);
    let body = bounds(cx, "diff-body");
    let at = point(
        body.left() + px(100.),
        body.top() + px(34. + 3. * 20. + 10.),
    );
    cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        (v.hovered_row().is_some(), v.painted().write_controls)
    })
}

#[gpui::test]
fn hovering_a_row_of_a_committed_diff_draws_no_pick_box(cx: &mut TestAppContext) {
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let (hovered, controls) = hover_removed_row(cx, mode, true);
        assert!(hovered, "{mode:?}: the row is hovered");
        assert_eq!(controls, 0, "{mode:?}");
    }
}

#[gpui::test]
fn hovering_a_row_of_an_uncommitted_diff_draws_the_pick_box(cx: &mut TestAppContext) {
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let (hovered, controls) = hover_removed_row(cx, mode, false);
        assert!(hovered, "{mode:?}: the row is hovered");
        // The hunk strip's buttons and the pick box: more than the strip alone.
        let (_, before) = {
            let (old, new) = one_change();
            let choices = DiffChoices {
                mode,
                ..DiffChoices::default()
            };
            let (view, _cx) = open_with(cx, choices, document(&old, &new, hunks()));
            (0, view.read_with(_cx, |v, _| v.painted().write_controls))
        };
        assert!(
            controls > before,
            "{mode:?}: {controls} vs {before} unhovered"
        );
    }
}
