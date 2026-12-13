# DES-0066: The hash column never wraps and its default width fits seven characters of the real font

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 3 |

## Context

In the wide layout the graph has a SHA column with the short hash. After trying the iteration 2 fix round, the maintainer found that at the default width the seventh character of the hash wrapped onto a second line.

## Options considered

The record names no alternatives.

## Decision

Hash column: The cell never wraps, and its default width is set from the real font so that seven characters fit, with a test. (Found by the maintainer on 2026-12-06: at the default width the seventh character wrapped onto a second line.)

## Consequences

The default width depends on the font in use.

## As built

Built in iteration 3 (package 6), in [`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs). The SHA column's default is 68 points, and a double-click on its edge puts it back ([graph column edges note](../../design/notes/graph-column-edges.md)).

## Related

- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0068: The column dividers' resize cursor has no test, under the standing exception](0068-column-divider-cursor-untested.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Hash column". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
