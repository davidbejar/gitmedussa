# DES-0159: A long name in the Branch/tag column is cut in the middle

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Fix round 0.6.1 |

This record decides how a branch or tag name that does not fit is shortened. It is decided and not yet built.

## Context

A long name in the Branch/tag column is cut at the end today, for example "origin/it…", so the part that tells branches apart is lost. On 2026-12-16 the maintainer noted: "keeping the ending is probably better".

## Options considered

The question dialog of 2026-12-21 offered two ways to shorten a long name:

- Cut in the middle, so that the start and the ending both stay readable.
- Cut at the start, keeping the ending: "…selection-hide-solo".

The maintainer chose the first.

## Decision

A long name is cut in the middle, so that the start and the ending both stay readable, for example "origin/…hide-solo".

## Consequences

The start of a name, such as "origin/", and its ending stay readable.

## As built

Not built. Fix round 0.6.1 has not started.

## Related

- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](0152-labels-hover-over-a-plus-chip.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's note of 2026-12-16 and his answer of 2026-12-21 in the question dialog, as the orchestrator relayed them.
