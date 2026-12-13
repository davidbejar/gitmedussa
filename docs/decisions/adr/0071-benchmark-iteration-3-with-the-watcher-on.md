# ADR-0071: Keep the three gates with the watcher on, record refresh figures, and add a refs data set

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record keeps the three gates for iteration 3, now measured with the watcher running, records the refresh figures without gating them, and adds a data set with many refs.

## Context

Iteration 3 added a file watcher, the left panel and automatic refresh. Each adds idle cost, and the existing data set has few refs, so the gates alone would miss the cost of hundreds of branches and tags ([ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md)).

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table:

> **Speed gates.** The three existing gates (first rows, idle memory, growth) stay and run on the unchanged `synthetic-100k` data, now with the watcher running and the left panel filled.

> **Speed, recorded and not gated.** The time from a change on disk to the view showing it, idle processor use with the watcher on, and the time for the ahead and behind counts.

> **Second data set.** A data set with 500 branches, 500 tags and a few stashes is added. The same measurements on it are recorded without gating.

## Consequences

- The refresh figures (signal-to-view times) were left as they are on 2026-12-08 (item 9, [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md)).
- The refs data set showed the ahead and behind fallback at 400 tracking branches (item 13 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)).

## As built

See [the benchmark document](../../benchmarks/README.md), "The refs dataset" and "The speed measurements of the automatic refresh"; [The test repository](../../performance/dataset.md).

## Related

- [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md), [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md).

Moved from the old decisions file: Iteration 3 table, rows "Speed gates", "Speed, recorded and not gated", "Second data set". The [source map](source-map.md) lists where every part of that file went.
