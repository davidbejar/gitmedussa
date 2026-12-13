# DES-0063: Refresh by hand from View > Refresh, Cmd+R, Ctrl+R or F5, or a toolbar button

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 3 |

## Context

Iteration 3 added automatic refresh: gitMedussa watches the repository and updates when it changes. Some folders cannot be watched ([DES-0064](0064-status-bar-notes.md)).

## Options considered

The record names no alternatives.

## Decision

Manual Refresh: A View > Refresh menu item, Cmd+R on macOS and Ctrl+R and F5 on Windows, and a button in the toolbar.

## Consequences

The toolbar button has no place in the mockup; its placement and glyph were accepted on 2026-12-09 ("Accept, check glyph on Windows", roadmap).

## As built

The keys and the menu item are set up in [`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs); the button is in [`shell/toolbar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/toolbar.rs). The finder also has a "Refresh" command ([DES-0083](0083-finder-commands.md)). See [keyboard shortcuts](../../guide/shortcuts.md).

## Related

- [DES-0064: The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up](0064-status-bar-notes.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Manual Refresh". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
