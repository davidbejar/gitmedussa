# DES-0129: Should the one-column graph beside a diff get the D2 stash head too?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

Stash rows of the full graph carry the D2 head since fix round 0.5.1 ([DES-0112](0112-stash-rows-lesser-snake-head.md)). Its working choice (3): "the one-column graph beside a diff keeps its small dashed square for stashes (its marker is a smaller, separate drawing)".

## The question

As the roadmap words it (item 2): *Should the one-column graph shown while a diff is open (`graph/view/narrow.rs`) get the D2 stash head too?* It keeps the old dashed stash marker.

## Options considered: what each answer would change

From the roadmap: "Yes: its marker is a smaller, separate drawing and would need its own D2 form. No: the two graphs differ for stashes."

## Decision

Yes: the one-column graph gets a stash marker of the same family as the full graph's. The form was first put as a small D2 head and was then replaced, in the same interview, by the tiny snake of [DES-0155](0155-stash-marker-tiny-snake.md). A mockup came first.

## As built

Built in iteration 6 (version 0.6.0), with [DES-0155](0155-stash-marker-tiny-snake.md) (`crates/gitmedussa/src/graph/view/narrow.rs`, `stash_marker`, and `graph/stash_snake.rs`). The dashed square is gone: a stash row of the one-column graph carries the tiny snake, always leaning right out of the strip's line, in the lane colour, inside the 44-point strip. Tests: `tests/graph_narrow.rs` and the shape tests of `stash_snake.rs`. The painting is code the test platform cannot observe.

## Related

- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)
- [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Stash rows, a lesser snake head (fix round 0.5.1)", working choice (3); and item 2 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
