# Results

Every figure of every committed benchmark run of gitMedussa, from iteration 0 (3 December 2026) to
round 0.6.2 (30 December 2026), as tables and charts. The two recorded-only runs of 0.3.0 are
not official runs and say so in the index. It is for a reader who wants to check a
claim or see how a figure moved from release to release.

Read these first:

- **Every point is one run on one machine.** All runs are on the maintainer's MacBook Pro (Apple
  M1 Pro, 16 GB, 120 Hz display, on mains power). Each release has one official run, so no figure
  has a repeat to compare with. The only pair of runs of the same code is attempts 1 and 2 of the
  iteration 2 fix round: first-rows median 229 and 208 ms, worst 266 and 220 ms, growth +5.0 and
  -2.9 %. A difference between two neighbouring versions is not a proven change: the same build run
  twice can differ by as much, and the machine was not always quiet (the load average at the start
  of each run is in the index below).
- **Scroll frames start a new series at 0.6.2.** The GPUI of 0.6.2 can put off presenting a frame on macOS, so the scroll-frame
  figures of 0.6.1 and earlier are not comparable with those of 0.6.2 and later, even where a table or chart shows them side by side
  (the maintainer's decision of 2027-01-01).
- **The limits changed once.** The first-rows limit was 300 ms and the idle-memory limit 100 MB
  until 10 December 2026; they are 350 ms and 120 MB since. Each table shows the limit of its own
  summary, and the charts draw it point by point.
- **Older runs are not re-analysed.** The summaries of iterations 0 to 3 are as they were
  committed. The dataset's head changed once (iteration 5 added a long file for the blame
  measurement), see [The test repository](dataset.md).
- **A dash means "not measured then".** Diff figures start in iteration 2, the automatic-refresh
  figures in iteration 3, search and tabs in iteration 4, history and blame and the window buffer
  readings in iteration 5. A dash is never a zero.
- **The tables are generated.** `tools/bench/results_tables.py` reads the committed
  `summary.json` and `launches.jsonl` files and writes everything between the two markers below.
  Before it writes, it checks each summary's own gate text ("max 242 ms, median 217 ms") against
  the figures it is about to print, and stops if they differ. Run it again after a new official
  run: `python3 tools/bench/results_tables.py`. Its test is
  `tools/bench/test_results_tables.py`. How a figure is measured is on [Method](method.md); what
  the limits are is on [Gates](gates.md).
- **The raw files are on GitHub.** The result folders are not part of this site. Every row links
  to its `summary.md`; the `summary.json` of each run is linked in the index.
- **The charts are Mermaid line charts** (`xychart-beta`, in the Mermaid 11.17.2 the site ships).
  They have no legend, so the line before each chart's caption says which line is which, in
  order. Short labels: `it1` is iteration 1; `it2 fix a1` and `a2` are the two attempts of the
  iteration 2 fix round; `0.3.0` to `0.6.2` are versions, and `0.6.1 base` is the run of the 0.6.1
  code made at the start of round 0.6.2.

The 0.3.1 fix round has no folder here. Its close-out gate run was made with a driver that copies
the official launch, not with the script, so it is not an official attempt; its figures are in
the [gate history](gates.md#the-history-of-the-gate-runs).

<!-- results-tables:start -->
## Index of the results folders

All 21 results folders under `docs/benchmarks/`, oldest first. The Run column links to the run's `summary.md` on GitHub; the last column links to its `summary.json`. Iteration 3 has three more folders besides its gate run: two with recorded measurements only (no gate launches), and one on the refs data set. Only the runs marked "gates, 100,000-commit data set" (and iteration 0) are gate runs; they are the rows of the gate tables below. A run marked "no" under Official is not an official run: the two recorded-only runs of 0.3.0 are of that kind. A run marked "official run of the same label, not the recorded result" is an official run that is listed here and left out of every table and chart below, because the label has one recorded result, fixed in `PINNED` in `tools/bench/results_tables.py`. For 0.6.0 (iteration 6) that is the first run, of 2026-12-15. The two later runs of 2026-12-16 were made on a build with the left panel cache, which was reverted; see [the outcome of iteration 6](../project/iterations/iteration-6.md). A run marked "official run of a comparison of two builds" was made to compare two builds, is no version's result and is left out of every table and chart below; see [the shaders comparison](../benchmarks/shaders-comparison.md).

| Run (summary) | Date (UTC) | Commit | What it is | Official | Load average at start (1 min) | Verdict | Raw data |
|---|---|---|---|---|---|---|---|
| [Iteration 0](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md) | 2026-12-03 | `d2375c2` | empty window (no repository yet) | yes | 8.07 | NOTHING GATED YET | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.json) |
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | `5e81bbf` | gates, 100,000-commit data set | yes | 12.66 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.json) |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | `9a89533` | gates, 100,000-commit data set | yes | 24.38 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.json) |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | `d95d751` | gates, 100,000-commit data set | yes | 10.12 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.json) |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | `fb5d2a3` | gates, 100,000-commit data set | yes | 25.65 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.json) |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | `6f10aa7` | gates, 100,000-commit data set | yes | 5.05 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.json) |
| [0.3.0, refs data set](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md) | 2026-12-09 | `44e0bc2` | refs data set, recorded not gated | yes | 9.99 | RECORDED, NOT GATED | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.json) |
| [0.3.0, recorded only](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md) | 2026-12-09 | `de32a32` | recorded measurements only | no | 4.72 | RECORDED MEASUREMENTS ONLY | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.json) |
| [0.3.0, recorded only, refs data set](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.md) | 2026-12-09 | `b9e0e7e` | recorded measurements only, refs data set | no | 3.50 | RECORDED MEASUREMENTS ONLY | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.json) |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | `e5b8c2b` | gates, 100,000-commit data set | yes | 6.71 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.json) |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | `d81b4c9` | gates, 100,000-commit data set | yes | 9.73 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.json) |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | `85df486` | gates, 100,000-commit data set | yes | 5.76 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.json) |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | `0785967` | gates, 100,000-commit data set | yes | 5.92 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.json) |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | `0db89f3` | gates, 100,000-commit data set | yes | 3.62 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.json) |
| [0.6.0 (iteration 6), extra run of 2026-12-16](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T052439Z/summary.md) | 2026-12-16 | `72f0b25` | gates, 100,000-commit data set; official run of the same label, not the recorded result (left out of the tables below) | yes | 5.85 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T052439Z/summary.json) |
| [0.6.0 (iteration 6), extra run of 2026-12-16](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T062240Z/summary.md) | 2026-12-16 | `ad09fde` | gates, 100,000-commit data set; official run of the same label, not the recorded result (left out of the tables below) | yes | 3.81 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T062240Z/summary.json) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | `a4c79f4` | gates, 100,000-commit data set | yes | 9.89 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.json) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | `d60fe50` | gates, 100,000-commit data set | yes | 18.70 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.json) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | `4fcd30b` | gates, 100,000-commit data set | yes | 5.54 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.json) |
| [0.6.2, shaders compiled at run time (comparison)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-runtime/attempt-1-20261231T141935Z/summary.md) | 2026-12-31 | `99a1b98` | official run of a comparison of two builds, not a version's result (left out of the tables below) | yes | 3.17 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-runtime/attempt-1-20261231T141935Z/summary.json) |
| [Shaders compiled ahead of time (comparison)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-aot/attempt-1-20261231T144909Z/summary.md) | 2026-12-31 | `6993b34` | official run of a comparison of two builds, not a version's result (left out of the tables below) | yes | 2.39 | PASS | [summary.json](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-aot/attempt-1-20261231T144909Z/summary.json) |

## Gate 1: first rows drawn, warm start

Launcher's clock to the end of the first frame that shows commit rows, on the 100,000-commit data set. The gate passes only if every one of the 10 warm launches of the latest run is under the limit, so the worst launch is the number that decides; the median is shown beside it. The limit was 300 ms in the runs from 2026-12-04 to 2026-12-09, and is 350 ms in the runs from 2026-12-10. Each row shows the limit of its own summary. Iteration 0 had no repository to open and is not in this table.

| Run | Date | Limit then | Median (ms) | Worst of 10 (ms) | Gate |
|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | under 300 ms | 213 | 238 | PASS |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | under 300 ms | 223 | 229 | PASS |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | under 300 ms | 229 | 266 | PASS |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | under 300 ms | 208 | 220 | PASS |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | under 300 ms | 237 | 244 | PASS |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | under 350 ms | 211 | 225 | PASS |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | under 350 ms | 250 | 279 | PASS |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | under 350 ms | 251 | 263 | PASS |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | under 350 ms | 217 | 242 | PASS |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | under 350 ms | 229 | 273 | PASS |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | under 350 ms | 197 | 220 | PASS |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | under 350 ms | 205 | 241 | PASS |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | under 350 ms | 197 | 228 | PASS |

```mermaid
xychart-beta
    title "First rows drawn, warm start (ms)"
    x-axis ["it1", "it2", "it2 fix a1", "it2 fix a2", "0.3.0", "0.4.0", "0.4.1", "0.5.0", "0.5.1", "0.6.0", "0.6.1", "0.6.1 base", "0.6.2"]
    y-axis "ms" 0 --> 374
    line [213.0, 223.4, 229.4, 207.7, 236.5, 210.6, 250.2, 250.9, 217.5, 229.2, 196.6, 204.6, 197.2]
    line [238.4, 228.7, 265.6, 219.5, 243.9, 224.6, 279.1, 262.7, 242.3, 272.6, 219.6, 240.8, 228.2]
    line [300.0, 300.0, 300.0, 300.0, 300.0, 350.0, 350.0, 350.0, 350.0, 350.0, 350.0, 350.0, 350.0]
```

Lines in the chart, in order: median, worst of 10, limit at the time. Each point is one run on one machine. Differences between neighbouring points are not proven changes: a second run of the same build can differ by as much.

## Gate 2: idle memory with the repository open

Physical footprint from `/usr/bin/footprint`, read 25 s after launch, 3 launches in the latest run; the worst launch decides. The limit was 100 MB in the runs from 2026-12-04 to 2026-12-09, and is 120 MB in the runs from 2026-12-10. The window buffer column says which level of window buffer the runs were on (see [Lessons](lessons.md)); earlier summaries did not record it.

| Run | Date | Limit then | Median (MB) | Worst of 3 (MB) | Window buffer level | Gate |
|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | under 100 MB | 74.4 | 74.9 | not recorded | PASS |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | under 100 MB | 75.8 | 76.0 | not recorded | PASS |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | under 100 MB | 76.9 | 93.5 | not recorded | PASS |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | under 100 MB | 77.1 | 93.8 | not recorded | PASS |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | under 100 MB | 80.2 | 80.5 | not recorded | PASS |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | under 120 MB | 78.5 | 79.2 | not recorded | PASS |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | under 120 MB | 94.5 | 94.8 | not recorded | PASS |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | under 120 MB | 80.8 | 81.4 | low | PASS |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | under 120 MB | 78.4 | 79.2 | low | PASS |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | under 120 MB | 79.3 | 79.4 | low | PASS |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | under 120 MB | 79.8 | 80.1 | low | PASS |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | under 120 MB | 79.1 | 79.7 | low | PASS |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | under 120 MB | 93.9 | 94.0 | high | PASS † |

† 0.6.2: the rise from about 80 to 94 MB is a third window drawable (one more window buffer, 16.6 MB), held in every idle reading with a repository loaded; this figure's runs of 0.6.1 held two. The worst run is 94.0 MB against 80.1 MB in 0.6.1, and 44.1 against 46.8 MB without the window buffers. The cause of the third drawable is not established; see [round 0.6.2](../project/iterations/round-0-6-2.md).

```mermaid
xychart-beta
    title "Idle memory with the repository open (MB)"
    x-axis ["it1", "it2", "it2 fix a1", "it2 fix a2", "0.3.0", "0.4.0", "0.4.1", "0.5.0", "0.5.1", "0.6.0", "0.6.1", "0.6.1 base", "0.6.2 †"]
    y-axis "MB" 0 --> 127
    line [74.4, 75.8, 76.9, 77.1, 80.2, 78.5, 94.5, 80.8, 78.4, 79.3, 79.8, 79.1, 93.9]
    line [74.9, 76.0, 93.5, 93.8, 80.5, 79.2, 94.8, 81.4, 79.2, 79.4, 80.1, 79.7, 94.0]
    line [100.0, 100.0, 100.0, 100.0, 100.0, 120.0, 120.0, 120.0, 120.0, 120.0, 120.0, 120.0, 120.0]
```

Lines in the chart, in order: median, worst of 3, limit at the time. Each point is one run on one machine. Differences between neighbouring points are not proven changes: a second run of the same build can differ by as much. The 0.4.1 median and the two iteration 2 fix round worst launches sit about 16.6 MB higher, which fits a third drawing buffer. Before 0.5.0 the level was not recorded, so that reading is an inference (see [Lessons](lessons.md)), not a measurement.

† 0.6.2: the rise from about 80 to 94 MB is a third window drawable (one more window buffer, 16.6 MB), held in every idle reading with a repository loaded; this figure's runs of 0.6.1 held two. The worst run is 94.0 MB against 80.1 MB in 0.6.1, and 44.1 against 46.8 MB without the window buffers. The cause of the third drawable is not established; see [round 0.6.2](../project/iterations/round-0-6-2.md).

## Gate 3: memory growth during five minutes of scrolling

Footprint at 15 s and at 285 s of one 300 s scroll; growth is the difference as a share of the first. The samples are read from the valid scroll launch in each run's `launches.jsonl` (a discarded launch is never used). With only two samples, one swing of the footprint can decide the figure.

| Run | Date | At 15 s (MB) | At 285 s (MB) | Growth | Limit then | Gate |
|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | 105.6 | 104.7 | -0.8 % | under 10 % | PASS |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 106.0 | 105.7 | -0.3 % | under 10 % | PASS |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 101.8 | 106.9 | 5.0 % | under 10 % | PASS |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 105.9 | 102.8 | -2.9 % | under 10 % | PASS |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 107.3 | 102.9 | -4.1 % | under 10 % | PASS |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 103.2 | 103.4 | 0.1 % | under 10 % | PASS |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 105.3 | 107.9 | 2.5 % | under 10 % | PASS |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 105.7 | 105.5 | -0.2 % | under 10 % | PASS |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 107.0 | 107.8 | 0.8 % | under 10 % | PASS |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 104.6 | 105.7 | 1.0 % | under 10 % | PASS |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 111.6 | 106.2 | -4.9 % | under 10 % | PASS |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 107.4 | 110.5 | 3.0 % | under 10 % | PASS |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 107.8 | 103.4 | -4.1 % | under 10 % | PASS |

```mermaid
xychart-beta
    title "Memory growth during five minutes of scrolling (%)"
    x-axis ["it1", "it2", "it2 fix a1", "it2 fix a2", "0.3.0", "0.4.0", "0.4.1", "0.5.0", "0.5.1", "0.6.0", "0.6.1", "0.6.1 base", "0.6.2"]
    y-axis "%" -8 --> 13
    line [-0.8, -0.3, 5.0, -2.9, -4.1, 0.1, 2.5, -0.2, 0.8, 1.0, -4.9, 3.0, -4.1]
    line [10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0]
```

Lines in the chart, in order: growth, limit (10 %). Each point is one run on one machine. Differences between neighbouring points are not proven changes: a second run of the same build can differ by as much. The vertical axis of this chart does not start at zero.

## Empty window

Not a gate. The window with no repository: time to the first frame and idle footprint. Iteration 0 is the only run where this was all there was to measure.

| Run | Date | Empty window to first frame, from `main`: median (min to max), ms | Idle footprint of the empty window: median (min to max), MB |
|---|---|---|---|
| [Iteration 0](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md) | 2026-12-03 | 179.9 (156.8 to 182.8) | 59.4 (59.4 to 59.5) |
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | 172.2 (150.1 to 186.4) | 59.6 (59.6 to 59.7) |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 194.2 (187.7 to 256.0) | 60.8 (60.8 to 60.9) |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 184.0 (160.0 to 334.0) | 62.1 (61.9 to 62.4) |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 171.9 (161.1 to 192.3) | 62.1 (61.9 to 62.3) |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 204.8 (194.1 to 224.5) | 64.4 (63.4 to 64.5) |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 195.6 (166.2 to 212.0) | 61.7 (61.3 to 61.7) |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 226.0 (202.0 to 246.4) | 61.1 (61.0 to 61.2) |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 225.0 (175.6 to 266.0) | 63.8 (62.9 to 63.8) |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 200.4 (177.8 to 211.9) | 61.3 (61.3 to 61.7) |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 208.5 (188.9 to 243.4) | 61.4 (61.1 to 61.5) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 160.7 (145.9 to 169.7) | 61.4 (61.4 to 61.9) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 173.2 (162.7 to 202.8) | 61.9 (61.5 to 61.9) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 165.9 (146.0 to 198.6) | 61.1 (60.9 to 61.2) |

The empty-window figures are medians of the launches of each run. Each point is one run on one machine. Differences between neighbouring points are not proven changes: a second run of the same build can differ by as much.

## Frame times while scrolling

Recorded and never gated. Every frame interval of the 300 s scroll, pooled; percentiles are nearest rank, so each is a real frame. The display is 120 Hz, so one frame is 8.33 ms and 16.67 ms is two. A share of frames "over 8.33 ms" is not shown here: a perfect 120 Hz interval prints as 8.333 and counts as over the mark.

| Run | Date | Frames | Median (ms) | p95 (ms) | p99 (ms) | Longest (ms) | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | 34,044 | 8.3 | 13.7 | 18.5 | 129.4 | 640 (1.9 %) |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 35,411 | 8.3 | 9.7 | 15.8 | 42.9 | 253 (0.7 %) |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 35,935 | 8.3 | 8.4 | 8.8 | 25.9 | 23 (0.1 %) |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 35,767 | 8.3 | 8.8 | 11.5 | 34.4 | 127 (0.4 %) |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 35,659 | 8.3 | 10.0 | 13.3 | 33.3 | 100 (0.3 %) |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 35,824 | 8.3 | 8.6 | 10.8 | 38.1 | 57 (0.2 %) |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 35,228 | 8.3 | 10.6 | 15.5 | 51.1 | 184 (0.5 %) |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 34,777 | 8.3 | 12.5 | 16.6 | 33.4 | 270 (0.8 %) |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 35,849 | 8.3 | 8.5 | 10.8 | 47.4 | 52 (0.1 %) |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 35,456 | 8.3 | 10.6 | 14.6 | 33.2 | 126 (0.4 %) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 35,495 | 8.3 | 9.4 | 14.7 | 37.6 | 168 (0.5 %) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 35,357 | 8.3 | 10.0 | 15.3 | 38.3 | 191 (0.5 %) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 35,863 | 8.3 | 9.1 | 11.7 | 41.6 | 69 (0.2 %) |

```mermaid
xychart-beta
    title "Frame time while scrolling (ms)"
    x-axis ["it1", "it2", "it2 fix a1", "it2 fix a2", "0.3.0", "0.4.0", "0.4.1", "0.5.0", "0.5.1", "0.6.0", "0.6.1", "0.6.1 base", "0.6.2"]
    y-axis "ms" 6 --> 21
    line [8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3, 8.3]
    line [13.7, 9.7, 8.4, 8.8, 10.0, 8.6, 10.6, 12.5, 8.5, 10.6, 9.4, 10.0, 9.1]
    line [18.5, 15.8, 8.8, 11.5, 13.3, 10.8, 15.5, 16.6, 10.8, 14.6, 14.7, 15.3, 11.7]
```

Lines in the chart, in order: median, p95, p99. Each point is one run on one machine. Differences between neighbouring points are not proven changes: a second run of the same build can differ by as much. The vertical axis of this chart does not start at zero.

From 0.6.1 a run also makes five scroll launches of 90 s, for the frame timing, because one launch varies by more than the effects being measured. Each figure below is taken per launch and shown as the median of the launches with the lowest and the highest in brackets. The table above stays the one 300 s launch, so that older and newer runs can be compared like for like, but not across the GPUI move of 0.6.2: the scroll-frame series starts again there, so the figures of 0.6.1 and earlier are not comparable with those of 0.6.2 and later (the maintainer's decision of 2027-01-01). A run's first median of the launches has no like-for-like figure before it: the 0.6.0 figures come from one launch. Runs that did not make the launches have no row here. "Over 8.33 ms" is a share of frames, and a perfect 120 Hz interval prints as 8.333 and counts as over the mark.

| Run | Date | Launches that count | Median (ms) | p95 (ms) | p99 (ms) | Longest (ms) | Over 8.33 ms (%) | Over 16.67 ms (%) |
|---|---|---|---|---|---|---|---|---|
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 5 of 5 | 8.3 (8.3 to 8.3) | 10.1 (9.9 to 10.3) | 15.5 (14.9 to 15.7) | 26.7 (24.8 to 104.3) | 53.8 (53.3 to 54.3) | 0.6 (0.5 to 0.7) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 5 of 5 | 8.3 (8.3 to 8.3) | 10.9 (10.6 to 11.2) | 16.1 (15.9 to 16.7) | 34.9 (26.2 to 53.5) | 53.5 (52.9 to 54.6) | 0.7 (0.7 to 1.0) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 5 of 5 | 8.3 (8.3 to 8.3) | 9.3 (9.2 to 9.4) | 13.1 (12.6 to 13.4) | 33.3 (24.8 to 36.7) | 53.4 (53.1 to 54.0) | 0.3 (0.3 to 0.3) |

## Diff

Recorded and never gated. Data set `synthetic-100k-diff`; five repetitions after one discarded. Medians. Runs from before the diff existed show a dash.

| Run | Date | Changed-file list, from Git (ms) | Line counts, from Git (ms) | List, from the cache (ms) | Click to rows, typical file (ms) | Click to rows, file at the limit (ms) | Click to "too large" panel (ms) | "Load anyway" to rows, 200,000 lines (ms) |
|---|---|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 16.0 | 84.4 | 2.1 | 32.3 | 44.2 | 24.3 | 69.7 |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 16.6 | 83.2 | 2.1 | 31.7 | 32.1 | 14.0 | 52.5 |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 16.0 | 81.2 | 2.1 | 31.7 | 31.7 | 14.0 | 52.6 |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 14.6 | 75.0 | 2.1 | 30.1 | 41.0 | 20.6 | 57.8 |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 15.5 | 77.5 | 2.1 | 31.4 | 41.6 | 24.7 | 62.8 |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 14.6 | 79.1 | 2.5 | 33.2 | 43.8 | 22.7 | 66.2 |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 14.4 | 79.2 | 2.1 | 29.9 | 44.0 | 20.4 | 59.1 |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 14.5 | 77.2 | 2.1 | 31.3 | 43.2 | 28.3 | 73.5 |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 14.6 | 77.1 | 2.1 | 29.5 | 43.8 | 27.1 | 71.2 |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 14.5 | 75.1 | 2.1 | 29.4 | 44.3 | 26.5 | 67.3 |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 14.7 | 77.6 | 2.1 | 28.0 | 44.4 | 25.6 | 65.8 |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 14.6 | 75.7 | 2.1 | 29.4 | 43.7 | 25.0 | 64.9 |

Memory around a large diff (200,000 lines a side opened and closed five times; `footprint` read after a 2 s rest). On this macOS the allocator does not return freed buffers, so the footprint after closing stays near the footprint with the diff open; see [Lessons](lessons.md).

| Run | Date | Before any diff (MB) | Diff open, first to last of 5 cycles (MB) | Diff closed, first to last of 5 cycles (MB) | Open, last against first | Closed, last against before |
|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 95.4 | 125.7 to 129.1 | 97.5 to 114.0 | +2.7 % | +19.5 % |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 98.5 | 137.1 to 147.6 | 137.0 to 147.6 | +7.7 % | +49.9 % |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 98.5 | 136.8 to 149.3 | 136.8 to 149.3 | +9.1 % | +51.6 % |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 100.4 | 137.7 to 130.7 | 137.7 to 130.6 | -5.1 % | +30.1 % |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 97.7 | 136.5 to 140.8 | 136.4 to 140.7 | +3.1 % | +44.1 % |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 99.4 | 138.1 to 153.2 | 138.1 to 153.2 | +11.0 % | +54.1 % |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 99.8 | 138.4 to 147.8 | 138.4 to 147.8 | +6.8 % | +48.1 % |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 80.2 | 136.0 to 144.9 | 136.0 to 144.9 | +6.5 % | +80.5 % |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 82.2 | 121.4 to 141.2 | 121.4 to 141.2 | +16.3 % | +71.8 % |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 81.9 | 137.9 to 144.0 | 137.9 to 144.0 | +4.5 % | +75.9 % |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 98.4 | 138.0 to 141.1 | 137.9 to 141.1 | +2.3 % | +43.4 % |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 96.5 | 135.5 to 142.8 | 135.5 to 142.8 | +5.4 % | +47.9 % |

## Automatic refresh

Recorded and never gated. Iteration 3 ran these in a separate recorded-only run after its gate run, so that row links to that run.

| Run | Date | Change on disk to the view: median (min to max), ms | To the state, median (ms) | Idle processor, watcher on, median (% of one core) |
|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - |
| [0.3.0, recorded only](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md) | 2026-12-09 | 313.2 (255.8 to 314.2) | 307.1 | 0.02 |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 348.1 (338.2 to 352.2) | 338.9 | 0.02 |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 322.7 (312.3 to 335.6) | 318.8 | 0.02 |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 342.8 (316.1 to 364.5) | 338.8 | 0.00 |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 316.0 (298.1 to 326.4) | 308.5 | 0.00 |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 347.2 (297.4 to 357.1) | 338.1 | 0.02 |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 335.0 (331.4 to 340.0) | 328.2 | 0.00 |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 344.6 (316.0 to 349.1) | 335.9 | 0.00 |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 342.9 (312.0 to 355.9) | 335.2 | 0.00 |

The ahead and behind counts (not applicable on the plain data set, which has no upstream branches) are in the refs data set table below.

## Search, tabs and restored tabs

Recorded and never gated; from iteration 4. Search time is paced by the frames (one slice of about half a millisecond per frame), so it is the time a user waits, not processor time. The three tabs are three full 100,000-commit histories, the worst case.

| Run | Date | "the": median (min to max), ms | Matches of "the" | "zzqx" (no match), median (ms) | Slices for "the" |
|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - | - |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 148.1 (106.3 to 176.9) | 28,825 | 41.6 | 18 |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 151.6 (73.0 to 216.9) | 28,825 | 28.7 | 18 |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 187.1 (135.2 to 218.7) | 28,825 | 41.5 | 23 |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 161.2 (120.5 to 221.1) | 28,825 | 33.2 | 18 |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 202.2 (153.2 to 232.7) | 28,825 | 36.7 | 24 |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 199.0 (165.1 to 230.8) | 28,825 | 41.6 | 20 |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 205.7 (163.9 to 251.6) | 28,825 | 41.0 | 21 |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 185.5 (132.2 to 208.7) | 28,825 | 34.3 | 22 |

| Run | Date | Three tabs idle: median (MB) | Worst of 3 (MB) | Opening the two other tabs, median (ms) | First rows with three restored tabs: median (min to max), ms |
|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - | - |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 104.2 | 120.4 | 1488.4 | 227.4 (198.6 to 231.9) |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 104.3 | 124.3 | 1637.7 | 215.4 (201.5 to 244.0) |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 106.8 | 106.8 | 1722.0 | 256.5 (208.3 to 297.6) |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 120.5 | 120.9 | 1898.7 | 229.9 (190.6 to 246.4) |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 106.8 | 122.9 | 1775.4 | 238.7 (204.3 to 251.6) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 107.0 | 107.5 | 1726.4 | 200.1 (194.1 to 210.6) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 107.1 | 107.2 | 1733.1 | 197.6 (179.9 to 229.3) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 121.7 | 121.8 | 1354.7 | 194.0 (186.1 to 227.3) |

## File history and blame

Recorded and never gated; from iteration 5. The long file `src/graph/layout.rs` (4,985 lines, 2,040 commits). The first blame result includes a deliberate 200 ms wait before blame starts. The blame runs alone, after the history list is complete.

| Run | Date | First history entry (ms) | Full history list (ms) | Text of the file (ms) | First blame result (ms) | Complete blame (ms) | Idle with history open: median (min to max), MB | Lane-colour lookup of the blamed commits: median (min to max), ms |
|---|---|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - | - | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - | - | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - | - | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - | - | - | - | - |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | - | - | - | - | - | - | - |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | - | - | - | - | - | - | - |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 51.0 | 382.5 | 51.7 | 333.8 | 1219.1 | 103.3 (102.9 to 106.7) | - |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 52.1 | 388.2 | 51.6 | 322.9 | 1223.4 | 100.5 (100.3 to 103.7) | - |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 49.5 | 388.4 | 51.7 | 342.7 | 1242.6 | 100.3 (100.3 to 100.8) | 9.2 (5.6 to 10.8) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 46.2 | 375.3 | 51.7 | 309.1 | 1207.6 | 100.6 (100.4 to 101.0) | 8.8 (7.8 to 9.3) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 48.4 | 385.5 | 51.8 | 317.4 | 1217.6 | 100.5 (83.8 to 100.7) | 9.8 (5.8 to 10.0) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 48.8 | 381.5 | 51.4 | 317.1 | 1208.8 | 98.3 (98.3 to 98.5) | 9.2 (6.0 to 9.4) |

## Hide, solo and show all

Recorded and never gated; from iteration 6. One local branch of the 100,000-commit dataset (the one whose hide removes the most rows), each step timed from the call to the end of the next frame presented with the new rows. Few rows leave the graph: most commits are reached by `HEAD` or a tag, which stay shown, so the figures are the cost of working out the rows shown again.

| Run | Date | Hide: median (min to max), ms | Solo: median (min to max), ms | Show all after a hide: median (min to max), ms | Show all after a solo: median (min to max), ms |
|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - | - |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | - | - | - | - |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | - | - | - | - |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | - | - | - | - |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | - | - | - | - |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 37.6 (32.9 to 45.9) | 39.6 (21.2 to 53.2) | 11.5 (4.5 to 18.6) | 22.4 (7.2 to 33.0) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 37.8 (24.6 to 42.2) | 39.5 (28.1 to 50.9) | 12.1 (4.2 to 15.5) | 17.3 (7.0 to 28.5) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 36.3 (27.7 to 45.2) | 41.8 (24.7 to 48.6) | 13.4 (9.1 to 16.8) | 22.6 (11.8 to 25.5) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 37.0 (23.9 to 45.3) | 39.3 (25.9 to 48.7) | 11.4 (4.6 to 14.9) | 18.8 (11.4 to 25.3) |

| Run | Date | Branch | Rows removed by its hide | Rows shown, a branch soloed | Rows in all | Idle with a branch soloed: median (min to max), MB |
|---|---|---|---|---|---|---|
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | - | - | - | - | - |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | - | - | - | - | - |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | - | - | - | - | - |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | - | - | - | - | - |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | - | - | - | - | - |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | - | - | - | - | - |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | - | - | - | - | - |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | - | - | - | - | - |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | - | - | - | - | - |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | `feature/gm-13670-palette` | 35 | 99,087 | 100,000 | 82.2 (81.9 to 82.3) |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | `feature/gm-13670-palette` | 35 | 99,087 | 100,000 | 82.5 (82.2 to 82.5) |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | `feature/gm-13670-palette` | 35 | 99,087 | 100,000 | 82.0 (81.9 to 82.2) |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | `feature/gm-13670-palette` | 35 | 99,087 | 100,000 | 97.0 (97.0 to 97.1) |

## Window buffers

Recorded and never gated; from iteration 5. IOSurface is the part of the footprint that holds the window's drawables: 33.3 MB is two drawables (low level), 49.9 MB is three (high level). A run can sit on either level with no change in the program.

| Run | Group of runs | Footprint, median (MB) | IOSurface (MB) | Drawables | Level |
|---|---|---|---|---|---|
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | Idle, empty window | 63.8 | 33.3 | 2 | low |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 80.8 | 33.3 | 2 | low |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | Idle, three tabs | 106.8 | 33.3 | 2 | low |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | Idle, history and blame open | 103.3 | 49.9 | 3 | high |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | Idle, empty window | 61.3 | 33.3 | 2 | low |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 78.4 | 33.3 | 2 | low |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | Idle, three tabs | 120.5 | 49.9 | 3 | high |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | Idle, history and blame open | 100.5 | 49.9 | 3 | high |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | Idle, empty window | 61.4 | 33.3 | 2 | low |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 79.3 | 33.3 | 2 | low |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | Idle, three tabs | 106.8 | 33.3/49.9 | 2/3 | high/low |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | Idle, history and blame open | 100.3 | 49.9 | 3 | high |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | Idle, a branch soloed | 82.2 | 33.3 | 2 | low |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | Idle, empty window | 61.4 | 33.3 | 2 | low |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 79.8 | 33.3 | 2 | low |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | Idle, three tabs | 107.0 | 33.3 | 2 | low |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | Idle, history and blame open | 100.6 | 49.9 | 3 | high |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | Idle, a branch soloed | 82.5 | 33.3 | 2 | low |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | Idle, empty window | 61.9 | 33.3 | 2 | low |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 79.1 | 33.3 | 2 | low |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | Idle, three tabs | 107.1 | 33.3 | 2 | low |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | Idle, history and blame open | 100.5 | 33.3/49.9 | 2/3 | high/low |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | Idle, a branch soloed | 82.0 | 33.3 | 2 | low |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | Idle, empty window | 61.1 | 33.3 | 2 | low |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | Idle, 100,000-commit repository (the memory gate) | 93.9 | 49.9 | 3 | high |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | Idle, three tabs | 121.7 | 49.9 | 3 | high |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | Idle, history and blame open | 98.3 | 49.9 | 3 | high |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | Idle, a branch soloed | 97.0 | 49.9 | 3 | high |

## The refs data set (recorded, not gated)

The same 100,000 commits with 500 local branches, 500 tags, two remotes and 5 stashes. Its gates show the status RECORDED, so it never counts as a gate attempt.

| Run | Date | First rows, median (ms) | Worst (ms) | Idle, median (MB) | Worst (MB) | Growth after 5 min |
|---|---|---|---|---|---|---|
| [0.3.0, refs data set](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md) | 2026-12-09 | 235 | 245 | 84.8 | 85.0 | -1.8 % |

| Run | Date | Local branches with an upstream | Step time, median (ms) | Mode |
|---|---|---|---|---|
| [0.3.0, recorded only](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md) | 2026-12-09 | 0 | not applicable (no branch has an upstream) | - |
| [0.3.0, recorded only, refs data set](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.md) | 2026-12-09 | 400 | 539.7 | checked-out-only |
<!-- results-tables:end -->
