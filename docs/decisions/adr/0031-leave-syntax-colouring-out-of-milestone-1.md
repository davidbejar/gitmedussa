# ADR-0031: Leave syntax colouring in diffs out of milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Milestone 1 |

This record keeps syntax colouring of diffs out of milestone 1.

## Context

Memory comes first in this project ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)), and the decision ties syntax colouring to a measurement against the memory budget. Further reasoning is not recorded.

## Options considered

The record names no alternatives.

## Decision

> Not in milestone 1. A later milestone, measured against the memory budget before adoption.

## Consequences

- The diff view shows plain text with line and word-level marks.
- Which later milestone, and whether it fits the memory budget, is still open for the maintainer ([open points](../../project/open-points.md), "Still open, for the maintainer").

## As built

Nothing is built for syntax colouring. See [The diff engine](../../architecture/diff.md).

## Related

- [ADR-0044](0044-compute-line-diffs-in-rust.md).

Moved from the old decisions file: Decided table, row "Syntax colouring in diffs". The [source map](source-map.md) lists where every part of that file went.
