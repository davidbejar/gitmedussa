# DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | The design round, before iteration 0 |

## Context

In early GitKraken each commit was one row with three zones: a column of branch and tag labels on the left, the graph lanes with an avatar node in the middle, and the commit message filling the rest, with a right-aligned relative date ("2 years ago"). There were no author, SHA or absolute-date columns and no column header; those came with the redesign of versions 6 and 7 ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Graph row: Early style (branch labels, graph with avatar nodes, message, relative date) by default; author, date and SHA columns can be switched on.

## Consequences

The default row stays as light as the original. Author, date and hash are available as columns for those who want them.

## As built

The graph has two layouts. The compact layout has no header and shows labels, graph, message and one relative-date column. The wide layout, used when the centre is wide enough, has a header and six columns: labels, graph, message, author, date and SHA. The switch between them is chosen by width, a working choice recorded in the architecture decisions ([`graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs)). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0020: Avatars are an initial or two in a coloured circle](0020-avatars-initials-in-circle.md)
- [DES-0066: The hash column never wraps and its default width fits seven characters of the real font](0066-hash-column-fits-seven.md)
- [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)

Source: the former design decisions file, section "Look and feel", row "Graph row". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
