//! Helpers shared by the diff view's tests: documents built in memory, a window around the view,
//! and a recorder of its events.
#![allow(dead_code)]

#[path = "../common/keep.rs"]
mod keep;

use gitmedussa::{
    bind_diff_keys, ChangeStatus, DiffBody, DiffChoices, DiffDocument, DiffEvent, DiffHeader,
    DiffView, SharedChoices, TextDiff,
};
use gitmedussa_core::diff::{Context, DiffOptions};
use gpui::{
    px, size, App, Bounds, Entity, Focusable, Modifiers, Pixels, Subscription, TestAppContext,
    VisualTestContext,
};
use keep::KeepWindow as _;
use std::cell::RefCell;
use std::rc::Rc;

pub fn hunks() -> DiffOptions {
    DiffOptions {
        context: Context::Lines(3),
        ignore_whitespace: false,
    }
}

pub fn whole_file() -> DiffOptions {
    DiffOptions {
        context: Context::WholeFile,
        ignore_whitespace: false,
    }
}

pub fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

pub fn text(old: &str, new: &str, options: DiffOptions) -> TextDiff {
    TextDiff::compute(
        Some(old.as_bytes().to_vec()),
        Some(new.as_bytes().to_vec()),
        options,
    )
    .expect("the diff can be computed")
}

/// A diff of uncommitted changes: the write controls are shown.
pub fn document(old: &str, new: &str, options: DiffOptions) -> DiffDocument {
    DiffDocument::text(
        DiffHeader::new("src/sync/socket.ts", ChangeStatus::Modified).uncommitted(),
        text(old, new, options),
    )
}

/// A diff of a change that is already committed: no write controls.
pub fn committed_document(old: &str, new: &str, options: DiffOptions) -> DiffDocument {
    DiffDocument::text(
        DiffHeader::new("src/sync/socket.ts", ChangeStatus::Modified),
        text(old, new, options),
    )
}

pub fn bytes_document(old: &[u8], new: &[u8], options: DiffOptions) -> DiffDocument {
    DiffDocument::text(
        DiffHeader::new("data.bin.txt", ChangeStatus::Modified),
        TextDiff::compute(Some(old.to_vec()), Some(new.to_vec()), options).unwrap(),
    )
}

pub fn with_body(body: DiffBody) -> DiffDocument {
    DiffDocument::new(
        DiffHeader::new("assets/logo.png", ChangeStatus::Modified).uncommitted(),
        body,
    )
}

/// A window around a diff view starting from `choices`, showing `document`, settled.
pub fn open_with(
    cx: &mut TestAppContext,
    choices: DiffChoices,
    document: DiffDocument,
) -> (Entity<DiffView>, &mut VisualTestContext) {
    cx.update(|cx: &mut App| bind_diff_keys(cx));
    let shared = SharedChoices::new();
    shared.set(choices);
    let (view, cx) = cx.keep_window_view(|_, cx| DiffView::new(shared, cx));
    view.update(cx, |view, cx| {
        view.record_painted(true);
        view.set_document(document, cx)
    });
    cx.run_until_parked();
    (view, cx)
}

pub fn open(
    cx: &mut TestAppContext,
    document: DiffDocument,
) -> (Entity<DiffView>, &mut VisualTestContext) {
    open_with(cx, DiffChoices::default(), document)
}

pub fn open_empty(cx: &mut TestAppContext) -> (Entity<DiffView>, &mut VisualTestContext) {
    cx.update(|cx: &mut App| bind_diff_keys(cx));
    let (view, cx) = cx.keep_window_view(|_, cx| DiffView::new(SharedChoices::new(), cx));
    cx.run_until_parked();
    (view, cx)
}

pub fn record(
    cx: &mut VisualTestContext,
    view: &Entity<DiffView>,
) -> (Rc<RefCell<Vec<DiffEvent>>>, Subscription) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let subscription = cx.update(|_, cx: &mut App| {
        cx.subscribe(view, move |_view, event: &DiffEvent, _cx| {
            sink.borrow_mut().push(event.clone())
        })
    });
    (seen, subscription)
}

pub fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

pub fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

pub fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

pub fn focus(cx: &mut VisualTestContext, view: &Entity<DiffView>) {
    cx.update(|window, cx| {
        let handle = view.focus_handle(cx);
        window.focus(&handle, cx);
    });
    cx.run_until_parked();
}

pub fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
    cx.simulate_resize(size(px(width), px(height)));
    cx.run_until_parked();
}
