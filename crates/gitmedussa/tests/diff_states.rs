//! The diff view's panels for the states that have no lines: loading, binary, too large,
//! submodule, unchanged, error, and a text diff with nothing to show.

mod diff_common;
#[path = "common/visual.rs"]
mod visual;

use diff_common::*;
use gitmedussa::{
    BinaryDiff, BinarySide, DiffBody, DiffEvent, Md5State, Side, SubmoduleDiff, TooLargeDiff,
    UnchangedReason,
};
use gitmedussa_core::ObjectId;
use gitmedussa_core::diff::{Exceeded, SizeLimit, md5_of_reader};
use gpui::Platform as _;
use gpui::TestAppContext;

fn blob(n: u8) -> ObjectId {
    ObjectId::from_bytes([n; 20])
}

fn side(size: u64, blob_id: Option<ObjectId>) -> Option<BinarySide> {
    Some(BinarySide {
        size,
        blob: blob_id,
        md5: Md5State::NotComputed,
    })
}

fn clipboard(cx: &mut crate::visual::VisualTestContext) -> Option<String> {
    cx.platform()
        .read_clipboard(gpui::ClipboardKind::Standard)
        .and_then(|item| item.text())
}

#[gpui::test]
fn a_binary_file_shows_both_sizes_and_both_hashes_with_copy_buttons(cx: &mut TestAppContext) {
    let binary = BinaryDiff {
        old: side(4_404_019, Some(blob(0xab))),
        new: side(12, Some(blob(0xcd))),
    };
    let (_view, cx) = open(cx, with_body(DiffBody::Binary(binary)));
    for selector in [
        "diff-state-binary",
        "diff-binary-old",
        "diff-binary-new",
        "diff-copy-old-hash",
        "diff-copy-new-hash",
        "diff-md5-old",
        "diff-md5-new",
    ] {
        assert!(present(cx, selector), "`{selector}` is not drawn");
    }
    click(cx, "diff-copy-old-hash");
    assert_eq!(clipboard(cx).as_deref(), Some("ab".repeat(20).as_str()));
    click(cx, "diff-copy-new-hash");
    assert_eq!(clipboard(cx).as_deref(), Some("cd".repeat(20).as_str()));
}

#[gpui::test]
fn an_added_binary_file_has_no_old_side(cx: &mut TestAppContext) {
    let binary = BinaryDiff {
        old: None,
        new: side(12, None),
    };
    let (_view, cx) = open(cx, with_body(DiffBody::Binary(binary)));
    assert!(!present(cx, "diff-binary-old"));
    assert!(present(cx, "diff-binary-new"));
    assert!(
        !present(cx, "diff-copy-new-hash"),
        "a file with no blob has no hash to copy"
    );
}

#[gpui::test]
fn compute_md5_asks_once_shows_computing_and_then_the_digest_with_a_copy_button(
    cx: &mut TestAppContext,
) {
    let binary = BinaryDiff {
        old: side(10, Some(blob(1))),
        new: side(12, Some(blob(2))),
    };
    let (view, cx) = open(cx, with_body(DiffBody::Binary(binary)));
    let (events, _subscription) = record(cx, &view);
    click(cx, "diff-md5-old");
    assert_eq!(*events.borrow(), [DiffEvent::ComputeMd5(Side::Old)]);
    assert!(
        !present(cx, "diff-md5-old"),
        "the button gives way to the computing state"
    );
    assert!(present(cx, "diff-md5-new"), "the other side is untouched");
    // Nothing more to click on the side that is computing.
    assert_eq!(events.borrow().len(), 1);

    let digest = md5_of_reader(&b"abc"[..]).unwrap();
    view.update(cx, |v, cx| {
        v.set_md5(Side::Old, Md5State::Digest(digest), cx)
    });
    cx.run_until_parked();
    assert!(present(cx, "diff-copy-old-md5"));
    click(cx, "diff-copy-old-md5");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("900150983cd24fb0d6963f7d28e17f72")
    );
}

#[gpui::test]
fn a_failed_md5_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let binary = BinaryDiff {
        old: side(10, None),
        new: None,
    };
    let (view, cx) = open(cx, with_body(DiffBody::Binary(binary)));
    let (events, _subscription) = record(cx, &view);
    click(cx, "diff-md5-old");
    view.update(cx, |v, cx| {
        v.set_md5(Side::Old, Md5State::Failed("the object is gone".into()), cx)
    });
    cx.run_until_parked();
    click(cx, "diff-md5-old");
    assert_eq!(
        *events.borrow(),
        [
            DiffEvent::ComputeMd5(Side::Old),
            DiffEvent::ComputeMd5(Side::Old)
        ]
    );
}

#[gpui::test]
fn a_too_large_file_waits_for_load_anyway(cx: &mut TestAppContext) {
    let large = TooLargeDiff {
        old_size: Some(3 * 1024 * 1024),
        new_size: Some(4 * 1024 * 1024),
        old_lines: None,
        new_lines: None,
        limit: SizeLimit::default(),
        exceeded: Exceeded::Bytes,
        lines: None,
        forcible: true,
    };
    let (view, cx) = open(cx, with_body(DiffBody::TooLarge(large)));
    let (events, _subscription) = record(cx, &view);
    assert!(present(cx, "diff-state-too-large"));
    click(cx, "diff-load-anyway");
    assert_eq!(*events.borrow(), [DiffEvent::LoadAnyway]);
}

#[gpui::test]
fn a_submodule_an_unchanged_file_loading_and_an_error_each_have_a_plain_panel(
    cx: &mut TestAppContext,
) {
    let cases = [
        (
            DiffBody::Submodule(SubmoduleDiff {
                old: Some(blob(1)),
                new: Some(blob(2)),
            }),
            "diff-state-submodule",
        ),
        (
            DiffBody::Unchanged(UnchangedReason::Renamed),
            "diff-state-unchanged",
        ),
        (DiffBody::Loading, "diff-state-loading"),
        (DiffBody::Error("git said no".into()), "diff-state-error"),
    ];
    let (view, cx) = open(cx, with_body(DiffBody::Loading));
    for (body, selector) in cases {
        view.update(cx, |v, cx| v.set_document(with_body(body), cx));
        cx.run_until_parked();
        assert!(present(cx, selector), "`{selector}` is not drawn");
        assert!(present(cx, "diff-header"), "{selector}: the header stays");
    }
}

#[gpui::test]
fn the_layout_switches_show_only_where_they_mean_something(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, with_body(DiffBody::Loading));
    assert!(present(cx, "diff-mode-unified"));
    view.update(cx, |v, cx| {
        v.set_document(with_body(DiffBody::Unchanged(UnchangedReason::Renamed)), cx)
    });
    cx.run_until_parked();
    assert!(!present(cx, "diff-mode-unified"));
    assert!(!present(cx, "diff-span-whole"));
}

#[gpui::test]
fn a_text_diff_with_nothing_to_show_says_so(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx, document("same\n", "same\n", hunks()));
    assert!(present(cx, "diff-state-empty"));
    assert!(!present(cx, "diff-body"));
}

#[gpui::test]
fn a_view_without_a_document_draws_nothing_but_itself(cx: &mut TestAppContext) {
    let (_view, cx) = open_empty(cx);
    assert!(present(cx, "diff-view"));
    assert!(!present(cx, "diff-header"));
    assert!(!present(cx, "diff-body"));
}

#[gpui::test]
fn setting_a_document_for_a_text_diff_after_a_panel_shows_the_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, with_body(DiffBody::Loading));
    assert!(!present(cx, "diff-body"));
    let old = numbered(5);
    let new = old.replace("line 3\n", "three\n");
    view.update(cx, |v, cx| {
        v.set_document(document(&old, &new, hunks()), cx)
    });
    cx.run_until_parked();
    assert!(present(cx, "diff-body"));
    assert!(view.read_with(cx, |v, _| !v.painted().rows.is_empty()));
}

#[gpui::test]
fn escape_closes_the_diff_in_every_state(cx: &mut TestAppContext) {
    let bodies = [
        DiffBody::Loading,
        DiffBody::Binary(BinaryDiff {
            old: side(1, None),
            new: side(2, None),
        }),
        DiffBody::TooLarge(TooLargeDiff {
            old_size: Some(3 * 1024 * 1024),
            new_size: None,
            old_lines: None,
            new_lines: None,
            limit: SizeLimit::default(),
            exceeded: Exceeded::Bytes,
            lines: None,
            forcible: true,
        }),
        DiffBody::Submodule(SubmoduleDiff {
            old: None,
            new: Some(blob(2)),
        }),
        DiffBody::Unchanged(UnchangedReason::Renamed),
        DiffBody::Error("git said no".into()),
    ];
    let (view, cx) = open(cx, with_body(DiffBody::Loading));
    let (events, _subscription) = record(cx, &view);
    let mut expected = 0;
    for body in bodies {
        view.update(cx, |v, cx| v.set_document(with_body(body.clone()), cx));
        cx.run_until_parked();
        focus(cx, &view);
        cx.simulate_keystrokes("escape");
        expected += 1;
        assert_eq!(events.borrow().len(), expected, "{body:?}");
    }
    // A text diff with nothing to show, and one with rows.
    for doc in [
        document("same\n", "same\n", hunks()),
        document("a\n", "b\n", hunks()),
    ] {
        view.update(cx, |v, cx| v.set_document(doc, cx));
        cx.run_until_parked();
        focus(cx, &view);
        cx.simulate_keystrokes("escape");
        expected += 1;
        assert_eq!(events.borrow().len(), expected);
    }
    assert!(
        events
            .borrow()
            .iter()
            .all(|e| *e == DiffEvent::CloseRequested)
    );
}

#[gpui::test]
fn a_file_too_large_even_when_asked_has_no_load_anyway(cx: &mut TestAppContext) {
    let large = TooLargeDiff {
        old_size: Some(3 * 1024 * 1024),
        new_size: Some(4 * 1024 * 1024),
        old_lines: None,
        new_lines: None,
        limit: SizeLimit::default(),
        exceeded: Exceeded::Lines,
        lines: Some(612_000),
        forcible: false,
    };
    let (view, cx) = open(cx, with_body(DiffBody::TooLarge(large.clone())));
    assert!(present(cx, "diff-state-too-large"));
    assert!(!present(cx, "diff-load-anyway"));
    // The same file within reach of "Load anyway" has the button.
    view.update(cx, |v, cx| {
        v.set_document(
            with_body(DiffBody::TooLarge(TooLargeDiff {
                forcible: true,
                ..large
            })),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(present(cx, "diff-load-anyway"));
}

#[gpui::test]
fn a_missing_file_has_a_quiet_panel(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx, with_body(DiffBody::Missing));
    assert!(present(cx, "diff-state-missing"));
    assert!(present(cx, "diff-header"));
    assert!(!present(cx, "diff-state-error"));
}

#[gpui::test]
fn a_whitespace_only_change_keeps_the_switch_that_explains_it(cx: &mut TestAppContext) {
    let (_view, cx) = open(
        cx,
        with_body(DiffBody::Unchanged(UnchangedReason::Whitespace {
            mode: None,
        })),
    );
    assert!(present(cx, "diff-state-unchanged"));
    assert!(
        present(cx, "diff-ignore-whitespace"),
        "the user must be able to switch ignore whitespace off again"
    );
}
