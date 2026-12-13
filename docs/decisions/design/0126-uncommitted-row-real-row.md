# DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer (decision 9c of the round); the marker and the detail text are working choices |
| Area | History and blame |
| Applies from | Fix round 0.5.1 |

## Context

In 0.5.0 the "Uncommitted changes" row of the file history ([DES-0102](0102-history-uncommitted-row.md)) read as a bare heading with much padding and no detail, as the reviewer of a README screenshot noticed (roadmap, iteration 5 open points).

## Options considered

The record names no alternatives.

## Decision

Open points taken: (c) The "Uncommitted changes" row looks like a real row, with a marker and a detail line.

## Consequences

The row sits in the list like the commit rows below it.

## As built

It has the height and columns of a commit row. The marker, a working choice, is a dashed circle of the avatar's size (28 px) with a 2 px dashed border and the word "WIP" in bold monospace (8.5 px), both in the accent colour; the snake head is not drawn here. The detail line, a working choice, is the fixed text "On disk · not committed". See the [pinned entry and uncommitted row note](../../design/notes/pinned-blame-entry-and-uncommitted-row.md), [`history/list.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/list.rs) and [file history and blame](../../guide/file-history-and-blame.md).

## Not seen on a screen

The marker's look was not seen.

## Related

- [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](0102-history-uncommitted-row.md)
- [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Open points taken", point (c). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
