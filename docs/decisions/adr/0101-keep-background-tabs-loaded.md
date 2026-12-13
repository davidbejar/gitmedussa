# ADR-0101: Keep background tabs loaded, and open one tab per repository

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 4 (0.4.0) |

This record keeps a background tab loaded so that switching is instant, refreshes it only when it is selected again, and opens one tab per repository.

## Context

Iteration 4 added repository tabs. A background tab could be unloaded to save memory, or kept so that switching back costs nothing; a watched background repository could refresh at once or wait. Answers of the maintainer at the interview for iteration 4.

## Options considered

The record names no alternatives.

## Decision

**Tabs.**

- A background tab stays loaded, so switching is instant. File watching goes on, but the refresh
  runs only when the tab is selected again. The idle gate stays measured with one repository.
- Opening a folder that is already open in a tab switches to that tab: no second tab, no reload.
  A subfolder of an open repository counts as the same repository.

## Consequences

- Memory grows with each open tab; the benchmark records memory with three tabs open without gating it.
- Opening a folder that is already open no longer reloads it, which replaced the iteration 2 behaviour ([ADR-0062](0062-use-the-native-menu-bar-on-macos-only.md)).

## As built

[`crates/gitmedussa/src/main_window/tabs.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/tabs.rs); see [Settings and saved state](../../architecture/settings-and-state.md).

## Related

- [ADR-0064](0064-refresh-automatically-only-while-the-window-can-be-seen.md), [ADR-0102](0102-save-the-session-in-one-small-text-file.md).

Moved from the old decisions file: Decisions of 2026-12-10 (interview for iteration 4), Tabs. The [source map](source-map.md) lists where every part of that file went.
