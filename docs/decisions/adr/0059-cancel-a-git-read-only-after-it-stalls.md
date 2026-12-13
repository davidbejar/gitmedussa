# ADR-0059: Cancel a `git` read for a newer request only after it has stalled for 100 ms

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record lets a newer request cancel a `git` read only after the read has been stuck for 100 ms. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

Cancelling a read means killing the reader and starting a new one. The reasoning for waiting 100 ms is not recorded beyond the decision's text; the file history screen later gives the effect: "Quick selections therefore do not start a `cat-file` each."

## Options considered

- **Cancel after a 100 ms stall** (taken).
- **Cancel at once**, the alternative in the iteration 2 table.

## Decision

From the iteration 2 table, row "Cancelling a `git` read":

> A newer request cancels a read only after it has been stuck for 100 ms (`STALLED_READ_AFTER`). Large reads and MD5 streams are cancelled at once. Not measured on Windows or on large repositories.

## Consequences

- Quick selections do not start a reader process each. The file history screen and the File view use the same rule (`ObjectCancel::cancel_if_stalled`; [The file history screen](../../architecture/notes/file-history-screen.md)).

## As built

`STALLED_READ_AFTER` in [`crates/gitmedussa-core/src/details/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/mod.rs); the reader is [`crates/gitmedussa-core/src/git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs). See [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0056](0056-run-each-diff-on-its-own-thread.md).

Moved from the old decisions file: PROPOSAL table, row "Cancelling a `git` read". The [source map](source-map.md) lists where every part of that file went.
