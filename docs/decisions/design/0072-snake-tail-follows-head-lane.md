# DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round after iteration 3 (version 0.3.1) |

## Context

After the rework was built ([DES-0071](0071-wip-snake-head-and-tail.md)) the maintainer saw a real capture and said: "The design looks good but the mock has an error, the snake comes from a branch that has a yellowish color, so the snake should follow that color, in the mock it is blue."

The explanation: the uncommitted changes hang from the checked-out commit, so the snake takes the colour of that commit's lane (`main`, blue); the colour was right and the path was wrong. In a wide history the graph column was capped at 240 points (seven lanes), the snake's lane did not fit, and the tail was drawn on the last visible lane, the yellow branch's, passing behind that branch's circle (the earlier dashed link did the same).

## Options considered

The chosen option is recorded as the recommended one; the other options offered are not recorded.

## Decision

Decision: "Fix the path, keep the colour (Recommended)" (2026-12-10).

## Consequences

The snake must be drawn in its own lane, which in a wide history needs a wider graph column ([DES-0073](0073-graph-grows-to-360-for-snake.md)).

## As built

The head and the tail are drawn by [`graph/snake.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/snake.rs) and [`graph/tail.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/tail.rs). See the [snake head and tail note](../../design/notes/snake-head-and-tail.md) and [the commit graph](../../guide/graph.md).

## Related

- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)
- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head and tail (rework)", the decision "Fix the path, keep the colour". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
