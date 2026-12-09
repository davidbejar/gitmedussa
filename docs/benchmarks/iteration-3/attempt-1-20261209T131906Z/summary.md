# Benchmark iteration-3, attempt 1

**Result: PASS.** Official run.

Started 2026-12-09T13:19:06Z (UTC), commit `6f10aa7f7f`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | PASS | max 244 ms, median 237 ms, of 10 runs | every warm run must be under 300 ms (ms since launch, first rows presented) |
| Idle memory | under 100 MB (100,000,000 bytes) | PASS | max 80.5 MB, median 80.2 MB, of 3 runs | every idle run must be under 100,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -4.1 % (107.3 MB to 102.9 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 204.8 | 194.1 | 224.5 | 10 |
| From the launcher's clock | 211.1 | 200.2 | 230.5 | 10 |
| Launch to `main` (process start-up) | 6.1 | 5.9 | 7.2 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 64.4 | 63.4 | 64.5 | 3 |
| Resident size (`ps`) | 99.2 | 98.7 | 99.2 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 236.5 | 229.6 | - |
| idle@synthetic-100k | 3 | - | - | 80.2 |
| scroll@synthetic-100k | 1 | 229.2 | 223.1 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35659 | 8.3 | 10.0 | 13.3 | 33.3 | 18752 (52.6 %) | 100 (0.3 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 14.6 | 14.2 | 14.6 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 75.0 | 75.0 | 81.0 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.1 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 2.1 | 2.1 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 14.6 | 12.9 | 20.7 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 14.8 | 12.9 | 20.7 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 30.1 | 28.0 | 32.2 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 41.0 | 40.7 | 45.1 | 5 |
| Forced file: click to the "too large" panel | 20.6 | 16.5 | 24.2 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 57.8 | 48.8 | 61.5 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 100.4 | 137.7, 137.0, 131.5, 130.7, 130.7 | 137.7, 136.9, 131.5, 130.7, 130.6 | -5.1 % | -5.1 % | +30.1 % |
| Resident size (`ps`) | 122.3 | 160.9, 164.0, 164.1, 164.1, 164.0 | 160.9, 164.0, 164.0, 164.0, 164.0 | +1.9 % | +1.9 % | +34.1 % |

`git` child processes of the product: 1 before any diff; with the diff open 3, 3, 3, 3, 3; after closing 1, 1, 1, 1, 1.
The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.
A figure shown as - was not readable on the machine.

## Compared with the previous result

Previous: `iteration-2-fixes/attempt-2-20261205T142557Z` (iteration-2-fixes, attempt 2, started 2026-12-05T14:25:57Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 201.1 | 229.6 | +28.4 | +14.1 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 207.7 | 236.0 | +28.3 | +13.6 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 207.7 | 236.5 | +28.8 | +13.9 % |
| idle footprint_bytes (median) (MB) | 62.1 | 64.4 | +2.3 | +3.7 % |
| idle rss_bytes (median) (MB) | 96.0 | 99.2 | +3.1 | +3.3 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 77.1 | 80.2 | +3.1 | +4.1 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 114.4 | 118.5 | +4.1 | +3.6 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 209.5 | 223.1 | +13.6 | +6.5 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 216.2 | 228.7 | +12.5 | +5.8 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 216.2 | 229.2 | +13.1 | +6.0 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 8.8 | 10.0 | +1.2 | +14.0 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 11.5 | 13.3 | +1.8 | +15.5 % |
| startup first_frame_ms (median) (ms) | 171.9 | 204.8 | +32.9 | +19.1 % |
| startup since_launch_ms (median) (ms) | 178.6 | 211.1 | +32.5 | +18.2 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 5.05 5.61 5.82 }, at end { 2.77 4.14 5.20 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
