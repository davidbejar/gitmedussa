# Benchmark shaders-aot, attempt 1

**Result: PASS.** Official run.

Started 2026-12-31T14:49:09Z (UTC), commit `6993b3468e`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms from launch | PASS | max 236 ms, median 198 ms, of 10 runs | every warm run must be under 350 ms (ms since launch, first rows presented) |
| Idle memory | under 120 MB (120,000,000 bytes) | PASS | max 93.3 MB, median 93.2 MB, of 3 runs | every idle run must be under 120,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -1.8 % (106.7 MB to 104.8 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 164.7 | 154.6 | 174.0 | 10 |
| From the launcher's clock | 170.4 | 161.1 | 179.3 | 10 |
| Launch to `main` (process start-up) | 5.9 | 5.2 | 6.5 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 60.0 | 60.0 | 60.2 | 3 |
| Resident size (`ps`) | 85.2 | 85.0 | 85.2 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 198.4 | 187.5 | - |
| idle@synthetic-100k | 3 | - | - | 93.2 |
| scroll@synthetic-100k | 1 | 187.9 | 182.1 | - |

### Window buffers (IOSurface), recorded, not gated

The part of the memory that is window drawables, read with `/usr/bin/footprint` (category `IOSurface`,
dirty bytes) just after the idle footprint of the same run. A window holds two drawables (the low level) or
three (the high level); one is the window's pixels times 4 bytes plus 262,144 bytes
(`docs/research/gpui-third-drawable.md`). So two runs can differ by one drawable
with no change in the program. The memory gate reads the footprint at either level. Megabytes (1 MB = 1,000,000 bytes).

| Run | Footprint (MB) | IOSurface (MB) | Regions | Drawables | Level |
|---|---|---|---|---|---|
| idle-01 | 60.0 | 33.3 | 5 | 2 | low |
| idle-02 | 60.0 | 33.3 | 5 | 2 | low |
| idle-03 | 60.2 | 33.3 | 5 | 2 | low |
| idle-repo-01 | 93.3 | 49.9 | 5 | 3 | high |
| idle-repo-02 | 93.1 | 49.9 | 5 | 3 | high |
| idle-repo-03 | 93.2 | 49.9 | 5 | 3 | high |
| idle-tabs-01 | 121.4 | 49.9 | 5 | 3 | high |
| idle-tabs-02 | 121.1 | 49.9 | 5 | 3 | high |
| idle-tabs-03 | 121.9 | 49.9 | 5 | 3 | high |
| history-01 | 98.3 | 49.9 | 5 | 3 | high |
| history-02 | 97.9 | 49.9 | 5 | 3 | high |
| history-03 | 97.9 | 49.9 | 5 | 3 | high |
| hide-solo-01 | 96.6 | 49.9 | 5 | 3 | high |
| hide-solo-02 | 96.8 | 49.9 | 5 | 3 | high |
| hide-solo-03 | 96.5 | 49.9 | 5 | 3 | high |

idle-01, idle-02, idle-03 report no window size, so they take the size the other runs report.

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35932 | 8.3 | 8.8 | 10.6 | 33.3 | 19206 (53.5 %) | 41 (0.1 %) |

### Frame timing of the 90-second scroll launches (median of 5 of 5)

Recorded, never gated (fix round 0.6.1, ADR-0131). The table above is the one 300-second scroll launch (row `scroll@synthetic-100k`):
every frame of that launch pooled, the same figures as in the results of earlier runs, so older and newer runs can still
be compared like for like. This section is the 5 scroll launches of 90 seconds each that the run makes beside it. Each
figure is taken per launch, and the table gives the **median of the launches**, with the lowest and the highest
beside it so that the spread is visible.
None of it changes a gate, the verdict or whether the run is official.

| Figure | Median of launches | Lowest | Highest | Launches |
|---|---|---|---|---|
| Frame interval, median (ms) | 8.3 | 8.3 | 8.3 | 5 |
| Frame interval, p95 (ms) | 9.1 | 9.0 | 9.2 | 5 |
| Frame interval, p99 (ms) | 12.0 | 11.2 | 13.0 | 5 |
| Frame interval, longest (ms) | 34.4 | 24.7 | 67.9 | 5 |
| Frames over 8.33 ms (%) | 54.0 | 53.5 | 54.5 | 5 |
| Frames over 16.67 ms (%) | 0.2 | 0.2 | 0.4 | 5 |
| First rows since launch (ms) | 199.0 | 189.9 | 204.5 | 5 |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 14.7 | 14.6 | 17.9 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 77.4 | 75.1 | 81.4 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.5 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.5 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 16.2 | 13.2 | 23.3 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 16.5 | 13.5 | 23.5 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 31.8 | 27.4 | 33.4 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 43.7 | 35.5 | 44.2 | 5 |
| Forced file: click to the "too large" panel | 28.9 | 24.5 | 31.4 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 69.3 | 65.4 | 81.6 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 96.6 | 134.9, 138.1, 138.1, 138.1, 138.2 | 134.9, 138.1, 138.1, 138.1, 138.1 | +2.4 % | +2.4 % | +43.0 % |
| Resident size (`ps`) | 109.3 | 147.8, 151.1, 151.1, 151.0, 151.1 | 147.8, 151.0, 151.0, 151.0, 151.1 | +2.2 % | +2.2 % | +38.2 % |

`git` child processes of the product: 2 before any diff; with the diff open 4, 4, 4, 4, 4; after closing 2, 2, 2, 2, 2.
The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.
A figure shown as - was not readable on the machine.

## Speed measurements (RECORDED, NOT GATED)

The time from a change on disk to the view, the idle processor use with the watcher on, and the time for
the ahead and behind counts. Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict,
the exit code or whether the run is official. Each is read from launches planned under `recorded_plan`.

### Change on disk to the view

A new file is made in a throwaway copy of the data set by the script; the product has the repository open with
the watcher on. Milliseconds from the moment before the file was made to the state seen, and to the end of the
frame that drew it. 5 timed repetitions after 1 discarded (0 dropped as unusable).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Change to the view showing it | 336.0 | 296.6 | 339.2 | 5 |
| Change to the state (before the frame) | 328.5 | 289.6 | 335.0 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.00 | 0.00 | 0.00 | 2 |
| Seconds between the two readings | 30.0 | 29.9 | 30.2 | 2 |
| Percent of one core | 0.00 | 0.00 | 0.00 | 2 |

### Ahead and behind counts

NOT APPLICABLE: no local branch has an upstream on this data set, so there are no ahead and behind counts to time

## Search, tabs and restored tabs (RECORDED, NOT GATED)

Three figures the maintainer asked to record from iteration 4 without a gate (decision of 2026-12-10).
Nothing here changes a gate, the verdict, the exit code or whether the run is official. A figure that could
not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

### Search time on the whole history (RECORDED, NOT GATED)

From the query being set to the search having caught up with all 100,000 loaded commits, in the real window (the frames drive the search). 5 timed repetitions after 1 discarded, in each of 3 launches, pooled.

The time is paced by the frames: the search runs one slice of about half a millisecond in each frame, so the figure is mostly the number of slices times the frame interval. It is the time a user waits for the count to settle, not processor time. Slices: the median over the launches, of the last repetition of each.

| Query | Matches | Median | Min | Max | Samples | Slices |
|---|---|---|---|---|---|---|
| `the` (common word) | 28,825 | 174.1 | 141.1 | 211.3 | 15 | 19 |
| `zzqx` (matches nothing) | 0 | 35.5 | 23.1 | 46.7 | 15 | 4 |

### Idle memory with three tabs open (RECORDED, NOT GATED)

Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused), idle for 35 s, the physical footprint read with `/usr/bin/footprint` 30 s after launch. Megabytes (1 MB = 1,000,000 bytes).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint | 121.4 | 121.1 | 121.9 | 3 |
| Resident size | 133.3 | 132.9 | 133.8 | 3 |
| Time to open and load the two other tabs | 1748.2 | 1342.1 | 1808.3 | 3 |

### First rows with restored tabs (RECORDED, NOT GATED)

The window starts from a saved session of 3 tabs (copies of the data set) with the 100,000-commit repository as the active tab; measured as the first rows gate is (launcher's clock to the first frame with rows). 1 tab(s) loaded at that point.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First rows since launch | 189.6 | 172.7 | 202.2 | 10 |
| First rows since the first statement of `main` | 184.0 | 166.7 | 196.6 | 10 |

## File history and blame (RECORDED, NOT GATED)

Five figures the maintainer decided to record from iteration 5 without a gate (decision 13): four times and the idle
memory with the history open. Nothing here changes a gate, the verdict, the exit code or whether the run is official.
A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

The file is `src/graph/layout.rs` of the dataset (2,040 entries in its history across the rename, 4,985 lines). The product opens its history at the commit `HEAD` names, on the Diff side, then asks for the File side with "Show blame" on and both switches off, in the real window with the installed `git`. Milliseconds, from the request to the end of the frame that shows the point; 3 launch(es), one figure of each in each.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First history entry (open request to the first entry shown) | 44.3 | 43.7 | 47.6 | 3 |
| Full history list (open request to the end of the list shown) | 381.1 | 377.1 | 381.8 | 3 |
| Text of the file (File side request to the text shown) | 51.7 | 51.2 | 51.8 | 3 |
| First blame result (File side request to the first result shown) | 309.6 | 308.8 | 317.4 | 3 |
| Complete blame (File side request to every line blamed and shown) | 1201.2 | 1200.2 | 1408.9 | 3 |

The first blame result includes the product's own wait of 200 ms after a file is shown before it starts the blame (a selection settles first).

### Lane-colour lookup of the blamed commits (RECORDED, NOT GATED)

The File view colours the bands of its blame gutter with the lane the graph draws each blamed commit in. After the blame is
complete (and after the idle stretch, so that the figures above and the memory are what they were) the run times one full
lane-colour lookup: the call the view makes through its lane lookup (`GraphView::lane_colours_of`), asked once for the
1,538 distinct commits of the blame, over a graph of 100,000 rows; the graph had a lane for 1,538 of them. The view asks only when blame
results arrive or the graph's rows change, never per frame. The blamed commits of the dataset's long file are all on the trunk, in a
graph that is branchy around them (topic branches open and merging all along it). Milliseconds, one call in each launch.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Lane-colour lookup of the blamed commits (one full call) | 10.0 | 6.7 | 10.4 | 3 |

### Idle memory with the history open (RECORDED, NOT GATED)

The History screen open on the File side, the blame complete, nothing happening for 30 s; the physical footprint read with `/usr/bin/footprint` 25 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface) memory of the same run is in the table of window buffers.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, History open (File side shown, blame complete) | 97.9 | 97.9 | 98.3 | 3 |
| Resident size | 110.9 | 110.8 | 111.3 | 3 |

## Hide, solo and show all (RECORDED, NOT GATED)

Figures the maintainer decided to record from iteration 6 without a gate: the time of a hide, of a solo and of "Show all" of
one branch, and the idle memory while branches are hidden. Nothing here changes a gate, the verdict, the exit code or whether the
run is official. A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

The branch is `feature/gm-13670-palette`: of the 399 local branches that are not checked out it is the one whose hide removes the most rows, found by
hiding each in turn (the first in name order when several remove as many). The steps, in the real window with the installed `git`:
hide it, show all, solo it, show all, 5 timed repetition(s) after 1 discarded in each of 3 launch(es). Milliseconds, from just
before the call to the end of the next frame presented with the new rows (the frame counts: at 120 Hz it is up to 8.3 ms), and,
below it, the call alone.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Hide a branch (call to the frame that shows the new rows) | 37.1 | 19.5 | 41.0 | 15 |
| Solo a branch (call to the frame that shows the new rows) | 38.9 | 28.3 | 48.2 | 15 |
| Show all, after a hide (call to the frame that shows the new rows) | 14.0 | 7.4 | 24.8 | 15 |
| Show all, after a solo (call to the frame that shows the new rows) | 19.0 | 13.9 | 28.2 | 15 |
| Hide a branch (the call alone) | 30.3 | 15.2 | 35.3 | 15 |
| Solo a branch (the call alone) | 29.7 | 20.6 | 36.2 | 15 |
| Show all, after a hide (the call alone) | 0.2 | 0.1 | 0.9 | 15 |
| Show all, after a solo (the call alone) | 0.4 | 0.1 | 0.6 | 15 |

Rows shown: 100,000 with every branch shown; 99,965 after the hide (35 rows removed, 0.035 %); 99,087 after the solo (913 rows removed, 0.913 %). In this
history most commits are reached by `HEAD` or by a tag, which stay shown, so a hide or a solo removes few rows: the figures are the cost
of working out the rows shown again, not of drawing many fewer rows.

### Idle memory while branches are hidden (RECORDED, NOT GATED)

The branch soloed (574 branches hidden, 99,087 of 100,000 rows shown), nothing happening for 40 s; the physical footprint read with
`/usr/bin/footprint` 33 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface)
memory of the same run is in the table of window buffers. Compare with the idle gate's figure of the same run.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, a branch soloed | 96.6 | 96.5 | 96.8 | 3 |
| Resident size | 108.6 | 108.6 | 108.9 | 3 |

## Compared with the previous result

Previous: `iteration-6.2/attempt-1-20261230T052105Z` (iteration-6.2, attempt 1, started 2026-12-30T05:21:05Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 190.4 | 187.5 | -2.9 | -1.5 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 196.6 | 193.3 | -3.3 | -1.7 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 197.2 | 198.4 | +1.2 | +0.6 % |
| idle footprint_bytes (median) (MB) | 61.1 | 60.0 | -1.1 | -1.8 % |
| idle rss_bytes (median) (MB) | 95.5 | 85.2 | -10.3 | -10.8 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 93.9 | 93.2 | -0.7 | -0.8 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 115.9 | 105.6 | -10.3 | -8.9 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 192.7 | 182.1 | -10.6 | -5.5 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 198.7 | 187.9 | -10.8 | -5.4 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 199.2 | 187.9 | -11.4 | -5.7 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 9.1 | 8.8 | -0.2 | -2.7 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 11.7 | 10.6 | -1.1 | -9.3 % |
| startup first_frame_ms (median) (ms) | 165.9 | 164.7 | -1.2 | -0.7 % |
| startup since_launch_ms (median) (ms) | 172.3 | 170.4 | -1.9 | -1.1 % |
| scroll-frames@synthetic-100k frame_ms median (median of launches) (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll-frames@synthetic-100k frame_ms p95 (median of launches) (ms) | 9.3 | 9.1 | -0.2 | -2.2 % |
| scroll-frames@synthetic-100k frame_ms p99 (median of launches) (ms) | 13.1 | 12.0 | -1.0 | -7.9 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.3.1 (26C91), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `55829ba2fe`, commit-graph present.
- Long file for blame: `src/graph/layout.rs` (moved from `src/core/graph_layout.rs`), 4,985 lines, 2,040 commits.
- Power: Now drawing from 'AC Power'.
- Load average at start { 2.39 3.18 4.32 }, at end { 2.92 3.53 4.05 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
