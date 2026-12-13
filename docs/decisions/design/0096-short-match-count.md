# DES-0096: In a narrow window the match count reads "2/2" instead of "2 of 2"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Wording |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

The search box shows a match count such as "2 of 2". In a narrow window it has little room.

## Options considered

The record names no alternatives.

## Decision

Short count: In a narrow window the count reads "2/2" in place of "2 of 2", and "0/2" when no match is selected.

## Consequences

The record gives no further reason.

## As built

The count is drawn by [`shell/search_box.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/search_box.rs). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0095: Two arrow buttons in the search box go to the previous and next match](0095-search-arrows.md)

Source: the former design decisions file, section "Fix round after iteration 4 (0.4.1): About, search arrows, saved root", row "Short count". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
