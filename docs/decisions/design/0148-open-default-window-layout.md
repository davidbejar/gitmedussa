# DES-0148: Open: what should change so that the default window does not open in the compact graph layout?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Layout |
| Applies from | Milestone 1; the iteration is not decided |

## Context

The graph has a wide layout (a header row and six columns) and a compact one (no header, the labels, the graph, the message and one date column). It is wide when the centre of the window is at least 734 points wide, counted as if both side panels were open ([The commit graph](../../guide/graph.md#reference-how-the-layout-is-chosen)). That threshold is a working choice of iteration 1 that the maintainer has not confirmed ([ADR-0050](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md)).

The default window is 1,280 points wide, and the side panels' default widths are 240 points (branches) and 380 points (details) ([Panels and layout](../../guide/panels-and-layout.md#reference-sizes)). That leaves a centre of 660 points, below 734, so gitMedussa opens in the compact layout.

On 2026-12-13 the maintainer placed this in milestone 1 as a topic to resolve, together with the features of [ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md).

## The question

What should change: a wider default window, narrower default panels, a different threshold, or something else?

## Options considered: what each answer would change

The options are the ones the maintainer named as examples; none was chosen.

- **A wider default window.** The default panels and the threshold stay; the window needs at least 1,354 points for the centre to reach 734, more than some screens offer.
- **Narrower default panels.** The window and the threshold stay; the panels must give up 74 points between them. At their smallest (180 and 280 points) they leave 820 points.
- **A different threshold.** The window and the panels stay; the wide layout would have to fit its six columns in 660 points. This changes [ADR-0050](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md).
- **Something else**, not yet named.

## Decision

Not decided. Nobody but the maintainer decides this. It is resolved in milestone 1, in the interview of the iteration that takes it.

## Related

- [ADR-0050: Switch the graph to a compact layout below 734 px](../adr/0050-switch-the-graph-to-a-compact-layout-below-734-px.md)
- [DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)
- [DES-0134: Open: should the graph choose its layout from the room it really has when the left panel is collapsed?](0134-open-layout-with-left-panel-collapsed.md)
- [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)
- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator after the documentation push, and recorded on the [roadmap](../../project/roadmap.md). The figures are those of the user guide for version 0.5.1.
