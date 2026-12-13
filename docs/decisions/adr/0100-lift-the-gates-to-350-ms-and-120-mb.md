# ADR-0100: Lift the first-rows gate to 350 ms and the idle memory gate to 120 MB

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 4 (0.4.0) |

This record lifts two of the three gates from iteration 4 on: first rows from 300 ms to 350 ms, and idle memory from 100 MB to 120 MB.

## Context

The gates were the probe pass marks: first rows under 300 ms warm, idle memory under 100 MB, growth under 10% ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)). Features added load: iteration 3's watcher and left panel, iteration 4's tabs and search. The idle memory was also bimodal because of GPUI's third window drawable, about 78 or about 95 MB ([ADR-0099](0099-postpone-the-third-window-drawable.md)), close to the 100 MB gate.

Answered by the maintainer in the question dialog. Text in quotes is the maintainer's own wording.
The maintainer gave the go for the iteration as explained ("ok, undertood. Go.").

## Options considered

The chosen options are quoted ("Lift to 120 MB now", "Lift to 350 ms"); the other options offered are not recorded.

## Decision

**Gates.**

- Idle memory: lifted from 100 MB to 120 MB, from iteration 4 on ("Lift to 120 MB now"). The
  maintainer: "Probably for 100k repo, we should lift a bit the gates, I am quite happy with the
  speed and memory footprint of the app so far." 1 MB stays 1,000,000 bytes.
- First rows: lifted from 300 ms to 350 ms ("Lift to 350 ms"). The analyser's rule on which figure
  is compared is unchanged; only the limit moves.
- Memory growth: unchanged, under 10%.
- The first-rows cost of the collapsed start (about 16 ms at the median) is accepted and not
  investigated: "Frankly 16ms are not something a human notices, not worth bothering".
- No measurement step before the work. The end-of-iteration benchmark gates on 350 ms and 120 MB
  and records, without gating: search time on 100,000 commits, memory with three tabs open, and
  first rows with restored tabs.
- Package I, the third window drawing buffer, moves from iteration 4 to iteration 5: "Postpone it
  to iteration 5, hopefully by then there's something in the discussion, otherwise we reconsider
  between options 1, 2 and 3, or others" (1: measure only; 2: measure, then patch our GPUI pin if
  clean; 3: drop it). The upstream discussion (zed-industries/zed discussion 68093) had no reply on
  2026-12-10. The idle gate no longer waits for it.
- At most two builds or test runs at once stays the rule (measured in iteration 0).

## Consequences

- The figures of iterations 0 to 3 were judged against the old limits and stay as recorded.
- The third drawable no longer decides whether an iteration passes.

## As built

[`tools/bench/analyze.py`](https://github.com/davidbejar/gitmedussa/blob/main/tools/bench/analyze.py); see [Gates](../../performance/gates.md) and [the benchmark document](../../benchmarks/README.md).

## Related

- Amends [ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md); [ADR-0099](0099-postpone-the-third-window-drawable.md).

Moved from the old decisions file: Decisions of 2026-12-10 (interview for iteration 4), Gates. The [source map](source-map.md) lists where every part of that file went.
