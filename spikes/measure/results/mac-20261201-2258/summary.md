# Measurement summary: Mac

Results folder: `~/code/gitmedussa/spikes/measure/results/mac-20261201-2258`

Refresh rate used for both toolkits: 120.0 Hz (probes (most common value)).

All figures are recomputed from raw `frame_ms` arrays and the external memory samples. This report does not rank the toolkits or name a winner.

## Machine

- model: MacBook Pro
- macos_version: 27.2.1 (26B131)
- cpu: Apple M1 Pro
- memory_bytes: 17179869184
- display: 3024 x 1964 Retina
- power: Now drawing from 'AC Power'
- power_source: mains
- git_version: git version 2.54.0 (Apple Git-157)
- load_average_start: { 5.07 3.89 5.98 }
- load_average_end: { 6.19 4.00 3.75 }
- memory_tool: footprint
- repository_commit: 1e44dcfef5c1669783959fc2b513527db1b86507

## gpui

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 235 ms of 10 runs | **PASS** | median 215 ms; in-main median 209 ms |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external footprint at 25 s of idle: every run < 100,000,000 bytes | max 93.9 MB of 3 runs | **PASS** | median 93.6 MB; under 100 MiB: PASS |  |
| Under 10% growth after five minutes of scrolling | (footprint at 285 s - at 15 s) / at 15 s < 10% | -5.0 % (127.6 MB to 121.2 MB) | **PASS** | absolute -6.4 MB |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 85.96 % | **FAIL** | median 88.45 %, max 88.83 %; render-start series (secondary): min 95.32 % | trivial rows: min 88.17 %, median 89.50 % |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 0, 2, 2, 1, 1 | **FAIL** | worst run 2; render-start series (secondary), per run: 0, 1, 2, 0, 1 | trivial rows: per run: 1, 1, 2 |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 215 (195 to 235) | 209 (188 to 228) |

Warm-up launch (not in the statistics): since launch 1454 ms, in-main 215 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 88.45 (85.96 to 88.83) | 0, 2, 2, 1, 1 | 8.29 (8.25 to 8.30) | 14.99 (14.64 to 15.40) | 19.47 (18.73 to 20.76) | 38.4 (29.3 to 43.0) | 2327 (2314 to 2347) | 95.60 (95.32 to 96.78) |
| scroll-trivial | 3 / 0 | 89.50 (88.17 to 90.37) | 1, 1, 2 | 8.42 (8.40 to 8.45) | 15.56 (14.82 to 15.87) | 20.74 (20.51 to 21.51) | 33.8 (33.7 to 35.8) | 2260 (2243 to 2281) | 92.21 (91.36 to 92.95) |
| scroll-topo | 2 / 0 | 87.02 (86.72 to 87.33) | 0, 2 | 8.31 (8.31 to 8.31) | 15.42 (15.15 to 15.69) | 20.05 (19.53 to 20.57) | 31.9 (28.3 to 35.4) | 2314 (2312 to 2315) | 94.93 (94.52 to 95.35) |
| scroll-stream | 3 / 0 | 85.63 (85.00 to 87.01) | 0, 1, 0 | 8.27 (8.26 to 8.27) | 15.61 (15.52 to 15.73) | 21.77 (21.05 to 22.15) | 30.1 (29.9 to 34.9) | 2305 (2301 to 2317) | 95.05 (94.85 to 95.35) |
| diff-scroll | 3 / 0 | 88.08 (87.12 to 88.16) | 0, 1, 1 | 8.27 (8.27 to 8.29) | 15.18 (14.90 to 15.38) | 20.61 (19.71 to 20.76) | 36.2 (31.3 to 55.1) | 2300 (2299 to 2331) | 95.08 (94.41 to 95.97) |
| select-walk | 3 / 0 | 90.35 (88.87 to 90.62) | 0, 0, 0 | 8.30 (8.29 to 8.32) | 14.95 (14.41 to 15.21) | 20.62 (19.93 to 24.26) | 30.3 (29.7 to 30.5) | 599 (599 to 599) | 95.69 (94.48 to 95.84) |
| scroll-300s | 1 / 1 | 90.75 | 11 | 8.29 | 13.93 | 17.89 | 45.6 | 34238 | 97.41 |

| Memory (external) | valid / discarded | value |
|---|---|---|
| idle at 25 s (footprint), MB | 3 / 0 | 93.6 (93.6 to 93.9) |
| idle, in-process figure at end (not used for a mark), MB | | 124.0 (124.0 to 124.3) |
| five-minute run, footprint at 15 s and 285 s, MB | 1 / 1 | 127.6 to 121.2 (growth -5.0 %, sample times [15, 285] s) |
| five-minute run, in-process peak, MB | | 129.1 |

### Warnings (runs kept)

- `runs/gpui/scroll-300s-01-a2.json`: probe was not the frontmost application early in the run
- `runs/gpui/scroll-300s-01-a2.json`: window not the active window in 68 frames

### Discarded runs: 1

| File | Scenario | Reasons | Frames | Slots on time % |
|---|---|---|---|---|
| `runs/gpui/scroll-300s-01-a1.json` | scroll-300s | script: frames 26243 below 80 percent of expected 36000.000; frames 26243 below 80% of expected 36000 | 26243 | 90.81 |

## slint

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 529 ms of 10 runs | **FAIL** | median 497 ms; in-main median 491 ms; max 400 ms if taken before the buffer swap (Slint only) |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external footprint at 25 s of idle: every run < 100,000,000 bytes | max 209.1 MB of 3 runs | **FAIL** | median 167.9 MB; under 100 MiB: FAIL |  |
| Under 10% growth after five minutes of scrolling | (footprint at 285 s - at 15 s) / at 15 s < 10% | -1.2 % (218.5 MB to 216.0 MB) | **PASS** | absolute -2.6 MB |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 98.66 % | **PASS** | median 99.17 %, max 99.46 %; render-start series (secondary): min 98.75 % | trivial rows: min 80.73 %, median 81.65 % |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 0, 0, 0, 0, 0 | **PASS** | worst run 0; render-start series (secondary), per run: 0, 0, 0, 0, 0 | trivial rows: per run: 0, 1, 1 |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 497 (437 to 529) | 491 (432 to 524) |

Warm-up launch (not in the statistics): since launch 1519 ms, in-main 777 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 99.17 (98.66 to 99.46) | 0, 0, 0, 0, 0 | 8.33 (8.32 to 8.35) | 9.72 (9.67 to 9.91) | 11.67 (11.17 to 13.15) | 24.5 (19.2 to 28.1) | 2378 (2365 to 2383) | 99.21 (98.75 to 99.37) |
| scroll-trivial | 3 / 0 | 81.65 (80.73 to 83.27) | 0, 1, 1 | 8.98 (8.87 to 9.10) | 16.92 (16.71 to 16.99) | 22.77 (21.11 to 23.04) | 33.1 (32.2 to 37.1) | 2033 (2023 to 2080) | 84.40 (83.60 to 85.99) |
| scroll-topo | 2 / 0 | 98.52 (98.46 to 98.58) | 0, 0 | 8.34 (8.33 to 8.34) | 9.70 (9.68 to 9.72) | 13.67 (13.38 to 13.95) | 23.8 (23.7 to 23.9) | 2360 (2359 to 2361) | 98.46 (98.42 to 98.50) |
| scroll-stream | 3 / 0 | 98.62 (96.16 to 98.87) | 0, 0, 0 | 8.36 (8.33 to 8.38) | 9.95 (9.94 to 11.52) | 13.04 (12.86 to 15.74) | 25.9 (24.8 to 28.8) | 2362 (2303 to 2364) | 98.54 (96.28 to 98.66) |
| diff-scroll | 3 / 0 | 96.05 (95.25 to 96.56) | 0, 0, 0 | 8.37 (8.37 to 8.39) | 11.64 (11.48 to 12.31) | 15.83 (15.18 to 15.90) | 29.8 (22.1 to 30.9) | 2313 (2306 to 2333) | 96.30 (96.21 to 97.29) |
| select-walk | 3 / 0 | 98.52 (89.67 to 98.52) | 0, 0, 0 | 8.34 (8.34 to 8.39) | 9.85 (9.72 to 14.73) | 13.68 (13.11 to 17.15) | 26.6 (24.7 to 27.1) | 599 (599 to 599) | 98.52 (91.60 to 98.68) |
| scroll-300s | 1 / 0 | 99.14 | 0 | 8.35 | 9.66 | 11.71 | 29.2 | 35712 | 99.23 |

| Memory (external) | valid / discarded | value |
|---|---|---|
| idle at 25 s (footprint), MB | 3 / 0 | 167.9 (167.6 to 209.1) |
| idle, in-process figure at end (not used for a mark), MB | | 136.6 (136.5 to 137.0) |
| five-minute run, footprint at 15 s and 285 s, MB | 1 / 0 | 218.5 to 216.0 (growth -1.2 %, sample times [15, 285] s) |
| five-minute run, in-process peak, MB | | 150.6 |

### Discarded runs: 0

None.

## slint / femtovg-wgpu (SECONDARY renderer)

SECONDARY result set: a different renderer; never mixed with the primary set.

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 296 ms of 10 runs | **PASS** | median 285 ms; in-main median 279 ms; max 280 ms if taken before the buffer swap (Slint only) |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external memory at 25 s of idle: every run < 100,000,000 bytes | no memory sample | **NOT MEASURED** |  |  |
| Under 10% growth after five minutes of scrolling | (memory at 285 s - at 15 s) / at 15 s < 10% | no valid scroll-300s run with both memory samples | **NOT MEASURED** |  |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 98.51 % | **PASS** | median 98.80 %, max 99.04 %; render-start series (secondary): min 98.63 % | trivial rows: no run |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 0, 0, 0, 0, 0 | **PASS** | worst run 0; render-start series (secondary), per run: 0, 0, 0, 0, 0 | trivial rows: no run |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 285 (273 to 296) | 279 (266 to 290) |

Warm-up launch (not in the statistics): since launch 1193 ms, in-main 311 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 98.80 (98.51 to 99.04) | 0, 0, 0, 0, 0 | 8.37 (8.36 to 8.38) | 10.26 (10.22 to 10.43) | 12.89 (12.36 to 13.27) | 18.4 (18.1 to 25.9) | 2380 (2376 to 2385) | 98.76 (98.63 to 98.92) |

### Discarded runs: 0

None.

## slint / skia (SECONDARY renderer)

SECONDARY result set: a different renderer; never mixed with the primary set.

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 291 ms of 10 runs | **PASS** | median 282 ms; in-main median 276 ms; max 283 ms if taken before the buffer swap (Slint only) |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external memory at 25 s of idle: every run < 100,000,000 bytes | no memory sample | **NOT MEASURED** |  |  |
| Under 10% growth after five minutes of scrolling | (memory at 285 s - at 15 s) / at 15 s < 10% | no valid scroll-300s run with both memory samples | **NOT MEASURED** |  |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 98.92 % | **PASS** | median 99.00 %, max 99.29 %; render-start series (secondary): min 98.88 % | trivial rows: no run |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 1, 0, 0, 0, 0 | **FAIL** | worst run 1; render-start series (secondary), per run: 1, 0, 0, 0, 0 | trivial rows: no run |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 282 (273 to 291) | 276 (267 to 283) |

Warm-up launch (not in the statistics): since launch 1245 ms, in-main 346 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 99.00 (98.92 to 99.29) | 1, 0, 0, 0, 0 | 8.34 (8.33 to 8.34) | 10.03 (9.80 to 10.23) | 12.37 (12.09 to 12.81) | 18.2 (17.9 to 47.6) | 2381 (2377 to 2385) | 99.00 (98.88 to 99.29) |

### Discarded runs: 0

None.

