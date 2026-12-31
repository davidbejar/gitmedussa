//! The right-click menu on a file of a stash: only copying the path works.

#[path = "history_common/mod.rs"]
mod history_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{StartWorkTree, StashPanel, WorkTreePort};
use gitmedussa_core::{
    changed_files_from_output, ChangedFiles, CommitBatch, LoadEvent, Result, Stash, StashFiles,
    UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{Entity, Modifiers, MouseButton, TestAppContext};
use history_common::*;
use std::rc::Rc;
use std::sync::Arc;

struct Hand(StashFiles);

impl WorkTreePort for Hand {
    fn read_status(&self, _: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        Ok(None)
    }
    fn untracked_files(
        &self,
        _: &[u8],
        _: usize,
        _: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        Ok(None)
    }
    fn diff(&self, _: &WorkTreeFileRequest, _: gitmedussa_core::RunOrigin) -> WorkTreeDiff {
        unreachable!("no working file is opened here")
    }
    fn stash_files(&self, _: &Stash) -> Result<StashFiles> {
        Ok(self.0.clone())
    }
}

fn list(paths: &[&str], status: char) -> ChangedFiles {
    let zero = "0".repeat(40);
    let blob = "3".repeat(40);
    let raw: String = paths
        .iter()
        .map(|p| match status {
            'A' => format!(":000000 100644 {zero} {blob} A\0{p}\0"),
            _ => format!(":100644 100644 {blob} {} M\0{p}\0", "4".repeat(40)),
        })
        .collect();
    changed_files_from_output(raw.as_bytes(), None).unwrap()
}

fn events() -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    let mut made = stash(1, 2, 0, "WIP on main: half done");
    made.untracked_commit = Some(oid(8001));
    events.push(LoadEvent::StashesKnown(vec![made]));
    events
}

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(|app| {
        gitmedussa::bind_main_keys(app);
    });
    let files = StashFiles {
        tracked: list(&["a.txt", "src/b.rs"], 'M'),
        untracked: Some(list(&["loose.txt"], 'A')),
    };
    let start: StartWorkTree =
        Rc::new(move |_| Arc::new(Hand(files.clone())) as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, events(), Some(start));
    cx.update(|window, _| window.activate_window());
    click(cx, "graph-row-1");
    (rig, cx)
}

fn right_click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

fn items(rig: &Rig, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    let menu = rig
        .main
        .read_with(cx, |m, _| m.file_menu())
        .expect("a menu is open");
    menu.read_with(cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|i| (i.label.to_string(), i.enabled))
            .collect()
    })
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, app| {
        app.read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text())
    })
}

fn panel(rig: &Rig, cx: &mut VisualTestContext) -> Entity<StashPanel> {
    rig.main.read_with(cx, |m, _| m.stash_panel().unwrap())
}

#[gpui::test]
fn a_file_of_a_stash_offers_the_three_items_but_only_copying_works(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    right_click(cx, "stash-row-0");
    assert_eq!(
        items(&rig, cx),
        [
            ("File history".to_string(), false),
            ("File blame".to_string(), false),
            ("Copy file path".to_string(), true)
        ]
    );
    for n in [0usize, 1] {
        let at = cx
            .debug_bounds(Box::leak(format!("context-menu-item-{n}").into_boxed_str()))
            .unwrap()
            .center();
        cx.simulate_click(at, Modifiers::none());
        assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_some()));
        assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    }
    let at = cx.debug_bounds("context-menu-item-2").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clipboard(cx).as_deref(), Some("a.txt"));
    assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_none()));
}

#[gpui::test]
fn a_file_the_stash_saved_as_untracked_can_be_copied_too(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    right_click(cx, "stash-row-2");
    cx.simulate_keystrokes("down down down enter");
    assert_eq!(clipboard(cx).as_deref(), Some("loose.txt"));
    assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_none()));
}

#[gpui::test]
fn a_right_click_opens_no_diff_and_marks_the_row_as_the_target(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    assert!(!drawn(cx, "stash-row-target"));
    right_click(cx, "stash-row-1");
    assert!(!rig.has_diff(cx));
    let panel = panel(&rig, cx);
    assert_eq!(panel.read_with(cx, |p, _| p.selected_entry()), None);
    assert_eq!(panel.read_with(cx, |p, _| p.menu_mark()), Some(1));
    assert_eq!(
        cx.debug_bounds("stash-row-target"),
        cx.debug_bounds("stash-row-1")
    );
    assert_target_look(cx, "stash-row-target");
    cx.simulate_keystrokes("escape");
    assert_eq!(panel.read_with(cx, |p, _| p.menu_mark()), None);
    assert!(!drawn(cx, "stash-row-target"));
}

#[gpui::test]
fn the_rows_own_left_click_still_opens_its_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    click(cx, "stash-row-0");
    assert_eq!(
        panel(&rig, cx).read_with(cx, |p, _| p.selected_entry()),
        Some(0)
    );
    assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_none()));
}

#[gpui::test]
fn escape_gives_the_keyboard_back_to_what_had_it(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let before = cx.update(|window, app| window.focused(app));
    right_click(cx, "stash-row-0");
    assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_some()));
    cx.simulate_keystrokes("escape");
    assert!(rig.main.read_with(cx, |m, _| m.file_menu().is_none()));
    let after = cx.update(|window, app| window.focused(app));
    assert_eq!(after, before);
}

#[gpui::test]
fn showing_the_stash_again_takes_the_target_mark_off(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    right_click(cx, "stash-row-1");
    let panel = panel(&rig, cx);
    assert_eq!(panel.read_with(cx, |p, _| p.menu_mark()), Some(1));
    let shown = panel
        .read_with(cx, |p, _| p.shown_stash().cloned())
        .expect("a stash");
    panel.update(cx, |p, cx| p.show(shown, 0, cx));
    assert_eq!(panel.read_with(cx, |p, _| p.menu_mark()), None);
}
