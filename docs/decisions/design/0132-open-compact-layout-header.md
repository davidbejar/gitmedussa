# DES-0132: Should the compact graph layout get a header or a visible resting mark for its edges?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The maintainer asked for draggable edges in the graph in a window that did not seem to have them. They existed since 0.5.0, but the default window is the compact layout, which has no header ([DES-0012](0012-graph-row-early-style.md)). Package 6 recorded: **Not changed, and open for the maintainer.** The compact layout, which is the default window, has no header, so the edges there are findable only by the hover line. Whether the compact layout should get a header or a visible resting mark is a design decision that is not made.

## The question

As the roadmap words it (item 5): *The compact graph layout has no column header, so its edges are found only by the hover line.* Should it get a header or a visible resting mark? Today it has neither.

## Options considered: what each answer would change

The roadmap names the two answers, a header or a visible resting mark, and states that today there is neither; it does not say what each would change. A visible resting mark is the same question as the divider look for every edge ([DES-0133](0133-open-divider-look.md)).

## Decision

The compact layout gets resting marks, not a header: the divider lines of [DES-0133](0133-open-divider-look.md) are always visible. A mockup came first and is in [the iteration 6 mockups](../../design/mockup-iteration-6/README.md), picture 1(b); the maintainer chose variant A, the line at full strength.

## As built

Built in iteration 6 (version 0.6.0), with [DES-0133](0133-open-divider-look.md): the compact layout has no header, and its column edges show the resting line of 1 point in the border colour over the rows, like the wide layout's edges. The line turns green under the pointer and while dragged. Tests: `tests/graph_edges.rs`. The line's look is pixel painting, which the test platform cannot observe.

## Related

- [DES-0133: Should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md)
- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0077: Should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 6): the graph's column edges, as built", "Not changed, and open for the maintainer"; and item 5 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
