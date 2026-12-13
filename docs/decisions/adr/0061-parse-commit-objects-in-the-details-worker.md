# ADR-0061: Lay out commit details in three parts and parse commit objects in the details worker

| | |
|---|---|
| Status | Open: proposal in use, awaiting the maintainer |
| Date | 2026-12-05 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record lays out the commit details as a fixed header, a scrolling message and a virtualised file list, and parses commit objects in the details worker. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The commit store keeps compact rows for the graph and no message body. The details panel needs the full message, which may be long, and the file list, which may hold thousands of entries.

## Options considered

The iteration 2 table records no alternative.

## Decision

From the iteration 2 table, row "Commit details":

> A fixed header, a scrolling message block and a separately scrolling, virtualised file list. The commit-object parser lives in the details worker, because the store has no message body.

## Consequences

- The store stays small; the message is read on selection.

## As built

[`crates/gitmedussa-core/src/details`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/details) and [`crates/gitmedussa-core/src/commit_object.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/commit_object.rs); see [Loading the history](../../architecture/loading-history.md).

## Related

- [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md).

Moved from the old decisions file: PROPOSAL table, row "Commit details". The [source map](source-map.md) lists where every part of that file went.
