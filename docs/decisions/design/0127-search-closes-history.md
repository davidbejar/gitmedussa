# DES-0127: Focusing the toolbar's search box while a file history is open closes the history

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer (decision 9d of the round) |
| Area | Search and finder |
| Applies from | Fix round 0.5.1 |

## Context

The commit search highlights rows of the graph ([DES-0079](0079-search-highlights-not-filters.md)). The history screen takes the graph's place. The iteration 5 build left an open question.

## Options considered

The open question as it was put: **Open question for the maintainer** (not decided): typing in the toolbar's search box while the history is open filters the graph underneath, which is hidden, so nothing shows the result. Should focusing the search close the history, so that the graph and its matches are seen? Until it is answered, the search box works as before and Escape in it gives the keyboard back to the history.

## Decision

Open points taken: (d) Focusing the toolbar's search box while a file history is open closes the history.

In the words of the package 8a note: Focusing the toolbar's search box while a file history is open closes the history first, as Escape does. The search then works on the graph that comes back.

## Consequences

The search's result is visible in the graph.

## As built

The box closes the history from the search shortcut and command and from a click in the box. The finder (Cmd+P / Ctrl+P) opens over the history and leaves it open; its "Search commits" command sends the same action as the shortcut, so it closes the history too (not tried by hand). See the [note on the search box over the history](../../design/notes/blame-from-changed-file-and-search-box.md), [`main_window/history_search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/history_search.rs) and [search and the finder](../../guide/search-and-finder.md).

## Not seen on a screen

Tested headless only.

## Related

- [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md)
- [DES-0103: "Show in graph" closes the history and selects the commit in the graph](0103-show-in-graph.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Open points taken", point (d); and the open question of the section "The file history screen as built (iteration 5, package 5)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
