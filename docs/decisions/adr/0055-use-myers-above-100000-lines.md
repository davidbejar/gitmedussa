# ADR-0055: Use Myers instead of histogram above 100,000 lines

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record switches the line diff from the histogram algorithm to Myers above 100,000 lines. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The source records one measurement: 1,000,000 lines a side with evenly spaced changes took 22.5 s with histogram and 91 ms with Myers. The reasoning is not recorded beyond that.

## Options considered

- **Myers above 100,000 lines** (taken).
- **Histogram everywhere**, the alternative in the iteration 2 table.

## Decision

From the iteration 2 table, row "Algorithm above 100,000 lines":

> Myers instead of histogram (`HISTOGRAM_MAX_LINES`). 1,000,000 lines a side with evenly spaced changes went from 22.5 s to 91 ms.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Myers has its own slow case on one input (repeated lines), which the "Load anyway" ceiling bounds ([ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md)).

## As built

`HISTOGRAM_MAX_LINES` in [`crates/gitmedussa-core/src/diff/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/file.rs); see [The diff engine](../../architecture/diff.md).

## Related

- [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md).

Moved from the old decisions file: PROPOSAL table, row "Algorithm above 100,000 lines". The [source map](source-map.md) lists where every part of that file went.
