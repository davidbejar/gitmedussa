# DES-0160: While branches are hidden, the status bar counts shown commits of the total

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Fix round 0.6.1 |

This record decides what the status bar's commit count says while branches are hidden. It is decided and not yet built.

## Context

In 0.6.0 the status bar's commit count includes the hidden commits ([Iteration 6, open questions](../../project/iterations/iteration-6.md)). The question was open in the outcome report of iteration 6, and the maintainer moved it into 0.6.1.

## Options considered

The question dialog offered ways to show the count; the record holds only the one chosen, "Shown of total".

## Decision

While branches are hidden, the count reads "shown of total", for example "1,240 of 100,000 commits". With nothing hidden it stays as it is today.

## Consequences

The count says how much of the history is on screen. The graph's own figures do not change.

## As built

Not built. Fix round 0.6.1 has not started.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's answer of 2026-12-21 in the question dialog, as the orchestrator relayed it.
