# DES-0148: What should change so that the default window does not open in the compact graph layout?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Layout |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The graph has a wide layout (a header row and six columns) and a compact one (no header, the labels, the graph, the message and one date column). It is wide when the centre of the window is at least 734 points wide, counted as if both side panels were open ([The commit graph](../../guide/graph.md#reference-how-the-layout-is-chosen)). That threshold is a working choice of iteration 1 that the maintainer has not confirmed ([ADR-0050](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md)).

The default window is 1,280 points wide, and the side panels' default widths are 240 points (branches) and 380 points (details) ([Panels and layout](../../guide/panels-and-layout.md#reference-sizes)). That leaves a centre of 660 points, below 734, so gitMedussa opens in the compact layout.

On 2026-12-13 the maintainer placed this in milestone 1 as a topic to resolve, together with the features of [ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md).

## The question

What should change so that the default window opens in the wide layout, or should it stay as it is?

## Options considered: what each answer would change

The options below are the ones that follow from the figures above. The maintainer has named none of them, and others are possible.

- **A wider default window.** The default panels and the threshold stay; the window needs at least 1,354 points for the centre to reach 734.
- **Narrower default panels.** The window and the threshold stay; the panels must give up 74 points between them. At their smallest (180 and 280 points) they leave 820 points.
- **A different threshold.** The window and the panels stay; the wide layout would have to fit its six columns in 660 points. This changes [ADR-0050](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md).
- **Something else**, not yet named.

## Decision

Narrower default panels: 210 points for the left panel and 330 for the details panel, which leaves a centre of 740 points (above the 734 the wide layout needs). The window stays 1,280 points wide. [ADR-0050](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md) is not changed. The default sizes of [DES-0120](0120-divider-limits.md) change; the minimum and maximum stand.

## As built

Built in iteration 6 (version 0.6.0): the default width of the branches panel is 210 points and of the details panel 330 (`crates/gitmedussa/src/shell/panels.rs`, `LEFT_DEFAULT` and `RIGHT_DEFAULT`); the minimums (180 and 280) and maximums (480 and 640) stand. In the default window of 1,280 points the centre is 740 points, which is at least the 734 of the wide layout, so the graph opens wide. Tests: the unit tests of `panels.rs`, `tests/left_divider.rs`, `tests/right_divider.rs` and `tests/divider_sizes.rs`.

## Related

- [ADR-0050: Switch the graph to a compact layout below 734 px](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md)
- [DES-0077: Should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)
- [DES-0134: Should the graph choose its layout from the room it really has when the left panel is collapsed?](0134-open-layout-with-left-panel-collapsed.md)
- [DES-0132: Should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)
- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The figures are those of the user guide for version 0.5.1.
