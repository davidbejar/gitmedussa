# DES-0151: The one-column graph gets a draggable edge that reveals a labels column

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record gives the one-column graph, shown beside an open diff, an edge the user can drag to show the labels column.

## Context

The one-column graph shows only the node of each commit, an avatar, beside a diff ([DES-0036](0036-one-column-graph-beside-diff.md)). Its labels are not shown there. In the full graph the column edges are draggable and their widths are saved ([DES-0119](0119-draggable-dividers.md), [DES-0120](0120-divider-limits.md)).

## Options considered

The record names no alternatives.

## Decision

The one-column graph gets a draggable edge that reveals the labels column. The width is saved. The default is one column, so a user who never drags sees the graph as before.

## Consequences

The exact limits of the edge are not stated in the source.

## As built

Built in package 9 of iteration 6 (`graph/view/narrow.rs`, the pure widths in `graph/columns.rs`).

- **The edge.** A 6 pt strip along the right edge of the one-column graph takes the mouse and shows the resize cursor. The accent line shows under the pointer and while the edge is held, as on the other edges. The border of the graph, 1 pt in the border colour, is the line at rest and is always visible.
- **The labels column.** The graph is 44 pt wide, as before, until the edge is dragged. A wider graph shows, in each row that has labels, the labels cell of the full graph (the same chips, with "+n" for what does not fit) to the left of the nodes, as the full graph has it. The strip with the node, the line and the stash snake keeps the right end, against the diff, and is drawn as before. Labels of hidden branches are not drawn. The diff takes the rest of the width.
- **The limits are the orchestrator's choice, not the maintainer's** (the record gives none): from 44 pt (the strip) to 344 pt (the strip and a labels column 300 pt wide). A drag is cut to them. As the side panels do for the centre, the diff keeps a minimum width: the graph is drawn no wider than the centre less 316 pt (the centre's own minimum of 360 less the strip), never under the strip, and a drag is held to that. A narrow window shrinks the drawn width without changing the saved one.
- **Saved.** The whole width is saved as `columns.narrow` in the settings file, when the drag ends, in the same way as the full graph's columns. A width of 44 pt is saved as nothing. It is one choice for the window, so it stays when the diff is closed and opened again, and in every repository of the window.
- **Reset.** A double-click on the edge puts the strip back and saves that. This is not in the decision; it follows the other edges ([DES-0131](0131-open-edge-double-click-resets-both.md)).
- **Painting.** The edge's look is code the test platform cannot observe (the standing exception of 2026-12-04); its place, its drag, the width, the labels column and the saving are tested.

## Related

- [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md)
- [DES-0129: Should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)
- [DES-0152: Hovering the "+1" chip of a label list shows all labels](0152-labels-hover-over-a-plus-chip.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
