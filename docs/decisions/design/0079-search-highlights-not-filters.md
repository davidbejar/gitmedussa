# DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The toolbar has a "Search commits" box. A search can either filter the list to the matches or keep the graph whole and mark them. Filtering breaks the lanes, which connect commits across rows. Early GitKraken's commit search had Enter step through results and Esc clear them ([research](../../research/early-gitkraken-features-and-design.md)). Decided on 2026-12-10 in the question dialog.

## Options considered

The record names no alternatives.

## Decision

Search in the graph: Typing in "Search commits" keeps the graph whole: matching rows are highlighted, the others dimmed, with a match count and next/previous (Enter, Shift+Enter). The list is not filtered.

## Consequences

The user sees matches in their place in the history. Arrows to step through matches came in 0.4.1 ([DES-0095: Two arrow buttons in the search box go to the previous and next match](0095-search-arrows.md)), and a short count for narrow windows ([DES-0096: In a narrow window the match count reads "2/2" instead of "2 of 2"](0096-short-match-count.md)).

## As built

The count reads like "12 of 340". The search runs in the core ([`store/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/search.rs)) and the box is [`shell/search_box.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/search_box.rs). Since 0.5.1, focusing the box while a file history is open closes the history ([DES-0127: Focusing the toolbar's search box while a file history is open closes the history](0127-search-closes-history.md)). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0080: Commit search looks in the first message line, the author and the hash, not the message body](0080-search-fields.md)
- [DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading](0081-search-working-choices.md)
- [DES-0095: Two arrow buttons in the search box go to the previous and next match](0095-search-arrows.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Search in the graph". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
