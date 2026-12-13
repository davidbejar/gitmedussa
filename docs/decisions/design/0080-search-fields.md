# DES-0080: Commit search looks in the first message line, the author and the hash, not the message body

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

A commit has a subject line, a message body, an author and a hash. Searching more fields finds more, but costs memory and time over 100,000 commits.

## Options considered

The record names no alternatives.

## Decision

What search looks in: The first message line, the author and the hash. Not the message body.

## Consequences

The body of a message is not searched.

## As built

"The author" is matched on the author's name or email; a query of 4 to 40 hexadecimal digits also matches a commit id prefix ([`store/needle.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/needle.rs)). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md)
- [DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading](0081-search-working-choices.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "What search looks in". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
