# ADR-0047: Compare a merge commit with its first parent

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record compares a merge commit with its first parent when its changes are shown.

## Context

A merge commit has two or more parents, so "what changed" has more than one answer. Git's own tools offer several views (combined diff, each parent, first parent).

## Options considered

The record names no alternatives.

## Decision

> A merge commit is compared with its first parent.

## Consequences

- The changed files of a merge are what the merge brought into the branch it was made on.
- The file history uses the same rule (`--diff-merges=first-parent`), so the history and the changed-file list agree ([The file history runs](../../architecture/notes/file-history-runs.md)).

## As built

See [The diff engine](../../architecture/diff.md).

## Related

- [ADR-0108](0108-read-a-files-history-with-git-log-follow.md).

Moved from the old decisions file: Decided table, row "Merge commits". The [source map](source-map.md) lists where every part of that file went.
