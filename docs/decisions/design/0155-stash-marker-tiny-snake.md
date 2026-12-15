# DES-0155: A stash is marked by a tiny snake leaning out of its lane, in both graphs

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record replaces the stash markers of both graphs with a tiny snake that leans out of the lane. It amends [DES-0112](0112-stash-rows-lesser-snake-head.md).

## Context

The full graph marks a stash row with the D2 head ([DES-0112](0112-stash-rows-lesser-snake-head.md)); the one-column graph keeps a dashed square ([DES-0129](0129-open-narrow-graph-d2.md)). The mockups drew several forms: a small D2 (sheet 2), the full D2 turned (2b, variants A to F), the tiny snake in the one-column graph (2c, variants A to H) and six treatments of the full graph (2d, panels 1 to 6) ([the iteration 6 mockups](../../design/mockup-iteration-6/README.md)).

## Options considered

The maintainer asked whether a tiny body could branch out of the lane. The variants of 2c were a quarter arc of 8, 10 or 6 pt, an S-curve, a dashed body, a 45° head and two level stubs; panels 1 to 6 of 2d were today's head upright, turned right, turned left, mixed, and the tiny snake all turned right and mixed. At 100 % the turned heads and arcs are soft; the maintainer accepted the softness and it is to be judged in the build. This replaces the earlier ideas of a small D2 and of a head turned in both directions.

## Decision

A stash is marked by a tiny snake leaning out of the lane. In the one-column graph: sheet 2c variant D, a quarter arc with a 6 pt body and the head at 30°. The maintainer typed "D"; that it means 2c D is the orchestrator's reading. In the full graph: sheet 2d panel 6, the tiny snake, mixed left and right. The turn rule of the mix is the orchestrator's reading, not the maintainer's words: a head looks away from the nearest lane in use; on a tie, even-numbered stashes look left and odd ones right.

## Consequences

Both graphs show the same creature for a stash. The full graph's stash box must become one-sided and reach about 18 pt from the axis; the mockup README lists what does not fit today's layout. The look at 100 % is judged in the build.

## As built

Not built yet. The painting is code the test platform cannot observe (the standing exception of 2026-12-04).

## Related

- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md), amended by this record
- [DES-0129: Should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md)
- [the iteration 6 mockups](../../design/mockup-iteration-6/README.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
