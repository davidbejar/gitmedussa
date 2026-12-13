# DES-0085: Cmd on the Mac and Ctrl on Windows, with P, Shift+P, F and 1 to 9, open the finder, its commands and the search, and switch tabs

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Iteration 4 added the finder, the command palette, commit search and tabs, each needing a key. Early GitKraken used Cmd/Ctrl+P for the Fuzzy Finder, Cmd/Ctrl+Shift+P for the Command Palette and Cmd/Ctrl+F to focus commit search ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Keys: Cmd on the Mac, Ctrl on Windows. Cmd/Ctrl+P opens the finder with everything in one box. Cmd/Ctrl+Shift+P opens the same box showing commands only. Cmd/Ctrl+F puts the caret in "Search commits". Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs.

## Consequences

Tabs 1 to 9 each have a key.

## As built

The keys are bound in [`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs) and [`finder/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/view.rs). Ctrl+Tab and Ctrl+Shift+Tab are the same on both systems ([DES-0091](0091-tabs-working-choices.md)). The full list of keys in 0.5.1 is in [keyboard shortcuts](../../guide/shortcuts.md).

## Related

- [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md)
- [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](0091-tabs-working-choices.md)
- [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Keys". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
