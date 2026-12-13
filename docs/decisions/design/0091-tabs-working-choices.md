# DES-0091: How tabs are added, closed, sized, scrolled and matched to repositories

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-11 |
| Decided by | Working choices of iteration 4's build (not asked, not decisions) |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The maintainer decided that background tabs stay loaded and that an open folder switches to its tab ([DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)), and set the tab keys ([DES-0085: Cmd/Ctrl+P opens the finder, Cmd/Ctrl+Shift+P its commands, Cmd/Ctrl+F the search, Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs](0085-keys-finder-search-tabs.md)). The build had to settle many details of how tabs behave.

## Options considered

The record names no alternatives.

## Decision

The working choices, sentence by sentence as recorded:

- A new tab goes after the last.
- Closing a tab shows its right neighbour, else its left.
- Ctrl+Tab and Ctrl+Shift+Tab go round; Cmd/Ctrl+1..9 select that tab and Cmd/Ctrl+9 is the ninth, not the last.
- Cmd/Ctrl+W closes the tab shown.
- A middle click closes a tab.
- Many tabs shrink to 100 px, then the strip scrolls sideways (no scroll bar), and the tab shown is scrolled into view.
- Two tabs with the same folder name are not told apart yet.
- The tab "x" and Cmd/Ctrl+W on the welcome screen do nothing.
- Tabs are at most 240 px wide (the single tab was at most 280 px).
- A folder inside an open repository with a `.git` entry (folder or file) on the way up is another repository and gets its own tab; a bare repository kept inside a work tree has no such entry and goes to the outer tab.
- A folder with `..` in its path opens a tab of its own.
- Two tabs found to be one repository once loaded become one: the newer closes, the older is shown.
- A tab of an unwatched repository is compared once when shown again, as a window return does (not within 90 s of its last refresh).
- A repository that moved while its tab was in the background opens again when the tab is selected.
- "Open another folder" on an error page leaves the failed tab open.
- Git's silence note is cleared on every switch.
- The right panel follows the selection of the tab shown, so opening or closing it by hand is forgotten on a switch.

## Consequences

The tab strip never wraps onto a second line. The right panel's state is not carried from tab to tab.

## As built

In use in 0.5.1. Once a tab has loaded, it is saved with the repository's root folder ([DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](0097-saved-root-folder.md)). The code is in [`shell/tab_bar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/tab_bar.rs) and [`main_window/tabs.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/tabs.rs). See [tabs](../../guide/tabs.md).

## Related

- [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)
- [DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](0097-saved-root-folder.md)
- [DES-0085: Cmd/Ctrl+P opens the finder, Cmd/Ctrl+Shift+P its commands, Cmd/Ctrl+F the search, Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs](0085-keys-finder-search-tabs.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Tabs working choices (not asked, not decisions)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
