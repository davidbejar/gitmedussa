# ADR-0137: Zoom scales the panels, not the window

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 7 (version 0.7.0) |

This record decides what the interface zoom of 0.7.0 scales.

## Context

Version 0.7.0 adds zoom of the whole interface in 10 % steps from 70 to 200 %, remembered ([DES-0145](../design/0145-interface-zoom-in-milestone-1.md)). The panel sizes are saved between launches ([DES-0121](../design/0121-sizes-saved-one-set.md)).

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Panels scale with the zoom; the window does not": widths are kept in unscaled points, and the layout is chosen from the room left after scaling.

## Later decision (2027-01-01)

The zoom is to be built as a factor in the product, with no fork of GPUI. It is to be capped at the largest level at which the open panels fit the current window (the main agent's reading of the maintainer's sentence). The range, the controls and the maintainer's words are in [DES-0145](../design/0145-interface-zoom-in-milestone-1.md#later-decision-2027-01-01).

## Consequences

A saved panel width means the same at every zoom level. A higher zoom leaves less room, so another layout can be chosen in the same window.

## As built

Not built. The route was decided on 2027-01-01, after a probe of the pinned GPUI (see the later decision above).

## Related

- [DES-0145](../design/0145-interface-zoom-in-milestone-1.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.

The later decision is from the maintainer's answer of 2027-01-01, given as text, as the orchestrator relayed it.
