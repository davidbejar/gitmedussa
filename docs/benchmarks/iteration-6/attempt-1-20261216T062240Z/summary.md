# Benchmark iteration-6, attempt 1

**Result: PASS.** Official run.

Started 2026-12-16T06:22:40Z (UTC), commit `ad09fdea3b`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms from launch | PASS | max 274 ms, median 255 ms, of 10 runs | every warm run must be under 350 ms (ms since launch, first rows presented) |
| Idle memory | under 120 MB (120,000,000 bytes) | PASS | max 81.6 MB, median 81.6 MB, of 3 runs | every idle run must be under 120,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -2.8 % (116.9 MB to 113.6 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 226.1 | 212.7 | 245.4 | 10 |
| From the launcher's clock | 232.7 | 218.7 | 251.9 | 10 |
| Launch to `main` (process start-up) | 6.5 | 6.0 | 7.2 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 63.7 | 63.5 | 64.7 | 3 |
| Resident size (`ps`) | 98.4 | 98.4 | 99.3 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 254.6 | 247.5 | - |
| idle@synthetic-100k | 3 | - | - | 81.6 |
| scroll@synthetic-100k | 1 | 261.3 | 254.4 | - |

### Window buffers (IOSurface), recorded, not gated

The part of the memory that is window drawables, read with `/usr/bin/footprint` (category `IOSurface`,
dirty bytes) just after the idle footprint of the same run. A window holds two drawables (the low level) or
three (the high level); one is the window's pixels times 4 bytes plus 262,144 bytes
(`docs/research/gpui-third-drawable.md`). So two runs can differ by one drawable
with no change in the program. The memory gate reads the footprint at either level. Megabytes (1 MB = 1,000,000 bytes).

| Run | Footprint (MB) | IOSurface (MB) | Regions | Drawables | Level |
|---|---|---|---|---|---|
| idle-01 | 63.5 | 33.3 | 6 | 2 | low |
| idle-02 | 64.7 | 33.3 | 6 | 2 | low |
| idle-03 | 63.7 | 33.3 | 6 | 2 | low |
| idle-repo-01 | 81.6 | 33.3 | 6 | 2 | low |
| idle-repo-02 | 81.2 | 33.3 | 6 | 2 | low |
| idle-repo-03 | 81.6 | 33.3 | 6 | 2 | low |
| idle-tabs-01 | 126.3 | 49.9 | 7 | 3 | high |
| idle-tabs-02 | 109.4 | 33.3 | 5 | 2 | low |
| idle-tabs-03 | 125.6 | 49.9 | 6 | 3 | high |
| history-01 | 86.0 | 33.3 | 4 | 2 | low |
| history-02 | 86.5 | 33.3 | 4 | 2 | low |
| history-03 | 102.7 | 49.9 | 6 | 3 | high |
| hide-solo-01 | 84.4 | 33.3 | 4 | 2 | low |
| hide-solo-02 | 101.2 | 49.9 | 7 | 3 | high |
| hide-solo-03 | 84.5 | 33.3 | 4 | 2 | low |

idle-01, idle-02, idle-03 report no window size, so they take the size the other runs report.

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35255 | 8.3 | 10.5 | 15.9 | 139.1 | 19435 (55.1 %) | 254 (0.7 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 27.5 | 18.4 | 52.1 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 131.7 | 99.7 | 175.4 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 3.6 | 1.8 | 4.7 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 3.6 | 1.8 | 4.7 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 34.9 | 16.7 | 121.0 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 41.4 | 16.7 | 136.9 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 59.0 | 36.2 | 77.8 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 56.9 | 40.4 | 93.0 | 5 |
| Forced file: click to the "too large" panel | 40.8 | 16.5 | 45.2 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 123.9 | 74.8 | 137.4 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 83.9 | 123.3, 126.6, 145.7, 147.8, 147.9 | 123.4, 126.6, 145.7, 147.8, 147.9 | +19.9 % | +19.8 % | +76.2 % |
| Resident size (`ps`) | 110.5 | 131.9, 128.2, 128.5, 128.4, 127.9 | 122.7, 126.0, 127.4, 128.4, 128.1 | -3.0 % | +4.3 % | +15.9 % |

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
| Change to the view showing it | 317.1 | 288.5 | 324.5 | 5 |
| Change to the state (before the frame) | 310.9 | 280.2 | 318.1 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.00 | 0.00 | 0.00 | 2 |
| Seconds between the two readings | 30.0 | 30.0 | 30.1 | 2 |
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
| `the` (common word) | 28,825 | 153.5 | 131.2 | 186.9 | 15 | 18 |
| `zzqx` (matches nothing) | 0 | 25.3 | 14.5 | 36.9 | 15 | 3 |

### Idle memory with three tabs open (RECORDED, NOT GATED)

Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused), idle for 35 s, the physical footprint read with `/usr/bin/footprint` 30 s after launch. Megabytes (1 MB = 1,000,000 bytes).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint | 125.6 | 109.4 | 126.3 | 3 |
| Resident size | 148.4 | 147.8 | 148.6 | 3 |
| Time to open and load the two other tabs | 1685.9 | 1359.5 | 1733.9 | 3 |

### First rows with restored tabs (RECORDED, NOT GATED)

The window starts from a saved session of 3 tabs (copies of the data set) with the 100,000-commit repository as the active tab; measured as the first rows gate is (launcher's clock to the first frame with rows). 1 tab(s) loaded at that point.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First rows since launch | 252.9 | 211.9 | 272.0 | 10 |
| First rows since the first statement of `main` | 246.7 | 205.2 | 265.8 | 10 |

## File history and blame (RECORDED, NOT GATED)

Five figures the maintainer decided to record from iteration 5 without a gate (decision 13): four times and the idle
memory with the history open. Nothing here changes a gate, the verdict, the exit code or whether the run is official.
A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

The file is `src/graph/layout.rs` of the dataset (2,040 entries in its history across the rename, 4,985 lines). The product opens its history at the commit `HEAD` names, on the Diff side, then asks for the File side with "Show blame" on and both switches off, in the real window with the installed `git`. Milliseconds, from the request to the end of the frame that shows the point; 3 launch(es), one figure of each in each.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First history entry (open request to the first entry shown) | 53.8 | 47.7 | 54.1 | 3 |
| Full history list (open request to the end of the list shown) | 391.0 | 389.9 | 393.6 | 3 |
| Text of the file (File side request to the text shown) | 60.2 | 59.6 | 60.2 | 3 |
| First blame result (File side request to the first result shown) | 342.0 | 317.5 | 342.7 | 3 |
| Complete blame (File side request to every line blamed and shown) | 1234.1 | 1208.9 | 1426.3 | 3 |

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
| Lane-colour lookup of the blamed commits (one full call) | 9.0 | 7.7 | 13.8 | 3 |

### Idle memory with the history open (RECORDED, NOT GATED)

The History screen open on the File side, the blame complete, nothing happening for 30 s; the physical footprint read with `/usr/bin/footprint` 25 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface) memory of the same run is in the table of window buffers.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, History open (File side shown, blame complete) | 86.5 | 86.0 | 102.7 | 3 |
| Resident size | 126.1 | 126.1 | 126.5 | 3 |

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
| Hide a branch (call to the frame that shows the new rows) | 36.5 | 22.8 | 45.6 | 15 |
| Solo a branch (call to the frame that shows the new rows) | 43.5 | 35.0 | 53.2 | 15 |
| Show all, after a hide (call to the frame that shows the new rows) | 9.4 | 7.7 | 17.8 | 15 |
| Show all, after a solo (call to the frame that shows the new rows) | 19.7 | 11.7 | 32.3 | 15 |
| Hide a branch (the call alone) | 29.2 | 18.0 | 35.1 | 15 |
| Solo a branch (the call alone) | 31.7 | 27.9 | 38.9 | 15 |
| Show all, after a hide (the call alone) | 0.1 | 0.1 | 0.2 | 15 |
| Show all, after a solo (the call alone) | 0.3 | 0.2 | 0.7 | 15 |

Rows shown: 100,000 with every branch shown; 99,965 after the hide (35 rows removed, 0.035 %); 99,087 after the solo (913 rows removed, 0.913 %). In this
history most commits are reached by `HEAD` or by a tag, which stay shown, so a hide or a solo removes few rows: the figures are the cost
of working out the rows shown again, not of drawing many fewer rows.

### Idle memory while branches are hidden (RECORDED, NOT GATED)

The branch soloed (574 branches hidden, 99,087 of 100,000 rows shown), nothing happening for 40 s; the physical footprint read with
`/usr/bin/footprint` 33 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface)
memory of the same run is in the table of window buffers. Compare with the idle gate's figure of the same run.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, a branch soloed | 84.5 | 84.4 | 101.2 | 3 |
| Resident size | 123.7 | 123.5 | 123.7 | 3 |

## Compared with the previous result

Previous: `iteration-6/attempt-1-20261216T052439Z` (iteration-6, attempt 1, started 2026-12-16T05:24:39Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 237.8 | 247.5 | +9.7 | +4.1 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 244.6 | 254.6 | +10.1 | +4.1 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 244.6 | 254.6 | +10.1 | +4.1 % |
| idle footprint_bytes (median) (MB) | 63.8 | 63.7 | -0.2 | -0.3 % |
| idle rss_bytes (median) (MB) | 98.5 | 98.4 | -0.1 | -0.1 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 81.9 | 81.6 | -0.3 | -0.3 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 120.8 | 120.5 | -0.3 | -0.2 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 208.4 | 254.4 | +46.0 | +22.1 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 215.3 | 261.3 | +46.0 | +21.4 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 215.3 | 261.3 | +46.0 | +21.4 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 9.1 | 10.5 | +1.4 | +15.0 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 11.5 | 15.9 | +4.4 | +38.6 % |
| startup first_frame_ms (median) (ms) | 236.0 | 226.1 | -9.9 | -4.2 % |
| startup since_launch_ms (median) (ms) | 242.2 | 232.7 | -9.5 | -3.9 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `55829ba2fe`, commit-graph present.
- Long file for blame: `src/graph/layout.rs` (moved from `src/core/graph_layout.rs`), 4,985 lines, 2,040 commits.
- Power: Now drawing from 'AC Power'.
- Load average at start { 3.81 3.75 3.71 }, at end { 5.77 5.08 5.65 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
