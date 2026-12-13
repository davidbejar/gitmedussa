# ADR-0056: Run each diff on its own thread and drop stale results

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record runs each diff on its own thread, one running and one waiting, and drops stale results, because a running diff cannot be cancelled. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The diff library has no cancel hook, so a diff that has started runs to its end.

## Options considered

- **Own thread, one running and one waiting, stale results dropped** (taken).
- The iteration 2 table's alternative: "Fork the library to add a cancel check (not done without approval)".

## Decision

From the iteration 2 table, row "Cancelling a running diff":

> Not possible, because the library has no hook. A diff runs on its own thread, one running and one waiting, and stale results are dropped.

## Consequences

The sources record no consequences beyond the decision's text.

## As built

See [The diff engine](../../architecture/diff.md) and [Threads and tasks](../../architecture/threads-and-tasks.md).

## Related

- [ADR-0044](0044-compute-line-diffs-in-rust.md), [ADR-0059](0059-cancel-a-git-read-only-after-it-stalls.md).

Moved from the old decisions file: PROPOSAL table, row "Cancelling a running diff". The [source map](source-map.md) lists where every part of that file went.
