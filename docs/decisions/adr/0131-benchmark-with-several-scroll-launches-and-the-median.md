# ADR-0131: A benchmark run makes several scroll launches and reports the median

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Fix round 0.6.1 |

This record changes how the scroll figures of a benchmark run are taken, from one launch to several. It is decided and not yet built.

## Context

In iteration 6 the scroll frame times of one build fell and rose between runs by more than the effects being measured. The report compared five alternating 90-second launches per build and found that part of a reported drop was probably run-to-run variation ([Iteration 6, "Frame timing"](../../project/iterations/iteration-6.md#frame-timing)). The report left the method as an open point: "several scroll launches per run, with the median reported". The method today is in [how an iteration runs](../../project/iteration-process.md).

## Options considered

The report named one alternative to the single launch: several launches and the median. The record names no others.

## Decision

A benchmark run makes several scroll launches and reports the median, instead of one launch. The maintainer agreed on 2026-12-21 ("Agree with the several scroll launches per run proposal").

The number of launches and their length are the main agent's proposal, not the maintainer's words: **five launches of 90 seconds**, as in the [left panel cache comparison](../../benchmarks/iteration-6/left-panel-cache-comparison.md). The maintainer agreed to the proposal as made.

## Consequences

A run takes longer, and the median of several launches is expected to vary less from run to run than one launch does. The three gates of [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) are not changed by this record. The earlier official runs, made with one launch, are not re-measured.

## As built

Not built. The benchmark tool and the text that describes a run still describe one scroll launch. They are changed in fix round 0.6.1.

## Related

- [ADR-0029: Gate each iteration on three speed figures, measured on the maintainer's Mac](0029-gate-each-iteration-on-three-speed-figures.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](0130-fix-round-0-6-1-and-its-scope.md)
- [How an iteration runs, and the speed gates](../../project/iteration-process.md)

Source: the maintainer's answer of 2026-12-21, as the orchestrator relayed it.
