# Benchmark iteration-6.2, attempt 1

**Result: PASS.** Official run.

Started 2026-12-30T05:21:05Z (UTC), commit `4fcd30bf98`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms from launch | PASS | max 228 ms, median 197 ms, of 10 runs | every warm run must be under 350 ms (ms since launch, first rows presented) |
| Idle memory | under 120 MB (120,000,000 bytes) | PASS | max 94.0 MB, median 93.9 MB, of 3 runs | every idle run must be under 120,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -4.1 % (107.8 MB to 103.4 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 165.9 | 146.0 | 198.6 | 10 |
| From the launcher's clock | 172.3 | 151.5 | 205.5 | 10 |
| Launch to `main` (process start-up) | 6.2 | 5.5 | 6.9 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 61.1 | 60.9 | 61.2 | 3 |
| Resident size (`ps`) | 95.5 | 95.2 | 95.6 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 197.2 | 190.4 | - |
| idle@synthetic-100k | 3 | - | - | 93.9 |
| scroll@synthetic-100k | 1 | 199.2 | 192.7 | - |

### Window buffers (IOSurface), recorded, not gated

The part of the memory that is window drawables, read with `/usr/bin/footprint` (category `IOSurface`,
dirty bytes) just after the idle footprint of the same run. A window holds two drawables (the low level) or
three (the high level); one is the window's pixels times 4 bytes plus 262,144 bytes
(`docs/research/gpui-third-drawable.md`). So two runs can differ by one drawable
with no change in the program. The memory gate reads the footprint at either level. Megabytes (1 MB = 1,000,000 bytes).

| Run | Footprint (MB) | IOSurface (MB) | Regions | Drawables | Level |
|---|---|---|---|---|---|
| idle-01 | 61.1 | 33.3 | 11 | 2 | low |
| idle-02 | 61.2 | 33.3 | 11 | 2 | low |
| idle-03 | 60.9 | 33.3 | 9 | 2 | low |
| idle-repo-01 | 93.9 | 49.9 | 11 | 3 | high |
| idle-repo-02 | 93.9 | 49.9 | 11 | 3 | high |
| idle-repo-03 | 94.0 | 49.9 | 11 | 3 | high |
| idle-tabs-01 | 121.6 | 49.9 | 11 | 3 | high |
| idle-tabs-02 | 121.7 | 49.9 | 10 | 3 | high |
| idle-tabs-03 | 121.8 | 49.9 | 11 | 3 | high |
| history-01 | 98.3 | 49.9 | 11 | 3 | high |
| history-02 | 98.5 | 49.9 | 11 | 3 | high |
| history-03 | 98.3 | 49.9 | 11 | 3 | high |
| hide-solo-01 | 97.0 | 49.9 | 11 | 3 | high |
| hide-solo-02 | 97.0 | 49.9 | 11 | 3 | high |
| hide-solo-03 | 97.1 | 49.9 | 11 | 3 | high |

idle-01, idle-02, idle-03 report no window size, so they take the size the other runs report.

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35863 | 8.3 | 9.1 | 11.7 | 41.6 | 19082 (53.2 %) | 69 (0.2 %) |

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
| Frame interval, p95 (ms) | 9.3 | 9.2 | 9.4 | 5 |
| Frame interval, p99 (ms) | 13.1 | 12.6 | 13.4 | 5 |
| Frame interval, longest (ms) | 33.3 | 24.8 | 36.7 | 5 |
| Frames over 8.33 ms (%) | 53.4 | 53.1 | 54.0 | 5 |
| Frames over 16.67 ms (%) | 0.3 | 0.3 | 0.3 | 5 |
| First rows since launch (ms) | 221.2 | 212.3 | 242.3 | 5 |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 14.6 | 14.5 | 15.3 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 75.7 | 74.6 | 77.1 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.1 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.1 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 15.7 | 13.7 | 30.8 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 16.2 | 14.0 | 30.8 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 29.4 | 27.9 | 29.6 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 43.7 | 35.7 | 52.1 | 5 |
| Forced file: click to the "too large" panel | 25.0 | 18.6 | 28.5 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 64.9 | 56.4 | 73.9 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 96.5 | 135.5, 138.6, 138.6, 142.8, 142.8 | 135.5, 138.6, 138.6, 142.7, 142.8 | +5.4 % | +5.4 % | +47.9 % |
| Resident size (`ps`) | 119.5 | 158.7, 161.9, 161.9, 166.1, 166.1 | 158.7, 161.8, 161.9, 166.0, 166.1 | +4.6 % | +4.6 % | +39.0 % |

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
| Change to the view showing it | 342.9 | 312.0 | 355.9 | 5 |
| Change to the state (before the frame) | 335.2 | 307.6 | 352.2 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.00 | 0.00 | 0.00 | 2 |
| Seconds between the two readings | 29.9 | 29.9 | 30.0 | 2 |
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
| `the` (common word) | 28,825 | 185.5 | 132.2 | 208.7 | 15 | 22 |
| `zzqx` (matches nothing) | 0 | 34.3 | 20.7 | 44.4 | 15 | 4 |

### Idle memory with three tabs open (RECORDED, NOT GATED)

Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused), idle for 35 s, the physical footprint read with `/usr/bin/footprint` 30 s after launch. Megabytes (1 MB = 1,000,000 bytes).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint | 121.7 | 121.6 | 121.8 | 3 |
| Resident size | 143.7 | 143.7 | 143.9 | 3 |
| Time to open and load the two other tabs | 1354.7 | 1345.8 | 1673.8 | 3 |

### First rows with restored tabs (RECORDED, NOT GATED)

The window starts from a saved session of 3 tabs (copies of the data set) with the 100,000-commit repository as the active tab; measured as the first rows gate is (launcher's clock to the first frame with rows). 1 tab(s) loaded at that point.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First rows since launch | 194.0 | 186.1 | 227.3 | 10 |
| First rows since the first statement of `main` | 187.5 | 179.6 | 221.2 | 10 |

## File history and blame (RECORDED, NOT GATED)

Five figures the maintainer decided to record from iteration 5 without a gate (decision 13): four times and the idle
memory with the history open. Nothing here changes a gate, the verdict, the exit code or whether the run is official.
A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

The file is `src/graph/layout.rs` of the dataset (2,040 entries in its history across the rename, 4,985 lines). The product opens its history at the commit `HEAD` names, on the Diff side, then asks for the File side with "Show blame" on and both switches off, in the real window with the installed `git`. Milliseconds, from the request to the end of the frame that shows the point; 3 launch(es), one figure of each in each.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First history entry (open request to the first entry shown) | 48.8 | 43.7 | 50.3 | 3 |
| Full history list (open request to the end of the list shown) | 381.5 | 378.3 | 388.3 | 3 |
| Text of the file (File side request to the text shown) | 51.4 | 51.1 | 51.5 | 3 |
| First blame result (File side request to the first result shown) | 317.1 | 300.5 | 317.2 | 3 |
| Complete blame (File side request to every line blamed and shown) | 1208.8 | 1192.6 | 1383.3 | 3 |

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
| Lane-colour lookup of the blamed commits (one full call) | 9.2 | 6.0 | 9.4 | 3 |

### Idle memory with the history open (RECORDED, NOT GATED)

The History screen open on the File side, the blame complete, nothing happening for 30 s; the physical footprint read with `/usr/bin/footprint` 25 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface) memory of the same run is in the table of window buffers.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, History open (File side shown, blame complete) | 98.3 | 98.3 | 98.5 | 3 |
| Resident size | 121.5 | 121.4 | 121.6 | 3 |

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
| Hide a branch (call to the frame that shows the new rows) | 37.0 | 23.9 | 45.3 | 15 |
| Solo a branch (call to the frame that shows the new rows) | 39.3 | 25.9 | 48.7 | 15 |
| Show all, after a hide (call to the frame that shows the new rows) | 11.4 | 4.6 | 14.9 | 15 |
| Show all, after a solo (call to the frame that shows the new rows) | 18.8 | 11.4 | 25.3 | 15 |
| Hide a branch (the call alone) | 29.6 | 18.5 | 35.2 | 15 |
| Solo a branch (the call alone) | 29.9 | 20.5 | 38.0 | 15 |
| Show all, after a hide (the call alone) | 0.2 | 0.1 | 0.9 | 15 |
| Show all, after a solo (the call alone) | 0.4 | 0.1 | 0.5 | 15 |

Rows shown: 100,000 with every branch shown; 99,965 after the hide (35 rows removed, 0.035 %); 99,087 after the solo (913 rows removed, 0.913 %). In this
history most commits are reached by `HEAD` or by a tag, which stay shown, so a hide or a solo removes few rows: the figures are the cost
of working out the rows shown again, not of drawing many fewer rows.

### Idle memory while branches are hidden (RECORDED, NOT GATED)

The branch soloed (574 branches hidden, 99,087 of 100,000 rows shown), nothing happening for 40 s; the physical footprint read with
`/usr/bin/footprint` 33 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface)
memory of the same run is in the table of window buffers. Compare with the idle gate's figure of the same run.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, a branch soloed | 97.0 | 97.0 | 97.1 | 3 |
| Resident size | 119.2 | 119.2 | 119.3 | 3 |

## Compared with the previous result

Previous: `iteration-6.2-baseline/attempt-1-20261229T225425Z` (iteration-6.2-baseline, attempt 1, started 2026-12-29T22:54:25Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 197.4 | 190.4 | -7.0 | -3.6 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 204.0 | 196.6 | -7.4 | -3.6 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 204.6 | 197.2 | -7.4 | -3.6 % |
| idle footprint_bytes (median) (MB) | 61.9 | 61.1 | -0.8 | -1.2 % |
| idle rss_bytes (median) (MB) | 96.1 | 95.5 | -0.6 | -0.6 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 79.1 | 93.9 | +14.8 | +18.7 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 117.9 | 115.9 | -2.0 | -1.7 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 228.4 | 192.7 | -35.7 | -15.6 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 234.2 | 198.7 | -35.6 | -15.2 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 234.8 | 199.2 | -35.6 | -15.2 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 10.0 | 9.1 | -0.9 | -8.8 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 15.3 | 11.7 | -3.6 | -23.5 % |
| startup first_frame_ms (median) (ms) | 173.2 | 165.9 | -7.3 | -4.2 % |
| startup since_launch_ms (median) (ms) | 182.5 | 172.3 | -10.3 | -5.6 % |
| scroll-frames@synthetic-100k frame_ms median (median of launches) (ms) | 8.3 | 8.3 | -0.0 | -0.0 % |
| scroll-frames@synthetic-100k frame_ms p95 (median of launches) (ms) | 10.9 | 9.3 | -1.5 | -14.2 % |
| scroll-frames@synthetic-100k frame_ms p99 (median of launches) (ms) | 16.1 | 13.1 | -3.0 | -18.7 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `55829ba2fe`, commit-graph present.
- Long file for blame: `src/graph/layout.rs` (moved from `src/core/graph_layout.rs`), 4,985 lines, 2,040 commits.
- Power: Now drawing from 'AC Power'.
- Load average at start { 5.54 4.14 2.83 }, at end { 1.81 2.52 3.01 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
