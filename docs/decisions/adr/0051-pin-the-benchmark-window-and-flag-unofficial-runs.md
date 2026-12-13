# ADR-0051: Pin the benchmark window and flag runs that are not official

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-04 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Performance |
| Applies from | Iteration 1 |

This record fixes the window of a benchmark run and says when a run does not count as official. It was built in iteration 1 and is awaiting the maintainer's confirmation.

## Context

The benchmark ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)) measures drawing. GPUI stops drawing a window that is not visible, and an inactive window may be drawn at a capped rate. A run whose window stops drawing ends with a time-out instead of a figure ([Benchmarks](../../benchmarks/README.md)).

## Options considered

The record names no alternatives.

## Decision

From "PROPOSAL, in use: graph layout and benchmark window rules":

- **Benchmark window.** Benchmark runs pin the window to 1280 by 800 logical points and lift the
  frame cap of an inactive window (`PINNED_WINDOW` and `inactive_frame_interval = None` in
  `crates/gitmedussa/src/bench/mod.rs`).
- **When a benchmark run is not official.** A run with a frame interval of 1 s or more (the window
  stopped drawing), with a window that is not the pinned size, or (scroll) with a window that is
  not the active one at the end, is reported as a problem of the result
  (`tools/bench/analyze.py`; see `docs/benchmarks/README.md`, "Window").

## Consequences

- A run with a stopped window is caught by the analyser and not taken as official.

## As built

[`crates/gitmedussa/src/bench/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/bench/mod.rs) and [`tools/bench/analyze.py`](https://github.com/davidbejar/gitmedussa/blob/main/tools/bench/analyze.py); see [Method](../../performance/method.md).

## Related

- [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md), [ADR-0050](0050-switch-the-graph-to-a-compact-layout-below-734-px.md).

Moved from the old decisions file: PROPOSAL, in use: graph layout and benchmark window rules. The [source map](source-map.md) lists where every part of that file went.
