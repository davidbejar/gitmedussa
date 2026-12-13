# ADR-0064: Refresh automatically only while the window can be seen

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record runs automatic refreshes only while the window can be seen, with one catch-up refresh when it comes back.

## Context

A refresh runs Git and costs processor time. A window the user cannot see gains nothing from it. The two systems report visibility differently: macOS reports a fully covered window; Windows reports minimised and hidden windows, not covered ones.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table:

> **When a refresh runs on macOS.** While any part of the window is visible (macOS reports a fully covered window). One refresh happens when the window comes back.

> **When a refresh runs on Windows.** Only while gitMedussa is the active window (Windows reports minimised and hidden windows, not covered ones). One refresh happens when the window comes back.

Item 3 of the decisions of 2026-12-08 accepted the result: "A minimised window never refreshes; a manual Refresh runs even when the window is hidden." ([ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md)).

## Consequences

- Idle processor use stays low while gitMedussa is in the background.
- On Windows a visible but inactive window does not refresh until it is activated.

## As built

[`crates/gitmedussa-core/src/refresh/window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/window.rs); see [The file watcher](../../architecture/watcher.md).

## Related

- [ADR-0063](0063-watch-the-git-folder-and-the-working-files.md), [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md), [ADR-0101](0101-keep-background-tabs-loaded.md) (background tabs).

Moved from the old decisions file: Iteration 3 table, rows "When a refresh runs on macOS" and "on Windows". The [source map](source-map.md) lists where every part of that file went.
