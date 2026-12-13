# DES-0103: "Show in graph" closes the history and selects the commit in the graph

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The history screen takes the place of the graph.

## Options considered

The record names no alternatives.

## Decision

"Show in graph": Clicks select within the history screen, as in the mockup. A "Show in graph" control on the selected commit's strip closes the history and scrolls the graph to that commit, selected. Closing with Esc or the X returns to the graph where it was.

## Consequences

Closing the history never loses the user's place in the graph.

## As built

The strip is [`history/strip.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/strip.rs). On the uncommitted row's strip, "Show in graph" selects the graph's uncommitted-changes row ([history uncommitted row note](../../design/notes/history-uncommitted-row.md)). See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "\"Show in graph\"". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
