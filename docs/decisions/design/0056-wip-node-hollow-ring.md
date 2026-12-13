# DES-0056: The work-in-progress node is a hollow ring in the lane colour

| Field | Value |
|---|---|
| Status | Superseded by [DES-0070](0070-wip-snake-head-first.md) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 3, until 2026-12-10 |

## Context

The node of the work-in-progress row in iteration 1 was dashed and could pass for a loading spinner (see [DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD](0055-wip-row-only-with-changes.md)). The research notes that the artwork of a dotted hollow circle for work in progress comes from later-era documents ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Work-in-progress node: A hollow ring: a solid outlined circle with an empty centre, in the lane colour. Replaced on 2026-12-10, see the next row.

## Consequences

The ring was built in iteration 3.

## As built

Replaced on 2026-12-10 by a snake head ([DES-0070: The uncommitted-changes row is marked by the logo's snake head (first version)](0070-wip-snake-head-first.md)), itself reworked the same day ([DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)). The approved mockups still show the old circle.

## Related

- [DES-0070: The uncommitted-changes row is marked by the logo's snake head (first version)](0070-wip-snake-head-first.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
