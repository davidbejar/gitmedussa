//! Joins the left panel to the graph and to the window: the refs the graph loaded go to the
//! panel, a click on a ref makes the graph select its commit, the commit the graph has selected
//! is marked in the panel, a click on a stash with no row sets the status bar note, and Escape in
//! the filter box gives the keyboard back to the graph.

use super::view::{PanelEvent, PanelView};
use crate::graph::{GraphEvent, GraphView, SelectionChanged, VisibilityChanged};
use crate::main_window::MainView;
use crate::page::PageId;
use crate::shell::branch_visibility::{self, BranchCommand, BranchMenuRequested, RowMenuRequested};
use gitmedussa_core::{panel::PanelEntry, ObjectId, Stash};
use gpui::{Context, Entity, Focusable, Subscription, Window};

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

/// What a click on a ref of the left panel does, and what the finder does for a ref: selects the
/// commit `commit` in `graph`, the graph of page `id`, as a click on its row would (details panel,
/// scroll into view, the keyboard). A commit that is not among the loaded rows changes nothing; a
/// stash with no row is told in the status bar, and anything else that is selected takes that
/// note away.
pub(crate) fn jump_to_commit(
    main: &mut MainView,
    id: PageId,
    graph: &Entity<GraphView>,
    commit: &ObjectId,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let selected = main.show_commit_in_graph(id, commit, window, cx);
    let unplaced = !selected && graph.read(cx).stash_is_unplaced(commit);
    if let Some(page) = main.page_mut(id) {
        page.set_unplaced_stash(unplaced.then_some(*commit), cx);
    }
}

/// Connects `panel` to `graph`, the graph of page `id` of the window `main`. What it listens to
/// goes into `subscriptions`.
pub(crate) fn connect_panel(
    id: PageId,
    panel: &Entity<PanelView>,
    graph: &Entity<GraphView>,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    // The refs: once the graph has rows and has been told its refs, the panel is told to read
    // them after the next frame. Nothing of the panel comes before the first rows.
    let target = panel.clone();
    subscriptions.push(cx.subscribe(graph, move |main, graph, _: &GraphEvent, cx| {
        // The stash of the note may have got a row, or gone from the list.
        if let Some(page) = main.page_mut(id) {
            if let Some(stash) = page.unplaced_stash {
                if !graph.read(cx).stash_is_unplaced(&stash) {
                    page.set_unplaced_stash(None, cx);
                }
            }
        }
        let (rows, version) = {
            let graph = graph.read(cx);
            (graph.row_count(), graph.refs_version())
        };
        if rows > 0 && version > 0 {
            // The refs of a refresh that is running are its own: the counts run as it does.
            let origin = crate::graph::running_origin(main, id);
            target.update(cx, |panel, cx| {
                panel.refs_available(&graph, version, origin, cx)
            });
        }
    }));
    // The stashes: handed over once the graph has rows, and again whenever its list changes (a
    // new load, or the loader announcing stashes). A stash entry points at the stash's own row,
    // so a click on it selects that row.
    let target = panel.clone();
    let fed = std::cell::Cell::new(0u32);
    subscriptions.push(cx.subscribe(graph, move |_, graph, _: &GraphEvent, cx| {
        let graph = graph.read(cx);
        let epoch = graph.stashes_epoch();
        if epoch == fed.get() || (graph.row_count() == 0 && !graph.stashes().is_empty()) {
            return;
        }
        fed.set(epoch);
        let entries = stash_entries(graph.stashes());
        target.update(cx, |panel, cx| panel.set_stashes(entries, cx));
    }));
    // The branches the graph hides are drawn dimmed in the panel.
    let target = panel.clone();
    subscriptions.push(
        cx.subscribe(graph, move |_, graph, _: &VisibilityChanged, cx| {
            // The status bar counts the hidden branches too: the window draws it again.
            cx.notify();
            let hidden = graph.read(cx).hidden_branches();
            target.update(cx, |panel, cx| panel.set_hidden(&hidden, cx));
        }),
    );
    // The eye of a row hides or shows its branch in the graph.
    let hide_graph = graph.clone();
    subscriptions.push(
        cx.subscribe(panel, move |_, _, command: &BranchCommand, cx| {
            branch_visibility::apply(&hide_graph, command, cx)
        }),
    );
    // A right-click on a branch row of the panel or a branch label of the graph opens the menu.
    subscriptions.push(cx.subscribe_in(
        panel,
        window,
        move |main, _, request: &BranchMenuRequested, window, cx| {
            main.open_branch_menu(id, request.clone(), window, cx)
        },
    ));
    subscriptions.push(cx.subscribe_in(
        graph,
        window,
        move |main, _, request: &BranchMenuRequested, window, cx| {
            main.open_branch_menu(id, request.clone(), window, cx)
        },
    ));
    // A right-click on a commit row of the graph opens the menu of its branches.
    subscriptions.push(cx.subscribe_in(
        graph,
        window,
        move |main, _, request: &RowMenuRequested, window, cx| {
            main.open_row_menu(id, request.clone(), window, cx)
        },
    ));
    // The selected commit is marked in the panel.
    let target = panel.clone();
    subscriptions.push(
        cx.subscribe(graph, move |main, graph, _: &SelectionChanged, cx| {
            if let Some(page) = main.page_mut(id) {
                page.set_unplaced_stash(None, cx);
            }
            let commit = graph.read(cx).selected_commit_id();
            target.update(cx, |panel, cx| panel.set_selected_commit(commit, cx));
        }),
    );
    // A click on a ref selects its commit as a click on its row would. A commit that is not among
    // the loaded rows changes nothing.
    let jump = graph.clone();
    subscriptions.push(cx.subscribe_in(
        panel,
        window,
        move |main, _, event: &PanelEvent, window, cx| match event {
            PanelEvent::Jump(commit) => jump_to_commit(main, id, &jump, commit, window, cx),
            PanelEvent::ReleaseFocus => {
                let focus = match main.page(id).and_then(|page| page.history.as_ref()) {
                    // Escape closes the history, so the keys go back to it.
                    Some((history, _)) => history.focus_handle(cx),
                    None => match main.page(id).and_then(|page| page.diff_view()) {
                        Some(diff) => diff.focus_handle(cx),
                        None => jump.read(cx).focus_handle(cx),
                    },
                };
                window.focus(&focus, cx);
            }
        },
    ));
}
