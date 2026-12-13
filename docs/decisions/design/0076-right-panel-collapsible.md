# DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected

| Field | Value |
|---|---|
| Status | Amended by [DES-0122](0122-collapsible-side-panels.md) |
| Date | 2026-12-10 |
| Decided by | The maintainer; sixteen details of the build are working choices |
| Area | Panels |
| Applies from | Fix round after iteration 3 (version 0.3.1) |

## Context

The right panel shows the selected commit's details. With nothing selected it was empty but still took its width. The maintainer asked: "Can we make the right panel collapsable with auto-collapse if no node is selected? In the case I saw that would allow the extra width to be visible and perhaps even more text of the commit messages."

## Options considered

For each question the chosen option is recorded, and some option texts; the other options are not, except for the motion, where option 1 was "instantly, in one frame".

## Decision

The decisions, in the words of the chosen options: when, "In this fix round"; collapsed shape, "A thin strip at the right edge"; strip content, "An arrow and a vertical label"; label, "\"Details\" (Recommended)"; manual toggle, "Yes, until the selection changes (Recommended)" (option text: clicking the strip opens the panel even with nothing selected, and a small arrow in the open panel's header closes it even with a commit selected; the manual choice holds until the next change of selection, then the automatic rule applies again); motion, "1. We may put slide in iteration 4 if I observe it being too ugly" (option 1 was: instantly, in one frame; settled on 2026-12-10: not built, see the decisions of iteration 4); clearing a selection, "Escape, and a click on the selected row (Recommended)" (option text: Escape first closes an open diff; pressed again, or with no diff open, it clears the selection and the panel collapses; clicking the already selected row also clears it); freed width, "To the commit message column (Recommended)" (the graph column keeps its own rule).

So the panel is open while a commit, a stash or the uncommitted-changes row is selected and collapsed to the strip while nothing is; the app starts collapsed; the panel opens again at its previous width; the strip has the tooltip "Show details".

## Consequences

The commit message gets the width when nothing is selected. A choice made by hand lasts only until the selection changes, so nothing about the right panel's collapse is saved ([DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md)). The panel changes in one frame ([DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md)).

## As built

The sixteen working choices of the build (strip width, stacked letters, the header arrow, the layout rule, the edge cases of Escape and clicks) are in the [right panel note](../../design/notes/right-panel-collapse.md); two of them are open questions ([DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md), [DES-0078: Open: a double click on the selected row clears and selects it again](0078-open-double-click-selected-row.md)). In fix round 0.5.1 the arrow was replaced by a side-bar glyph, the left panel became collapsible the same way, and Cmd+Alt+B / Ctrl+Alt+B toggles the right panel ([DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md), [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md)). The code is in [`shell/collapse.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/collapse.rs) and [`shell/panel_strip.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panel_strip.rs). See [panels and layout](../../guide/panels-and-layout.md).

## Not seen on a screen

Not judged without eyes, the roadmap says: how the strip, the stacked label and the arrow look on macOS and on Windows. The "Show details" tooltip and the general view were seen on Windows by the maintainer on 2026-12-10.

## Related

- [DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md)
- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)
- [DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Right panel, collapsible". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
