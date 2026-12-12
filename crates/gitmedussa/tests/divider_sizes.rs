//! The wanted sizes and when they are saved: the entity, without a window.

use gitmedussa::divider::{Divider, Limits, Settled, Side, Sizes, Spec};
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{AppContext as _, Entity, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

const SPEC: Spec = Spec {
    key: LayoutKey::LeftPanel,
    limits: Limits {
        default: 240.,
        min: 180.,
        max: 480.,
    },
};

fn make(cx: &mut TestAppContext, saved: LayoutSettings) -> (Entity<Sizes>, Rc<Cell<usize>>) {
    let entity = cx.new(|_| Sizes::new(saved));
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    cx.update(|cx| {
        cx.subscribe(&entity, move |_, _: &Settled, _| seen.set(seen.get() + 1))
            .detach()
    });
    (entity, count)
}

fn wanted(cx: &mut TestAppContext, sizes: &Entity<Sizes>) -> f32 {
    sizes.read_with(cx, |sizes, _| sizes.wanted(&SPEC))
}

#[gpui::test]
fn nothing_saved_is_the_default(cx: &mut TestAppContext) {
    let (sizes, _) = make(cx, LayoutSettings::default());
    assert_eq!(wanted(cx, &sizes), 240.);
    sizes.read_with(cx, |sizes, _| {
        assert_eq!(sizes.to_settings(), LayoutSettings::default());
        assert!(!sizes.collapsed(Side::Left) && !sizes.collapsed(Side::Right));
        assert_eq!(sizes.dragging(), None);
    });
}

#[gpui::test]
fn a_saved_size_is_the_wanted_size_cut_to_the_limits_and_the_saved_one_is_not_changed(
    cx: &mut TestAppContext,
) {
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::LeftPanel, Some(900.));
    let (sizes, _) = make(cx, saved);
    assert_eq!(wanted(cx, &sizes), 480., "larger than the maximum");
    sizes.read_with(cx, |sizes, _| {
        assert_eq!(
            sizes.to_settings(),
            saved,
            "what was saved is kept as it was"
        );
    });
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::LeftPanel, Some(20.));
    let (sizes, _) = make(cx, saved);
    assert_eq!(wanted(cx, &sizes), 180., "smaller than the minimum");
}

#[gpui::test]
fn a_drag_sets_the_wanted_size_inside_the_limits_and_the_room(cx: &mut TestAppContext) {
    let (sizes, _) = make(cx, LayoutSettings::default());
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&SPEC, 300., f32::INFINITY, cx)
    });
    assert_eq!(wanted(cx, &sizes), 300.);
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&SPEC, 9000., f32::INFINITY, cx)
    });
    assert_eq!(wanted(cx, &sizes), 480.);
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&SPEC, -9000., f32::INFINITY, cx)
    });
    assert_eq!(wanted(cx, &sizes), 180.);
    sizes.update(cx, |sizes, cx| sizes.drag_to(&SPEC, 9000., 350., cx));
    assert_eq!(wanted(cx, &sizes), 350.);
    sizes.update(cx, |sizes, cx| sizes.drag_to(&SPEC, 9000., 10., cx));
    assert_eq!(wanted(cx, &sizes), 180., "the minimum wins over the room");
}

#[gpui::test]
fn the_drag_is_saved_as_a_size_and_the_default_is_saved_as_nothing(cx: &mut TestAppContext) {
    let (sizes, _) = make(cx, LayoutSettings::default());
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&SPEC, 300., f32::INFINITY, cx)
    });
    let saved = sizes.read_with(cx, |sizes, _| sizes.to_settings());
    assert_eq!(saved.size(LayoutKey::LeftPanel), Some(300.));
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&SPEC, 240., f32::INFINITY, cx)
    });
    let saved = sizes.read_with(cx, |sizes, _| sizes.to_settings());
    assert_eq!(saved.size(LayoutKey::LeftPanel), None);
}

#[gpui::test]
fn a_drag_is_settled_once_at_its_end_and_never_while_it_moves(cx: &mut TestAppContext) {
    let (sizes, count) = make(cx, LayoutSettings::default());
    sizes.update(cx, |sizes, cx| sizes.begin_drag(LayoutKey::LeftPanel, cx));
    assert_eq!(
        sizes.read_with(cx, |sizes, _| sizes.dragging()),
        Some(LayoutKey::LeftPanel)
    );
    for asked in [250., 260., 270., 280.] {
        sizes.update(cx, |sizes, cx| {
            sizes.drag_to(&SPEC, asked, f32::INFINITY, cx)
        });
    }
    assert_eq!(count.get(), 0, "no event while the drag moves");
    sizes.update(cx, |sizes, cx| sizes.settle(cx));
    assert_eq!(count.get(), 1);
    assert_eq!(sizes.read_with(cx, |sizes, _| sizes.dragging()), None);
    sizes.update(cx, |sizes, cx| sizes.settle(cx));
    assert_eq!(
        count.get(),
        1,
        "a second release changes nothing and says nothing"
    );
}

#[gpui::test]
fn a_release_after_no_change_says_nothing(cx: &mut TestAppContext) {
    let (sizes, count) = make(cx, LayoutSettings::default());
    sizes.update(cx, |sizes, cx| {
        sizes.begin_drag(LayoutKey::LeftPanel, cx);
        sizes.drag_to(&SPEC, 240., f32::INFINITY, cx);
        sizes.settle(cx);
    });
    assert_eq!(count.get(), 0);
    assert_eq!(sizes.read_with(cx, |sizes, _| sizes.dragging()), None);
}

#[gpui::test]
fn a_reset_goes_back_to_the_default_and_is_settled_at_once(cx: &mut TestAppContext) {
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::LeftPanel, Some(300.));
    let (sizes, count) = make(cx, saved);
    sizes.update(cx, |sizes, cx| sizes.reset(&SPEC, cx));
    assert_eq!(wanted(cx, &sizes), 240.);
    assert_eq!(count.get(), 1);
    assert_eq!(
        sizes.read_with(cx, |sizes, _| sizes.to_settings()),
        LayoutSettings::default()
    );
    sizes.update(cx, |sizes, cx| sizes.reset(&SPEC, cx));
    assert_eq!(count.get(), 1, "already the default: nothing to save");
}

#[gpui::test]
fn a_collapse_change_is_settled_and_a_repeat_is_not(cx: &mut TestAppContext) {
    let (sizes, count) = make(cx, LayoutSettings::default());
    sizes.update(cx, |sizes, cx| sizes.set_collapsed(Side::Left, true, cx));
    assert!(sizes.read_with(cx, |sizes, _| sizes.collapsed(Side::Left)));
    assert!(!sizes.read_with(cx, |sizes, _| sizes.collapsed(Side::Right)));
    assert_eq!(count.get(), 1);
    sizes.update(cx, |sizes, cx| sizes.set_collapsed(Side::Left, true, cx));
    assert_eq!(count.get(), 1);
    sizes.update(cx, |sizes, cx| sizes.set_collapsed(Side::Right, true, cx));
    assert_eq!(count.get(), 2);
    let saved = sizes.read_with(cx, |sizes, _| sizes.to_settings());
    assert!(saved.left_collapsed && saved.right_collapsed);
}

#[gpui::test]
fn loading_takes_in_the_saved_layout_without_an_event(cx: &mut TestAppContext) {
    let (sizes, count) = make(cx, LayoutSettings::default());
    let mut saved = LayoutSettings::default();
    saved.set_size(LayoutKey::LeftPanel, Some(333.));
    saved.left_collapsed = true;
    sizes.update(cx, |sizes, cx| sizes.load(saved, cx));
    assert_eq!(wanted(cx, &sizes), 333.);
    assert!(sizes.read_with(cx, |sizes, _| sizes.collapsed(Side::Left)));
    assert_eq!(count.get(), 0);
}

#[gpui::test]
fn the_size_of_each_divider_is_kept_apart(cx: &mut TestAppContext) {
    let (sizes, _) = make(cx, LayoutSettings::default());
    let other = Spec {
        key: LayoutKey::BlameGutter,
        limits: Limits {
            default: 120.,
            min: 60.,
            max: 200.,
        },
    };
    sizes.update(cx, |sizes, cx| {
        sizes.drag_to(&other, 150., f32::INFINITY, cx)
    });
    assert_eq!(wanted(cx, &sizes), 240., "the left panel did not move");
    assert_eq!(sizes.read_with(cx, |sizes, _| sizes.wanted(&other)), 150.);
}

#[cfg(debug_assertions)]
#[gpui::test]
#[should_panic(expected = "limits")]
fn a_divider_with_limits_out_of_order_is_refused_in_a_debug_build(cx: &mut TestAppContext) {
    let (sizes, _) = make(cx, LayoutSettings::default());
    let bad = Spec {
        key: LayoutKey::HistoryList,
        limits: Limits {
            default: 100.,
            min: 200.,
            max: 300.,
        },
    };
    let _ = Divider::new("bad", &sizes, bad, Side::Left, 200.);
}
