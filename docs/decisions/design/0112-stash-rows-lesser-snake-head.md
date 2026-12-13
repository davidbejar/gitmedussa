# DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer (the form D2); the build's details are working choices |
| Area | Graph |
| Applies from | Fix round 0.5.1 |

## Context

Since iteration 3 a stash row was marked by a dashed square, as the mockup draws it ([DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)), and since the fix round after iteration 3 by a "STASH" badge ([DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md)). The uncommitted-changes row had become a filled snake head on a banded tail ([DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)). In fix round 0.5.1 the maintainer chose a form for stashes from a mock-up sheet of variants.

## Options considered

The variants on the mock-up sheet were labelled; the record keeps only the chosen form, "D2". The other forms and what spoke for or against them are not recorded.

## Decision

Stash rows: A stash row gets a lesser snake head, "D2": the uncommitted head's own shape at full size (12 pt), in outline only (2 pt), dark inside, with a solid crown, a dashed jaw (about 5 pt on, 2 pt off, three dashes), a forked tongue and two eyes in the lane colour, on the normal solid lane line. The uncommitted row keeps its filled head and thick dashed body.

In the longer words of the iteration 3 table: Maintainer's decision, 2026-12-12, form "D2" of the mock-up sheet: a stash row's dashed square becomes the uncommitted head's own shape at its full size (12 points high), as an outline only, 2 points wide, in the lane colour; the interior is the same dark colour the square had; the crown is solid from cheek to cheek; the jaw is dashed in three dashes that meet the crown with no gap; the tongue is forked and points up; two eyes in the lane colour; the normal solid lane line leaves from the chin.

## Consequences

Stashes and uncommitted work are both snakes of the logo, told apart by filled against outlined, dashed tail against solid line, and the "STASH" badge. The one-column graph beside a diff keeps its small dashed square for stashes, an open point ([DES-0129: Open: should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)).

## As built

The head is built from the same curves and tongue as the uncommitted head, once per display scale, and shared by every stash row. The jaw has three dashes of 3.7 to 3.9 points with 2 points between them, not the sheet's 5 on and 2 off, because the jaw is about 16 points long. The numbers, the pixel snapping, the four working choices and the follow-up that smoothed the outline are in the [stash head note](../../design/notes/stash-head-d2.md). The code is in [`graph/stash_head.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/stash_head.rs) and [`graph/snake.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/snake.rs). See [the commit graph](../../guide/graph.md).

## Not seen on a screen

Painting is not observable on the test platform: the paths were not seen on a screen. To look at: the Mac at 2x and Windows at 100% and 125%: the outline is crisp, three separate dashes are visible, the tongue is not cut by the row above, the lane line leaves the chin without a gap.

## Related

- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)
- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)
- [DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md)
- [DES-0129: Open: should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Stash rows, a lesser snake head (fix round 0.5.1)", and section "Fix round 0.5.1: decisions of 2026-12-12", row "Stash rows". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
