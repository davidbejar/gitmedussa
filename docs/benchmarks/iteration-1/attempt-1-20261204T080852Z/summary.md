# Benchmark iteration-1, attempt 1

**Result: PASS.** Official run.

Started 2026-12-04T08:08:52Z (UTC), commit `5e81bbf872`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | PASS | max 238 ms, median 213 ms, of 10 runs | every warm run must be under 300 ms (ms since launch, first rows presented) |
| Idle memory | under 100 MB (100,000,000 bytes) | PASS | max 74.9 MB, median 74.4 MB, of 3 runs | every idle run must be under 100,000,000 bytes of physical footprint |
| Memory growth after five minutes of scrolling | under 10% | PASS | -0.8 % (105.6 MB to 104.7 MB) | (footprint at the end - footprint at the start) / at the start must be under 10% |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 172.2 | 150.1 | 186.4 | 10 |
| From the launcher's clock | 180.4 | 155.8 | 194.0 | 10 |
| Launch to `main` (process start-up) | 6.7 | 5.6 | 12.4 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 59.6 | 59.6 | 59.7 | 3 |
| Resident size (`ps`) | 81.3 | 81.2 | 83.1 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k | 10 | 213.0 | 202.7 | - |
| idle@synthetic-100k | 3 | - | - | 74.4 |
| scroll@synthetic-100k | 1 | 215.7 | 209.2 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k | 34044 | 8.3 | 13.7 | 18.5 | 129.4 | 18796 (55.2 %) | 640 (1.9 %) |

## Compared with the previous result

Previous: `iteration-0/attempt-1-20261203T113806Z` (iteration-0, attempt 1, started 2026-12-03T11:38:06Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| idle footprint_bytes (median) (MB) | 59.4 | 59.6 | +0.2 | +0.3 % |
| idle rss_bytes (median) (MB) | 94.0 | 81.3 | -12.7 | -13.5 % |
| startup first_frame_ms (median) (ms) | 179.9 | 172.2 | -7.7 | -4.3 % |
| startup since_launch_ms (median) (ms) | 186.1 | 180.4 | -5.7 | -3.1 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 12.66 8.67 5.69 }, at end { 4.78 5.80 5.58 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
