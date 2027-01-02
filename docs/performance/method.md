# Method

How a gitMedussa benchmark run works, from the command to the committed summary, and what each
figure on [Results](results.md) actually measures. It is for a reader who wants to check that the
numbers mean what they say, or to repeat the run on their own Mac. The detailed reference, with
every field of every result file, is the [benchmark document](../benchmarks/README.md); this page
is the plain-language version of it.

The short version: one script starts the real release build of the application many times, in a
real window, on a generated repository of 100,000 commits. The application measures some figures
itself, the script measures others from outside with the operating system's own tools, and a
separate program does the arithmetic. Nothing is timed in CI.

## What runs

| Part | File | What it does |
|---|---|---|
| The script | `tools/bench/bench-mac.sh` | Checks the run conditions, builds, makes the data set, launches the application one scenario at a time, reads memory from outside, then calls the analysis. macOS only. |
| The data set maker | `tools/bench/prepare-dataset.sh`, `crates/gitmedussa-testrepo` | Makes or reuses the synthetic repository. See [The test repository](dataset.md). |
| The product's bench modes | `crates/gitmedussa/src/bench/` | The release binary measures itself when started with `--bench <scenario>`: it opens its real window, drives it, and writes one JSON result file. Normal users never see these modes. |
| The helpers | `tools/bench/bench_helpers.py` | Reads processor time with `ps`, reads the window-buffer memory, copies the data set for the launches that change files. |
| The analysis | `tools/bench/analyze.py` | Applies the gates, computes medians and percentiles, writes `summary.md` and `summary.json`, updates the index in the benchmark document. |
| The privacy check | `tools/bench/privacy-check.sh` | Searches the results for the home folder, user name and host names before anything is committed. The run fails if it finds one. |
| The page generator | `tools/bench/results_tables.py` | Builds the tables and charts of [Results](results.md) from the committed summaries. |

## One run, step by step

```mermaid
sequenceDiagram
    participant S as bench-mac.sh
    participant L as Launcher
    participant P as Product in bench mode
    participant O as footprint and ps
    participant A as analyze.py
    S->>S: check power, screen lock, no build running
    S->>S: build the release binary with --locked
    S->>S: make or reuse the data set, write machine.json
    loop each launch of the plan
        S->>S: check the conditions again
        S->>L: start, with a fresh empty settings folder
        L->>P: read the wall clock, then exec the product
        P->>P: open the real window, load the repository, run the scenario
        S->>O: at fixed seconds after launch, read the footprint
        O-->>S: bytes
        P-->>S: write the result file, exit
        S->>S: check the conditions after, write one line to launches.jsonl
    end
    S->>A: analyse the folder
    A-->>S: summary.md, summary.json, results index
    S->>S: privacy check of every file
```

### 1. The run conditions

The script refuses to start (exit code 10), or waits with `--wait`, unless:

- the Mac is on mains power (`pmset -g batt`);
- the screen is not locked, because GPUI draws nothing while the screen is locked or the window is
  hidden;
- no `cargo` or `rustc` process is running, so no build disturbs a timing.

The conditions are checked again before and after every launch. A launch during which one of them
changed is discarded with that reason and tried again. The script keeps the machine and display awake
with `caffeinate` for its whole run. It never uses `osascript` or System Events. **The load average is
not a condition.** It is recorded in `machine.json` and shown in each summary (5.92 at the start of
the 0.5.1 run), but a busy machine does not stop a run.

### 2. Build, data set, machine record

The script builds the release binary with `cargo build --release --locked`, using a stable Rust
toolchain. It makes the data set (about 40 s the first time, then reused from a cache folder outside
the repository, after checking its head commit and its commit-graph file), and writes `machine.json`:
model, chip, memory, macOS version, display, power state, load average at the start and the end, the
commit being measured, whether the working tree is clean, the compiler, the data set's name and head,
and the planned number of each launch. No user name, host name or home folder is written.

### 3. The launches

Each launch is one process of the real application, started through a one-line Python launcher
that reads the wall clock in whole milliseconds and then replaces itself with the product
(`execv`), so the process keeps its id and the product knows the launcher's start time. Start-up and
dynamic linking are inside the measured time.

Every launch gets an empty, fresh settings folder (`GITMEDUSSA_SETTINGS_DIR`), and the bench modes
read and write no settings anyway, so a run can never touch the settings of the person who runs it.
A launch that fails, times out, runs with the screen locked, or whose window does not show the
repository is discarded, recorded with its reason, and tried again, up to three times. A launch
that still fails after three tries is recorded as "GAVE UP" and the summary reports the figure as
not measured.

The window of every bench launch is pinned: 1,280 by 800 logical points (2,560 by 1,600 pixels at
scale 2.0 on the maintainer's Mac), at a whole-point position, not resizable, with the frame-rate
cap of an inactive window lifted. A run whose window is another size is reported as a problem and its
frames are left out of the frame figures.

### 4. The plan

In order, for a full run on the 100,000-commit data set (`plan_main` in `bench-mac.sh`):

| Launches | Scenario | Gate or recorded |
|---|---|---|
| 1 discarded, then 10 | start-up: empty window to first frame | recorded |
| 3 | idle, empty window, 30 s, memory read at 25 s | recorded |
| 1 discarded, then 10 | first rows on the data set | gate 1 |
| 3 | idle with the repository open, 30 s, read at 25 s | gate 2 |
| 1 | scroll for 300 s, memory read at 15 s and 285 s | gate 3 and frame times |
| 1 | diff (5 repetitions after 1 discarded, 5 memory cycles, inside one launch) | recorded |
| 3, 2, 1 | ahead and behind counts; idle processor with the watcher on (50 s); change on disk to the view | recorded |
| 3, 3, 1 discarded then 10 | search; idle with three tabs (35 s); first rows with three restored tabs | recorded |
| 3 | file history and blame of the long file (30 s) | recorded |
| 3 | hide, solo and show all of one branch (5 repetitions after 1 discarded), then idle with a branch soloed (40 s) | recorded |

The 0.5.1 run took 20 minutes from the start of the script to the end of the last launch (00:04 to
00:24 UTC on 2026-12-13, `machine.json`), build and data set check included; the launches
themselves added up to 15 minutes.

## How each figure is measured

Every figure names what exactly was timed, with its clock and its resolution. "Product" means the
application measures it itself in its bench mode; "script" means the script reads it from outside.

| Figure | Who | Tool and clock | What is timed | Resolution and caveats |
|---|---|---|---|---|
| First rows (gate 1) | product, with the launcher's clock | wall clock, minus the launcher's epoch | Launcher's `execv` to the end of the first frame that shows commit rows | Launcher clock truncated to the millisecond (bias up to 1 ms). The first frame of a repository run is an empty "loading" frame and is not this figure. |
| Empty window to first frame | product | the monotonic clock from the first statement of `main`; also the launcher's clock | To the first frame GPUI presented | The clock stops right after `present()` returned: on macOS the Metal command buffer is committed, the frame is not yet on the glass, which is a few milliseconds more. |
| Idle memory (gate 2), growth (gate 3) | script | `/usr/bin/footprint -f bytes --noCategories <pid>` | The process's physical footprint at a fixed second after launch | Sample times are whole seconds and polled every 0.2 s. Footprint is what the system charges to the process. `ps` resident size is recorded, never gated. |
| Frame times | product | the interval between runs of a per-frame callback | Every frame of the 300 s scroll (about 35,800 frames) | The log is allocated and touched before the scroll starts, so recording never allocates. 8.333 ms is one frame at 120 Hz. |
| Diff times | product | polling every millisecond on the foreground thread | Selecting a commit to its changed-file list and its line counts; a file click to its first painted rows | Each is the end of the work plus up to about 1 ms; the painted-rows figures also include up to one frame. |
| Diff memory | product on its own process | `footprint` and `ps`, after a 2 s rest | Before any diff, then five cycles of open and close | The same tool and quantity as the gates. Live heap is not recorded. |
| Change on disk to the view | product with a helper | the same machine's wall clock | A helper makes a new file in a throwaway copy of the data set; the product notes when its state knows it and when the frame that draws it ends | Includes the watcher's 200 ms quiet period by design. |
| Idle processor | script | `ps -o time=` read at 12 s and 42 s | Processor seconds between the two readings, as a percentage of one core | `ps` gives hundredths of a second, so about 0.1 % over 30 s. |
| Ahead and behind | product | monotonic clock | From the first statement of `main` to the moment the left panel holds the counts | Needs branches with an upstream; the plain data set has none, so it reads "not applicable". |
| Search | product | polls until the search has caught up with every row | From the query being set to the count settled | Paced by the frames: one slice of about half a millisecond per frame. It is the time a user waits, not processor time. |
| Idle with three tabs | script | `footprint`, 30 s after launch | Three full histories open as tabs, the first shown | Two more copies of the data set are loaded first, so idle starts later. |
| History and blame | product | `std::time::Instant` | From the request to open the history, or the File side, to the end of the frame that shows the point | The first blame result includes a 200 ms wait the product always makes before it starts a blame. |
| Hide, solo and show all | product | `std::time::Instant` | From just before the call (`hide`, `solo`, `show_all`) to the end of the next frame presented with the new rows, and the call alone | The frame is up to 8.3 ms at 120 Hz. Few rows leave the graph on this data set, so it is the cost of working out the rows shown again. |
| Idle with a branch soloed | script | `footprint`, 33 s after launch | The window with one branch soloed (every other branch hidden), nothing happening | Read inside the idle stretch, which starts after the choice of the branch and the repetitions. |
| Lane-colour lookup of the blamed commits | product | `std::time::Instant` | One full `GraphView::lane_colours_of` call over every distinct blamed commit, after the blame is complete and the idle stretch is over | One call in each of the three history launches. |
| Window buffers | script | `footprint -f bytes <pid>` with categories, the `IOSurface` row | The memory of the window's drawables | Recorded beside the idle footprint, never gated. |

The "end of a frame" in the product's figures is taken from a deferred effect of the frame that
drew the point, which runs after the platform's `present()` returned. That is how the benchmark
tells a frame that shows a result from a frame that is merely queued.

### Warm-up and repetitions

- **Warm start.** One launch of the same binary is discarded first, and one more on the data set, so
  the file cache holds the product and the repository. One unofficial hand run saw the first launch
  on the data set after a build at 0.92 s against 0.21 to 0.23 s for later ones. Cold starts are
  not measured.
- **Repetitions.** Ten launches for first rows, three for each idle reading, one 300 s scroll (which decides the growth gate) and, from 0.6.1,
  five 90 s scroll launches whose frame figures are reported as a median. Inside
  the diff, search and change-to-view launches, five timed repetitions after one discarded. The
  summaries give median, minimum and maximum (the median of an even number is the mean of the two
  middle values). Frame percentiles use the nearest-rank rule, so every p95 or p99 is a real frame.
- **No warm-up for history and blame.** The three launches are not preceded by a discarded one, so
  the first may be the coldest.

## Official and unofficial runs

A result is **official** when it is not a quick test run, was not forced past a failed condition
(`--force`), has every planned launch valid, and was made with a clean working tree. Only official
runs are compared with each other and used on [Results](results.md). The previous result for a
comparison is the latest earlier official result of the same machine model, chip and memory. A run made
to compare two builds is never taken ([the shaders comparison](../benchmarks/shaders-comparison.md)). A round's baseline (below) is
taken as the previous result of that round's run, and of no other.

From 2027-01-01, by the maintainer's decision ("Same-day baseline, medians"), a round that could change performance also runs a
baseline of the previous version on the same day and compares the medians of the two. The gates do not change: first rows and idle
memory are still read on the worst run ([how an iteration runs](../project/iteration-process.md#speed-gates-and-the-benchmark)).
The baseline has a results label of its own, registered in `BASELINES` in `tools/bench/results_tables.py` (for iteration 7,
`iteration-7-baseline` beside `iteration-7`). It is made first, and its folder is committed under `docs/benchmarks/` before the round's
run starts: a folder not yet committed would leave the working tree unclean, and the round's run would not be official. A round's run
that finds no baseline says so with a warning in its summary and on the terminal. [Results](results.md) shows the two side by side on
medians.

**Scroll frames start a new series at 0.6.2** (the maintainer's decision of 2027-01-01). The GPUI of 0.6.2 can put off presenting a
frame on macOS, so the scroll-frame figures of 0.6.1 and earlier are not comparable with those of 0.6.2 and later.

Other runs exist and say so in their summary: a `--quick` run (one or two launches of each, to test
the script, never a result); a `--recorded-only` run (no gate launches, only the recorded
measurements, with the verdict "RECORDED MEASUREMENTS ONLY"); a run on the refs data set (its gates
read "RECORDED", never PASS or FAIL). Hand runs by agents, used for investigations such as the
window-buffer A/B in [Lessons](lessons.md), are not in the repository's result folders and are not
official.

## Repeat it on your own Mac

You need an Apple Silicon Mac, `git`, a stable Rust toolchain (an older one cannot build GPUI) and
the system Python 3. From the root of a clean checkout of the repository:

```sh
# 1. Make the data set (about 40 s, about 140 MB, kept in ~/Library/Caches/gitmedussa/bench)
tools/bench/prepare-dataset.sh

# 2. Test the script itself: a few launches, never a result
tools/bench/bench-mac.sh --quick --label try --out-root "$TMPDIR/bench-try" --no-index

# 3. A full run, unattended: waits for power, an unlocked screen and no builds
tools/bench/bench-mac.sh --label try --attempt 1 --wait --out-root "$TMPDIR/bench-try" --no-index
```

A full run is about 20 minutes once the release build exists; the first build from a fresh checkout takes longer. Leave the Mac alone while it runs: do not lock it, and put no other
window over the application's. The summary is `summary.md` in the results folder it prints. Your
figures will differ from the maintainer's: they depend on the chip, the memory, the macOS version,
the display and the load. Without `--out-root` the script writes into `docs/benchmarks/` and
updates the results index in the benchmark document, which is what the maintainer's run does.

To run the tests of the analysis and of the page generator:

```sh
/usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
```

To rebuild the tables of [Results](results.md) and the history on [Gates](gates.md) after a new
result is committed: `python3 tools/bench/results_tables.py` (with `--check` it only reports whether
they are out of date).

## Known sources of noise

- **Load.** Not a run condition. The one-minute load average at the start of the official runs was
  between 5.05 (0.3.0) and 25.65 (iteration 2 fix round, attempt 2); it was 5.92 for 0.5.1. No
  official run started on a quiet machine. The index on [Results](results.md) lists it for every
  run. A burst of slow launches among normal ones is the pattern of load from outside, but the
  cause is rarely proven.
- **The window must be drawn.** GPUI stops drawing when the window is hidden, covered or the screen
  is locked. The run then waits on a wall-clock limit and ends with `timeout` instead of a figure,
  which the script discards and retries. In iteration 2's fix round two scroll launches ended that
  way because the window was not the active one.
- **The window-buffer levels.** The idle footprint has two levels about 16.6 MB apart that depend on
  whether the window holds two or three drawables, not on the program. See
  [Lessons](lessons.md#two-or-three-window-buffers).
- **The macOS allocator.** Freed memory is not always returned, so a footprint after a large diff
  stays high. Compare cycles against each other, not "closed against before".
- **Test data.** Generated files whose lines are all alike. See [The test repository](dataset.md).
- **One run.** A release's recorded figures come from one official run. The baseline of round 0.6.2 ran the code of tag `v0.6.1`
  again and has rows of its own in the tables. From 2027-01-01 a round that could change performance also runs a same-day baseline
  of the previous version (above).
- **The frame marks.** The share of frames "over 8.33 ms" counts a perfect 120 Hz frame (8.333 ms
  once printed with three decimals) as over, so about half of all frames are "over". Read the
  percentiles and the count over 16.67 ms instead. The benchmark document lists the choice of the
  marks as open.

Next: the repository the benchmark runs on, on [The test repository](dataset.md).
