# Benchmark iteration-2-fixes, attempt 2

**Result: PASS.** Official run.

Started 2026-12-05T14:25:57Z (UTC), commit `fb5d2a3a77`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | PASS | max 220 ms, median 208 ms, of 10 runs | every warm run must be under 300 ms (ms since launch, first rows presented) |
| Idle memory | under 100 MB (100,000,000 bytes) | PASS | max 93.8 MB, median 77.1 MB, of 3 runs | every idle run must be under 100,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -2.9 % (105.9 MB to 102.8 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 171.9 | 161.1 | 192.3 | 10 |
| From the launcher's clock | 178.6 | 168.3 | 199.2 | 10 |
| Launch to `main` (process start-up) | 6.5 | 6.0 | 7.1 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 62.1 | 61.9 | 62.3 | 3 |
| Resident size (`ps`) | 96.0 | 95.8 | 96.2 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 207.7 | 201.1 | - |
| idle@synthetic-100k | 3 | - | - | 77.1 |
| scroll@synthetic-100k | 1 | 216.2 | 209.5 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 35767 | 8.3 | 8.8 | 11.5 | 34.4 | 19814 (55.4 %) | 127 (0.4 %) |

## Diff measurements (recorded, not gated)

Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is
official. The data is the diff dataset (`synthetic-100k-diff`: the 100,000-commit history with two commits of large files
on top). 5 timed repetitions after one discarded, 5 open and close cycles; milliseconds. Times are taken by
polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;
the painted-rows figures also include up to one frame.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 16.0 | 14.3 | 16.4 | 5 |
| Selection to the final line counts, fixture commit, read from Git | 81.2 | 79.2 | 83.4 | 5 |
| Selection to the changed-file list, fixture commit, from the worker's cache | 2.1 | 2.1 | 3.3 | 5 |
| Selection to the final line counts, fixture commit, from the worker's cache | 2.1 | 2.1 | 3.3 | 5 |
| Selection to the changed-file list, ordinary commit, read from Git | 16.7 | 13.4 | 40.1 | 50 |
| Selection to the final line counts, ordinary commit, read from Git | 16.7 | 14.2 | 40.1 | 50 |
| File click to first painted rows, typical file (about 300 lines) | 31.7 | 28.1 | 38.0 | 5 |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 31.7 | 31.6 | 31.7 | 5 |
| Forced file: click to the "too large" panel | 14.0 | 12.4 | 18.4 | 5 |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 52.6 | 50.5 | 71.2 | 5 |

Rows of the layout painted: typical 54, at the limit 1800, forced 36000.

Process memory, megabytes (1 MB = 1,000,000 bytes), read after 2000 ms of rest in each state. The first cycle is the first diff the process opens.
On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.

| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |
|---|---|---|---|---|---|---|
| Footprint (`footprint`) | 98.5 | 136.8, 147.0, 149.3, 149.3, 149.3 | 136.8, 147.0, 149.3, 149.3, 149.3 | +9.1 % | +9.1 % | +51.6 % |
| Resident size (`ps`) | 118.6 | 157.2, 163.7, 166.0, 166.1, 163.1 | 153.5, 163.7, 166.0, 163.1, 163.1 | +3.8 % | +6.3 % | +37.5 % |

`git` child processes of the product: 1 before any diff; with the diff open 3, 3, 3, 3, 3; after closing 1, 1, 1, 1, 1.
The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.
A figure shown as - was not readable on the machine.

## Compared with the previous result

Previous: `iteration-2-fixes/attempt-1-20261205T131906Z` (iteration-2-fixes, attempt 1, started 2026-12-05T13:19:06Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| first-rows@synthetic-100k first_frame_ms (median) (ms) | 222.4 | 201.1 | -21.3 | -9.6 % |
| first-rows@synthetic-100k since_launch_ms (median) (ms) | 229.4 | 207.7 | -21.7 | -9.5 % |
| first-rows@synthetic-100k first_rows_since_launch_ms (median) (ms) | 229.4 | 207.7 | -21.7 | -9.5 % |
| idle footprint_bytes (median) (MB) | 62.1 | 62.1 | -0.1 | -0.1 % |
| idle rss_bytes (median) (MB) | 87.9 | 96.0 | +8.2 | +9.3 % |
| idle@synthetic-100k footprint_bytes (median) (MB) | 76.9 | 77.1 | +0.2 | +0.2 % |
| idle@synthetic-100k rss_bytes (median) (MB) | 98.6 | 114.4 | +15.8 | +16.0 % |
| scroll@synthetic-100k first_frame_ms (median) (ms) | 237.4 | 209.5 | -27.9 | -11.7 % |
| scroll@synthetic-100k since_launch_ms (median) (ms) | 244.9 | 216.2 | -28.8 | -11.8 % |
| scroll@synthetic-100k first_rows_since_launch_ms (median) (ms) | 244.9 | 216.2 | -28.8 | -11.8 % |
| scroll@synthetic-100k frame_ms median (ms) | 8.3 | 8.3 | +0.0 | +0.0 % |
| scroll@synthetic-100k frame_ms p95 (ms) | 8.4 | 8.8 | +0.4 | +4.4 % |
| scroll@synthetic-100k frame_ms p99 (ms) | 8.8 | 11.5 | +2.7 | +30.9 % |
| startup first_frame_ms (median) (ms) | 184.0 | 171.9 | -12.1 | -6.6 % |
| startup since_launch_ms (median) (ms) | 191.1 | 178.6 | -12.5 | -6.5 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 25.65 18.90 10.40 }, at end { 5.27 6.35 7.48 }.
- Waited for the conditions: 1649 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
