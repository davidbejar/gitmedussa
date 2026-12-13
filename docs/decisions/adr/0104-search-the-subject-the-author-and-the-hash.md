# ADR-0104: Search the first message line, the author and the hash

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 4 (0.4.0) |

This record limits commit search to the first message line, the author and the hash, not the message body.

## Context

Iteration 4 added search and filter of commits. The commit store holds the first line, author and hash for every row, but no message body ([ADR-0061](0061-parse-commit-objects-in-the-details-worker.md)). Searching bodies would mean reading every commit's message from Git. An answer of the maintainer at the interview for iteration 4.

## Options considered

The record names no alternatives.

## Decision

**Search.** In the first message line, the author and the hash; not the message body. Working
choices (main agent's, not asked): substring match, case-insensitive; the hash matches by prefix;
results grow while the history loads.

## Consequences

- Search runs over data already in memory, with no Git run; the benchmark records search time on 100,000 commits without gating it.
- Text that appears only in a message body is not found.

## As built

[`crates/gitmedussa-core/src/store/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/search.rs); see [Loading the history](../../architecture/loading-history.md).

## Related

- [ADR-0061](0061-parse-commit-objects-in-the-details-worker.md).

Moved from the old decisions file: Decisions of 2026-12-10 (interview for iteration 4), Search. The [source map](source-map.md) lists where every part of that file went.
