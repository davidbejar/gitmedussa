# ADR-0078: Read only a work tree whose `.git` is this repository's

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-07 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Security |
| Applies from | Iteration 3 |

This record reads a work tree only when its own `.git` is this repository's git dir and the opened folder is inside it. Built in iteration 3 (package 2), awaiting the maintainer's review.

## Context

A repository's `core.worktree` can name a folder elsewhere. The proposed threat model ([ADR-0080](0080-threat-model-for-reading-a-repository.md)) says gitMedussa's own reads must not read "files outside the opened work tree (a `core.worktree` elsewhere, ...)". The iteration 2 open points listed "the work-tree check" as owed.

## Options considered

The record names no alternatives. Replacing `GIT_IMPLICIT_WORK_TREE` with `--bare` was considered and was not needed by the iteration 3 reads; it is left as is.

## Decision

From the safe reads section, "Which work tree is read":

> Only one whose own `.git` is this repository's git dir (the folder, or a "gitdir:" file), and only when the opened folder is inside it. A `core.worktree` naming a folder above or beside the opened one is not read.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- A residual case stays: a folder above the opened one is still read when `core.worktree` names it and that folder holds its own `.git` naming this git dir ([ADR-0080](0080-threat-model-for-reading-a-repository.md)).

## As built

[`crates/gitmedussa-core/src/git/work_tree.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/work_tree.rs); see [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md).

## Related

- [ADR-0080](0080-threat-model-for-reading-a-repository.md).

Moved from the old decisions file: PROPOSAL, in use: iteration 3 safe reads, "Which work tree is read". The [source map](source-map.md) lists where every part of that file went.
