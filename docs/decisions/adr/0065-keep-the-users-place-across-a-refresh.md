# ADR-0065: Keep the user's place across a refresh

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record keeps the user's place when a refresh changes the history: the selected commit stays selected and in place.

## Context

An automatic refresh can arrive while the user is reading a commit or a diff. If the view jumped or lost the selection, automatic refresh would get in the way.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table, row "Keeping the user's place":

> A refresh keeps the selected commit selected and in place on screen. If it no longer exists, the selection moves to `HEAD` and the details panel says the commit is gone. An open diff stays open if its file still exists.

## Consequences

- During a rebuild, visible rows freeze until the anchor row arrives again (accepted as item 4 of 2026-12-08, [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md)).

## As built

See [Loading the history](../../architecture/loading-history.md) and [The file watcher](../../architecture/watcher.md).

## Related

- [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md).

Moved from the old decisions file: Iteration 3 table, row "Keeping the user's place". The [source map](source-map.md) lists where every part of that file went.
