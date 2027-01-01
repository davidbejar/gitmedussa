# ADR-0136: Record the figures of the 0.7.0 features without a new gate

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 7 (version 0.7.0) |

This record says how the performance of the new features of 0.7.0 is reported.

## Context

The three gates are measured on every iteration ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md), [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md)). A round that could change performance runs a baseline of the previous version the same day and compares medians ([round 0.6.2](../../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer), question 10).

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Recorded figures, no new gate": the time to open the tree's root and a large folder, scroll frames at 150 % zoom, and idle memory with the tree open; with a baseline of 0.6.2 on the same day, compared by medians.

## Consequences

The three existing gates stay. The new figures are recorded and do not block.

## As built

Not built. No figure of 0.7.0 has been measured.

## Related

- [ADR-0112](0112-record-file-history-and-blame-figures-without-gating.md)
- [ADR-0131](0131-benchmark-with-several-scroll-launches-and-the-median.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
