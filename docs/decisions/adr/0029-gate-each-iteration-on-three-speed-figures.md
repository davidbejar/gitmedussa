# ADR-0029: Gate each iteration on three speed figures, measured on the maintainer's Mac

| Field | Value |
|---|---|
| Status | Amended by [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md) |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 0 |

This record turns the probe pass marks into gates that every iteration must meet, measured by one benchmark run on the maintainer's Mac.

## Context

Speed outranks everything ([ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md)), and the target scale is 100,000 commits ([ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md)). The probe pass marks ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)) gave figures to hold. The decision puts the measurement on the maintainer's Mac and says "No timing checks in CI"; why is not recorded.

## Options considered

The record names no alternatives. The gates keep the probe pass marks ([ADR-0019](0019-choose-the-ui-toolkit-by-measured-probes.md)) except the frame-timing marks, which the maintainer had set aside for GPUI ([ADR-0022](0022-use-gpui-for-the-interface.md)).

## Decision

> Gates per iteration (limits lifted on 2026-12-10, see the decisions of iteration 4 below; they were 300 ms and 100 MB until then): first rows under 350 ms warm, idle memory under 120 MB, memory growth under 10% after five minutes of scrolling. Frame timing is recorded and a clear drop is flagged, but it does not fail an iteration. No timing checks in CI. At the end of each iteration the main agent runs one benchmark script on the maintainer's Mac (100,000-commit data) and records the figures in the repository. A missed gate means a retry; after three failed attempts the figures become recorded, not gated, and the maintainer decides. Conditions are in the [roadmap](../../roadmap.md).

The limits decided on 2026-12-03 were 300 ms and 100 MB; the lift is [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Figures are committed per attempt ([ADR-0033](0033-record-benchmark-results-in-the-repository.md)); run conditions (mains power, `caffeinate`, no builds at the same time, no `osascript`) are in [Conditions for a run](../../project/iteration-process.md#conditions-for-a-run).
- A result is compared only with the previous official result of the same machine ([Benchmarks](../../benchmarks/README.md)).
- Later records add figures that are recorded but not gated ([ADR-0071](0071-benchmark-iteration-3-with-the-watcher-on.md), [ADR-0112](0112-record-file-history-and-blame-figures-without-gating.md)).

## As built

The script and analyser are in [`tools/bench`](https://github.com/davidbejar/gitmedussa/tree/main/tools/bench); the gates and definitions are in [the benchmark document](../../benchmarks/README.md) and [Gates](../../performance/gates.md).

## Related

- Amends [ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md); amended by [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md); [ADR-0033](0033-record-benchmark-results-in-the-repository.md), [ADR-0051](0051-pin-the-benchmark-window-and-flag-unofficial-runs.md).

Moved from the old decisions file: Decided table, row "Speed gates and who benchmarks". The [source map](source-map.md) lists where every part of that file went.
