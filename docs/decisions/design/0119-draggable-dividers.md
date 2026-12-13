# DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Fix round 0.5.1 |

## Context

The mockup left panel widths to be "tuned in the real application" ([DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)). After trying iteration 5 the maintainer wanted to resize more of the window. The orchestrator told him at the start of the round that only the left panel's edge was draggable; that was wrong: 0.5.0 already had a draggable right edge and draggable graph column edges, hard to find (roadmap, fix round 0.5.1 outcome).

## Options considered

The record names no alternatives.

## Decision

Dividers: The edge of the right details panel is draggable, as the left panel's is. In the file history, the edge between the commit list and the Diff / File view is draggable. In the File view, the edge between the blame gutter and the code is draggable. In the graph there are three edges: after the branch labels, after the lanes, and the date column.

## Consequences

All the edges share one divider with the same look and rules ([DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md), [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)).

## As built

The edges are the left panel's, the right panel's, the history list's, the blame gutter's, and the graph's column edges: five in the wide layout (labels|graph, graph|message, message|author, author|date, date|sha) and three in the compact one. At rest a divider is invisible; under the pointer a 2 point line in the accent colour at 60 % shows in the middle of its 6 point strip; while dragged the line is the accent at full opacity. That look is a working choice of the orchestrator ([DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md)). The notes: [shared divider](../../design/notes/shared-divider.md), [graph column edges](../../design/notes/graph-column-edges.md), [side panels](../../design/notes/side-panels.md), [history dividers](../../design/notes/history-dividers.md). The code is in [`shell/divider/`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/divider/handle.rs) and [`graph/view/edges.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view/edges.rs). See [panels and layout](../../guide/panels-and-layout.md).

## Not seen on a screen

The look of the hover and held lines was tested headless only. To look at, on the Mac at 2x and on Windows at 100 %: the line is crisp and centred on the edge, it follows the edge while dragging, and it is visible against the rows.

## Related

- [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)
- [DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md)
- [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Dividers". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
