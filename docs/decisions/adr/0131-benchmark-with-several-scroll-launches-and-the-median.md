# ADR-0131: A benchmark run makes several scroll launches and reports the median

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-21 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Fix round 0.6.1 |

This record changes how the scroll figures of a benchmark run are taken, from one launch to several. It was decided on 2026-12-21 and built in fix round 0.6.1 (see "As built").

## Context

In iteration 6 the scroll frame times of one build fell and rose between runs by more than the effects being measured. The report compared five alternating 90-second launches per build and found that part of a reported drop was probably run-to-run variation ([Iteration 6, "Frame timing"](../../project/iterations/iteration-6.md#frame-timing)). The report left the method as an open point: "several scroll launches per run, with the median reported". The method today is in [how an iteration runs](../../project/iteration-process.md).

## Options considered

The report named one alternative to the single launch: several launches and the median. On 2026-12-21 the maintainer first agreed to "several scroll launches per run" ("Agree with the several scroll launches per run proposal"). The shape was then settled the same day in the question dialog. The main agent had found that the official scroll is one launch of 300 seconds and that the memory growth gate is measured inside it (samples at 15 s and 285 s), so the earlier proposal of five launches of 90 seconds did not take that into account. The dialog offered three shapes:

1. **Keep the 300-second launch and add five launches of 90 seconds** (recommended by the main agent). The 300-second launch stays and still decides the growth gate, so growth stays comparable with earlier iterations. The five extra launches give the frame-timing figures, with the median reported. About 8 more minutes per run.
2. **Five launches of 300 seconds.** Every launch gives growth and frame timing. About 20 more minutes per run.
3. **Five launches of 90 seconds only, replacing the 300-second launch.** The growth gate would be measured over 90 seconds, which is a change to a gate.

The maintainer chose the first.

## Decision

A benchmark run keeps the one 300-second scroll launch and adds five scroll launches of 90 seconds. The 300-second launch still decides the memory growth gate (samples at 15 s and 285 s), as before. The five 90-second launches give the frame-timing figures, and the median of the five is reported. The maintainer chose this on 2026-12-21 in the question dialog ("Keep 300 s, add five of 90 s"). Frame timing stays a flagged figure, not a gate, and the gates do not change.

## Consequences

A run takes about 8 more minutes, and the median of several launches is expected to vary less from run to run than one launch does. The three gates of [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md) are not changed by this record, and the growth gate is still measured over the 300-second launch. The earlier official runs, made with one launch, are not re-measured.

## As built

Built in fix round 0.6.1, package P6 (`tools/bench/`; the product's own scroll scenario is unchanged).

- **Plan.** `bench-mac.sh` plans five launches of the product's `scroll` scenario with `--seconds 90` under the plan name `scroll-frames`, right after the one 300-second `scroll` launch, with no memory sample. The names and counts are in `machine.json` under `recorded_plan` (with `scroll_frames_seconds`), never under `plan`, because the growth gate counts every launch planned as `scroll` and a 90-second launch has no sample at 285 s. `--quick` makes two of 20 seconds, to try the plumbing; a `--recorded-only` run makes none.
- **Analysis.** `analyze.py` keeps the `scroll-frames` launches out of the gates, the figure groups, the problems and the discarded list. It reports them in a section `scroll_frames`: per launch the frame figures (median, p95, p99, longest, the share over 8.33 ms and over 16.67 ms) and the first rows since launch, then per figure the median of the launches with the lowest and the highest, taken per launch and not pooled. A launch that was discarded, never ran, had a window problem or a stall of a second or more, is of another scenario or dataset, or has no usable frame list is left out and listed with its reason. The report then says "median of n of 5" and marks the figure incomplete, or says NOT MEASURED with no valid launch. None of this changes a gate, the verdict, whether the run is official or the exit code.
- **The 300-second launch's own figures** stay as they were (`scroll@synthetic-100k` in `figures` and `frame_timing`), so older and newer runs compare like for like. The growth gate code is untouched, and every recorded result analyses to the same verdicts, figures and `summary.md` as before.
- **Tables.** `results_tables.py` adds one table to the frame-time part of the results page for the runs that have the section, and nothing for the runs that do not.
- **Length.** The first official run with the five launches, of 2026-12-21 on commit `a4c79f4f1f`, took 30 minutes 33 seconds, from 16:58:42 to 17:29:15 UTC (from `machine.json`). The estimate was 29 to 31 minutes; iteration 6's pass took 20 minutes 49 seconds, so the run was 9 minutes 44 seconds longer.
- **The first run.** All five launches counted: "median of 5 of 5" ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md)): p95 10.1 ms (9.9 to 10.3), p99 15.5 ms (14.9 to 15.7).
- **A stalled launch is not retried** (an open point for the maintainer): a run can read "median of 4 of 5" and stay official. The five launches run right after the 300-second one, so the recorded measurements that follow start about 8 minutes later and warmer than in 0.6.0.
- **No like-for-like baseline yet.** 0.6.0's official frame figures come from one 300-second launch, so the first median of five (the 0.6.1 run above) has no median before it to be compared with. The 300-second launch's own figures remain the bridge.

## Related

- [ADR-0029: Gate each iteration on three speed figures, measured on the maintainer's Mac](0029-gate-each-iteration-on-three-speed-figures.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](0130-fix-round-0-6-1-and-its-scope.md)
- [How an iteration runs, and the speed gates](../../project/iteration-process.md)

Source: the maintainer's answer of 2026-12-21, as the orchestrator relayed it.
