# DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer (shape, tongue colour, tail and priority); the build's details are working choices |
| Area | Graph |
| Applies from | Fix round after iteration 3 (version 0.3.1) |

## Context

The first snake head ([DES-0070](0070-wip-snake-head-first.md)) did not look like the logo on screen. The maintainer judged it: "I think it doesn't look too much alike" to the logo. Two sheets of variants followed, mock-up sheets made for the decision and not kept in the repository.

## Options considered

The variants on the sheets were labelled by letters. The maintainer's words after sheet 1: "The best tongue is H, the best head is A, but I think the bottom of the head, the part that connects to the body looks weird on that oval finish, instead should have some other shape, maybe much less oval, or maybe convex or not sure, give me more designs preserving the tongue of H and the head size of A." and "Or maybe the head of A, but with a body like in B, but it is not a neck, it is the whole tail, and it goes until the node/circle of the last commit." The other options of each question are not recorded beyond the chosen ones.

## Decision

The decisions, verbatim. Tongue colour: "The lane's colour, as in the logo (Recommended)". After sheet 2: head shape "As in J", tail "Banded, tapering (Recommended)" (thick at the head, about 7 points, thin at the commit, about 2 points, in solid segments with small gaps; keeps the "not committed yet" meaning and stays light), priority "Balanced (Recommended)".

Built: the head of panel J, a shield with rounded shoulders and a nearly flat bottom as wide as the tail, 12 points wide and 12 high (the outline is the logo's head as quadratic curves, scaled); a forked tongue of 3.3 points above it (stem 1.9, fork 1.4, spread 1.1 each side, stroke 1.0, round caps) in the lane colour; two round eyes of 1.2 points radius in the background colour; the tail in the lane colour from the flat bottom down the lane to the circle of the commit the changes hang from, 7.2 points wide at the head narrowing to 2.2, in solid bands of 8 points with gaps of 3. The same in the one-column graph. Only the uncommitted-changes row gets it; stash rows keep their dashed circles; every other link is untouched.

## Consequences

The marker and the link to the commit form one drawing in the lane colour. The tail's path and the graph's width were settled the same day ([DES-0072](0072-snake-tail-follows-head-lane.md), [DES-0073](0073-graph-grows-to-360-for-snake.md)). In fix round 0.5.1 stash rows got a lesser form of the same head ([DES-0112](0112-stash-rows-lesser-snake-head.md)). The approved mockup still shows the old circle and is not changed.

## As built

The shape is drawn in [`graph/snake.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/snake.rs) and the tail in [`graph/tail.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/tail.rs). The seven working choices of the build (the taper length, band shape, bent tails, where the first band starts, the one-column graph, the column while `HEAD` is not loaded, and the fallback lane) are in the [snake head and tail note](../../design/notes/snake-head-and-tail.md). See [the commit graph](../../guide/graph.md).

<!-- picture: uncommitted | the graph's top rows of 0.5.1 with the uncommitted-changes row: the snake head and its banded, tapering tail down to HEAD | alt: The uncommitted-changes row marked by the logo's snake head, with a banded tail down to the HEAD commit | caption: The snake head and tail of the uncommitted-changes row in version 0.5.1. -->

## Not seen on a screen

How it looks on macOS and on Windows is judged by the maintainer in the running app. The roadmap lists how it looks by eye on both platforms, and at the scalings of each, as open.

## Related

- [DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD](0055-wip-row-only-with-changes.md)
- [DES-0070: The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day)](0070-wip-snake-head-first.md)
- [DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane](0072-snake-tail-follows-head-lane.md)
- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md)
- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)
- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress node, snake head and tail (rework)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
