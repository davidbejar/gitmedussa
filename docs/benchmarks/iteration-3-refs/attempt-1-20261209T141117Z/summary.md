# Benchmark iteration-3-refs, attempt 1

**Result: RECORDED, NOT GATED.** Official run.

Started 2026-12-09T14:11:17Z (UTC), commit `44e0bc254e`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | RECORDED | max 245 ms, median 235 ms, of 10 runs | recorded, not gated: the data set is synthetic-100k-refs and the gates apply only to synthetic-100k (the maintainer's decision of 2026-12-06). Limit for reference: under 300 ms from launch. |
| Idle memory | under 100 MB (100,000,000 bytes) | RECORDED | max 85.0 MB, median 84.8 MB, of 3 runs | recorded, not gated: the data set is synthetic-100k-refs and the gates apply only to synthetic-100k (the maintainer's decision of 2026-12-06). Limit for reference: under 100 MB (100,000,000 bytes). |
| Memory growth after five minutes of scrolling | under 10% | RECORDED | -1.8 % (111.9 MB to 109.9 MB) | recorded, not gated: the data set is synthetic-100k-refs and the gates apply only to synthetic-100k (the maintainer's decision of 2026-12-06). Limit for reference: under 10%. |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 186.2 | 175.8 | 320.2 | 10 |
| From the launcher's clock | 193.1 | 182.7 | 332.8 | 10 |
| Launch to `main` (process start-up) | 7.0 | 6.1 | 12.7 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 65.4 | 65.0 | 65.4 | 3 |
| Resident size (`ps`) | 99.2 | 99.0 | 99.5 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

### Runs on a repository

Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.

| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |
|---|---|---|---|---|
| first-rows@synthetic-100k-refs | 10 | 234.9 | 226.3 | - |
| idle@synthetic-100k-refs | 3 | - | - | 84.8 |
| scroll@synthetic-100k-refs | 1 | 239.0 | 231.1 | - |

## Frame timing

Recorded, never gated. recorded and compared with the previous result, never gated. The comparison table shows a drop from the previous iteration; nothing flags it automatically, and it does not fail an iteration.

Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,
so one frame is 8.33 ms; 'over' means strictly longer than the mark.

| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |
|---|---|---|---|---|---|---|---|
| scroll@synthetic-100k-refs | 35708 | 8.3 | 9.7 | 12.6 | 129.3 | 18804 (52.7 %) | 81 (0.2 %) |

## Diff measurements (recorded, not gated)

Not measured: no diff run in this result (the diff scenario runs on the synthetic-100k-diff dataset, made with --diff-fixtures)

## Compared with the previous result

Previous: `iteration-3/attempt-1-20261209T131906Z` (iteration-3, attempt 1, started 2026-12-09T13:19:06Z UTC): the latest earlier official result of this machine.

| Figure | Previous | Now | Change | Change % |
|---|---|---|---|---|
| idle footprint_bytes (median) (MB) | 64.4 | 65.4 | +1.0 | +1.5 % |
| idle rss_bytes (median) (MB) | 99.2 | 99.2 | +0.0 | +0.0 % |
| startup first_frame_ms (median) (ms) | 204.8 | 186.2 | -18.6 | -9.1 % |
| startup since_launch_ms (median) (ms) | 211.1 | 193.1 | -18.1 | -8.6 % |

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Dataset prepared: synthetic-100k-refs, 100000 commits, head `8542cb6c07`, commit-graph present.
- Power: Now drawing from 'AC Power'.
- Load average at start { 9.99 9.08 7.56 }, at end { 4.52 7.35 7.53 }.
- Waited for the conditions: 101 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
