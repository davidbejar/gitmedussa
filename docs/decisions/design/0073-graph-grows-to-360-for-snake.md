# DES-0073: The graph column grows up to 360 points to show the snake's lane

| Field | Value |
|---|---|
| Status | Amended by [DES-0074](0074-open-twelfth-snake-lane.md) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round after iteration 3 (version 0.3.1) |

## Context

The graph column's automatic width was capped at 240 points, seven lanes. In a wide history the lane of `HEAD`, where the snake must be drawn ([DES-0072](0072-snake-tail-follows-head-lane.md)), could lie beyond it.

## Options considered

The chosen option's text is recorded; the other options offered are not.

## Decision

Width decision (2026-12-10): "Grow, up to 360 points (Recommended)" (option text: the graph column grows just enough to show the snake's lane, to at most 360 points, twelve lanes; beyond that the old fallback applies (last visible lane, may overlap), as a documented limit).

## Consequences

The graph can take up to 120 points more in a wide history, taken from other columns. A snake lane beyond the limit is still drawn on the last visible lane. A width the user dragged still wins.

## As built

As built: the automatic graph width is the larger of the history's own width (cap 240) and the width that shows the snake's lane, at most 360; 360 points show eleven lanes fully (columns 0 to 10), so a snake lane at column 11 or further right uses the fallback, and twelve lanes would need 372 points (open for the maintainer, [DES-0074](0074-open-twelfth-snake-lane.md)). In the wide layout the message column gives way first, down to its 160 points; in the compact layout the labels column first, down to 40 points. The full rule, with its figures, is in the [snake head and tail note](../../design/notes/snake-head-and-tail.md).

The width is set in [`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs). See [the commit graph](../../guide/graph.md).

## Related

- Amended on 2026-12-15 by [DES-0074](0074-open-twelfth-snake-lane.md): the automatic growth stays 360 for the history lanes too, lanes beyond are clipped and revealed by dragging the edge, and the snake fallback goes.
- [DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane](0072-snake-tail-follows-head-lane.md)
- [DES-0074: Should the graph grow to 372 points so that a twelfth snake lane shows fully?](0074-open-twelfth-snake-lane.md)
- [DES-0031: Shorter cut-offs of messages and narrower lanes wait until after milestone 1](0031-graph-layout-tuning-after-milestone-1.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head and tail (rework)", the width decision. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
