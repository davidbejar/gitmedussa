# Lessons

What the measurements taught, as short stories with the figures and where they come from. It is for
a reader who wants to see that the benchmark found things, including things that were not
flattering, and what was done about them. Only what the records show is here; where the cause was
never established, the story says so.

## Two or three window buffers

**What was seen.** The official 0.4.1 run read an idle footprint of 94.5 MB with the repository open.
The run before it (0.4.0) had read 78.5 MB, and nothing in the program had changed in a way that
could explain 16 MB. Two earlier official runs had hinted at it: in the iteration 2 fix round one idle
launch in three read 93.5 MB and in the other attempt 93.8 MB, against 76.8 to 77.1 MB for the
others.

**What it turned out to be.** The idle footprint has two levels, about 74 to 78 MB and about 90 to
95 MB, from one launch to the next. The difference is one window drawable: an IOSurface of
16,646,144 bytes (2,560 x 1,600 pixels x 4 bytes, plus 262,144). GPUI, the interface library,
allows a macOS window up to three drawables; a low run holds two (33.3 MB of IOSurface), a high run
three (49.9 MB). `footprint` by category put the whole difference there.

- A start reaches three drawables by chance in a few launches, with no input; any scrolling takes the
  window to three, and in the tests it never went back down on its own (that test was run on the
  earlier GPUI version only).
- In a probe, setting the layer's maximum to two drawables took a window from three back to two
  within about two seconds, and the footprint fell from about 96 MB to about 79 MB. The drop was seen
  in one run only.
- The rate of high runs was not constant: 1 of 15 and 2 of 15 idle launches in the comparison of two
  GPUI versions, but 6 of 14 for each build in a later alternating check. Machine load did not change
  the rate in that check (3 of 6 runs were high with ten busy processes). What decides whether a run
  reaches three was not established.
- That later check ran the 0.4.0 and 0.4.1 builds alternately, 14 idle runs each, and found no
  difference between the builds. The official run's three high idle runs were read as three draws of
  the high level. That is an inference (chance, a few percent to under 10 %), not a measurement, and
  the research note says so.

**What was changed.** The benchmark, not the program. From 0.5.0 every idle reading gets a second
reading beside it, the `IOSurface` row of `footprint`, and the summary prints the number of
drawables and the level (`low` or `high`). The idle gate (under 120 MB) holds on both levels. The
fix for the memory itself, limiting a window to two drawables, was postponed twice (the maintainer's
decisions of 2026-12-10 and 2026-12-11); the evidence was prepared for the GPUI project and raised
upstream as
[a discussion](https://github.com/zed-industries/zed/discussions/68093). The full evidence, the
options and what is still unknown are in [the research note](../research/gpui-third-drawable.md).

**What 0.5.1 shows.** Idle with three 100,000-commit tabs read 106.8 MB in 0.5.0 (low level) and
120.5 MB in 0.5.1 (high level, 49.9 MB of IOSurface). The footprint rose 13.7 MB while the IOSurface
rose 16.6 MB, one drawable, so the rise is the window level, not more memory held by the program.
That is arithmetic on three launches, not a measurement of what the program uses. See
[Results](results.md#window-buffers) for the groups of runs on each level.

**What it means for reading the gate.** The 78.4 MB of 0.5.1 is the figure for a window that sits
on two drawables. A window that has been scrolled sits on three, and the footprint in the growth
gate's samples, taken during scrolling, was 107.0 and 107.8 MB. Both are inside the limit; neither
is "the" memory of the application.

## Allocations per frame, and the tests that bound them

**What was seen.** In the 0.5.1 fix round an independent count of the allocations of one full-window
redraw of the graph (500 commits, left panel open, test build) gave 2,715 in the wide layout, against
2,641 in 0.5.0. The side-panel work of the same round had added 72 (the panels' strips and collapse
controls, 2,641 to 2,713) and the graph's column edges 2 more. Behind that sat something older: the
painter of icons rebuilt each icon's path (stroke outline and curves) on every frame, which cost 257
allocations even in 0.5.0.

**What was changed.** Each icon's path is now built once per place and kept: a cache of two
generations of at most 128 paths (at most about 600 KB, normally 50 to 150 KB). An icon is its own
small element instead of a canvas with two boxed closures, and two panel click listeners that were
boxed twice are boxed once. Looks and behaviour are unchanged.

| Redraw, 500 commits | Wide layout | Compact layout |
|---|---|---|
| 0.5.0 | 2,641 | 1,965 |
| With the side panels' strips and controls | 2,713 | 2,036 |
| Plus the graph's column edges | 2,715 | 2,039 |
| After the fix round (left panel open) | 2,459 | 1,784 |
| After the fix round (left panel collapsed) | 2,230 | 1,555 |

The result is 182 allocations below 0.5.0 in the wide layout (181 in the compact one). In round
0.6.2 the move to a newer GPUI alone brought the same four figures of the fix round to 1,866, 1,348,
1,682 and 1,165 (wide and compact, left panel open, then collapsed), and the test's bounds with them.

**How it is held.** `crates/gitmedussa/tests/graph_alloc.rs` counts allocations on the test's own
thread with a counting allocator, and fails if one redraw costs more than the measured figure plus 5.
It also holds that twenty pointer moves resting on a column edge allocate a handful each (at most 6)
and so do not redraw the graph, while a move onto or off an edge redraws exactly once.
`crates/gitmedussa/tests/diff_alloc.rs` holds two things for the diff view: a frame that finds its
caches full allocates no more with word marks on than with them off, and an inline frame allocates
the same however many rows it merges. An earlier use of these tests: the first design of the graph's
edge strips, a child element and three listeners on each, raised the redraw from 2,641 to 2,697
allocations; the design was changed to one canvas for all the strips, which reads 2,643.

**What this does not show.**

- The counts are from a test build. They include GPUI's own work for the 30 or so rows in view, and
  test-only `debug_selector` strings that do not exist in the application.
- An allocation count is not a time. In the 0.5.1 run the scroll frame p95 and p99 were 8.5 and
  10.8 ms against 12.5 and 16.6 ms in 0.5.0, but that is one run against one run, both on a loaded
  machine, and the roadmap itself says the faster figures are not shown to be improvements made by
  the round.
- The bounds in `graph_alloc.rs` were set from measurement after the code, not as failing tests
  first. The cache and an equality test for the icon paths were written test first. A frame in which
  every icon misses the cache (more than about 130 icons at once) rebuilds some paths, as before.

## The allocator does not give memory back after a large diff

**What was seen.** Opening a 200,000-line diff and closing it leaves the process footprint high. In
the iteration 2 official run, the footprint before any diff was 95.4 MB, 122.1 to 129.6 MB with the
diff open, and 97.5, 122.2, 115.4, 122.8 and 114.0 MB after closing it five times. In 0.5.1 the
five cycles read 136.0 to 144.9 MB open, and the first and last readings with the diff closed were
the same (136.0 and 144.9 MB), with the middle readings within 0.1 MB of the open ones
(`git` child processes: 3 with the diff open, 1 after closing).

**What it is.** The live heap does return. Measured with a counting allocator in tests, it read 5.1,
43.6 and 5.1 MB over cycles; the footprint does not follow, because on macOS the allocator keeps
freed buffers that grew by reallocation. A review with the real worker on a 200,000-line file
measured 27.1 MB before any diff and about 15, 22 and 26.5 MB above that after successive cycles,
then flat.

**What was decided.** On 2026-12-09 the maintainer decided that it stays a known issue and nothing
is built: about 48 MB are kept on macOS after a 200,000-line diff. Only an arena, or mapping buffers
of 64 KiB and more, would return it at once. Windows was not measured; the assumption that it is
smaller is written down as an assumption in the architecture decisions.

**What the benchmark learned from it.** Memory around a diff is judged by comparing the cycles
against each other (last open against first open, last closed against first closed), not "closed
against before". The "before" reading was 80.2 MB in 0.5.1 and 95 to 100 MB in the earlier runs. The
diff run did not record the window-buffer level, so whether the level explains the gap is not
established; the "closed against before" column on [Results](results.md#diff) should not be compared
between runs.

## One long-lived Git process, and what a spawn costs

**What was measured first.** Before the architecture was chosen, a throwaway program, `git-cost`,
timed what starting `git` costs and what a kept-open process costs, on a 100,000-commit repository.
On a Mac under load a spawn took about 16 ms at the median and a request to one running
`git cat-file --batch` took about 0.01 ms. On the shared CI runners (one run, indicative only; the
shared virtual machines are not a measurement of a physical PC) a spawn took 9.3 ms on macOS arm64,
34.2 ms on Windows x64 and 45.9 ms on Windows ARM64, and a batch request 0.036 to 0.048 ms on all
three.

**What was decided.** Reads go through long-lived `git` processes; writes start `git` each time (the
decision of 2026-12-03, refined on 2026-12-04: the long-lived process is built in iteration 2 with
its first user, commit details and diffs). Iteration 1 reads the history with one streaming `git`
run per load. Details are in [The Git process](../architecture/git-process.md).

**What the product benchmark shows.** The diff run records the cost where it is felt: from selecting
a commit to its changed-file list, 14.5 ms read from Git and 2.1 ms from the worker's cache (0.5.1),
and the processes counted at each step. One thing did not follow the plan: the changed-file list
still uses short `git` runs, two per commit, because the long-lived form has no end-of-reply mark;
file contents go through the long-lived process.

**Limits.** The Windows figures are from CI runners. Nothing on Windows was measured in the
product, and whether Microsoft Defender was active on the runners was not checked.

## The commit-graph file

The same spike showed what Git's commit-graph file is worth: streaming the whole ordered history of
a 93,000-commit repository took about 98 ms with it and 561 ms without it (median of 5 runs each), on a loaded Mac. In the
iteration 2 fix round a package measured the product's first rows at 100,000 commits: 92 ms with the
file and 567 ms without (medians of 5, generated repositories with 50 branches; the raw data was not
kept, so these cannot be re-checked from the repository). At 1,000 commits there was no difference.
That is why the benchmark checks that the data set has the file before every run, and why the
application shows a hint, with the command to create it, when a repository has no commit-graph file
and at least 10,000 commits have loaded. gitMedussa never runs that command itself.

## Some figures measure a design choice

Reading the recorded figures taught a rule: look at what a number contains before comparing it.

- **Search** settles in a median of 161.2 ms for the common word "the" in 0.5.1, but the search runs
  one slice of about half a millisecond per frame, so the time is mostly the number of slices times
  the frame interval: 18 slices, about 9 ms each at 120 Hz. It is the time a user waits for the
  count, not processor time, and it would not change if the scan itself got a little faster.
- **Change on disk to the view** is 316.0 ms in 0.5.1, of which about 200 ms is the watcher's quiet
  period by design (a change is passed on only after nothing has changed for 200 ms).
- **The first blame result** (322.9 ms) includes a 200 ms wait the product always makes after a file
  is shown, so that a selection can settle first.
- **The blame runs alone** in the benchmark, after the history list is complete; a user who opens
  "File blame" from the menu starts both at once, so the figure is not that case.

## Measure first, then decide

- **Batch size (no change).** The history loads in batches of 4,096 commits after the first. In the
  iteration 3 fix round batches of 4,096, 1,024, 512 and 256 were compared (first rows 221, 213 and
  214 ms for the first three, a difference under 10 ms; smaller batches did not lower the memory,
  and their peak was higher: about 103 to 105 MB against 86.1 MB). The baseline's own idle level
  was bimodal, which was later traced to the window buffers, so the memory part of that comparison
  says little. The code was not changed. The raw files were kept outside the repository.
- **Ahead and behind counts (changed).** On the refs data set (400 branches with an upstream) the full count
  took a median of 1,306 ms under a load average of 19 to 38, about 4 ms per branch that differs
  from its upstream. The maintainer chose "batches, parallel, cache"; the package's own figures were
  the first batch in 128 to 154 ms and all counts in 421 to 463 ms, and one Git process on an idle
  refresh. The 0.3.0 benchmark run, made before that change, recorded a step of 539.7 ms and the
  mode `checked-out-only`, the fallback to the checked-out branch when the full count passes its
  500 ms budget. The budget was replaced by a 3 s safety net in the fix round. Those are the
  figures the records hold; no later benchmark run on the refs data set exists to compare.

## Gates with little room

When a gate has little room, the record says so, and the limit is the maintainer's to move.

- The measurement of the 0.3.1 round had a worst first-rows launch of 294.7 ms against a limit of
  300 ms, a median 15.9 ms higher than the build before it. A likely explanation, not a measured
  one: the right panel now starts collapsed, so the centre is wider and more message text is shaped
  on the first frame. The maintainer accepted it ("Frankly 16ms are not something a human notices,
  not worth bothering") and on 2026-12-10 lifted the first-rows limit to 350 ms and the idle limit to
  120 MB.
- The idle memory at the high window-buffer level reached 97.7 MB once, 2.3 MB under the old limit
  of 100 MB.
- The start-up slowdown of iteration 2 (4.9 to 12.8 % over iteration 1) was not investigated; the
  load average at the start of that run was 24.38.

## What the runs taught about measuring

- **A run can be spoiled by the machine, not the code.** In attempt 1 of the iteration 2 fix round the
  application's window was not the active one in four launches, and two scroll launches were ended
  by the product's own watchdog: GPUI draws only while the window is visible. Attempt 2, with the
  same code and the window active throughout, read first rows at a worst of 220 ms against 266 ms.
  The benchmark now records whether the window was active and reports a run with a window problem,
  leaving its frames out of the frame figures.
- **Load is not a run condition.** Every official run started with a one-minute load average of at
  least 5 (see the index on [Results](results.md)). The 0.5.1 run's record names the load, and the roadmap
  says plainly that the comparison with 0.5.0 is one run against one run, both under load.
- **A result that is not repeated is a result with one sample.** The scroll launch of 0.5.0 read
  first rows of 280.6 ms against 209.2 ms in 0.4.1, in a run on a loaded machine that was not
  repeated. The ten gated first-rows launches of the same run were unchanged. No cause is claimed.

Back to the start of this part: [Performance overview](overview.md).
