# DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-10 |
| Decided by | Working choices of the interview's record (not asked, not decisions) |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The maintainer decided what search does and where it looks ([DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md), [DES-0080: Commit search looks in the first message line, the author and the hash, not the message body](0080-search-fields.md)). How a match is made was not asked.

## Options considered

The record names no alternatives.

## Decision

Search working choices (not asked, not decisions): Substring match, case-insensitive; the hash matches by prefix; results grow while the history loads.

## Consequences

A search can start before the whole history is loaded.

## As built

The query is cut at 256 characters; there is no Unicode normalisation or full case folding. See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0080: Commit search looks in the first message line, the author and the hash, not the message body](0080-search-fields.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Search working choices (not asked, not decisions)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
