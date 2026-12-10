# Benchmark iteration-4, attempt 1

**Result: PASS.** Official run.

Started 2026-12-10T21:21:36Z (UTC), commit `e5b8c2bd07`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 350 ms from launch | PASS | max 225 ms, median 211 ms, of 10 runs | every warm run must be under 350 ms (ms since launch, first rows presented) |
| Idle memory | under 120 MB (120,000,000 bytes) | PASS | max 79.2 MB, median 78.5 MB, of 3 runs | every idle run must be under 120,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | 0.1 % (103.2 MB to 103.4 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 195.6 | 166.2 | 212.0 | 10 |
| From the launcher's clock | 202.5 | 173.1 | 218.6 | 10 |
| Launch to `main` (process start-up) | 6.8 | 6.0 | 7.4 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 61.7 | 61.3 | 61.7 | 3 |
| Resident size (`ps`) | 95.9 | 95.5 | 95.9 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 210.6 | 202.8 | - |
| idle@synthetic-100k | 3 | - | - | 78.5 |
| scroll@synthetic-100k | 1 | 227.2 | 219.7 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35824 | 8.3 | 8.6 | 10.8 | 38.1 | 19833 (55.4 %) | 57 (0.2 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 15.5 | 13.9 | 17.1 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 77.5 | 76.7 | 79.4 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 1.4 | 2.4 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 1.4 | 2.4 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 14.8 | 13.2 | 25.3 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 15.7 | 13.7 | 25.3 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 31.4 | 28.4 | 33.2 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 41.6 | 40.6 | 45.3 | 5 |
| Forced file: click to the "too large" panel | 24.7 | 14.0 | 29.1 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 62.8 | 47.7 | 70.6 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 97.7 | 136.5, 140.7, 140.7, 140.8, 140.8 | 136.4, 140.7, 140.7, 140.7, 140.7 | +3.1 % | +3.2 % | +44.1 % |
| Resident size (`ps`) | 119.8 | 159.1, 163.3, 163.4, 163.4, 163.4 | 159.0, 163.4, 163.3, 163.4, 163.4 | +2.7 % | +2.7 % | +36.4 % |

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
| Change to the view showing it | 348.1 | 338.2 | 352.2 | 5 |
| Change to the state (before the frame) | 338.9 | 331.0 | 345.9 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.01 | 0.00 | 0.01 | 2 |
| Seconds between the two readings | 29.9 | 29.9 | 30.0 | 2 |
| Percent of one core | 0.02 | 0.00 | 0.03 | 2 |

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
| `the` (common word) | 28,825 | 148.1 | 106.3 | 176.9 | 15 | 18 |
| `zzqx` (matches nothing) | 0 | 41.6 | 32.3 | 55.5 | 15 | 4 |

### Idle memory with three tabs open (RECORDED, NOT GATED)

Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused), idle for 35 s, the physical footprint read with `/usr/bin/footprint` 30 s after launch. Megabytes (1 MB = 1,000,000 bytes).

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Footprint | 104.2 | 103.8 | 120.4 | 3 |
| Resident size | 141.2 | 141.1 | 141.5 | 3 |
| Time to open and load the two other tabs | 1488.4 | 1484.2 | 1529.3 | 3 |

### First rows with restored tabs (RECORDED, NOT GATED)

The window starts from a saved session of 3 tabs (copies of the data set) with the 100,000-commit repository as the active tab; measured as the first rows gate is (launcher's clock to the first frame with rows). 1 tab(s) loaded at that point.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| First rows since launch | 227.4 | 198.6 | 231.9 | 10 |
| First rows since the first statement of `main` | 220.6 | 192.4 | 225.0 | 10 |

## Compared with the previous result

Previous: `iteration-3-refs/attempt-1-20261209T141117Z` (iteration-3-refs, attempt 1, started 2026-12-09T14:11:17Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| idle footprint_bytes (median) (MB) | 65.4 | 61.7 | -3.7 | -5.6 % |
| idle rss_bytes (median) (MB) | 99.2 | 95.9 | -3.3 | -3.4 % |
| startup first_frame_ms (median) (ms) | 186.2 | 195.6 | +9.3 | +5.0 % |
| startup since_launch_ms (median) (ms) | 193.1 | 202.5 | +9.4 | +4.9 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 6.71 6.30 7.12 }, at end { 5.34 3.92 4.75 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
