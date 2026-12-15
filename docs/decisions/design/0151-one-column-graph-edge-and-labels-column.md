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

A user can read the branch and tag labels of the commits beside a diff without closing the diff. The exact limits of the edge are not stated in the source.

## As built

Not built yet.

## Related

- [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md)
- [DES-0129: Should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)
- [DES-0152: Hovering the "+1" chip of a label list shows all labels](0152-labels-hover-over-a-plus-chip.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
