# DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches

| Field | Value |
|---|---|
| Status | Amended by [DES-0162](0162-hide-and-solo-for-tags.md) and [DES-0163](0163-right-click-selects-the-row.md) |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round 0.6.1 |

This record decides the right-click menu of a commit row: what it offers on a row with one branch, with several branches and with none. It is decided and built in fix round 0.6.1 (see As built).

## Context

Hide and Solo of a branch ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)) are offered on a branch's label chip and in the branches panel. On 2026-12-16, trying 0.6.0, the maintainer right-clicked commit nodes looking for Hide and Solo and found none. The problem is discoverability. He said: "ok, put this then into 0.6.1 fixes round" ([ADR-0130](../adr/0130-fix-round-0-6-1-and-its-scope.md)).

## Options considered

For a row with several branches the question dialog of 2026-12-21 offered three shapes:

- A flat list: one "Hide" line and one "Solo" line per branch.
- A submenu per branch, with Hide and Solo inside it.
- A flat list with submenus past three branches.

The maintainer typed his own answer: like the third, but with four branches still flat, and submenus for five or more.

## Decision

A right-click on a commit row (a graph node) opens a menu with Hide and Solo for the branches at that commit.

- **One branch or up to four:** a flat list, with one `Hide <branch>` line and one `Solo <branch>` line for each branch.
- **Five branches or more:** one line for each branch, which opens a submenu with Hide and Solo.
- Then "Show all".
- **A row with no branch** (decided 2026-12-16, the question dialog's "Disabled items + note"): the menu still opens, with the same shape. Hide and Solo are greyed out, a line says "This commit has no branch", and "Show all" is active only when something is hidden.

## Later decision (2027-01-01)

For version 0.7.0, not built yet:

- A right-click also selects the row ([DES-0163](0163-right-click-selects-the-row.md)).
- A tag label's menu offers Hide and Solo for the tag ([DES-0162](0162-hide-and-solo-for-tags.md)).
- On long names the maintainer chose "Long names cut in the middle" ([DES-0164](0164-row-menu-long-names-cut-in-the-middle.md)).
- A row frozen during a refresh still opens no menu.

## Consequences

The same actions can be reached from the row, the label chip and the branches panel. With up to four branches the menu holds at most eight lines of Hide and Solo, and from five branches on it holds one line per branch.

## As built

Built in fix round 0.6.1 (package P1, branch `it61/p1-row-menu`). The menu's items and what each does are `row_menu` in `crates/gitmedussa/src/shell/branch_visibility.rs`; the right-click is `GraphView::row_menu_at` in `graph/view/hiding.rs`, with its listener in `graph/view/hover.rs`; the window opens the menu in `main_window/file_menu_slot.rs` (`open_row_menu`), through the same slot as the label's menu.

- **The shapes.** With one to four branches the menu lists "Hide <branch>" and "Solo <branch>" for each branch, with a line between branches. With five or more it lists one line per branch, which opens a submenu of "Hide" and "Solo". With none, "Hide" and "Solo" are greyed out and a muted line says "This commit has no branch". "Show all" comes last, set apart, and works only while a branch is hidden. Hide, Solo and Show all carry the eye, the viewfinder and the open eye, as the label's menu does. The branch lines of the submenu shape carry the branch icon (a cloud for a remote-tracking branch), as the branches panel does: the builder's choice, so that their text lines up with "Show all".
- **Which branches.** The local and remote-tracking branches that point at the commit, in the order of the refs: the set the details panel gives hide and solo icons to. A hidden branch whose commit is still shown (another branch reaches it) is listed, and offers "Show <branch>" in place of "Hide <branch>", as the label's menu does for a hidden branch. Tags, `HEAD` and stashes are not listed.
- **The same actions.** Each line sends the `BranchCommand` that the label's menu and the branches panel send, applied by the same `branch_visibility::apply`; what each line does is decided when the menu opens. If a refresh takes a branch away while the menu is open, its Hide and Solo lines do nothing (Solo of a branch the graph no longer lists would hide every other branch); the label's menu does the same.
- **The submenu** is the overlay menu's own (see the overlay menu module): it opens when the pointer rests on its line for 200 ms, at once on a click, or with Right or Enter; Left or Escape closes it.
- **Where the submenu sits (checked on 2026-12-21, after the pictures).** The first line of the submenu has the same top as the line that opened it, measured on the test platform at 2x (a Retina Mac), for the first, a middle and the last branch line: the difference is 0. The picture `row-menu-submenu` agrees: "Hide" is level with "release/2.5". What the maintainer saw as the small menu opening "a little above its line" is the small menu's own frame: its border and padding (6 points) start above its first line, as in a native menu, so its top edge is 6 points above the lit line's top. That is what "first line level" means, and nothing was changed for it at 2x, so the picture will look the same when retaken. The maintainer decided on 2026-12-21 (question dialog): keep it, first line level. The submenu stays as built, and nothing more changes. One real fault was found and fixed: at the fractional scales of Windows (1.25, 1.5, 1.75) the panel's border and padding are 5.33 points at 1.5, not 6, so the first line was one device pixel above its line (0.67 point at 1.5) and the small menu could stand a device pixel off the menu's edge. The offset now uses the border and padding that layout makes at the current scale (`inset` in `overlay/menu_view.rs`). `anchored` rounds its position to whole points, so at fractional scales the difference stays within half a point (tested at 2.25, 2, 1.75, 1.5, 1.25 and 1, at whole and fractional click positions).
- **Where it opens.** On every commit row of the full graph (wide and compact) and of the one-column graph. A right-click on a branch label still opens the label's own menu, which stops the press. A tag label has no menu of its own, so a right-click on it opens the row's menu. The "Uncommitted changes" row and a stash row have none. While a rebuild keeps the rows frozen, a right-click opens nothing: the new load's refs may not be known yet. The row is found from the frame the press was on: its row count and the row height the list measured, which at a fractional scale (1.25, 1.75) is a whole number of device pixels and not 34 points.
- **Selection and keyboard.** The right-click does not change the selection, as the label's menu does not. The keyboard stays where it was and comes back there when the menu closes. A right press that opens no menu (the uncommitted row, below the last row) gives the graph the keyboard, as any press on it did before.
- **Long names.** A branch name longer than 40 characters is cut in the middle by the rule of [DES-0159](0159-cut-long-labels-in-the-middle.md), so that no line wraps and the menu's width stays bounded. The 40 characters are the builder's choice; the menu's own width was not measured on a screen.
- **Cost.** One listener for the whole view, beside the tooltip's, finds the row from the pointer and the list's geometry; nothing is added per row. The branches of the commit are looked up only on the right-click. To keep the bounds of `tests/graph_alloc.rs` unchanged, the edges' canvas no longer shares its hitboxes through an `Rc`, which saves the one allocation per frame the new listener costs; a redraw stays at 2,464 allocations wide and 1,789 compact (2,235 and 1,560 with the left panel collapsed). The one-column graph has no edges to take that saving from: its redraw costs one allocation more, 1,496 against 1,495, and `tests/graph_alloc.rs` now holds it to 1,496 + 5. An open menu with a submenu draws nothing more while the pointer rests (tested).

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [DES-0158: The details panel shows a dimmed eye and viewfinder for a commit with no branch](0158-details-panel-commit-with-no-branch.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's words and answers of 2026-12-16 and 2026-12-21, as the orchestrator relayed them.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
