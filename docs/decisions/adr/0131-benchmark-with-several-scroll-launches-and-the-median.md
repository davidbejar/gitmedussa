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

Not built. The benchmark tool and the text that describes a run still describe one scroll launch. They are changed in fix round 0.6.1.

## Related

- [ADR-0029: Gate each iteration on three speed figures, measured on the maintainer's Mac](0029-gate-each-iteration-on-three-speed-figures.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](0130-fix-round-0-6-1-and-its-scope.md)
- [How an iteration runs, and the speed gates](../../project/iteration-process.md)

Source: the maintainer's answer of 2026-12-21, as the orchestrator relayed it.
