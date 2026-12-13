# ADR-0048: Do not load very large diffs until the user asks

| | |
|---|---|
| Status | Accepted; the limits are [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record holds back very large diffs until the user asks for them.

## Context

A diff of a generated or vendored file can be hundreds of thousands of lines. Reading and diffing it costs time and memory that the user may not want to spend just by selecting a commit.

## Options considered

The record names no alternatives here; the limits are [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md).

## Decision

> Very large diffs are not loaded until the user asks.

## Consequences

- The diff view shows a "Load anyway" choice for a diff over the limit.

## As built

[`crates/gitmedussa-core/src/diff/limit.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/limit.rs); see [The diff engine](../../architecture/diff.md).

## Related

- The limits: [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md); [ADR-0055](0055-use-myers-above-100000-lines.md).

Moved from the old decisions file: Decided table, row "Large diffs". The [source map](source-map.md) lists where every part of that file went.
