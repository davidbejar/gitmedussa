//! Joins the left panel to the graph and to the window: the refs the graph loaded go to the
//! panel, a click on a ref makes the graph select its commit, the commit the graph has selected
//! is marked in the panel, a click on a stash with no row sets the status bar note, and Escape in
//! the filter box gives the keyboard back to the graph.

use super::view::{PanelEvent, PanelView};
use crate::graph::{GraphEvent, GraphView, SelectionChanged};
use crate::main_window::MainView;
use gitmedussa_core::{panel::PanelEntry, Stash};
use gpui::{Context, Entity, Focusable, Window};

/// The panel's entries for `stashes`, in their order (newest first): `stash@{n}` for the name,
/// the message for the row, the stash's own commit as the target.
fn stash_entries(stashes: &[Stash]) -> Vec<PanelEntry> {
    stashes
        .iter()
        .map(|stash| {
            PanelEntry::stash(
                format!("stash@{{{}}}", stash.index),
                String::from_utf8_lossy(&stash.message).into_owned(),
                stash.id,
            )
        })
        .collect()
}

/// Connects `panel` to `graph`, for the window `main`.
pub(crate) fn connect_panel(
    panel: &Entity<PanelView>,
    graph: &Entity<GraphView>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    // The refs: once the graph has rows and has been told its refs, the panel is told to read
    // them after the next frame. Nothing of the panel comes before the first rows.
    let target = panel.clone();
    cx.subscribe(graph, move |main, graph, _: &GraphEvent, cx| {
        // The stash of the note may have got a row, or gone from the list.
        if let Some(id) = main.unplaced_stash() {
            if !graph.read(cx).stash_is_unplaced(&id) {
                main.set_unplaced_stash(None, cx);
            }
        }
        let (rows, version) = {
            let graph = graph.read(cx);
            (graph.row_count(), graph.refs_version())
        };
        if rows > 0 && version > 0 {
            // The refs of a refresh that is running are its own: the counts run as it does.
            let origin = crate::graph::running_origin(main);
            target.update(cx, |panel, cx| {
                panel.refs_available(&graph, version, origin, cx)
            });
        }
    })
    .detach();
    // The stashes: handed over once the graph has rows, and again whenever its list changes (a
    // new load, or the loader announcing stashes). A stash entry points at the stash's own row,
    // so a click on it selects that row.
    let target = panel.clone();
    let fed = std::cell::Cell::new(0u32);
    cx.subscribe(graph, move |_, graph, _: &GraphEvent, cx| {
        let graph = graph.read(cx);
        let epoch = graph.stashes_epoch();
        if epoch == fed.get() || (graph.row_count() == 0 && !graph.stashes().is_empty()) {
            return;
        }
        fed.set(epoch);
        let entries = stash_entries(graph.stashes());
        target.update(cx, |panel, cx| panel.set_stashes(entries, cx));
    })
    .detach();
    // The selected commit is marked in the panel.
    let target = panel.clone();
    cx.subscribe(graph, move |main, graph, _: &SelectionChanged, cx| {
        main.set_unplaced_stash(None, cx);
        let id = graph.read(cx).selected_commit_id();
        target.update(cx, |panel, cx| panel.set_selected_commit(id, cx));
    })
    .detach();
    // A click on a ref selects its commit as a click on its row would. A commit that is not among
    // the loaded rows changes nothing.
    let jump = graph.clone();
    cx.subscribe_in(
        panel,
        window,
        move |main, _, event: &PanelEvent, window, cx| match event {
            PanelEvent::Jump(id) => {
                // A stash with no row is told in the status bar; anything else that is selected
                // takes the note away.
                let unplaced = jump.update(cx, |graph, cx| {
                    !graph.select_commit_id(id, window, cx) && graph.stash_is_unplaced(id)
                });
                main.set_unplaced_stash(unplaced.then_some(*id), cx);
            }
            PanelEvent::ReleaseFocus => {
                let focus = match main.diff_view() {
                    Some(diff) => diff.focus_handle(cx),
                    None => jump.read(cx).focus_handle(cx),
                };
                window.focus(&focus, cx);
            }
        },
    )
    .detach();
}
