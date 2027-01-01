//! The ahead and behind counts of a local branch stay fully inside the branches panel at every
//! width the panel allows: the branch name gives way first. The eye of a hovered row and the
//! checked-out tick sit beside the counts and must not push them out either.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use common::oid;
use gitmedussa::{PanelBackend, PanelView, TrackingSink, bind_filter_keys};
use gitmedussa_core::panel::{AheadBehind, Tracking, TrackingMode, TrackingPolicy, UpstreamState};
use gitmedussa_core::{GitRef, RefKind};
use gpui::{Bounds, Modifiers, TestAppContext, px, size};
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Quiet;

impl PanelBackend for Quiet {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _folder: &Path,
        _checked_out: Option<String>,
        _policy: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        let mut states = HashMap::new();
        for name in [
            "main",
            "feature/a-very-long-branch-name-that-needs-the-room",
        ] {
            states.insert(
                name.to_string(),
                UpstreamState::Counts(AheadBehind {
                    ahead: 1234,
                    behind: 5678,
                }),
            );
        }
        sink(Ok(Tracking::from_states(TrackingMode::All, states, true)));
        Some(Box::new(()))
    }

    fn focus_tracking(&self, _folder: &Path, _branches: Vec<String>) {}
}

fn bounds(cx: &mut VisualTestContext, name: String) -> Option<Bounds<gpui::Pixels>> {
    cx.debug_bounds(Box::leak(name.into_boxed_str()))
}

#[gpui::test]
fn the_counts_stay_inside_the_panel_at_every_width(cx: &mut TestAppContext) {
    cx.update(bind_filter_keys);
    let (view, cx) = cx.add_visual_window(|_window, cx| {
        let mut view = PanelView::new(cx);
        view.set_backend(Arc::new(Quiet));
        view
    });
    view.update(cx, |v, cx| {
        v.set_repository(Some(PathBuf::from("/work/one")), cx);
        v.set_refs(
            &[
                GitRef {
                    kind: RefKind::LocalBranch,
                    name: "main".into(),
                    target: oid(0),
                    is_checked_out: true,
                },
                GitRef {
                    kind: RefKind::LocalBranch,
                    name: "feature/a-very-long-branch-name-that-needs-the-room".into(),
                    target: oid(1),
                    is_checked_out: false,
                },
            ],
            cx,
        );
    });
    cx.run_until_parked();
    for width in [180., 210., 260., 330., 500.] {
        cx.simulate_resize(size(px(width), px(400.)));
        cx.run_until_parked();
        let rows: Vec<(usize, String)> = view.read_with(cx, |v, _| {
            v.rows()
                .iter()
                .enumerate()
                .filter(|(_, r)| r.ahead_behind.is_some())
                .map(|(ix, r)| (ix, r.label.clone()))
                .collect()
        });
        assert_eq!(rows.len(), 2, "both branches have counts");
        for (ix, label) in rows {
            // Once with the pointer away (no eye), once on the row (its eye shows).
            for over in [false, true] {
                let at = if over {
                    bounds(cx, format!("lp-row-{ix}")).expect("row").center()
                } else {
                    gpui::point(px(width - 1.), px(395.))
                };
                cx.simulate_mouse_move(at, None, Modifiers::none());
                cx.run_until_parked();
                let row = bounds(cx, format!("lp-row-{ix}")).expect("row");
                let behind = bounds(cx, format!("lp-behind-{ix}")).expect("behind drawn");
                let ahead = bounds(cx, format!("lp-ahead-{ix}")).expect("ahead drawn");
                assert!(
                    row.right() <= px(width) + px(0.5),
                    "{label} at {width}: the row ({:?}) is wider than the panel",
                    row.right()
                );
                let track = bounds(cx, "lp-scrollbar".into()).expect("the scrollbar track");
                assert!(
                    behind.right() <= track.left(),
                    "{label} at {width}: the counts end at {:?}, under the scrollbar that starts at {:?}",
                    behind.right(),
                    track.left()
                );
                assert!(
                    behind.right() <= row.right() && ahead.left() >= row.left(),
                    "{label} at {width}: the counts {:?}..{:?} leave the row {:?}..{:?}",
                    ahead.left(),
                    behind.right(),
                    row.left(),
                    row.right()
                );
            }
        }
    }
}
