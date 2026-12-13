# DES-0070: The uncommitted-changes row is marked by the logo's snake head (first version)

| Field | Value |
|---|---|
| Status | Superseded by [DES-0071](0071-wip-snake-head-and-tail.md) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round after iteration 3, replaced the same day |

## Context

Since iteration 3 the uncommitted-changes row was marked by a hollow ring and joined to `HEAD` by a dashed line ([DES-0056: The work-in-progress node is a hollow ring in the lane colour](0056-wip-node-hollow-ring.md)). On 2026-12-09 the maintainer said: "The dotted hollow circle that we use to indicate WIP not committed, we could use instead snake heads with the tongue out like in the logo of gitMedussa. It would align with the logo and I think would be a nice design touch." On 2026-12-10 he moved the idea into the fix round after iteration 3 (roadmap, iteration 3 outcome).

## Options considered

The roadmap records the options the maintainer chose: which rows, "The WIP row only"; colour, "The lane's colour"; placement, "Head up, body is the line"; approval, "Merge, I look myself". The other options offered are not recorded.

## Decision

Work-in-progress node, snake head (first version): The uncommitted-changes row, and only that row, is marked by the snake head of the logo instead of the ring: the head faces up with its forked tongue out above it, in the colour of the lane it sits on (the lane of `HEAD`), and the dashed link down to the commit leaves its chin and reads as the snake's body. About the size of a commit node. The tongue takes the logo's accent green (`#35d39a`, the theme's accent). Stash rows keep their dashed squares, so the two kinds stay easy to tell apart. The same marker is drawn in the one-column graph beside a diff. The approved mockup (`mockup/Main.dc.html`, `mockup/Diff.dc.html`) still shows the old circle and is not changed. Judged by the maintainer in the running app, no screenshot. Replaced the same day, see the next row: on screen it did not look like the logo (it was small, its green tongue read as a sprout, and the head on a hairline read as a balloon).

## Consequences

The first version did not survive the maintainer's look on screen and led to the rework of the same day.

## As built

Replaced by [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md).

## Related

- [DES-0056: The work-in-progress node is a hollow ring in the lane colour](0056-wip-node-hollow-ring.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)
- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head (first version)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
