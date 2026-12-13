# ADR-0050: Switch the graph to a compact layout below 734 px

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-04 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 1 |

This record switches the commit graph between a compact layout and a six-column layout at 734 px. It was built in iteration 1 and is awaiting the maintainer's confirmation.

## Context

The approved mockup has a compact graph (no header, one relative-date column) beside panels, and the centre's width changes with the window and the panels. Iteration 1 needed a rule for when each layout applies.

## Options considered

The record names no alternatives.

## Decision

From "PROPOSAL, in use: graph layout and benchmark window rules":

Built in iteration 1 (packages 8 and 9), in use, awaiting the maintainer's confirmation.

- **Graph layout.** The graph view switches to the mockup's compact layout (no header, and one
  relative-date column on the right) when the centre is narrower than 734 px, and shows six columns
  with a header (branch and tag labels, graph, message, author, date, SHA) when it is wider
  (`columns::budget` in `crates/gitmedussa/src/graph/columns.rs`; see `crates/README.md`).

## Consequences

The sources record no consequences beyond the decision's text.

## As built

`columns::budget` in [`crates/gitmedussa/src/graph/columns.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/columns.rs); see [Graph layout](../../architecture/graph-layout.md).

## Related

- [ADR-0051](0051-pin-the-benchmark-window-and-flag-unofficial-runs.md) (recorded in the same section).

Moved from the old decisions file: PROPOSAL, in use: graph layout and benchmark window rules. The [source map](source-map.md) lists where every part of that file went.
