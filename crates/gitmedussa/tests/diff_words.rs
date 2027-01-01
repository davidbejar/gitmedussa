//! The inline layout, the aligned split layout, and the word-level marks, headless: what rows a
//! layout has, which words are marked, and how the marks reach the screen (quads behind the
//! text).

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_common::*;
use gitmedussa::{
    DiffChoices, DiffEvent, DiffMode, DiffView, MAX_LINE_BYTES, MarkKind, PaintedKind, PaintedRow,
};
use gpui::{Entity, Hsla, TestAppContext, rgb};

/// The third block of the mockup: a comment added, a line changed (compared with the second added
/// line), a line removed.
fn mockup_pair() -> (String, String) {
    let old = "a\nconst delay = RECONNECT * (this.retries + 1);\nthis.retries += 1;\nz\n";
    let new = "a\n// jitter keeps clients apart\nconst delay = nextDelay(this.retries++, this.backoff);\nz\n";
    (old.to_string(), new.to_string())
}

fn mode(mode: DiffMode) -> DiffChoices {
    DiffChoices {
        mode,
        ..DiffChoices::default()
    }
}

fn rows(view: &Entity<DiffView>, cx: &mut VisualTestContext) -> Vec<PaintedRow> {
    view.read_with(cx, |v, _| v.painted().rows.clone())
}

fn has_quad(cx: &mut VisualTestContext, colour: u32) -> bool {
    let wanted = Hsla::from(rgb(colour));
    cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .any(|quad| quad.background.as_solid() == Some(wanted))
    })
}

/// The marked words of a text of a row.
fn marked(row: &PaintedRow, text: usize, kind: MarkKind) -> Vec<String> {
    let shown = row.texts[text].as_deref().unwrap_or("");
    row.marks
        .iter()
        .filter(|m| m.text == text && m.kind == kind)
        .map(|m| shown[m.range.clone()].to_string())
        .collect()
}

// ---- The split layout puts a compared pair on one row --------------------------------------------

#[gpui::test]
fn the_split_layout_puts_a_pair_on_one_row_and_unrelated_lines_apart(cx: &mut TestAppContext) {
    let (old, new) = mockup_pair();
    let (view, cx) = open_with(cx, mode(DiffMode::Split), document(&old, &new, hunks()));
    let shown = rows(&view, cx);
    let kinds: Vec<_> = shown.iter().map(|r| r.kind).collect();
    // Header, "a", the added comment alone (its right half only), the pair, the removed line
    // alone, "z".
    assert_eq!(
        kinds,
        [
            PaintedKind::Header,
            PaintedKind::Context,
            PaintedKind::Changed,
            PaintedKind::Paired,
            PaintedKind::Changed,
            PaintedKind::Context
        ]
    );
    let pair = &shown[3];
    assert_eq!((pair.old, pair.new), (Some(2), Some(3)));
    assert!(pair.texts[0].as_deref().unwrap().contains("RECONNECT"));
    assert!(pair.texts[1].as_deref().unwrap().contains("nextDelay"));
    assert_eq!(shown[2].texts[0], None);
    assert_eq!(shown[4].texts[1], None);
}

#[gpui::test]
fn lines_that_are_not_alike_stay_on_two_rows_in_the_split_layout(cx: &mut TestAppContext) {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    let (view, cx) = open_with(cx, mode(DiffMode::Split), document(&old, &new, hunks()));
    assert!(
        rows(&view, cx)
            .iter()
            .all(|r| r.kind != PaintedKind::Paired)
    );
}

// ---- Word marks -----------------------------------------------------------------------------------

#[gpui::test]
fn the_unified_layout_marks_the_changed_words_of_a_compared_pair(cx: &mut TestAppContext) {
    let (old, new) = mockup_pair();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let shown = rows(&view, cx);
    let removed = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Removed && r.old == Some(2))
        .unwrap();
    let added = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Added && r.new == Some(3))
        .unwrap();
    assert!(
        marked(removed, 0, MarkKind::Removed)
            .iter()
            .any(|w| w.contains("RECONNECT"))
    );
    assert!(
        marked(added, 0, MarkKind::Added)
            .iter()
            .any(|w| w.contains("nextDelay"))
    );
    // A line that has no partner has no marks: the comment, and the removed line below the pair.
    for row in &shown {
        if row.old == Some(3) || row.new == Some(2) {
            assert!(row.marks.is_empty(), "{row:?}");
        }
    }
    // The marks reach the screen as quads in the mockup's colours.
    assert!(has_quad(cx, 0x5a2630));
    assert!(has_quad(cx, 0x1f4f33));
}

#[gpui::test]
fn word_diff_off_draws_no_marks_and_on_again_shapes_nothing_and_moves_no_row(
    cx: &mut TestAppContext,
) {
    let (old, new) = mockup_pair();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    let before = rows(&view, cx);
    assert!(before.iter().any(|r| !r.marks.is_empty()));
    click(cx, "diff-word-diff");
    let off = rows(&view, cx);
    assert!(off.iter().all(|r| r.marks.is_empty()));
    assert!(!view.read_with(cx, |v, _| v.choices().word_diff));
    assert!(!has_quad(cx, 0x5a2630) && !has_quad(cx, 0x1f4f33));
    // The same rows, in the same places, with the same texts, and nothing was shaped again.
    let strip = |rows: &[PaintedRow]| {
        rows.iter()
            .map(|r| (r.row, r.top, r.kind, r.texts.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(strip(&before), strip(&off));
    assert_eq!(view.read_with(cx, |v, _| v.painted().shaped), 0);
    click(cx, "diff-word-diff");
    assert_eq!(strip(&rows(&view, cx)), strip(&before));
    assert_eq!(view.read_with(cx, |v, _| v.painted().shaped), 0);
    assert_eq!(
        *events.borrow(),
        [
            DiffEvent::WordDiffChanged(false),
            DiffEvent::WordDiffChanged(true)
        ]
    );
}

#[gpui::test]
fn the_split_layout_marks_both_halves_of_a_pair(cx: &mut TestAppContext) {
    let (old, new) = mockup_pair();
    let (view, cx) = open_with(cx, mode(DiffMode::Split), document(&old, &new, hunks()));
    let shown = rows(&view, cx);
    let pair = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Paired)
        .unwrap();
    assert!(
        marked(pair, 0, MarkKind::Removed)
            .iter()
            .any(|w| w.contains("RECONNECT"))
    );
    assert!(
        marked(pair, 1, MarkKind::Added)
            .iter()
            .any(|w| w.contains("nextDelay"))
    );
    assert!(marked(pair, 0, MarkKind::Added).is_empty());
    click(cx, "diff-word-diff");
    assert!(rows(&view, cx).iter().all(|r| r.marks.is_empty()));
}

#[gpui::test]
fn marks_land_on_the_right_characters_after_tabs_and_wide_characters(cx: &mut TestAppContext) {
    let old = "a\n\tvalue = compute(\u{e9}t\u{e9}, 1);\nz\n";
    let new = "a\n\tvalue = compute(\u{e9}t\u{e9}, 2);\nz\n";
    let (view, cx) = open(cx, document(old, new, hunks()));
    let shown = rows(&view, cx);
    let removed = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Removed)
        .unwrap();
    let added = shown.iter().find(|r| r.kind == PaintedKind::Added).unwrap();
    // The tab is four spaces in the text that was shaped; the marked words are still "1" and "2".
    assert!(
        removed.texts[0]
            .as_deref()
            .unwrap()
            .starts_with("    value")
    );
    assert_eq!(marked(removed, 0, MarkKind::Removed), ["1"]);
    assert_eq!(marked(added, 0, MarkKind::Added), ["2"]);
}

// ---- The inline layout ----------------------------------------------------------------------------

#[gpui::test]
fn the_inline_layout_merges_a_pair_into_one_row_with_both_kinds_of_marks(cx: &mut TestAppContext) {
    let (old, new) = mockup_pair();
    let (view, cx) = open_with(cx, mode(DiffMode::Inline), document(&old, &new, hunks()));
    let shown = rows(&view, cx);
    let kinds: Vec<_> = shown.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [
            PaintedKind::Header,
            PaintedKind::Context,
            PaintedKind::Added,
            PaintedKind::Merged,
            PaintedKind::Removed,
            PaintedKind::Context
        ]
    );
    let merged = &shown[3];
    assert_eq!((merged.old, merged.new), (Some(2), Some(3)));
    let text = merged.texts[0].as_deref().unwrap();
    // The removed words and the added words are both in the row, and nothing is in it twice.
    assert!(text.contains("RECONNECT") && text.contains("nextDelay"));
    assert_eq!(text.matches("const delay = ").count(), 1);
    assert!(
        marked(merged, 0, MarkKind::Removed)
            .iter()
            .any(|w| w.contains("RECONNECT"))
    );
    assert!(
        marked(merged, 0, MarkKind::Added)
            .iter()
            .any(|w| w.contains("nextDelay"))
    );
    // The mockup's inline colours: the changed row and its gutter.
    assert!(has_quad(cx, 0x1e2129));
    assert!(has_quad(cx, 0x242833));
}

#[gpui::test]
fn the_inline_layout_always_shows_marks_and_its_word_diff_box_is_locked(cx: &mut TestAppContext) {
    let (old, new) = mockup_pair();
    let choices = DiffChoices {
        mode: DiffMode::Inline,
        word_diff: false,
        ..DiffChoices::default()
    };
    let (view, cx) = open_with(cx, choices, document(&old, &new, hunks()));
    let (events, _subscription) = record(cx, &view);
    let shown = rows(&view, cx);
    assert!(shown.iter().any(|r| !r.marks.is_empty()));
    click(cx, "diff-word-diff");
    assert!(events.borrow().is_empty(), "the locked box does nothing");
    assert!(!view.read_with(cx, |v, _| v.choices().word_diff));
    // The preference is kept for the other layouts: back in unified, it is off.
    click(cx, "diff-mode-unified");
    assert!(rows(&view, cx).iter().all(|r| r.marks.is_empty()));
}

#[gpui::test]
fn switching_between_the_three_layouts_keeps_the_same_line_on_top(cx: &mut TestAppContext) {
    let old: String = (1..=300)
        .map(|i| format!("let value_{i} = compute({i}, 1);\n"))
        .collect();
    let new: String = (1..=300)
        .map(|i| {
            if i % 10 == 0 {
                format!("let value_{i} = compute({i}, 2);\n")
            } else {
                format!("let value_{i} = compute({i}, 1);\n")
            }
        })
        .collect();
    let (view, cx) = open(cx, document(&old, &new, whole_file()));
    for target in [0, 57, 123, 200] {
        view.update(cx, |v, cx| v.scroll_to_row(target, cx));
        cx.run_until_parked();
        let before = rows(&view, cx)[0].clone();
        let line = (before.old, before.new);
        for selector in [
            "diff-mode-inline",
            "diff-mode-split",
            "diff-mode-unified",
            "diff-mode-split",
            "diff-mode-inline",
            "diff-mode-unified",
        ] {
            click(cx, selector);
            let top = rows(&view, cx)[0].clone();
            if before.kind == PaintedKind::Header {
                assert_eq!(top.kind, PaintedKind::Header, "{selector}");
                continue;
            }
            // The same file line (a pair is on one row in two of the layouts).
            let same = match (line.0, line.1) {
                (Some(o), _) if top.old.is_some() => top.old == Some(o),
                (_, Some(n)) if top.new.is_some() => top.new == Some(n),
                (Some(o), None) | (None, Some(o)) => top.old == Some(o) || top.new == Some(o),
                _ => false,
            };
            assert!(same, "{selector}: {before:?} became {top:?}");
        }
    }
}

#[gpui::test]
fn an_inline_row_cut_by_the_cap_marks_only_what_is_shown(cx: &mut TestAppContext) {
    // Two lines of 3,400 bytes that share words and differ in 1,900 bytes each: merged they are
    // 5,300 bytes, past the cap, so the cut falls inside the added words.
    let word = |tag: &str, i: usize| format!("{tag}abcdefghijklmnop{i:04} ");
    let shared: String = (0..71).map(|i| word("s", i)).collect();
    let old_part: String = (0..90).map(|i| word("o", i)).collect();
    let new_part: String = (0..90).map(|i| word("n", i)).collect();
    let old = format!("a\n{shared}{old_part}\nz\n");
    let new = format!("a\n{shared}{new_part}\nz\n");
    let (view, cx) = open_with(cx, mode(DiffMode::Inline), document(&old, &new, hunks()));
    let shown = rows(&view, cx);
    let merged = shown
        .iter()
        .find(|r| r.kind == PaintedKind::Merged)
        .expect("the long pair is compared");
    let text = merged.texts[0].as_deref().unwrap();
    assert!(text.contains("more bytes not shown"), "the row is cut");
    let shown_len = text
        .find("  \u{2026}")
        .expect("the marker follows the text");
    assert!(shown_len <= MAX_LINE_BYTES);
    assert!(!merged.marks.is_empty());
    for mark in &merged.marks {
        assert!(
            mark.range.end <= shown_len,
            "{mark:?} reaches into the marker"
        );
        assert!(text.is_char_boundary(mark.range.start) && text.is_char_boundary(mark.range.end));
    }
    assert!(
        merged.marks.iter().any(|m| m.range.end == shown_len),
        "the last marked words are cut where the text is"
    );
}

// ---- Safe text, the hatch, the pinned header -----------------------------------------------------------

#[gpui::test]
fn bidirectional_controls_are_drawn_as_visible_escapes(cx: &mut TestAppContext) {
    let old = "a\nlet s = \"safe\";\nz\n";
    let new = "a\nlet s = \"\u{202e}esac\";\nz\n";
    let (view, cx) = open(cx, document(old, new, hunks()));
    let shown = rows(&view, cx);
    let added = shown.iter().find(|r| r.kind == PaintedKind::Added).unwrap();
    let text = added.texts[0].as_deref().unwrap();
    assert!(!text.contains('\u{202e}'), "{text:?}");
    assert!(text.contains("<U+202E>"));
}

#[gpui::test]
fn the_empty_half_of_a_split_row_is_hatched(cx: &mut TestAppContext) {
    let old = numbered(10);
    let new = old.replace("line 5\n", "");
    let (_view, cx) = open_with(cx, mode(DiffMode::Split), document(&old, &new, hunks()));
    let hatched = cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .any(|quad| format!("{:?}", quad.background).contains("PatternSlash"))
    });
    assert!(hatched, "no hatch was painted");
    // The ground under the stripes.
    assert!(has_quad(cx, 0x1a1d23));
}

fn wheel_down(cx: &mut VisualTestContext, dy: f32) {
    let at = bounds(cx, "diff-body").center();
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-dy))),
        ..Default::default()
    });
    cx.run_until_parked();
}

fn two_hunks() -> (String, String) {
    let old = numbered(120);
    let new = old
        .replace("line 10\n", "ten\n")
        .replace("line 90\n", "ninety\n");
    (old, new)
}

#[gpui::test]
fn the_header_of_the_hunk_at_the_top_stays_pinned_until_the_next_pushes_it_out(
    cx: &mut TestAppContext,
) {
    let (old, new) = two_hunks();
    for layout_mode in [DiffMode::Unified, DiffMode::Split, DiffMode::Inline] {
        let (view, cx) = open_with(cx, mode(layout_mode), document(&old, &new, hunks()));
        resize(cx, 1000., 260.);
        assert_eq!(view.read_with(cx, |v, _| v.painted().sticky), None);
        // Scroll past the first header: it is pinned at the top.
        wheel_down(cx, 100.);
        let pinned = view
            .read_with(cx, |v, _| v.painted().sticky)
            .expect("pinned");
        assert_eq!((pinned.hunk, pinned.y), (0, 0.));
        // Rows under the pinned strip do not react to the pointer.
        let body = bounds(cx, "diff-body");
        cx.simulate_mouse_move(
            gpui::point(body.left() + gpui::px(200.), body.top() + gpui::px(10.)),
            None,
            gpui::Modifiers::none(),
        );
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.hovered_row()), None);
        // Far down, in the second hunk: that header is pinned.
        view.update(cx, |v, cx| v.scroll_by(0., 1e12, cx));
        cx.run_until_parked();
        let last = view
            .read_with(cx, |v, _| v.painted().sticky)
            .expect("pinned");
        assert_eq!(last.hunk, 1);
    }
}

#[gpui::test]
fn the_next_header_pushes_the_pinned_one_out_a_pixel_at_a_time(cx: &mut TestAppContext) {
    let (old, new) = two_hunks();
    let (view, cx) = open(cx, document(&old, &new, hunks()));
    resize(cx, 1000., 260.);
    // The second header is row 9 (header, 3 + 2 + 3 lines of the first hunk): scrolled to the
    // top, its strip starts below the 14 px gap.
    view.update(cx, |v, cx| v.scroll_to_row(9, cx));
    cx.run_until_parked();
    assert_eq!(rows(&view, cx)[0].kind, PaintedKind::Header);
    let second_top = view.read_with(cx, |v, _| v.scroll_top()) + 14.;
    let mut seen_pushed = false;
    for lead in [60., 34., 20., 10., 1.] {
        view.update(cx, |v, cx| v.scroll_by(0., -1e12, cx));
        cx.run_until_parked();
        let target = second_top - lead;
        view.update(cx, |v, cx| v.scroll_by(0., target, cx));
        cx.run_until_parked();
        let pin = view.read_with(cx, |v, _| v.painted().sticky);
        let expected = (lead - 34.).min(0.) as f32;
        let pin = pin.unwrap_or_else(|| panic!("nothing pinned {lead} px before the strip"));
        assert_eq!(pin.hunk, 0, "{lead}");
        assert!((pin.y - expected).abs() < 0.01, "{lead}: {pin:?}");
        seen_pushed |= pin.y < 0.;
    }
    assert!(seen_pushed);
}
