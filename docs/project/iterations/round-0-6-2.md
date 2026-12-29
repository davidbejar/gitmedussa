# Round 0.6.2

Round 0.6.2 is the second round on iteration 6. It was decided on 2026-12-29 and the maintainer gave the go that day. It moves the product from its GPUI pin to a pinned commit of the new GPUI repository and upgrades the other dependencies. This page holds its scope, its packages and, at the close, its outcome report.

*Section names in this text, such as "Iteration 6", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Move to the new GPUI repository and the latest dependencies without changing any behaviour. Nothing new from GPUI is adopted.

**Scope.** Only the dependency move, cut from `main` after pull request 38 was merged as `d60fe50f` (version 0.6.1, tag `v0.6.1`, released on 2026-12-29). The round's branch is `iteration/6.2-gpui-move`.

**Decisions of 2026-12-29.** The full record, with the quoted words, is [ADR-0132](../../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md). In short:

- **Version:** "0.6.2 after 0.6.1".
- **GPUI:** "Pinned commit of main" of [zed-industries/gpui](https://github.com/zed-industries/gpui), not the released 0.3.0.
- **Other dependencies:** every direct dependency goes to its latest version, major versions included, except `md-5` and `windows-sys` ("Match GPUI for these two").
- **Third window drawable:** "Yes, measure only". No patch, no upstream post.
- **Benchmark:** if it fails a gate or is clearly worse than 0.6.1, defined as "Over 10 % worse on any" of first rows, idle memory, scroll-frame p95 or p99, "Stop and report": the work stays on the round's branch, with no pull request into `main`, and the maintainer decides. The third drawable level is read apart and does not trigger this alone.
- **Pictures:** "Compare, retake what changed".
- **Windows:** "CI only".
- **Records:** "Inside the round's branch".

## Packages and staffing

As explained to the maintainer before the go.

| Package | What it is for | Writer; reviewer |
|---|---|---|
| P1 | These records | Sonnet, medium |
| P2 | Baseline benchmark on the current pin | Main agent |
| P3 | The pin move | Opus, high; Opus, high |
| P4 | The other dependencies, one upgrade per commit | Opus, high; Opus, high |
| P5 | The `gpui-rules` skill rechecked against the new pin | Opus, high; Opus, high |
| P6 | Benchmark after the move | Main agent |
| P7 | Third drawable probe | Sonnet, high; Sonnet, medium |
| P8 | Pictures compared, changed ones retaken | Sonnet, high; Sonnet, medium |
| P9 | Close | Sonnet, medium; Sonnet, medium |

## Baseline benchmark (P2)

Official run, PASS, on commit `d60fe50faf`, working tree clean, on the maintainer's Mac (MacBook Pro, M1 Pro), dataset `synthetic-100k`, started 2026-12-29 at 22:54 UTC. Summary: [iteration-6.2-baseline/attempt-1-20261229T225425Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md).

| Figure | Limit of the gate | Baseline | 0.6.1 (recorded run of 2026-12-21) |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 205 ms, worst of 10 launches 241 ms: PASS | median 197, worst 220 |
| Idle memory | under 120 MB | median 79.1 MB, worst of 3 runs 79.7 MB: PASS | median 79.8, worst 80.1 |
| Memory growth after five minutes of scrolling | under 10% | 3.0 % (107.4 MB to 110.5 MB): PASS | -4.9 % |
| Scroll frames, p95 (median of 5 launches of 90 s) | not a gate | 10.9 ms | 10.1 ms |
| Scroll frames, p99 (median of 5 launches of 90 s) | not a gate | 16.1 ms | 15.5 ms |

Every idle run (empty window, with the repository, and with three tabs) held two window drawables. Two of the three runs with the file history open held three.

**Read before comparing.** The baseline is the commit tagged `v0.6.1`. That is the code of the recorded 0.6.1 run (`a4c79f4f1f`) plus the fixes made after it. It already reads 9.5 % above 0.6.1 on the worst first-rows launch (241 against 220 ms, from the rounded figures; 9.7 % from the recorded values, 240.8 against 219.6 ms). On the same comparison the summary reads scroll-frame p95 7.7 % and p99 3.7 % higher. The load average at the start of the run was 18.7 (2.15 at the end); the script waited 253 s for its conditions. No cause of the difference is claimed.

## Open questions

- Which commit of zed-industries/gpui is pinned: chosen in P3.
- Decision 9 compares with the 0.6.1 figures, and the baseline on the old pin already stands at 9.5 % above them (9.7 % unrounded) on the worst first-rows launch. How a result after the move is read in that light is for the maintainer.

## Round 0.6.2 outcome

To be filled at the close.

### What was built

To be filled at the close.

### Benchmark after the move

To be filled at the close.

### The third window drawable

To be filled at the close.

### Code written under the standing test-first exception

To be filled at the close.

### Where the method was not kept

To be filled at the close.

### Seen on the real window

To be filled at the close.

### Not done

To be filled at the close.

### Assumptions and open questions for the maintainer

To be filled at the close.
