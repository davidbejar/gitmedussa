# DES-0036: A one-column graph sits beside an open diff

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-05 |
| Decided by | The maintainer (moved into iteration 3 on 2026-12-06) |
| Area | Graph |
| Applies from | Iteration 3 |

## Context

When a diff opens it takes the centre of the window. In early GitKraken a narrow "tiny graph" column of avatar circles stayed between the left panel and the diff ([research](../../research/early-gitkraken-features-and-design.md)), and the approved diff mockup draws one. Iteration 2 did not build it.

## Options considered

The record names no alternatives.

## Decision

One-column graph beside the diff: Not built. Recommended as a package of its own. Now in iteration 3 (decided 2026-12-06).

## Consequences

While a diff is open the user still sees the history and can select another commit; the diff follows the selection (accepted 2026-12-08, roadmap). The markers of the full graph are repeated there in small form: the snake head of the uncommitted row ([DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)), and a small dashed square for stashes ([DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)).

## As built

Built in iteration 3 ([`graph/view/narrow.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view/narrow.rs)). It has no columns, so the graph's column edges do not apply to it. See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0129: Open: should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)
- [DES-0043: A click in the panel while a diff is shown gives the keyboard to the diff](0043-click-gives-keys-to-diff.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "One-column graph beside the diff". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
