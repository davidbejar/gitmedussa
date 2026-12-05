# Benchmark iteration-2, attempt 1

**Result: PASS.** Official run.

Started 2026-12-05T03:44:11Z (UTC), commit `9a8953347c`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | PASS | max 229 ms, median 223 ms, of 10 runs | every warm run must be under 300 ms (ms since launch, first rows presented) |
| Idle memory | under 100 MB (100,000,000 bytes) | PASS | max 76.0 MB, median 75.8 MB, of 3 runs | every idle run must be under 100,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -0.3 % (106.0 MB to 105.7 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 194.2 | 187.7 | 256.0 | 10 |
| From the launcher's clock | 201.0 | 194.0 | 265.3 | 10 |
| Launch to `main` (process start-up) | 7.2 | 6.2 | 9.6 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 60.8 | 60.8 | 60.9 | 3 |
| Resident size (`ps`) | 74.2 | 74.2 | 89.6 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 223.4 | 216.0 | - |
| idle@synthetic-100k | 3 | - | - | 75.8 |
| scroll@synthetic-100k | 1 | 234.7 | 225.9 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35411 | 8.3 | 9.7 | 15.8 | 42.9 | 19078 (53.9 %) | 253 (0.7 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 16.0 | 14.0 | 17.2 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 84.4 | 79.0 | 85.5 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 1.5 | 2.8 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 1.5 | 2.8 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 17.5 | 14.0 | 27.9 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 17.5 | 14.3 | 27.9 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 32.3 | 31.7 | 35.9 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 44.2 | 35.9 | 52.4 | 5 |
| Forced file: click to the "too large" panel | 24.3 | 22.4 | 28.0 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 69.7 | 61.1 | 104.7 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 95.4 | 125.7, 122.1, 129.6, 129.3, 129.1 | 97.5, 122.2, 115.4, 122.8, 114.0 | +2.7 % | +16.9 % | +19.5 % |
| Resident size (`ps`) | 108.3 | 140.1, 138.5, 152.0, 150.3, 127.7 | 118.4, 138.5, 141.4, 141.0, 111.2 | -8.8 % | -6.1 % | +2.7 % |

`git` child processes of the product: 1 before any diff; with the diff open 3, 3, 3, 3, 3; after closing 1, 1, 1, 1, 1.
The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.
A figure shown as - was not readable on the machine.

## Compared with the previous result

Previous: `iteration-1/attempt-1-20261204T080852Z` (iteration-1, attempt 1, started 2026-12-04T08:08:52Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 202.7 | 216.0 | +13.3 | +6.6 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 209.2 | 223.4 | +14.2 | +6.8 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 213.0 | 223.4 | +10.4 | +4.9 % |
| idle footprint_bytes (median) (MB) | 59.6 | 60.8 | +1.2 | +2.0 % |
| idle rss_bytes (median) (MB) | 81.3 | 74.2 | -7.0 | -8.7 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 74.4 | 75.8 | +1.3 | +1.8 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 107.5 | 99.0 | -8.5 | -7.9 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 209.2 | 225.9 | +16.6 | +8.0 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 215.7 | 234.7 | +18.9 | +8.8 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 215.7 | 234.7 | +18.9 | +8.8 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | -0.0 | -0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 13.7 | 9.7 | -4.0 | -29.4 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 18.5 | 15.8 | -2.8 | -14.9 % |
| startup first_frame_ms (median) (ms) | 172.2 | 194.2 | +22.0 | +12.8 % |
| startup since_launch_ms (median) (ms) | 180.4 | 201.0 | +20.6 | +11.4 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 24.38 17.19 9.53 }, at end { 4.62 6.95 7.87 }.
- Waited for the conditions: 771 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
