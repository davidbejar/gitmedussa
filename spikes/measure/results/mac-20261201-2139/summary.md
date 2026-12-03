# Measurement summary: Mac

Results folder: `~/code/gitmedussa/spikes/measure/results/mac-20261201-2139`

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
- load_average_start: { 3.93 5.63 6.21 }
- load_average_end: { 8.13 8.90 8.77 }
- memory_tool: footprint
- repository_commit: 1e44dcfef5c1669783959fc2b513527db1b86507

## gpui

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 274 ms of 10 runs | **PASS** | median 246 ms; in-main median 235 ms |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external footprint at 25 s of idle: every run < 100,000,000 bytes | max 83.2 MB of 3 runs | **PASS** | median 83.1 MB; under 100 MiB: PASS |  |
| Under 10% growth after five minutes of scrolling | (footprint at 285 s - at 15 s) / at 15 s < 10% | 3.7 % (116.9 MB to 121.2 MB) | **PASS** | absolute 4.3 MB |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 84.94 % | **FAIL** | median 85.90 %, max 87.50 %; render-start series (secondary): min 92.53 % | trivial rows: min 87.98 %, median 88.14 % |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 0, 2, 3, 1, 3 | **FAIL** | worst run 3; render-start series (secondary), per run: 0, 1, 2, 1, 1 | trivial rows: per run: 4, 2, 3 |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 246 (210 to 274) | 235 (203 to 259) |

Warm-up launch (not in the statistics): since launch 1173 ms, in-main 708 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 85.90 (84.94 to 87.50) | 0, 2, 3, 1, 3 | 8.36 (8.35 to 8.39) | 15.87 (15.23 to 16.68) | 21.39 (20.75 to 21.88) | 39.4 (31.6 to 76.8) | 2267 (2256 to 2297) | 93.18 (92.53 to 94.64) |
| scroll-trivial | 3 / 0 | 88.14 (87.98 to 88.24) | 4, 2, 3 | 8.45 (8.45 to 8.47) | 16.30 (15.68 to 16.31) | 22.68 (21.75 to 23.51) | 39.0 (35.2 to 44.5) | 2237 (2225 to 2250) | 90.68 (90.56 to 91.46) |
| scroll-topo | 2 / 0 | 85.15 (84.46 to 85.83) | 3, 1 | 8.36 (8.34 to 8.39) | 16.72 (16.62 to 16.81) | 24.20 (24.11 to 24.29) | 39.9 (37.6 to 42.2) | 2243 (2241 to 2245) | 92.46 (92.41 to 92.50) |
| scroll-stream | 3 / 0 | 85.19 (84.79 to 88.38) | 1, 1, 0 | 8.35 (8.34 to 8.35) | 16.32 (15.30 to 16.38) | 21.95 (21.84 to 22.69) | 34.1 (32.3 to 42.8) | 2260 (2257 to 2281) | 93.08 (92.69 to 94.41) |
| diff-scroll | 3 / 0 | 86.34 (86.33 to 87.10) | 1, 0, 3 | 8.35 (8.34 to 8.36) | 15.81 (15.68 to 16.16) | 21.90 (20.87 to 22.35) | 34.2 (30.0 to 35.9) | 2261 (2251 to 2276) | 93.16 (92.48 to 94.05) |
| select-walk | 3 / 0 | 87.32 (87.19 to 89.81) | 2, 1, 1 | 8.34 (8.33 to 8.34) | 15.15 (14.48 to 15.53) | 21.67 (19.06 to 22.47) | 70.8 (63.0 to 72.3) | 599 (599 to 599) | 93.30 (92.15 to 94.03) |
| scroll-300s | 1 / 0 | 88.04 | 29 | 8.34 | 15.44 | 21.54 | 50.9 | 34264 | 94.07 |

| Memory (external) | valid / discarded | value |
|---|---|---|
| idle at 25 s (footprint), MB | 3 / 0 | 83.1 (82.8 to 83.2) |
| idle, in-process figure at end (not used for a mark), MB | | 95.8 (77.8 to 99.4) |
| five-minute run, footprint at 15 s and 285 s, MB | 1 / 0 | 116.9 to 121.2 (growth 3.7 %, sample times [15, 285] s) |
| five-minute run, in-process peak, MB | | 124.0 |

### Discarded runs: 0

None.

## slint

### Pass marks (mechanical)

| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |
|---|---|---|---|---|---|
| First drawn rows under 300 ms, warm | every warm startup run's first_rows_since_launch_ms < 300 | max 674 ms of 10 runs | **FAIL** | median 651 ms; in-main median 642 ms; max 455 ms if taken before the buffer swap (Slint only) |  |
| First drawn rows under 1 s, cold | every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot) | no cold run supplied | **NOT MEASURED** |  |  |
| Under 100 MB memory, idle | external footprint at 25 s of idle: every run < 100,000,000 bytes | max 158.5 MB of 3 runs | **FAIL** | median 157.1 MB; under 100 MiB: FAIL |  |
| Under 10% growth after five minutes of scrolling | (footprint at 285 s - at 15 s) / at 15 s < 10% | 3.1 % (211.2 MB to 217.8 MB) | **PASS** | absolute 6.6 MB |  |
| 95% of scroll frames within one screen refresh | slots on time % of every valid scroll run >= 95 (5 runs) | min 94.26 % | **FAIL** | median 97.76 %, max 98.17 %; render-start series (secondary): min 95.16 % | trivial rows: min 79.31 %, median 80.51 % |
| None over 33 ms | zero intervals over 33 ms in every valid scroll run (5 runs) | per run: 0, 0, 0, 1, 0 | **FAIL** | worst run 1; render-start series (secondary), per run: 0, 0, 1, 0, 0 | trivial rows: per run: 5, 2, 6 |
| Drag onto a row and the right-click menu work on both systems | by hand: CHECKLIST.md |  | **NOT MEASURED** |  |  |

### Scenarios (median, range over valid runs)

| Start-up | valid / discarded | since launch ms | in-main ms |
|---|---|---|---|
| startup | 10 / 0 | 651 (610 to 674) | 642 (603 to 666) |

Warm-up launch (not in the statistics): since launch 1534 ms, in-main 983 ms.

| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |
|---|---|---|---|---|---|---|---|---|---|
| scroll | 5 / 0 | 97.76 (94.26 to 98.17) | 0, 0, 0, 1, 0 | 8.35 (8.35 to 8.39) | 10.78 (10.07 to 13.05) | 14.34 (13.70 to 17.21) | 28.0 (19.6 to 34.4) | 2357 (2281 to 2364) | 98.29 (95.16 to 98.54) |
| scroll-trivial | 3 / 1 | 80.51 (79.31 to 82.11) | 5, 2, 6 | 8.81 (8.78 to 8.89) | 17.85 (17.38 to 18.29) | 24.27 (23.35 to 27.08) | 40.2 (36.2 to 45.3) | 2008 (1970 to 2020) | 82.54 (80.94 to 82.73) |
| scroll-topo | 2 / 0 | 97.51 (97.18 to 97.84) | 0, 0 | 8.35 (8.35 to 8.35) | 10.69 (10.64 to 10.75) | 14.49 (14.23 to 14.76) | 25.4 (23.2 to 27.5) | 2347 (2343 to 2351) | 97.75 (97.50 to 98.00) |
| scroll-stream | 3 / 0 | 95.78 (95.10 to 96.38) | 0, 0, 0 | 8.38 (8.38 to 8.38) | 11.95 (11.44 to 12.28) | 15.42 (15.32 to 16.13) | 23.4 (23.1 to 29.0) | 2314 (2289 to 2315) | 96.54 (95.42 to 96.62) |
| diff-scroll | 3 / 0 | 90.01 (89.81 to 91.01) | 0, 0, 1 | 8.51 (8.48 to 8.52) | 14.78 (14.66 to 14.81) | 19.31 (18.78 to 19.74) | 30.6 (29.9 to 33.4) | 2217 (2204 to 2226) | 92.46 (91.95 to 92.83) |
| select-walk | 3 / 0 | 97.72 (97.08 to 98.04) | 1, 0, 0 | 8.33 (8.32 to 8.34) | 10.50 (10.10 to 10.99) | 14.14 (13.24 to 14.17) | 23.1 (16.2 to 44.0) | 599 (599 to 599) | 98.04 (97.72 to 99.01) |
| scroll-300s | 1 / 0 | 96.69 | 8 | 8.36 | 10.89 | 15.54 | 41.9 | 34981 | 97.20 |

| Memory (external) | valid / discarded | value |
|---|---|---|
| idle at 25 s (footprint), MB | 3 / 0 | 157.1 (156.7 to 158.5) |
| idle, in-process figure at end (not used for a mark), MB | | 103.2 (102.9 to 106.7) |
| five-minute run, footprint at 15 s and 285 s, MB | 1 / 0 | 211.2 to 217.8 (growth 3.1 %, sample times [15, 285] s) |
| five-minute run, in-process peak, MB | | 124.7 |

### Discarded runs: 1

| File | Scenario | Reasons | Frames | Slots on time % |
|---|---|---|---|---|
| `runs/slint/scroll-trivial-01-a1.json` | scroll-trivial | script: frames 1877 below 80 percent of expected 2400; frames 1877 below 80% of expected 2400 | 1877 | 74.93 |

