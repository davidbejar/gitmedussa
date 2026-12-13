# DES-0053: Each stash is its own row in the graph, attached to the commit it was made on

| Field | Value |
|---|---|
| Status | Amended by [DES-0075](0075-stash-badge.md) and [DES-0112](0112-stash-rows-lesser-snake-head.md) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 3 |

## Context

A stash saves uncommitted work aside. Git stores it as a small group of commits: the stash itself and internal helper commits for the index and the untracked files. Early GitKraken drew stashes as their own nodes in the graph ([research](../../research/early-gitkraken-features-and-design.md)), and the approved mockup draws a stash as a dashed square.

## Options considered

The record names no alternatives.

## Decision

Stash rows: Each stash is its own row in the graph, attached to the commit it was made on, as the mockup draws it (a dashed square). The stash's internal helper commits are never drawn.

## Consequences

A stash is seen where it belongs in the history. How older stashes could be listed safely was a point to verify (see [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md)).

## As built

Two changes followed. A "STASH" badge was added in front of the message ([DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md)), and in fix round 0.5.1 the dashed square in the full graph became a lesser snake head ([DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)); the one-column graph beside a diff keeps a small dashed square. A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with its helper commits visible, a known limit. See [the commit graph](../../guide/graph.md) and [limits](../../guide/limits.md).

## Related

- [DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds](0054-stash-details.md)
- [DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md)
- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Stash rows". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
