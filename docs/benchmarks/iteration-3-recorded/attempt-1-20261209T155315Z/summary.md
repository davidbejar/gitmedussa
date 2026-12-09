# Recorded measurements only: iteration-3-recorded

**This result holds recorded measurements only and no gate figures.** It is not a gate attempt and
has no gate verdict: the gate launches were not run. The gates of this iteration are in its own result.

Started 2026-12-09T15:53:15Z (UTC), commit `de32a32ca2`, working tree clean.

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
| Change to the view showing it | 313.2 | 255.8 | 314.2 | 5 |
| Change to the state (before the frame) | 307.1 | 252.7 | 309.9 | 5 |

### Idle processor use, watcher on

The repository open, the watcher on, nothing happening for 50 s. The processor time of the product is read twice
from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.

| Figure | Median | Min | Max | Runs |
|---|---|---|---|---|
| Processor seconds over the stretch | 0.01 | 0.00 | 0.01 | 2 |
| Seconds between the two readings | 30.1 | 30.0 | 30.2 | 2 |
| Percent of one core | 0.02 | 0.00 | 0.03 | 2 |

### Ahead and behind counts

NOT APPLICABLE: no local branch has an upstream on this data set, so there are no ahead and behind counts to time

## Run conditions

- Dataset prepared: synthetic-100k, 100000 commits, head `8542cb6c07`.
- Power: Now drawing from 'AC Power'.
- Load average at start { 4.72 6.95 7.65 }, at end { 2.52 5.21 6.84 }.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25).
