# Benchmark iteration-0, attempt 1

**Result: NOTHING GATED YET.** Official run.

Started 2026-12-03T11:38:06Z (UTC), commit `d2375c2c87`, working tree clean.

## Gates

| Gate | Limit | Status | Value | Why |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms from launch | NOT MEASURABLE YET | - | needs the 100,000-commit repository opened and its first rows drawn; the product cannot open a repository yet. The start-up figure is an empty window to first frame. |
| Idle memory | under 100 MB (100,000,000 bytes) | NOT MEASURABLE YET | - | the gate is defined with the 100,000-commit repository open; this iteration's idle run is an empty window, recorded only. |
| Memory growth after five minutes of scrolling | under 10% | NOT MEASURABLE YET | - | needs the five-minute scroll over the 100,000-commit repository; there is no scroll yet. |

## Recorded figures (not gates)

### Start-up, empty window to first frame

This is an empty window to first frame, warm: **not the gate's "first rows"**, which needs the
100,000-commit repository (not measurable yet). Milliseconds; the first frame is the end of the
first frame GPUI presented.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` | 179.9 | 156.8 | 182.8 | 10 |
| From the launcher's clock | 186.1 | 162.5 | 188.7 | 10 |
| Launch to `main` (process start-up) | 6.2 | 5.5 | 6.9 | 10 |

Display refresh rate: 120 Hz.

### Idle memory, empty window

Empty window, no repository: recorded only, the memory gate is not measurable yet. Megabytes (1 MB = 1,000,000 bytes).
The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Physical footprint (`footprint`) | 59.4 | 59.4 | 59.5 | 3 |
| Resident size (`ps`) | 94.0 | 81.2 | 94.1 | 3 |

Sampled 25 s after launch, in a run idle for 30 s.

## Frame timing

Not measurable yet: needs a scroll scenario; the product draws one static frame. When it exists, frame timing is recorded and a clear drop from the previous iteration is flagged, but it does not fail an iteration.

## Compared with the previous result

There is no earlier official result for this machine, so there is nothing to compare with.

## Run conditions

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, 16 GB, macOS 27.2.1 (26B131), display 3024 x 1964 Retina.
- Power: Now drawing from 'AC Power'.
- Load average at start { 8.07 5.69 4.52 }, at end { 3.81 5.17 4.51 }.
- Waited for the conditions: 0 s.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25). Memory tool: footprint.
