# ADR-0058: Open two more `git cat-file` processes while a diff is open

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record opens two more `git cat-file` processes while a diff is open and closes them when it closes. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

A diff reads two sides per file, beside the repository's shared reader ([ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md)). Extra readers cost memory while they live (see the figures below).

## Options considered

- **Close them when the diff closes** (taken).
- **Keep them until the next commit is selected**, the alternative in the iteration 2 table.

## Decision

From the iteration 2 table, row "Reader processes during a diff":

> Two more `git cat-file` processes (about 11.5 MiB) while a diff is open, closed when it closes. The first file after that pays about 65 ms.

## Consequences

- The two processes (about 11.5 MiB) close when the diff closes; the first file of the next diff pays about 65 ms.

## As built

See [The Git process](../../architecture/git-process.md) and [The diff engine](../../architecture/diff.md).

## Related

- [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md).

Moved from the old decisions file: PROPOSAL table, row "Reader processes during a diff". The [source map](source-map.md) lists where every part of that file went.
