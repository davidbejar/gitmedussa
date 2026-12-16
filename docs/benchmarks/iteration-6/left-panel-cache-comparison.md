# Iteration 6: the left panel cache, measured on the real window

This page records one comparison made on 2026-12-16 and its verdict. It belongs to [the outcome of iteration 6](../../project/iterations/iteration-6.md). It is not a gate run and it is not one of the official runs of this folder. There is no raw data here: the figures below are the per-launch results.

## The question

The maintainer allowed the left panel to be cached as a view, not rebuilt on every graph scroll frame, and said to drop it if there was no relevant improvement. The cache was built, reviewed twice and merged as `72f0b25f`.

- **Headless measure:** a scrolled frame at 1280 points wide with the left panel open took 0.562 ms without the cache and 0.440 ms with it, and made 2,338 allocations without it against 1,475 with it.
- **On the real window**, one launch per build could not tell the builds apart: the official runs (ii) of `72f0b25f` and (iii) of `ad09fdea` (same product code) differ from each other by 1.4 ms at p95 (9.1 against 10.5 ms), about as much as run (ii) differs from run (i) of `0db89f31`, which has no cache (1.5 ms). Run (iii) was disturbed by other work on the machine (see the outcome page).

## Method

- Two builds: **A** is `76d06be3`, without the cache. **B** is `72f0b25f`, with it.
- Five scroll launches of each, 90 seconds each, alternating A, B, A, B and so on, on the real window (1280 by 800 points, 120 Hz).
- The machine was not idle: the load average was 2.5 to 4.6, from other programs. That affects every launch, and a single launch (B3) was elevated throughout.
- Frame times are those of the scroll launch. One frame is 8.33 ms at 120 Hz.

## The rule, fixed before measuring

The cache counts as a measurable gain only if it wins at least 4 of the 5 pairs on the share of frames over 9.5 ms, **and** has the lower median p95.

## Results per launch

| Launch | Frames | p95 (ms) | p99 (ms) | Over 9.5 ms (%) | Over 16.67 ms (%) |
|---|---|---|---|---|---|
| A1 | 10,712 | 9.365 | 11.873 | 4.51 | 0.196 |
| A2 | 10,679 | 9.310 | 12.513 | 4.45 | 0.272 |
| A3 | 10,733 | 9.392 | 11.642 | 4.53 | 0.112 |
| A4 | 10,724 | 9.196 | 11.157 | 3.88 | 0.168 |
| A5 | 10,714 | 9.416 | 12.313 | 4.72 | 0.196 |
| B1 | 10,710 | 9.648 | 12.832 | 5.41 | 0.196 |
| B2 | 10,705 | 9.492 | 12.931 | 4.95 | 0.290 |
| B3 | 10,612 | 10.329 | 14.182 | 9.49 | 0.179 |
| B4 | 10,707 | 9.733 | 12.538 | 5.77 | 0.131 |
| B5 | 10,677 | 9.653 | 13.591 | 5.46 | 0.253 |

Medians of the five launches, with the range in brackets:

| Figure | Without the cache (A) | With the cache (B) |
|---|---|---|
| p95 (ms) | 9.365 [9.196 to 9.416] | 9.653 [9.492 to 10.329] |
| p99 (ms) | 11.873 [11.157 to 12.513] | 12.931 [12.538 to 14.182] |
| Frames over 9.5 ms | 4.51 % [3.88 to 4.72] | 5.46 % [4.95 to 9.49] |
| Frames over 16.67 ms | 0.196 % | 0.196 % |
| Median frame (ms) | 8.335 | 8.335 |

The empty window's idle footprint in the same comparison was 63.7 and 63.2 MB without the cache and 63.3 and 63.9 MB with it: no difference.

## Verdict

The cache won **0 of 5 pairs** on the share over 9.5 ms, and its median p95 was higher. By the rule: **no measurable gain.** The cache was slightly worse. The cause is not explained. Launch B3 was elevated throughout; without it the verdict is the same.

## Decision

By the maintainer's rule the cache was **dropped**. The merge was reverted (`12a4c281`). The work stays on the branch `it6/left-panel-cache` (head `337dcd19`), with its tests: 14 behaviour tests of the left panel, and a fix that reports the branches in view at the end of a frame.

## Limits

- Five launches a build, on a machine with other programs running. The p95 values of the two builds do not overlap, but the difference between the medians is small (0.29 ms).
- The comparison was made in one window size (1280 by 800 points). It says nothing about other sizes.
- It does not explain the gap between 0.5.1 and 0.6.0 in the scroll figures; see "Frame timing" in the outcome page.
