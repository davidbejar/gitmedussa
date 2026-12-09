# Recorded measurements only: iteration-3-recorded-refs

**This result holds recorded measurements only and no gate figures.** It is not a gate attempt and
has no gate verdict: the gate launches were not run. The gates of this iteration are in its own result.

Started 2026-12-09T15:56:06Z (UTC), commit `b9e0e7ed89`, working tree clean.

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
| Change to the view showing it | 314.2 | 296.7 | 328.4 | 5 |
| Change to the state (before the frame) | 307.4 | 288.0 | 320.7 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.01 | 0.00 | 0.01 | 2 |
| Seconds between the two readings | 30.0 | 29.9 | 30.1 | 2 |
| Percent of one core | 0.02 | 0.00 | 0.03 | 2 |

### Ahead and behind counts

400 local branches have an upstream; the step ran in mode: checked-out-only. Milliseconds after the repository was opened.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| From the first statement of `main` to the counts | 815.1 | 810.8 | 872.8 | 3 |
| From the launcher's clock to the counts | 821.1 | 818.0 | 878.6 | 3 |
| The step's own time (Git work) | 539.7 | 538.7 | 543.7 | 3 |

## Run conditions

- Dataset prepared: synthetic-100k-refs, 100000 commits, head `8542cb6c07`.
- Power: Now drawing from 'AC Power'.
- Load average at start { 3.50 5.20 6.78 }, at end { 4.63 4.88 6.39 }.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25).
