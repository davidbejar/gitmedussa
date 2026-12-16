# DES-0074: Should the graph grow to 372 points so that a twelfth snake lane shows fully?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-10) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The maintainer chose "Grow, up to 360 points (Recommended)", whose text says "to at most 360 points, twelve lanes" ([DES-0073](0073-graph-grows-to-360-for-snake.md)). As built, 360 points show eleven lanes fully.

## The question

The record words it: "360 points show eleven lanes fully (columns 0 to 10), so a snake lane at column 11 or further right uses the fallback, and twelve lanes would need 372 points (open for the maintainer)."

## Options considered: what each answer would change

- Keep 360 points: a snake in the twelfth lane (column 11) or beyond is drawn on the last visible lane, where it may run along another branch's line, as today.
- Grow to 372 points: twelve lanes show fully, as the option's text said.

The record does not weigh these further.

## Decision

The automatic growth stays at 360 points, not 372. Lanes beyond the width shown are drawn in their real place and clipped behind the message column, and dragging the graph column's edge reveals them. The snake fallback (drawing a snake lane on the last visible lane) goes. In a later round the same day the maintainer added that everything grows to 360 by itself, the history lanes too and not only the snake's lane; beyond 360 the lanes stay clipped until the edge is dragged.

## As built

Built in iteration 6 (version 0.6.0), in `crates/gitmedussa/src/graph/columns.rs`. The automatic width of the graph column is the width of the lanes loaded so far or of the snake's lane, whichever is wider (12 points plus 30 for each lane), between 72 and 360 points (`auto_graph_width`, `GRAPH_AUTO_MAX`); 360 points show eleven lanes in full. Lanes beyond the column are drawn in their real place and clipped at its edge. The edge can be dragged to 720 points, or further when the history needs more (`graph_max`). The code has no fallback that draws a snake lane on the last visible lane any more. This amends [DES-0073](0073-graph-grows-to-360-for-snake.md). Tests: the unit tests of `columns.rs` (`auto_graph_width`, `graph_max`) and `tests/graph_edges.rs`.

## Related

- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head and tail (rework)", the "As built" part. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
