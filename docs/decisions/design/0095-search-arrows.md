# DES-0095: Two arrow buttons in the search box go to the previous and next match

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

Since iteration 4, Enter and Shift+Enter move through the matches of a commit search ([DES-0079](0079-search-highlights-not-filters.md)). The record does not give further reasoning.

## Options considered

The record names no alternatives.

## Decision

Search arrows: Two arrow buttons inside the search box, at its right end: up for the previous match and down for the next. They show only when there are matches. They do what Shift+Enter and Enter do. The down arrow takes the accent colour while the keyboard is in the box, so it is evident that Enter goes to the next match. No tooltips.

## Consequences

The search can be stepped through with the mouse, and the accent shows what Enter does.

## As built

The box is [`shell/search_box.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/search_box.rs). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md)
- [DES-0096: In a narrow window the match count reads "2/2" instead of "2 of 2"](0096-short-match-count.md)

Source: the former design decisions file, section "Fix round after iteration 4 (0.4.1): About, search arrows, saved root", row "Search arrows". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
