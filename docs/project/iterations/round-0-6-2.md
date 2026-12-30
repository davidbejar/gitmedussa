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

## Benchmark before and after the move (P2, P6)

Both runs are official, on the maintainer's Mac (MacBook Pro, M1 Pro), dataset `synthetic-100k`, working tree clean.

- **Baseline (P2):** commit `d60fe50faf`, started 2026-12-29 at 22:54 UTC. Summary: [iteration-6.2-baseline/attempt-1-20261229T225425Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md).
- **After the move (P6):** commit `4fcd30bf98`, started 2026-12-30 at 05:21 UTC, on mains power, attempt 1. Summary: [iteration-6.2/attempt-1-20261230T052105Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md). The version is not set to 0.6.2 yet, so the run's files say 0.6.1; the performance tables name it 0.6.2 after the round.

| Figure | Limit of the gate | 0.6.1 (recorded run of 2026-12-21) | Baseline | After the move |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 197, worst 220 | median 205 ms, worst of 10 launches 241 ms: PASS | median 197 ms, worst 228 ms: PASS |
| Idle memory | under 120 MB | median 79.8, worst 80.1 | median 79.1 MB, worst of 3 runs 79.7 MB: PASS | median 93.9 MB, worst 94.0 MB: within the limit, 17 % above 0.6.1 (see below) |
| Idle memory without the window buffers, worst run | not a gate | 46.8 MB | 46.4 MB | 44.1 MB |
| Memory growth after five minutes of scrolling | under 10% | -4.9 % | 3.0 % (107.4 MB to 110.5 MB): PASS | -4.1 % (107.8 MB to 103.4 MB): PASS |
| Scroll frames, p95 (median of 5 launches of 90 s) | not a gate | 10.1 ms | 10.9 ms | 9.3 ms |
| Scroll frames, p99 (median of 5 launches of 90 s) | not a gate | 15.5 ms | 16.1 ms | 13.1 ms |
| Scroll frames, p95 and p99 (one launch of 300 s) | not a gate | 9.4 and 14.7 ms | 10.0 and 15.3 ms | 9.1 and 11.7 ms |
| Idle memory with three tabs, median of 3 runs | not a gate | 107.0 MB | 107.1 MB | 121.7 MB (121.6 to 121.8) |
| Idle processor use, watcher on | not a gate | 0.00 % | 0.00 % | 0.00 % |

**Read before comparing.** The baseline is the commit tagged `v0.6.1`. That is the code of the recorded 0.6.1 run (`a4c79f4f1f`) plus the fixes made after it. It already reads 9.5 % above 0.6.1 on the worst first-rows launch (241 against 220 ms, from the rounded figures; 9.7 % from the recorded values, 240.8 against 219.6 ms). On the same comparison the summary reads scroll-frame p95 7.7 % and p99 3.7 % higher. The load average at the start of the run was 18.7 (2.15 at the end); the script waited 253 s for its conditions. No cause of the difference is claimed.

**The idle rise is in the window buffers.** Window drawables in the runs that read them, at 16,646,144 bytes each:

| Idle reading (3 runs each) | 0.6.1 | Baseline | After the move |
|---|---|---|---|
| Empty window | 2 | 2 | 2 |
| Repository loaded (the memory gate) | 2 | 2 | **3** |
| Three tabs | 2 | 2 | **3** |
| A branch soloed | 2 | 2 | **3** |
| File history and blame open | 3 | 3 in two runs, 2 in one | 3 |

Every idle reading with a repository loaded now holds three drawables (49.9 MB of window buffers). Before the move the idle repository, three-tab and soloed readings held two (33.3 MB). On the gate's run the window buffers grew by one drawable, 16.6 MB. The rest of the footprint fell from 46.8 to 44.1 MB, so the worst idle figure rose by 13.9 MB, from 80.1 to 94.0 MB. The cause of the third drawable is not established.

**The three-tab figure is above 120 MB.** 120 MB is the limit of the idle gate. The gate does not read this run.

**The stop rule (decision 9).** ADR-0132 point 9 reads: "Over 10 % worse on any": first rows, idle memory, or scroll-frame p95 or p99 more than 10 % worse than 0.6.1, and ends: "The third drawable level is read apart and does not trigger this alone."

- As measured, idle memory is 17 % worse than 0.6.1 (worst run).
- Read apart from the window buffers, none of decision 9's figures is more than 10 % worse. First rows are 3.6 % higher on the worst launch (228 against 220 ms; 3.9 % from the recorded values, 228.2 against 219.6 ms). Idle memory without the buffers is lower. Scroll-frame p95 and p99 are lower.
- **The main agent's reading of the clause:** the stop rule did not fire, and the round continues. This is not a decision of the maintainer. The clause was written when the drawable level varied by chance between runs; see the open question below.

**Scroll frames are not strictly comparable.** The new GPUI can put off presenting a frame on macOS (`DrawOutcome::Deferred`, when no drawable is ready yet; rule A6 of the `gpui-rules` skill). So the figures of the two GPUI versions may not measure quite the same thing.

## Open questions

- Which commit of zed-industries/gpui is pinned: chosen in P3.
- Decision 9 compares with the 0.6.1 figures, and the baseline on the old pin already stands at 9.5 % above them (9.7 % unrounded) on the worst first-rows launch. How a result after the move is read in that light is for the maintainer.
- After the move a third drawable is held on every idle reading with a repository loaded. Does "The third drawable level is read apart and does not trigger this alone" also cover this, where it was held in 12 of 12 readings with a repository loaded? As measured, idle memory is 17 % above 0.6.1. Open: for the maintainer.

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
