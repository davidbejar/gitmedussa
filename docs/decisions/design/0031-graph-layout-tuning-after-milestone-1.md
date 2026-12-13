# DES-0031: Shorter cut-offs of messages and narrower lanes wait until after milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | After milestone 1 |

## Context

After trying iteration 1 the maintainer noticed two things in the graph. Commit messages were cut short beside empty space, because the graph column is sized for the widest point of the whole history and the labels column keeps its width when mostly empty. And lanes were wider than needed, because a side branch takes a new lane when another lane ends on the same row (roadmap, open points).

## Options considered

The record names no alternatives.

## Decision

Graph layout tuning: Messages cut short and lanes wider than needed come after milestone 1, not in iteration 2.

## Consequences

Both effects remain in milestone 1. The user can widen the message by dragging the column edges ([DES-0119](0119-draggable-dividers.md)).

## As built

Not built. Lane compaction and a wider message column are open points after milestone 1. The lane layout is [`layout/lanes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/layout/lanes.rs). See [limits](../../guide/limits.md).

## Related

- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Graph layout tuning". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
