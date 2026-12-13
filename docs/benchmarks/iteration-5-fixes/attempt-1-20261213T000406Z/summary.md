# Benchmark iteration-5-fixes, attempt 1

**Result: PASS.** Official run.

Started 2026-12-13T00:04:06Z (UTC), commit `078596762d`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms from launch | PASS | max 242 ms, median 217 ms, of 10 runs | every warm run must be under 350 ms (ms since launch, first rows presented) |
| Idle memory | under 120 MB (120,000,000 bytes) | PASS | max 79.2 MB, median 78.4 MB, of 3 runs | every idle run must be under 120,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | 0.8 % (107.0 MB to 107.8 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 200.4 | 177.8 | 211.9 | 10 |
| From the launcher's clock | 206.8 | 183.7 | 218.6 | 10 |
| Launch to `main` (process start-up) | 6.6 | 5.9 | 7.1 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 61.3 | 61.3 | 61.7 | 3 |
| Resident size (`ps`) | 95.9 | 95.9 | 96.3 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 217.5 | 210.3 | - |
| idle@synthetic-100k | 3 | - | - | 78.4 |
| scroll@synthetic-100k | 1 | 210.7 | 203.6 | - |

### Window buffers (IOSurface), recorded, not gated

The part of the memory that is window drawables, read with `/usr/bin/footprint` (category `IOSurface`,
dirty bytes) just after the idle footprint of the same run. A window holds two drawables (the low level) or
three (the high level); one is the window's pixels times 4 bytes plus 262,144 bytes
(`docs/research/gpui-third-drawable.md`). So two runs can differ by one drawable
with no change in the program. The memory gate reads the footprint at either level. Megabytes (1 MB = 1,000,000 bytes).

| Run | Footprint (MB) | IOSurface (MB) | Regions | Drawables | Level |
|---|---|---|---|---|---|
| idle-01 | 61.7 | 33.3 | 3 | 2 | low |
| idle-02 | 61.3 | 33.3 | 6 | 2 | low |
| idle-03 | 61.3 | 33.3 | 6 | 2 | low |
| idle-repo-01 | 78.4 | 33.3 | 6 | 2 | low |
| idle-repo-02 | 79.2 | 33.3 | 6 | 2 | low |
| idle-repo-03 | 78.4 | 33.3 | 6 | 2 | low |
| idle-tabs-01 | 120.2 | 49.9 | 7 | 3 | high |
| idle-tabs-02 | 120.9 | 49.9 | 7 | 3 | high |
| idle-tabs-03 | 120.5 | 49.9 | 7 | 3 | high |
| history-01 | 103.7 | 49.9 | 8 | 3 | high |
| history-02 | 100.5 | 49.9 | 8 | 3 | high |
| history-03 | 100.3 | 49.9 | 7 | 3 | high |

idle-01, idle-02, idle-03 report no window size, so they take the size the other runs report.

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35849 | 8.3 | 8.5 | 10.8 | 47.4 | 19998 (55.8 %) | 52 (0.1 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 14.5 | 14.5 | 14.6 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 77.2 | 77.0 | 77.5 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.8 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.8 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 14.6 | 13.3 | 24.1 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 14.6 | 13.3 | 24.1 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 31.3 | 27.2 | 33.7 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 43.2 | 43.0 | 52.0 | 5 |
| Forced file: click to the "too large" panel | 28.3 | 24.6 | 35.9 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 73.5 | 64.9 | 78.9 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 80.2 | 136.0, 140.9, 141.0, 141.0, 144.9 | 136.0, 140.9, 140.9, 140.9, 144.9 | +6.5 % | +6.5 % | +80.5 % |
| Resident size (`ps`) | 119.9 | 159.5, 164.4, 164.5, 164.5, 168.4 | 159.5, 164.4, 164.4, 164.4, 168.3 | +5.6 % | +5.6 % | +40.4 % |

`git` child processes of the product: 1 before any diff; with the diff open 3, 3, 3, 3, 3; after closing 1, 1, 1, 1, 1.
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
| Change to the view showing it | 316.0 | 298.1 | 326.4 | 5 |
| Change to the state (before the frame) | 308.5 | 294.0 | 316.4 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.00 | 0.00 | 0.00 | 2 |
| Seconds between the two readings | 29.8 | 29.8 | 29.8 | 2 |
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
| `the` (common word) | 28,825 | 161.2 | 120.5 | 221.1 | 15 | 18 |
| `zzqx` (matches nothing) | 0 | 33.2 | 16.3 | 62.5 | 15 | 4 |

### Idle memory with three tabs open (RECORDED, NOT GATED)

Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused), idle for 35 s, the physical footprint read with `/usr/bin/footprint` 30 s after launch. Megabytes (1 MB = 1,000,000 bytes).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint | 120.5 | 120.2 | 120.9 | 3 |
| Resident size | 142.0 | 141.7 | 142.4 | 3 |
| Time to open and load the two other tabs | 1898.7 | 1836.6 | 1906.4 | 3 |

### First rows with restored tabs (RECORDED, NOT GATED)

The window starts from a saved session of 3 tabs (copies of the data set) with the 100,000-commit repository as the active tab; measured as the first rows gate is (launcher's clock to the first frame with rows). 1 tab(s) loaded at that point.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First rows since launch | 229.9 | 190.6 | 246.4 | 10 |
| First rows since the first statement of `main` | 223.5 | 184.4 | 240.2 | 10 |

## File history and blame (RECORDED, NOT GATED)

Five figures the maintainer decided to record from iteration 5 without a gate (decision 13): four times and the idle
memory with the history open. Nothing here changes a gate, the verdict, the exit code or whether the run is official.
A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.

The file is `src/graph/layout.rs` of the dataset (2,040 entries in its history across the rename, 4,985 lines). The product opens its history at the commit `HEAD` names, on the Diff side, then asks for the File side with "Show blame" on and both switches off, in the real window with the installed `git`. Milliseconds, from the request to the end of the frame that shows the point; 3 launch(es), one figure of each in each.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First history entry (open request to the first entry shown) | 52.1 | 49.9 | 53.4 | 3 |
| Full history list (open request to the end of the list shown) | 388.2 | 386.3 | 408.5 | 3 |
| Text of the file (File side request to the text shown) | 51.6 | 51.3 | 51.9 | 3 |
| First blame result (File side request to the first result shown) | 322.9 | 305.8 | 340.1 | 3 |
| Complete blame (File side request to every line blamed and shown) | 1223.4 | 1214.0 | 1414.2 | 3 |

The first blame result includes the product's own wait of 200 ms after a file is shown before it starts the blame (a selection settles first).

### Idle memory with the history open (RECORDED, NOT GATED)

The History screen open on the File side, the blame complete, nothing happening for 30 s; the physical footprint read with `/usr/bin/footprint` 25 s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface) memory of the same run is in the table of window buffers.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint, History open (File side shown, blame complete) | 100.5 | 100.3 | 103.7 | 3 |
| Resident size | 123.3 | 123.2 | 123.5 | 3 |

## Compared with the previous result

Previous: `iteration-5/attempt-1-20261212T025544Z` (iteration-5, attempt 1, started 2026-12-12T02:55:44Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 243.5 | 210.3 | -33.1 | -13.6 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 250.3 | 216.9 | -33.4 | -13.3 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 250.9 | 217.5 | -33.4 | -13.3 % |
| idle footprint_bytes (median) (MB) | 63.8 | 61.3 | -2.5 | -3.9 % |
| idle rss_bytes (median) (MB) | 97.4 | 95.9 | -1.5 | -1.5 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 80.8 | 78.4 | -2.4 | -3.0 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 118.8 | 116.6 | -2.3 | -1.9 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 273.5 | 203.6 | -69.9 | -25.5 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 280.0 | 210.1 | -69.9 | -25.0 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 280.6 | 210.7 | -69.9 | -24.9 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | -0.0 | -0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 12.5 | 8.5 | -4.0 | -31.8 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 16.6 | 10.8 | -5.8 | -35.1 % |
| startup first_frame_ms (median) (ms) | 225.0 | 200.4 | -24.6 | -10.9 % |
| startup since_launch_ms (median) (ms) | 231.3 | 206.8 | -24.5 | -10.6 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `55829ba2fe`, commit-graph present.
- Long file for blame: `src/graph/layout.rs` (moved from `src/core/graph_layout.rs`), 4,985 lines, 2,040 commits.
- Power: Now drawing from 'AC Power'.
- Load average at start { 5.92 5.26 3.72 }, at end { 2.82 3.66 3.80 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
