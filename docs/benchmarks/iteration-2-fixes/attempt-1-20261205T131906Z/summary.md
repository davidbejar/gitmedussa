# Benchmark iteration-2-fixes, attempt 1

**Result: PASS.** Official run.

Started 2026-12-05T13:19:06Z (UTC), commit `d95d7511ba`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | PASS | max 266 ms, median 229 ms, of 10 runs | every warm run must be under 300 ms (ms since launch, first rows presented) |
| Idle memory | under 100 MB (100,000,000 bytes) | PASS | max 93.5 MB, median 76.9 MB, of 3 runs | every idle run must be under 100,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | 5.0 % (101.8 MB to 106.9 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 184.0 | 160.0 | 334.0 | 10 |
| From the launcher's clock | 191.1 | 167.2 | 362.0 | 10 |
| Launch to `main` (process start-up) | 7.2 | 6.1 | 28.0 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 62.1 | 61.9 | 62.4 | 3 |
| Resident size (`ps`) | 87.9 | 86.3 | 90.8 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 229.4 | 222.4 | - |
| idle@synthetic-100k | 3 | - | - | 76.9 |
| scroll@synthetic-100k | 1 | 244.9 | 237.4 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35935 | 8.3 | 8.4 | 8.8 | 25.9 | 20219 (56.3 %) | 23 (0.1 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 16.6 | 15.7 | 16.8 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 83.2 | 80.7 | 89.5 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 1.6 | 2.1 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 1.6 | 2.1 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 16.7 | 15.0 | 27.4 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 16.7 | 15.0 | 27.4 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 31.7 | 27.5 | 31.7 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 32.1 | 31.6 | 39.8 | 5 |
| Forced file: click to the "too large" panel | 14.0 | 12.4 | 14.5 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 52.5 | 50.5 | 54.1 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 98.5 | 137.1, 144.2, 144.2, 147.6, 147.6 | 137.0, 144.1, 144.1, 147.6, 147.6 | +7.7 % | +7.8 % | +49.9 % |
| Resident size (`ps`) | 111.5 | 147.7, 151.6, 151.1, 153.9, 153.9 | 147.0, 151.6, 150.1, 153.9, 153.9 | +4.2 % | +4.7 % | +38.1 % |

`git` child processes of the product: 1 before any diff; with the diff open 3, 3, 3, 3, 3; after closing 1, 1, 1, 1, 1.
The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.
A figure shown as - was not readable on the machine.

## Compared with the previous result

Previous: `iteration-2/attempt-1-20261205T034411Z` (iteration-2, attempt 1, started 2026-12-05T03:44:11Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 216.0 | 222.4 | +6.4 | +3.0 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 223.4 | 229.4 | +6.0 | +2.7 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 223.4 | 229.4 | +6.0 | +2.7 % |
| idle footprint_bytes (median) (MB) | 60.8 | 62.1 | +1.3 | +2.1 % |
| idle rss_bytes (median) (MB) | 74.2 | 87.9 | +13.6 | +18.3 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 75.8 | 76.9 | +1.1 | +1.5 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 99.0 | 98.6 | -0.4 | -0.4 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 225.9 | 237.4 | +11.5 | +5.1 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 234.7 | 244.9 | +10.3 | +4.4 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 234.7 | 244.9 | +10.3 | +4.4 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | -0.0 | -0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 9.7 | 8.4 | -1.2 | -12.7 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 15.8 | 8.8 | -7.0 | -44.3 % |
| startup first_frame_ms (median) (ms) | 194.2 | 184.0 | -10.1 | -5.2 % |
| startup since_launch_ms (median) (ms) | 201.0 | 191.1 | -9.8 | -4.9 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 10.12 10.08 9.30 }, at end { 3.69 3.95 5.31 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.

## Discarded launches

- runs/scroll-01.json: exit code 3
- runs/scroll-01-a2.json: exit code 3
