# DES-0067: An author with neither name nor email leaves the cell empty

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Wording |
| Applies from | Iteration 3 |

## Context

Git allows a commit whose author has no name and no email. The author column then has nothing to show.

## Options considered

The record names no alternatives.

## Decision

Empty author: An author with neither name nor email: the cell is left empty, with no placeholder.

## Consequences

No invented text appears in the author column.

## As built

The avatar circle of such a commit shows "?" ([DES-0020](0020-avatars-initials-in-circle.md)); the row's text is made in [`graph/rowtext.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/rowtext.rs). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0020: Avatars are an initial or two in a coloured circle](0020-avatars-initials-in-circle.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Empty author". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
