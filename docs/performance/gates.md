# Gates

The three pass-or-fail limits every iteration of gitMedussa must meet, how each is measured, what
happens when one is missed, and the record of every gate run so far. It is for a reader who wants
to know exactly what "it passed" means. The figures behind each run are on [Results](results.md);
how a run works is on [Method](method.md).

## The three gates

The data is the synthetic 100,000-commit repository (see [The test repository](dataset.md)). The
machine is the maintainer's MacBook Pro with an Apple M1 Pro. Limits are strict: a gate fails when
its worst figure is at or over the limit.

| Gate | Limit | What is measured | Why this limit |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms (300 ms until 2026-12-10) | From the launcher's clock to the end of the first frame that shows commit rows (`first_rows_since_launch_ms`). Ten launches after one discarded warm-up launch on the data set; every one must be under the limit, so the worst launch decides. | Maintainer's decision. The 300 ms was a pass mark of the toolkit probe of 2026-11-30; on 2026-12-10 the maintainer lifted it ("Lift to 350 ms"). |
| Idle memory | under 120 MB (100 MB until 2026-12-10) | The physical footprint of the process, from `/usr/bin/footprint`, read from outside 25 s after launch with the repository open and nothing happening. Three launches; every one must be under 120,000,000 bytes. | As above: the 100 MB was a probe pass mark; lifted on 2026-12-10 ("Lift to 120 MB now"). |
| Memory growth after five minutes of scrolling | under 10 % | One 300 s scroll of the 100,000-commit history. The footprint is read at 15 s and at 285 s; growth is (end minus start) divided by start. | A probe pass mark of 2026-11-30, unchanged. |

When the limits were lifted the maintainer wrote: "Probably for 100k repo, we should lift a bit
the gates, I am quite happy with the speed and memory footprint of the app so far." The records
give no further reason for any particular number, and this page does not invent one. The
[roadmap](../project/iteration-process.md#speed-gates-and-the-benchmark) states what the gates are for: speed outranks everything else in this project, so each
iteration is measured against fixed gates.

Some details that decide what a figure means:

- **Warm start only.** Before the gate launches, one launch of the same binary is thrown away,
  and one more on the data set, so the product and the repository are in the system's file cache.
  Cold starts (right after a reboot) are not measured.
- **The clock stops at the present call, not on the glass.** The first-rows time ends when the
  first frame with rows has been handed to the system; the pixels reach the display a few
  milliseconds later. See [Method](method.md#how-each-figure-is-measured).
- **"MB" is 1,000,000 bytes**, not 1,048,576: the stricter reading of "120 MB".
- **The footprint is the number the system charges to the process** (dirty, compressed and
  graphics memory included), not the resident size that `ps` shows, which misses compressed pages.
- **Idle memory has two levels.** The window holds two or three drawing buffers, and the third adds
  about 16.6 MB. The gate holds on both levels. See [Lessons](lessons.md#two-or-three-window-buffers).
- **Idle is not scrolling.** The idle figure (78.4 MB in 0.5.1) is read before any scrolling. The
  growth gate's two samples, taken while the list scrolls, were 107.0 MB and 107.8 MB in the same
  run.

### When the measurement is taken

At the end of each iteration, and of each fix round, once the work is merged into the iteration
branch. The main agent runs one script, `tools/bench/bench-mac.sh`, on the maintainer's Mac, and the
results are committed under `docs/benchmarks/`. There are no timing checks in CI: CI builds and
tests, and shared CI machines are too noisy to time anything.

### When a gate is not measured

A gate has three possible outcomes: PASS, FAIL, or NOT MEASURED with the reason. A missing figure is
never a pass.

- A gate is never passed on part of its runs. With fewer valid runs than planned it stays NOT
  MEASURED (a run already over the limit still fails it).
- A gate reads only runs on `synthetic-100k` whose commit count is exactly 100,000. A run with
  another count is NOT MEASURED, and never fails a gate either.
- An iteration passes when no gate fails and every gate is measured.
- A run counts as official only if it is not a quick test run, was not forced past a failed run
  condition, has every planned launch valid, and was made with a clean working tree. Otherwise
  the summary says why it is not official.

## The three-attempt rule

If a gate is missed, the iteration is retried. Each attempt is its own results folder
(`--attempt 1`, `2` or `3`; the script refuses any other number), and its summary records the
attempt number, the commit and the figures, so the attempts can be told apart. Failed attempts are
committed too.

After three failed attempts the figures become recorded, not gated, and the maintainer decides what
to do. No agent decides that for him.

## What happens on a failure

1. The run is committed as it is, with its verdict FAIL and the gate that failed.
2. The iteration is retried: the next attempt is made with `--attempt 2`, and what was tried is
   recorded with each attempt.
3. After attempt 3 the gate stops failing the iteration: its figures are recorded, and the
   maintainer decides.

The record is plain about one thing: **this path has never been used.** Every official gate run so
far passed on its first attempt, so the retry and the fall-back to "recorded, not gated" are
written down (the script enforces the attempt numbers 1 to 3), but they have not happened in
practice.

## The history of the gate runs

One row per official gate run, from the committed summaries (generated by
`tools/bench/results_tables.py`). The first-rows and idle columns give the worst launch against
the limit of that run's own summary. The refs data set row is recorded, not gated. Each point is one
run on one machine.

<!-- gate-history:start -->
| Run | Date | Attempt | First rows | Idle memory | Growth | Verdict |
|---|---|---|---|---|---|---|
| [Iteration 0](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md) | 2026-12-03 | 1 | NOT MEASURABLE YET | NOT MEASURABLE YET | NOT MEASURABLE YET | NOTHING GATED YET |
| [Iteration 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | 2026-12-04 | 1 | PASS: worst 238 ms of under 300 ms | PASS: worst 74.9 MB of under 100 MB | PASS: -0.8 % of under 10 % | PASS |
| [Iteration 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | 2026-12-05 | 1 | PASS: worst 229 ms of under 300 ms | PASS: worst 76.0 MB of under 100 MB | PASS: -0.3 % of under 10 % | PASS |
| [Iteration 2 fix round, attempt 1](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | 2026-12-05 | 1 | PASS: worst 266 ms of under 300 ms | PASS: worst 93.5 MB of under 100 MB | PASS: 5.0 % of under 10 % | PASS |
| [Iteration 2 fix round, attempt 2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | 2026-12-05 | 2 | PASS: worst 220 ms of under 300 ms | PASS: worst 93.8 MB of under 100 MB | PASS: -2.9 % of under 10 % | PASS |
| [0.3.0 (iteration 3)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | 2026-12-09 | 1 | PASS: worst 244 ms of under 300 ms | PASS: worst 80.5 MB of under 100 MB | PASS: -4.1 % of under 10 % | PASS |
| [0.3.0, refs data set](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md) | 2026-12-09 | 1 | RECORDED: worst 245 ms of under 300 ms | RECORDED: worst 85.0 MB of under 100 MB | RECORDED: -1.8 % of under 10 % | RECORDED, NOT GATED |
| [0.4.0 (iteration 4)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | 2026-12-10 | 1 | PASS: worst 225 ms of under 350 ms | PASS: worst 79.2 MB of under 120 MB | PASS: 0.1 % of under 10 % | PASS |
| [0.4.1 (iteration 4 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | 2026-12-11 | 1 | PASS: worst 279 ms of under 350 ms | PASS: worst 94.8 MB of under 120 MB | PASS: 2.5 % of under 10 % | PASS |
| [0.5.0 (iteration 5)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | 2026-12-12 | 1 | PASS: worst 263 ms of under 350 ms | PASS: worst 81.4 MB of under 120 MB | PASS: -0.2 % of under 10 % | PASS |
| [0.5.1 (iteration 5 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | 2026-12-13 | 1 | PASS: worst 242 ms of under 350 ms | PASS: worst 79.2 MB of under 120 MB | PASS: 0.8 % of under 10 % | PASS |
| [0.6.0 (iteration 6)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | 2026-12-15 | 1 | PASS: worst 273 ms of under 350 ms | PASS: worst 79.4 MB of under 120 MB | PASS: 1.0 % of under 10 % | PASS |
| [0.6.1 (iteration 6 fix round)](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | 2026-12-21 | 1 | PASS: worst 220 ms of under 350 ms | PASS: worst 80.1 MB of under 120 MB | PASS: -4.9 % of under 10 % | PASS |
| [0.6.1, baseline of round 0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | 2026-12-29 | 1 | PASS: worst 241 ms of under 350 ms | PASS: worst 79.7 MB of under 120 MB | PASS: 3.0 % of under 10 % | PASS |
| [0.6.2](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | 2026-12-30 | 1 | PASS: worst 228 ms of under 350 ms | PASS: worst 94.0 MB of under 120 MB | PASS: -4.1 % of under 10 % | PASS |
<!-- gate-history:end -->

What the history shows, and does not:

- **Iteration 0** was an empty window, so all three gates read NOT MEASURABLE YET (the label of
  that time; the committed files still say so). The figures recorded were the empty window's time
  to first frame and its idle memory, the baseline later runs are compared with.
- **Up to and including 0.5.1, all nine gate runs passed, and none was a retry after a miss.** There was no failed attempt, so
  there is no history of failed attempts to show.
- **The iteration 2 fix round has two attempts, both PASS.** The second was not a retry after a
  miss: it was run after review to settle anomalies in the first (the window was not the active one
  in some launches of attempt 1, and two scroll launches were discarded by the product's own
  watchdog), with the same code.
- **The closest calls on record**, against the limit in force at the time:
    - first rows 294.7 ms of 300 ms and idle memory 97.7 MB of 100 MB, both in the 0.3.1 driver run
      below (not an official run);
    - then, in official runs, first rows 266 ms of 300 ms (iteration 2 fix round, attempt 1) and idle
      memory 93.5 MB and 93.8 MB of 100 MB (attempts 1 and 2 of the same round). The idle readings
      were not explained then; they were later read as the high window-buffer level, which the
      summaries of that time did not record, so that reading is an inference.
- **The lift of the limits.** The maintainer lifted the first-rows limit to 350 ms and the idle limit
  to 120 MB on 2026-12-10, the same day as the 0.3.1 measurement below. The
  [iteration 3 fix round report](../project/iterations/fix-round-iteration-3.md) records that
  the 16 ms first-rows cost that measurement found (worst launches near the 300 ms limit) was accepted on 2026-12-10 and that the gate is 350 ms. The maintainer's words for the lift are that
  the limits should be lifted a bit for a 100,000-commit repository and that he is happy with the speed
  and memory so far; they do not mention the measurement. For the idle limit, the same report lists
  the margin in the same bullet as the lift: "The idle memory gate and the third drawable: were owed
  to iteration 4 (above); settled on 2026-12-10: the gate is lifted to 120 MB and package I moved to
  iteration 5. The idle margin at the high level is 2.3 MB (97.7 MB against 100 MB in the close-out
  gate run), tied to the third-drawable question." The bullet ties the 2.3 MB margin to the
  third-drawable question; it does not say that the margin was the reason for the lift, and the
  records state no reason beyond the maintainer's words above. Every run from 0.4.0 on would also have passed the old 300 ms and 100 MB limits
  (worst first-rows launch 279 ms in 0.4.1, worst idle launch 94.8 MB in 0.4.1).
- **0.3.1 (the iteration 3 fix round) was measured outside the script.** The round measured the
  gates with a driver that copies the script's launch, on 2026-12-10, in three blocks: first rows
  median 246.9 ms over 30 launches with a worst of 294.7 ms against a limit then of 300 ms; idle
  memory median 78.4 MB over 9 launches, range 77.9 to 97.7 MB against 100 MB; growth +0.17 %.
  The raw files were kept outside the repository, so this run has no summary here and is not an
  official attempt. It is recorded in the [iteration 3 fix round
  report](../project/iterations/fix-round-iteration-3.md). A comparison of the GPUI pin before and after the move, also by driver, is
  there too; it is not an official attempt either.
- **Pass or fail says nothing about speed between releases.** A gate is a floor, not a trend. The
  differences between neighbouring runs on [Results](results.md) are single runs on a Mac that was
  not always quiet.

## Recorded, but not gated

Everything else the benchmark measures is recorded beside the gates and never decides whether an
iteration passes. Each of these has its own section in a run's `summary.md`, planned apart from the
gate launches, so a failed or missing one is reported "NOT MEASURED" and never stops the gates. The
analysis tests check that gates, verdict and every other figure are the same with and without them.

| Figure | Since | Why it is not a gate |
|---|---|---|
| Frame times while scrolling | iteration 1 | The maintainer set the two frame-timing marks aside for GPUI on 2026-12-02. The summary shows the change from the previous run; nothing flags it automatically and it never fails an iteration. |
| Diff times and memory | iteration 2 | Planned as recorded-only in the iteration 2 plan. On test data whose lines are all alike. |
| Change on disk to the view, idle processor use, ahead and behind time | iteration 3 | The maintainer's decision of 2026-12-06. About 200 ms of the change-to-view time is the watcher's deliberate quiet period. |
| Search time, memory with three tabs, first rows with three restored tabs | iteration 4 | The maintainer's decision of 2026-12-10. Search time is paced by the frames, and the three-tab memory moves with the window-buffer level. |
| File history and blame times, idle memory with the history open | iteration 5 | The maintainer's decision 13 of 2026-12-11. |
| Hide, solo and show all times, idle memory with a branch soloed, lane-colour lookup of the blamed commits | iteration 6 | The maintainer's decision for iteration 6: the three gates stay as they are. |
| Window buffer (IOSurface) memory beside the idle footprint | iteration 5 | The maintainer's decision 12. It explains two idle levels; it does not measure the program. |
| The refs data set (500 branches, 500 tags, two remotes, 5 stashes) | iteration 3 | The maintainer's decision of 2026-12-06: the gates keep running on the plain data set. |

The records give the decision for each of these, not a separate reason, so the "why" column adds
only what the benchmark document itself says about the figure.

Next: how a run works, step by step, on [Method](method.md).
