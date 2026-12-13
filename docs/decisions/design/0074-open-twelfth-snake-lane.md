# DES-0074: Open: should the graph grow to 372 points so that a twelfth snake lane shows fully?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-10 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Graph |
| Applies from | Not decided |

## Context

The maintainer chose "Grow, up to 360 points (Recommended)", whose text says "to at most 360 points, twelve lanes" ([DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)). As built, 360 points show eleven lanes fully.

## The question

The record words it: "360 points show eleven lanes fully (columns 0 to 10), so a snake lane at column 11 or further right uses the fallback, and twelve lanes would need 372 points (open for the maintainer)."

## Options considered: what each answer would change

- Keep 360 points: a snake in the twelfth lane (column 11) or beyond is drawn on the last visible lane, where it may run along another branch's line, as today.
- Grow to 372 points: twelve lanes show fully, as the option's text said, and the graph can take 12 points more from the other columns.

The record does not weigh these further.

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head and tail (rework)", the "As built" part. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
