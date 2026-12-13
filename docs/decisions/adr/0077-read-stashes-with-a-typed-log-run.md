# ADR-0077: Read stashes with a typed `git log -g` run; never run `stash` or `reflog`

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-07 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record lists every stash with a typed `git log -g` run and never runs `git stash` or `git reflog`. Built in iteration 3 (package 2), awaiting the maintainer's review.

## Context

The left panel and the graph show stashes. The usual commands (`git stash list`, `git reflog`) were refused by the safe command builder of iteration 2. How to list older stashes safely was marked TO VERIFY at the iteration 3 interview ([ADR-0070](0070-never-run-programs-a-repository-names.md)).

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table, row "To verify, settled: stashes" (2026-12-07):

> Settled by package 2: every stash is listed with `git log -g --ignore-missing ... refs/stash` through the safe log builder; `stash` and `reflog` stay refused. Details below.

The details ("Stashes" in the safe reads section) are in [How stashes are found](../../architecture/notes/stashes.md).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- The graph loader walks only `--branches --remotes --tags`, so the base of a stash on no branch is added as an extra start of the walk.
- How the history load finds its stashes in the files and the reftable formats was decided on 2026-12-09 ([ADR-0092](0092-find-stashes-in-reftable-repositories.md)).

## As built

See [How stashes are found](../../architecture/notes/stashes.md) and [`crates/gitmedussa-core/src/load/stashes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/stashes.rs); [Loading the history](../../architecture/loading-history.md).

## Related

- [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0083](0083-accept-iteration-3s-stash-behaviour.md), [ADR-0092](0092-find-stashes-in-reftable-repositories.md).

Moved from the old decisions file: PROPOSAL, in use: iteration 3 safe reads; Iteration 3 table, row "To verify, settled: stashes". The [source map](source-map.md) lists where every part of that file went.
