# DES-0077: Should collapsing the right panel switch the graph to its wide layout?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-10) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Layout |
| Applies from | Version 0.5.1 (as built; unchanged) |

## Context

The graph has a compact layout (no header; labels, graph, message, one date column) and a wide layout (a header and six columns), chosen by the width of the centre ([DES-0012](0012-graph-row-early-style.md)). When the right panel collapses ([DES-0076](0076-right-panel-collapsible.md)) the centre gets wider.

## The question

The build's working choice (4): "the layout of the commit list (wide or compact) is chosen from the centre width the open panel leaves, so collapsing never switches it: no header comes or goes and the rows stay under the pointer, and the freed width goes to the message column (the labels column grows back to its own width first: at the default 1280-point window, with a wide history, from 138 to 184 points, and the message takes the other 306 of the 352)". The record adds: "Choice (4) differs from what the build brief expected (a switch to the wide layout when the panel collapses): with it, at the default 1280-point window the wide layout and its column header no longer appear while the panel is collapsed. Open for the maintainer."

## Options considered: what each answer would change

- Keep the choice: collapsing never switches the layout, no header comes or goes and the rows stay under the pointer; at the default window the wide layout does not appear while the panel is collapsed.
- Switch to the wide layout when the panel collapses, as the build brief expected: the wide layout and its column header would appear at the default window while the panel is collapsed, and would come and go as the panel opens and closes.

The same question returned for the left panel in fix round 0.5.1 ([DES-0134](0134-open-layout-with-left-panel-collapsed.md)).

## Decision

Keep today's rule: the layout is chosen as if both panels were open, so collapsing the right panel never switches it.

## As built

Holds as built in 0.5.1; nothing changes.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)
- [DES-0134: Should the graph choose its layout from the room it really has when the left panel is collapsed?](0134-open-layout-with-left-panel-collapsed.md)
- [DES-0132: Should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Right panel, collapsible", working choice (4). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
