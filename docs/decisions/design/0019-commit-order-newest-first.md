# DES-0019: Commits are listed by date, newest first

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 1 |

## Context

The graph lists every commit of every branch in one column of rows, so it needs one order. Decided in the interview before iteration 1. The record's only reason is "like GitKraken".

## Options considered

The record names no alternatives.

## Decision

Commit order: By date, newest first, like GitKraken.

## Consequences

The newest commits are at the top, under the uncommitted-changes row when there is one ([DES-0055](0055-wip-row-only-with-changes.md)).

## As built

The history is read with Git's date order (`--date-order`) over local branches, remote-tracking branches, tags and `HEAD`, and stashes appear as their own rows ([`graph.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/graph.rs)). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)

Source: the former design decisions file, section "Iteration 1: opening a repository", row "Commit order". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
