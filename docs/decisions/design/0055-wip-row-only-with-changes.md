# DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD

| Field | Value |
|---|---|
| Status | Amended by [DES-0071](0071-wip-snake-head-and-tail.md) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 3 |

## Context

In early GitKraken a "// WIP" node sat at the top of the graph whenever the working tree had changed ([research](../../research/early-gitkraken-features-and-design.md)). After trying iteration 1 the maintainer found that gitMedussa's work-in-progress row was always drawn, on a clean repository too, because iteration 1 ran no Git command for it; it was not joined to the `HEAD` commit by a line, and its dashed node could pass for a loading spinner (roadmap, open points).

## Options considered

The record names no alternatives.

## Decision

Work-in-progress row: Drawn only when the repository has uncommitted changes; on a clean repository there is none. It is joined to `HEAD` by a dashed line.

## Consequences

A clean repository has no such row. Its text and node are set by [DES-0057](0057-wip-row-text.md) and [DES-0056](0056-wip-node-hollow-ring.md). Since 2026-12-10 the row is a snake, and its dashed line is the snake's tail ([DES-0071](0071-wip-snake-head-and-tail.md)).

## As built

The row is built in [`graph/uncommitted.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/uncommitted.rs). Since 2026-12-10 the dashed line is drawn as the banded, tapering tail of a snake whose head marks the row ([DES-0071](0071-wip-snake-head-and-tail.md)). See [the commit graph](../../guide/graph.md).

<!-- picture: uncommitted | the graph's top rows of 0.5.1 with the uncommitted-changes row, its WIP badge, counts and snake head joined to HEAD | alt: The uncommitted-changes row at the top of the graph, marked by a snake head joined to the HEAD commit | caption: The uncommitted-changes row in version 0.5.1. Since 2026-12-10 it is marked by a snake head (DES-0071). -->

## Related

- [DES-0056: The work-in-progress node is a hollow ring in the lane colour](0056-wip-node-hollow-ring.md)
- [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress row". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
