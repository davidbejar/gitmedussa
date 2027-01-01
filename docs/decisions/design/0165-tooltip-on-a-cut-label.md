# DES-0165: A cut label has a tooltip with the whole name

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 7 (version 0.7.0) |

This record adds a way to read a name that is cut.

## Context

A long name in the Branch/tag column is cut in the middle ([DES-0159](0159-cut-long-labels-in-the-middle.md)). In 0.6.2 a single cut label has no tooltip, so nothing shows the whole name on hover.

## Options considered

To keep the behaviour as built, or to change it. The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Tooltip with the whole name on a cut label".

## Consequences

A cut name can be read in full without another screen.

## As built

Not built.

## Related

- Amends [DES-0159](0159-cut-long-labels-in-the-middle.md)
- [DES-0152](0152-labels-hover-over-a-plus-chip.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
