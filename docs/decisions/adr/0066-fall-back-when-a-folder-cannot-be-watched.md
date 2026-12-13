# ADR-0066: Fall back to manual and on-activation refresh when a folder cannot be watched

| | |
|---|---|
| Status | Accepted; amended by [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md) (item 6) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record keeps gitMedussa usable when a folder cannot be watched: the manual Refresh works, the window refreshes once each time it becomes active, and a note says so.

## Context

Watching can fail: network volumes are refused ([ADR-0085](0085-accept-the-watchers-known-limits.md)), and a watch can be lost. The application must still show current data, without the user having to know why.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table, row "A folder that cannot be watched":

> The manual Refresh still works, and the window still refreshes once each time it becomes active. The user sees a note in the status bar (see the design decisions).

## Consequences

- Item 6 of 2026-12-08 limited the catch-up for unwatched repositories: none when a refresh ran in the last 90 s ([ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md)).
- The note's wording during a catch-up after a lost watch was settled in item 19 of 2026-12-09 ([ADR-0096](0096-answer-iteration-3s-open-questions.md)).

## As built

See [The file watcher](../../architecture/watcher.md).

## Related

- Amended by [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md) (item 6); [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Iteration 3 table, row "A folder that cannot be watched". The [source map](source-map.md) lists where every part of that file went.
