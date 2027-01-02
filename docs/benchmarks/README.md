# Benchmarks

**Reading this for the first time?** The Performance part of the documentation explains the
benchmark in plain language: the promise and the 0.5.1 figures in the [overview](../performance/overview.md),
the three limits and every gate run in [Gates](../performance/gates.md), how a run works in
[Method](../performance/method.md), the generated repository in [The test repository](../performance/dataset.md),
every figure of every committed run as tables and charts in [Results](../performance/results.md), and what the
measurements taught in [Lessons](../performance/lessons.md). This document stays the detailed
reference (every definition, every result field, how to add a scenario) and holds the results index
that `tools/bench/analyze.py` updates after each run.

After a new official run, run `python3 tools/bench/results_tables.py` and commit the pages.

Speed outranks everything else in this project, so every iteration is measured against fixed gates.
At the end of an iteration the main agent runs one script on the maintainer's Mac and the figures
are committed here. There are no timing checks in CI.

The tooling is in [`tools/bench/`](https://github.com/davidbejar/gitmedussa/tree/main/tools/bench): `bench-mac.sh` (the one script),
`prepare-dataset.sh` (makes or reuses the dataset), `analyze.py` (the arithmetic, the gates, the
summaries) and `test_analyze.py` and `test_prepare_dataset.py` (their tests). The
product measures itself: the released binary has the bench modes described in
[`crates/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md), and the script runs that binary.

## The gates

The data is the synthetic 100,000-commit repository, on the maintainer's Mac
([roadmap](../project/iteration-process.md#speed-gates-and-the-benchmark)).

| Gate | Limit | How it is decided |
|---|---|---|
| First rows drawn, warm start | under 350 ms (300 ms until 2026-12-10) | Every one of the 10 warm launches (after a discarded warm-up launch on the dataset) is under 350 ms, measured from the launcher's clock to the end of the first frame with rows (result field `first_rows_since_launch_ms`, scenario `first-rows`). The first frame itself is the empty "loading" frame and is not this figure. |
| Idle memory | under 120 MB (100 MB until 2026-12-10) | Every one of the 3 idle launches is under 120,000,000 bytes of physical footprint, sampled 25 s after launch. |
| Memory growth after five minutes of scrolling | under 10% | (footprint at the end - footprint at the start) / footprint at the start. |

The maintainer lifted the first rows limit from 300 ms to 350 ms and the idle memory limit from
100 MB to 120 MB on 2026-12-10, from iteration 4 on ("Lift to 350 ms", "Lift to 120 MB now"; the
memory growth limit stays under 10%). The results recorded under iteration 0 to 3 were judged
against the old limits and stay as recorded; they are not analysed again. The end-of-iteration run
of iteration 4 also records, without gating, the search time on 100,000 commits, the memory with
three tabs open, and the first rows with restored tabs.

A gate is never passed on part of its runs: with fewer valid runs than planned it stays "NOT
MEASURED" (a run already over the limit still fails it).

Frame timing is recorded and reported, and compared with the previous result in a table. It never
fails an iteration. The roadmap says a clear drop is flagged in the report; the analysis only shows
the change and does not flag it by itself.

Each gate is evaluated only on results with `"dataset": "synthetic-100k"` whose `commits` is exactly
the dataset's commit count (`dataset.commits` in `machine.json`, 100,000), and reads one of three
verdicts: PASS or FAIL with the figure, or "NOT MEASURED" with the reason when its input is
absent (no such run, or the run lacks the field or the memory samples) or cannot be trusted (a run
with another commit count, no commit count, or a machine file that does not say how many commits the
dataset has). The commit count outranks the figures: a run with the wrong count never fails a gate
either. A missing figure is never a pass. An iteration passes when no gate fails and all are measured.

**Iteration 0.** The product was an empty window. So the three gates were reported as
"NOT MEASURED", with the reason, and were never reported as passed (the committed iteration 0 files
still say "NOT MEASURABLE YET", the label of that time). What is measured and
recorded is the **empty window to first frame** (not the gate's "first rows") and the idle memory
of the empty window. These figures are the baseline that later iterations are compared with.

A gate becomes measurable when a result carries `"dataset": "synthetic-100k"`, the right `commits`
and the scenario that the gate reads (see "Adding a scenario"). The scenarios that open the
repository (`first-rows`, `scroll`, and `idle` with a repository) are in the product: a run with
`--repo` opens the folder like a folder on the command line, and a run whose load fails, stops or does
not finish, or whose window does not show that folder, ends with a non-ok status (and a non-zero exit
code) and so never counts.

## Idle memory is bimodal

Added on 2026-12-11. The idle footprint with a repository open has two levels, about 74 MB and
about 90 to 94 MB, from one launch to the next. The difference is one extra window drawable of
about 16.6 MB (2560 x 1600 x 4 bytes, window 1280 x 800 at scale 2.0), the effect described in
[the third window drawable](../research/gpui-third-drawable.md). So two official runs can differ
by about 16 MB without any change in the program. The fix round's run (94.5 MB) was on the high
level (read from the memory figure; the level was not recorded in that result); the iteration 4 run (78.5 MB) was on the low one. The evidence of 2026-12-11 is in the
research document. The gate (under 120 MB) holds on both levels. The remedy is the buffer work,
postponed again (the maintainer's decision of 2026-12-11, iteration 5). From iteration 5 the IOSurface total is
reported beside the footprint, so a reader sees at once which level a run was on: see "The window buffers
(recorded, not gated)" below. Not built: running enough idle repetitions to show both levels.

## The window buffers (recorded, not gated)

Added in iteration 5 (the maintainer's decision 12 of 2026-12-11). Every idle sample (the idle run of the empty
window, the idle run on the dataset that the memory gate reads, and the idle run with three tabs) gets a
second reading beside the footprint: `/usr/bin/footprint -f bytes <pid>` with its categories, the `IOSurface`
row, as the research note
[the third window drawable](../research/gpui-third-drawable.md) read it. It is taken just after the gate's
own reading and the resident size, which are the calls they always were. It is recorded in the launch line
(`iosurface_bytes`, the dirty bytes of the category, and `iosurface_regions`) and never gated; when `footprint`
gives nothing usable the sample is what it was before, and the run is still valid.

`summary.md` gets one added section, "Window buffers (IOSurface)", with a row for each idle run: the footprint,
the IOSurface total, the regions, the number of drawables and the level (`low` for two drawables, `high` for
three). The number of drawables is the IOSurface total divided by the size of one drawable, which the
analysis takes from the window the result reports (`window_width`, `window_height`, `scale_factor`: pixels
times 4 bytes plus 262,144 bytes, 16,646,144 bytes at 1280 x 800 and scale 2.0). A total that is not a whole
number of drawables (within 0.2) is listed as `unclear`. A run that does not report its window (the idle run
of the empty window does not) takes the size the other runs agree on, and the summary says so; when they do not
agree, or none reports one, its level is `unknown`. The
section appears only when a run has the figure, so older summaries read as they did, and no other line of the
summary changes. Gates, verdict and every other figure are the same with and without it.

## The long file of the dataset

Added in iteration 5 (decision 13), for the history and blame measurements (see "File history and blame" below). Until then the
dataset had only nine one-line files, so it could not exercise blame. The generator now also writes one long text
file, `src/graph/layout.rs`: about 5,000 lines (4,985 at the head), created in the root commit and changed by
2,040 of the 100,000 commits, spread over the whole history and over all 34 authors. Each change replaces,
inserts or deletes lines in one to three places. At the first change at or after three tenths of the history
(commit 6,162 of the 20,509 on the first-parent line of `main`, with 570 of the file's commits before it) the file
is moved from `src/core/graph_layout.rs`, with a small edit in the same commit, so `git log --follow` finds the
rename (similarity 99%). The changes ride on commits the history already makes, with a random stream of
their own: the commit count, the graph, the refs and every author, date and message are the same as before, and
only the trees, so the commit ids, differ. The head of `synthetic-100k` is now
`55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba` (it was `8542cb6c07617ff2992d57d6dcbdb2ea58f98612`). Only trunk
commits carry the file, because a merge keeps the tree of its first parent.

`prepare-dataset.sh` describes the file from the dataset itself, also when it reuses one (`dataset_long_file`,
`dataset_long_file_old`, `dataset_long_file_lines`, `dataset_long_file_commits`), `bench-mac.sh` writes it into
`machine.json` under `dataset.long_file` (`path`, `old_path`, `lines`, `commits`), and `summary.md` has one added
line in its run conditions, "Long file for blame", so a later result can name the file it measured. A
`--recorded-only` summary has both added parts too.

## The diff measurements (recorded, not gated)

From iteration 2 the product's `diff` scenario measures what the diff feature costs. These figures are
**recorded beside the gates and never gated**: they have their own section in `summary.md` and
`summary.json` (`diff`), and nothing in them changes a gate, the verdict, the group figures, the
comparison or whether a run is official. The launch is planned under `diff_plan` in `machine.json`, not
under `plan`, so a missing or failed diff launch is reported in its own section as "NOT MEASURED" with the
reason and is never a problem of the run. The analysis tests check that gates, verdict and every other
figure are the same with and without diff launches, valid or not.

**Data.** The diff dataset, `synthetic-100k-diff`: the same 100,000 commits as `synthetic-100k` (the
same generator and seed) and two commits of large files on top of `main` (so 100,002 commits; head
`3d20570baf984c2e7767fbf71ed72fad22734273` since iteration 5, when the long file below was added;
`ce40372fb268ab1410f8afe2cd4542285325c1af` before), made by `gitmedussa-testrepo --diff-fixtures` and cached
beside the plain dataset (`~/Library/Caches/gitmedussa/bench/synthetic-100k-diff-3d20570b`, about 150 MB, about
40 s to make, once). The fixtures are opt-in in the generator, so the plain dataset, its head and every other
repository the generator makes are unchanged (a test pins that). The two commits are dated in the far
future, so they are the first rows. The first adds three files in `bench-diff/`; the second changes about
one line in fifty of each (this commit, "the fixture commit", has three changed files):

| File | Lines on each side | Why |
|---|---|---|
| `typical.rs` | 300 | a typical file |
| `near-limit.rs` | 10,000 | 20,000 together: exactly the limit, which is not over it (the limit is 20,000 lines over both sides) |
| `forced.rs` | 200,000 | far over the limit: the diff is refused until "Load anyway" |

**How it is driven.** The product's own window and real worker (`open_main_window_with_options`); a
commit is selected with `GraphView::select_commit_row`, a file with `CommitDetailsPanel::select_file_at`
(a release build has no debug selectors, so nothing is clicked), a forced file is loaded by emitting
`DiffEvent::LoadAnyway` on the view, and the diff is closed with `MainView::clear_diff` (a new view each
time, with `record_painted` armed again). The run starts when the repository is loaded and its rows are
presented (the same gateway as the gates) and checks that the first row lists the three fixture files,
otherwise it ends with `no-fixtures` (exit code 6).

**What is measured**, in this order, inside one launch:

1. **Memory**, first, so that nothing else has opened a diff: one reading **before any diff** (the
   fixture commit's list is shown), then **5 cycles** of: open the 200,000-line forced diff, wait until its
   rows are painted, rest 2 s, read (**open**); close it, rest 2 s, read (**closed**). Each reading is the
   process's physical footprint from `/usr/bin/footprint -f bytes --noCategories <pid>` (the tool of the
   idle gate) and its resident size from `ps`, taken by the product itself on its own pid at the end of
   each rest, so each reading belongs to its state. The same moment also counts the `git` child processes
   of the product with `ps` (Unix only: `null` elsewhere). The file reader adds two while a diff is open.
2. **Times**, after one discarded repetition, over **5 repetitions** each of: select ten ordinary commits
   of the history (the first ten of the rows after the fixtures with changed files) and the fixture
   commit, each time to its **changed-file list** and to its **final line counts** (the list is there
   with counts still pending, then the counts arrive: both are recorded). The details worker keeps the
   answers of its last 8 commits, so the ten ordinary commits are cycled to keep every selection **cold**
   (read from Git), the fixture commit's included; the fixture commit is then selected once more right
   after, which is the **cached** figure. Then, from the file click (`select_file_at`) to the **first
   painted rows**, for the typical file, the near-limit file and the forced file. The forced file is two
   times: the click to the "too large" panel (`forced_toolarge_ms`), and "Load anyway" to the first
   painted rows (`forced_first_lines_ms`). The diff is closed between every two opens. The first rows
   are painted when the document is a text diff, its layout is not being built, it has rows, and the
   last frame painted rows (`DiffView::painted`). The summary gives median, minimum and maximum over
   the samples (ten ordinary commits a repetition, one of each other figure).

**Caveats.**
- The figures are of **test data**: generated files whose lines are all alike and one in fifty changed.
  Real files differ in line length and in how the changes are spread.
- Times are taken by polling the model every millisecond on the foreground thread, so each is the end of its
  work plus up to about a millisecond (the painted-rows figures also include up to one frame); "first painted rows" is seen after the frame that painted them, never
  before. It is a **drawn window** that is measured: GPUI stops drawing when the window is hidden, covered
  or the screen is locked. The run then waits on a wall-clock limit (90 s a step, 240 s in all) and ends
  with `timeout` (exit code 3) instead of a figure, which the script discards and tries again. This is why
  the official run needs the same conditions as the gates.
- **Allocator.** On this macOS version the allocator does not return freed, grown buffers to the system,
  so the footprint after closing a diff can stay near the footprint with it open although the heap is
  freed. The figures that say whether memory grows are therefore **the cycles against each other** (last
  against first, open and closed), not "closed against before". The first cycle also includes the one-time
  cost of the first diff (the worker's threads, the caches).
- **Live heap is not recorded**: the product has no counting allocator (those exist only in test
  binaries), and none was built for this.
- The memory is read by the product with `footprint` and `ps` on its own process, not by the script from
  outside as for the gates; it is the same tool and the same quantity, taken at the end of a rest.
- The run adds about 30 s to an official pass (two trial launches took 30 s each, on a loaded machine; 20 s of
  it are the rests before the memory readings), and about 15 s the first time, to make the diff dataset.

## The speed measurements of the automatic refresh (recorded, not gated)

By the maintainer's decision of 2026-12-06 three more speeds are recorded and not gated: the time from a
change on disk to the view showing it, the idle processor use with the watcher on, and the time for the
ahead and behind counts. They run on the data set of the run (`synthetic-100k`, or `synthetic-100k-refs`
with `--dataset`), after the gate launches and the diff launch, only when there is a data set. They have
their own section in `summary.md` ("Speed measurements (RECORDED, NOT GATED)") and their own key in
`summary.json` (`recorded`: `change_to_view`, `idle_cpu`, `ahead_behind`). Their launches are planned under
`recorded_plan` in `machine.json`, not under `plan`, so they are kept out of every gate, group figure,
problem, verdict, comparison and the exit code, valid or not; a missing or failed launch leaves its section
"NOT MEASURED" with the reason. The choices below are the working choices of the package that built them,
not decisions of the maintainer.

| Measurement | Plan name (launches) | Product scenario | What is read |
|---|---|---|---|
| Change on disk to the view | `change-to-view` (1) | `change-to-view` | 1 discarded and 5 timed repetitions inside one launch: milliseconds from just before a new file is made in the work tree to the product's state knowing it (`change_to_state_ms`) and to the end of the frame that draws it (`change_to_view_ms`). Median, min and max of the 5. |
| Idle processor use, watcher on | `idle-cpu` (2) | `idle`, with the dataset, 50 s | The product's cumulative CPU time from `ps -o time=`, read at 12 s and at 42 s after launch: processor seconds over the stretch, the seconds between the two readings, and the percent of one core. Both readings must lie inside the idle stretch (which starts when the load has ended and the rows are presented), with a second of room, or the launch is not counted. |
| Ahead and behind time | `ahead-behind` (3) | `ahead-behind` | From the first statement of `main` (and from the launcher's clock) to the moment the left panel holds the counts of the local branches that have an upstream, the step's own time (`tracking_elapsed_ms`), how many branches have an upstream and the mode of the step (`all`, or `checked-out-only` when the full count was over its 500 ms budget). The first result after the open is the one recorded. |

**Never written by the product.** The change is made by the script's helper
(`tools/bench/bench_helpers.py drive`), in a throwaway copy of the data set made for the launch in the
temporary folder (`bench_helpers.py copy`: a clone on APFS, its index refreshed, refused unless the copy is a
clean repository) and deleted after it. The cached `synthetic-100k` and `synthetic-100k-refs` folders are only
read. Product and helper meet in a folder next to the result file (`runs/change-to-view-01.sync/`, deleted
after the launch, by the exit trap if the run is interrupted, and by a sweep before the analysis; git ignores
such folders and the analysis never reads them): the product makes `ready-<i>` once the view is at rest, the helper reads the wall clock,
makes `gitmedussa-bench-change-<i>.txt` at the top of the work tree and publishes the reading as `t-<i>`; the
product, whose watcher is on, notes the moment the uncommitted row knows one more file, then the moment of the
next presented frame, and subtracts the helper's reading (the same machine's clock; the reading is taken just
before the file is made, so the figure includes the watcher's coalescing delay and the status read, which is
the point). The coalescing delay is the watcher's quiet period: a change is passed on only after nothing has
changed for 200 ms (`QUIET` in `crates/gitmedussa-core/src/watch/mod.rs`). So about 200 ms of every
change-to-view figure is that wait by design, not the cost of the status read or of the frame; read the figure
as "change to view, with the quiet period inside". A new file is a new state every time, so one repetition cannot be mistaken for the last. A launch
with `automatic_refresh_off` true is not counted: nothing would be heard.

**Idle processor.** The product measures nothing of itself here (no new dependency, no system call of its own):
the script reads `ps` from outside. `ps` gives the CPU time in hundredths of a second, so over 30 s the reading
is good to about 0.1 %. 100 % is one core. The helper that reads it also records the wall clock before and after
the call, and the analysis uses the middle of the two for the seconds between the readings.

**Ahead and behind on `synthetic-100k`.** The plain data set has no branch with an upstream
(`tracked_branches` is 0): the section reads "NOT APPLICABLE", with no figure. The refs data set has 400 local
branches with an upstream, so there the time is a figure; the step may fall back to the checked-out branch
alone, which the mode says.

**Adding them to an iteration whose gate run exists: `--recorded-only`.** The option runs only the build, the run
conditions, `machine.json` and these three measurements (with a dataset; no start-up, gate, warm-up or diff launch). Its
`machine.json` says `recorded_only: true` and has an empty `plan`. Its summary says in its first lines that it holds
recorded measurements only and no gate figures, is not a gate attempt, and has no gate section, no PASS and no
comparison; its verdict is `RECORDED MEASUREMENTS ONLY`, and its line in the results index has the kind `recorded only`.
It is never taken as the previous result of a later comparison. Use a label of its own, for example:

```sh
tools/bench/bench-mac.sh --recorded-only --label iteration-3-recorded
tools/bench/bench-mac.sh --recorded-only --label iteration-3-recorded-refs --dataset synthetic-100k-refs
```

Result fields of these scenarios are in "Result file of the product" below. In the script, `--quick` runs each
once (`idle-cpu` for 14 s, readings at 6 s and 12 s) and tests the script, never a result.

## Search, tabs and restored tabs (recorded, not gated)

By the maintainer's decision of 2026-12-10 the gates stay exactly as above (first rows under 350 ms, idle
memory under 120 MB, growth under 10 %), and from iteration 4 the benchmark also records, without any gate,
the three figures below. They run after every gate launch, the diff launch and the speed measurements, only when
there is a dataset, and are planned under `recorded_plan` in `machine.json` (not `plan`): so they are kept out
of every gate, group figure, problem, verdict, comparison and the exit code, valid or not. A figure that could
not be taken is discarded by the script (it says `DISCARD` or `GAVE UP`) and the summary says **NOT MEASURED**
with the reason, in its own section "Search, tabs and restored tabs (RECORDED, NOT GATED)"; it is never a pass
or a failure and never stops the gates. They have their own keys in `summary.json` (`recorded.search`,
`recorded.idle_tabs`, `recorded.first_rows_restored`). The tests of the analysis check that gates, verdict and
every other figure are the same with and without them, valid or not.

| Figure | Plan name (launches) | Product scenario | What is read |
|---|---|---|---|
| Search time on 100,000 commits | `search` (3) | `search` | After the load and the first rows (the gates' gateway), for each of two queries, in the real window: the time from `GraphView::set_search_query` to `search_caught_up()` over every loaded row, then the query is cleared. The frames of the window drive the search, one slice of about half a millisecond each, so the figure is mostly the number of slices times the frame interval: it is the time a user waits for the count to settle, not processor time, and it will not change if the scan itself gets a little faster or slower. The slices it took are recorded beside it (`search_*_slices`). One discarded repetition then 5 timed ones, for each query, inside each launch; the summary pools the samples of the 3 launches (15 a query) and gives median, min and max. Beside each time it records the match count (`search_common_matches`, `search_none_matches`), the rows scanned (`search_rows`, which must equal the commits or the launch does not count) the heap the search held (`search_*_heap_bytes`) and the slices it ran (`search_*_slices`, the last repetition). |
| Idle memory with three tabs open | `idle-tabs` (3) | `idle-tabs`, 35 s | Three repositories open as tabs: the dataset (the active tab) and two throwaway copies of it opened as the user would open them (`MainView::open_repository`), each loaded ("Loaded, refresh paused" is the decided behaviour of a background tab), then the first tab is shown again and the window is idle for 35 s. The memory is the gate's measure: the physical footprint from `/usr/bin/footprint`, read from outside 30 s after launch (the idle gate reads at 25 s; idle starts later here because two more repositories are loaded first, about 10 s after launch), with the resident size from `ps`. A launch whose result does not show 3 open and 3 started tabs does not count. |
| First rows with restored tabs | `first-rows-restored` (10, after 1 discarded warm-up launch) | `first-rows-restored` | The first-rows figure (`first_rows_since_launch_ms`: the launcher's clock to the end of the first frame with commit rows, taken by the gates' gateway) when the window starts from a saved session of three tabs with the dataset as the active tab (tab 0) and the two copies behind it. The session is built in memory by the product from `--repo` and the `--tab` arguments (`StartState::Restored`, `Remembered::new` on a `Settings` made in memory): the bench run opens no settings store and reads or writes no file. Only the active tab loads at start (the decided behaviour); the result says how many tabs were open and started (`tabs_open` 3, `tabs_started` 1), and the analysis warns if more than one had started. The tab count is the number of `--tab` arguments plus one, so a run can use more. Compare it with the gated first-rows median of the same run: the difference is the cost of restoring three tabs (the strip, the restore work), not a gate. |

**Queries.** Chosen from what the dataset generator writes (`crates/gitmedussa-testrepo/src/sim.rs`,
`data.rs`), searched as the box does it: case-insensitive substring in the first message line and the author's
name, the hash by prefix. `the` is a common word: it matches about 28,800 of the 100,000 commits (28,825 in a smoke
run on the cached dataset; the analysis warns, and still records, when the count is outside 10 % to 50 % of the rows). `zzqx`
matches nothing (it is not hexadecimal, so not a hash prefix either): the whole history is scanned and no row is
marked. Both are single-line and far under 256 characters, which a test pins: a query the search box would alter
makes the window redraw for ever.

**What the tabs figure means.** The two other tabs are APFS clones of the dataset (made once per run by
`bench_helpers.py copy`, in the script's temporary folder, removed at the end): three *distinct* folders of the same
100,000-commit history, because the same folder three times would be one tab by the "already open" rule. It is
therefore the worst realistic case for memory: three full-size histories, not three small repositories. It says what
three large repositories cost, not what the average user's three tabs cost. Compare it with the single-repository
idle figure of the same run to see the cost of two more tabs.

**Settings.** The script sets `GITMEDUSSA_SETTINGS_DIR` to a fresh temporary folder for every launch it makes and
removes it afterwards. The bench modes open no settings store anyway; the variable is belt and braces so a benchmark
run can never touch the real settings.

**Cost.** About 3 x 25 s for `search`, 3 x 55 s for `idle-tabs` and 11 x 8 s for `first-rows-restored`, plus the
two copies (a few seconds): about 7 minutes more than before.

**How the official run is started.** Unchanged: `tools/bench/bench-mac.sh --label iteration-4 --attempt 1`. It
prints each launch (`ok`, `DISCARD`, `GAVE UP`), then the summary, in which the section "Search, tabs and restored
tabs (RECORDED, NOT GATED)" holds the three figures, each with its median, min and max or its NOT MEASURED reason.

## File history and blame (recorded, not gated)

By the maintainer's decision 13 of iteration 5 (2026-12-11) the three gates stay the only gates, and the
benchmark records five more figures, without any gate: the time to the first history entry, the time to the full
history list, the time to the first blame result, the time to the complete blame, and the idle memory with the
history open. They are one launch of the product's `history` scenario, repeated 3 times, planned **last** (after
every gate launch, the diff launch and the other recorded ones), only when there is a dataset and the dataset has
the long file, and under `recorded_plan` in `machine.json` (not `plan`). So they are kept out of every gate, group
figure, problem, verdict, comparison and the exit code, valid or not; a launch that fails is only discarded
(`DISCARD` or `GAVE UP`) and the summary says **NOT MEASURED** with the reason. The tests of the analysis check that
gates, verdict and every other figure are the same with and without them.

**The data is the dataset's long file**: `src/graph/layout.rs` of `synthetic-100k` (see "The long file of the
dataset": 4,985 lines at the head, 2,040 commits, moved once from `src/core/graph_layout.rs`). The script reads its
path from the dataset (`prepare-dataset.sh` prints it, `machine.json` records it under `dataset.long_file`) and gives
it to the product with `--file`. A dataset without the long file (an older cached one) has no history launch.

**What each figure measures.** In the real window, with the installed `git`, after the repository is loaded and its
first rows are presented (the gates' gateway):

| Figure | Result field | From | To |
|---|---|---|---|
| First history entry | `history_first_entry_ms` | the request to open the file history of the file at the commit `HEAD` names (`MainView::open_file_history`, Diff side, the call the History button makes) | the end of the frame that shows the first entry of the list (`HistoryPoint::FirstEntryShown`) |
| Full history list | `history_list_complete_ms` | the same request | the end of the frame that shows the list complete, the earlier history ended (`HistoryPoint::ListComplete`) |
| Text of the file (extra, same run) | `history_text_ms` | the request for the File side with "Show blame" on and both switches off (`FileView::set_blame(true)` and `HistoryView::set_view_kind(File)` on the screen the first request opened in Diff view: the same state the menu's "File blame" (`MainView::open_file_blame`) ends in, reached without the menu) | the end of the frame that shows the text of the file (`FilePoint::TextShown`) |
| First blame result | `history_first_blame_ms` | the File side request | the end of the frame that shows the first blame result (`FilePoint::FirstBlameShown`) |
| Complete blame | `history_blame_complete_ms` | the File side request | the end of the frame that shows every line blamed (`FilePoint::BlameComplete`) |
| Idle memory with the history open | the `idle` sample of the launch | | the physical footprint from `/usr/bin/footprint` and the resident size from `ps`, read from outside 25 s after launch, with the History open, **File side shown and the blame complete**, nothing happening |

The first blame result includes a wait of 200 ms that the product always makes after a file is shown before it starts
the blame (a selection settles first, `SELECTION_SETTLE`); the result names it (`history_blame_settle_ms`) and the summary
says so. The blame is plain (both switches off): "Detect moved lines" and "Detect copied lines" are much slower in Git and
are not measured. The window-buffer (IOSurface) memory of the same sample is recorded beside the footprint, in the
table of window buffers of the summary, as for the other idle runs (decision 12).

**Clock and "shown".** The times are `std::time::Instant` readings, the clock of the first-rows figure (`Run::t0`), taken in
the product: no clock of the script and no launcher epoch is involved. A point is "shown" in the sense of the other
figures: the screen tells its sink from a deferred effect of the frame that drew it, which runs after the platform's
`present()` returned (rule A6 of the GPUI rules). The two sinks are armed only by this scenario; in a normal start nothing is
armed, no clock is read and nothing is allocated for them. Each launch gives one figure of each time and the summary pools the
launches (median, min, max). There is no discarded warm-up launch: the dataset's files have been read by the gate launches before, which is
an expectation, not a checked fact, so the first of the three launches may be the coldest.

**The memory sample must be inside the idle stretch.** The idle stretch starts when the list, the text and the blame are all
shown, which depends on the machine (a shell run of `git log --follow` and `git blame --incremental` on the cached dataset took about 0.7 s and 1.0 s, so an estimate is 5 to 10 s after launch). The result says when it began (`history_idle_started_ms`, from the first statement of
`main`; the analysis adds `main_start_after_launch_ms`), and the analysis counts a memory sample only if it lies inside the
stretch with one second of room at each end. A sample outside it is listed ("Not counted") and the times of the launch still
count. Planned: 3 launches of 30 s, a nominal time of 50 s each (the killer allows 60 s more), the sample at 25 s.

**Failures.** The scenario ends with a status other than `ok` (and the script discards the launch) when: the history did not open or
has no entry or its list failed (`history-not-shown`, exit 6); the File side showed a notice (a deleted, binary or too large
file) or the blame failed or was stopped (`file-view-failed`, exit 6); the list, the text and the blame were not all shown within 60 s
of the load (`timeout`, exit 3, for example when the window is hidden and GPUI draws nothing).

**Result fields.** Besides the common ones: `history_file`, `history_entries`, the five times above (milliseconds),
`history_file_lines`, `history_blamed_lines` (a blame that did not reach every line is not counted), `history_blame_settle_ms`,
`history_idle_started_ms` and `idle_seconds`. The analysis checks the file against `dataset.long_file` and warns when the list has
another number of entries than the file has commits.

**The blame runs alone.** The blame is asked for after the history list is complete, so the history's `git log` has ended and
git's caches are warm when the blame starts. A user who opens "File blame" from the menu starts both at once, so this figure is
not that case.

**Older results.** A result of an earlier iteration has no history launch and no `history` plan, so it has no such section: the
committed results of iterations 3 and 4 (0.4.0 and 0.4.1 among them) re-render with this analysis the same as the previous analysis
rendered them, not as they are committed. The committed `summary.json` of iterations 4 and 4-fixes lacks the `window_buffers` block, and
the committed `summary.md` of iteration 3 shows the older gate limits. A test compares the `summary.md` of 0.4.0 and 0.4.1 with their
re-rendering. A `summary.md` of this iteration or later has the section "File history and blame (RECORDED, NOT GATED)" after the iteration 4
figures.

**Lane-colour lookup of the blamed commits (added in iteration 6, recorded, not gated).** A reviewer asked what the lookup
that colours the blame gutter's bands costs on a history that is not a straight line: the 2.65 ms measured before was on a linear
chain. After the idle stretch of each `history` launch, so that the five times and the memory sample above are what they were, the
product times one full lane-colour lookup: the call the File view makes through its `LaneLookup`, `GraphView::lane_colours_of`,
asked once for every distinct commit of the complete blame, over the graph of the 100,000-commit dataset as it is laid out then. It
is the same call the view makes when blame results arrive or the graph's rows change (`crates/gitmedussa/src/history/file_view/lanes.rs`),
never one per frame, and no extra launch is made: each of the three launches gives one figure (`history_lane_lookup_ms`). Beside it
the result says how many distinct commits were asked (`history_lane_lookup_commits`), how many the graph had a lane for
(`history_lane_lookup_found`) and how many rows the graph had (`history_lane_lookup_rows`). **Is the graph branchy?** Yes: the
dataset has 12,153 merges (526 of them octopus), up to 24 topic branches open at the same time and 150 unmerged branches, so the lane
replay passes through many lanes. But the blamed commits are all on the trunk: only trunk commits carry the long file (see "The long
file of the dataset"), so the lookup asks about commits of one line in a branchy graph, not about commits on many branches. A history
whose blamed commits sit on many side branches is not measured. The figure is in its own table of `summary.md` and in the history
table of the results page, and only when the launch has it.

## Hide, solo and show all (recorded, not gated)

By the maintainer's decision for iteration 6 the three gates stay exactly as they are (first rows under 350 ms, idle memory under
120 MB, growth under 10 %), the five file history and blame figures stay, and the benchmark records, without any gate, four more
figures: the time of a hide, of a solo and of "Show all", and the idle memory while branches are hidden. They are one launch of the
product's `hide-solo` scenario, repeated 3 times, planned **last** (after the `history` launches), only when there is a dataset
(it needs no long file), and under `recorded_plan` in `machine.json` (not `plan`). So they are kept out of every gate, group
figure, problem, verdict, comparison and the exit code, valid or not; a launch that fails is only discarded (`DISCARD` or `GAVE UP`)
and the summary says **NOT MEASURED** with the reason, in its own section "Hide, solo and show all (RECORDED, NOT GATED)" and its
own key `recorded.hide_solo` in `summary.json`. The tests of the analysis check that gates, verdict and every other figure are
the same with and without them, and that a result of an earlier iteration has no such section (its `summary.md` re-renders
byte for byte).

**Which branch.** The scenario takes the local branches that are not checked out, in name order, and hides each one in turn and
shows it again at once (no frame in between; an estimate of about 10 ms each at 100,000 commits, taken from the engine's test measurement and
not yet measured through the view). The branch whose hide removes the most rows from
the graph is the one the run measures, the first in name order when several remove as many. That is the choice that makes a hide
change the most rows, and it is the same branch in every launch of a dataset. A history in which no hide removes a row (every
branch is reached by `HEAD`, a tag or a stash, all of which stay shown) ends the run with the status `nothing-to-hide` (exit code 6).
**On `synthetic-100k` a hide changes few rows.** A topic branch is merged into the trunk or still open; a merged one has no commit of
its own, and in all only 948 of the 100,000 commits (read with plain `git rev-list --branches --remotes --not HEAD --tags` on the
generated dataset) are reached by no `HEAD`, tag or stash, so no hide or solo can remove more than that. Counting, for each local
branch, the commits that no other ref reaches (`git rev-list --count <branch> --not <every other ref>`, the condition of the hide),
the best single branch of the generated dataset has 35 of its own (`feature/gm-13670-palette`, then 27, 25, 15, 13; 138 of the 399
local branches other than `main` have at least one), so that is the branch the run is expected to pick; the run's own result names
the branch it did pick. So these figures are the cost of working out the rows shown again (the layout of the rows that
stay), not the cost of drawing many fewer rows. The result gives the branch (`hide_branch`) and the rows: all of them
(`hide_rows_total`), after the hide (`hide_rows_after_hide`) and after the solo (`hide_rows_after_solo`), and the summary prints how
small the share is.

**What each figure measures.** In the real window, with the installed `git`, after the repository is loaded and its first rows are
presented (the gates' gateway). One discarded repetition, then 5 timed ones, inside each launch; the summary pools the 3 launches (15
samples a step) and gives median, min and max (the worst is the max):

| Figure | Result fields | From | To |
|---|---|---|---|
| Hide a branch | `hide_ms` (and `hide_call_ms`) | just before `GraphView::hide(branch)` | the end of the next frame presented with the new rows (the call alone for `hide_call_ms`) |
| Show all, after the hide | `show_all_after_hide_ms` (and `show_all_after_hide_call_ms`) | just before `GraphView::show_all` | the same |
| Solo a branch | `solo_ms` (and `solo_call_ms`) | just before `GraphView::solo(branch)` | the same |
| Show all, after the solo | `show_all_after_solo_ms` (and `show_all_after_solo_call_ms`) | just before `GraphView::show_all` | the same |
| Idle memory while branches are hidden | the `idle` sample of the launch | | the physical footprint from `/usr/bin/footprint` and the resident size from `ps`, read from outside 33 s after launch, with the branch soloed (every other local and remote-tracking branch hidden) and nothing happening |

The four steps run in that order in each repetition (hide, show all, solo, show all), each followed by a rest of 50 ms so that the next
starts from a quiet window. The clock is `std::time::Instant`. The frame is "presented with the new rows" in the sense of the other
figures: the hook `on_first_rows_presented` is armed in the same update as the call, after it, so no frame with the old rows can
satisfy it, and it runs from a deferred effect of the frame that drew the rows, after the platform's `present()` returned (rule A6 of the
GPUI rules); the moment is taken in the hook itself, not polled. The figure is therefore the call (the engine's recomputation of the
shown rows, which was measured at about 10 ms at 100,000 commits and about 2,200 refs in a test) plus up to one frame (about 8.3 ms
at 120 Hz) plus the frame's own draw; the call alone is recorded beside it for the engine's share. Nothing else is read while a step
runs.

**The memory figure.** After the repetitions the branch is soloed once more, the window waits for the frame, and is idle for
`--seconds` (40). The result says when the stretch began (`hide_idle_started_ms`, from the first statement of `main`, after the load,
the choice of the branch, an estimated 5 to 8 s on the dataset (about 800 hide and show calls, of which the 400 hides cost about 10 to 15 ms each: the engine's index and layout of 100,000 rows measured at about 2.6 and 7 ms in release), and the repetitions, an estimated 2 s), and the analysis counts a memory sample only if it
lies inside the stretch with one second of room at each end, as for the history figure; a sample outside it is listed ("Not counted") and
the times still count. It also records the rows shown (`hide_idle_rows_shown`, against `hide_rows_total`) and how many branches were
hidden (`hide_idle_hidden_branches`), so the figure can be read. The window-buffer (IOSurface) memory of the same sample is in the table of
window buffers, group "Idle, a branch soloed". The idle stretch is 40 s and the sample is read at 33 s. If the choice of the branch and the repetitions take more than about 31 s, the sample falls before the stretch: the summary then says that the memory
sample was taken before the idle stretch began, and `HIDE_SECONDS` and `HIDE_SAMPLE` in `bench-mac.sh` are to be raised. The choice of the branch
happens before the idle stretch in the same process, so its
transient allocations are part of what the memory figure includes; whether they raise it is not known until a run (the allocator on this
macOS does not return grown buffers). Compare it with the idle gate's figure of the same run.

**Before the result is written** every branch is shown again (a `show_all` with no frame wait), so that `commits` in the result is the
whole history that the common checks compare. **Failures.** The scenario ends with a status other than `ok` (and the script discards the
launch) when: no hide removes a row (`nothing-to-hide`, exit 6); a hide left every row shown, a show all left rows hidden, or a call
changed nothing (`hide-failed`, exit 6); the choice of the branch and the steps did not finish within 90 s of the load (`timeout`, exit 3, for example when the window is
hidden and GPUI draws nothing; the idle stretch is not under this deadline). **Result fields.** Besides the common ones: `idle_seconds`, `hide_branch`, `hide_candidates` (the local
branches tried), `hide_branch_rows_removed` (rows its hide removed), `hide_reps`, `hide_warmups`, `hide_rows_total`,
`hide_rows_after_hide`, `hide_rows_after_solo`, the eight arrays above, `hide_idle_rows_shown`, `hide_idle_hidden_branches` and
`hide_idle_started_ms`. The analysis does not count a launch whose arrays are missing, empty or of different lengths, whose whole-history
row count is not the result's `commits`, or whose hide removed no row.

## Frame timing: the median of five 90-second launches (recorded, not gated)

From fix round 0.6.1 ([ADR-0131](../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)) an official run
keeps its **one 300 s scroll launch**, which still decides the memory growth gate (samples at 15 s and at 285 s), exactly as
before, and adds **five scroll launches of 90 s**. They are the product's `scroll` scenario run with `--seconds 90`, planned
right after the 300 s launch under their own plan name, `scroll-frames` (result files `runs/scroll-frames-01.json` to `-05`), with
no memory sample, and under `recorded_plan` in `machine.json` (not `plan`), together with `scroll_frames_seconds`. A
`--recorded-only` run makes none of them; `--quick` makes two of 20 s so that the plumbing can be tried (its text names 20 seconds and says it is not a result; a quick run is never
in the results page). Reason: one scroll
launch varies from run to run by more than the effects being measured (see "Frame timing" in
[the outcome of iteration 6](../project/iterations/iteration-6.md#frame-timing)).

**Why a name of their own.** The growth gate counts every valid launch planned as `scroll` and reads the samples at 15 s and 285 s
from each; a 90 s launch has no sample at 285 s. The `scroll-frames` launches are kept out of every gate, group figure, problem,
discarded list and the exit code, like the other recorded launches, and the tests of the analysis check that the gates, the verdict,
the problems, the exit code and the 300 s launch's own figures are the same with and without them (also when a 300 s launch is missing
beside five good 90 s ones, or only the 90 s launches exist), and that the committed results of 0.4 and 0.6 still re-render byte for byte.

**What is reported.** For each launch the frame figures are worked out as for the 300 s launch (median, p95, p99, longest, and the
share of frames over 8.33 ms and over 16.67 ms; nearest rank) and the first rows since launch is read. Then, per figure, the
**median of the launches**, with the **lowest** and the **highest**, and how many launches counted (`scroll_frames` in
`summary.json`, "Frame timing of the 90-second scroll launches" in `summary.md`, one table in
[the results page](../performance/results.md#frame-times-while-scrolling)). The figures are not pooled: the median of five p95
values is not the p95 of the 500 frames. The comparison with the previous result gets rows for the median of the launches' median,
p95 and p99 when the previous result has them.

**The 300 s launch's own frame figures** stay where they were (`figures` and `frame_timing` in `summary.json`, the row
`scroll@synthetic-100k` of the frame timing table): every frame of that one launch, pooled. Older and newer runs can still be
compared like for like on that row, except across the GPUI move: the scroll-frame series starts again at 0.6.2, and earlier figures are not comparable with it (the maintainer's decision of 2027-01-01). **The first median of five has no such baseline:** 0.6.0's official frame figures come from
one 300 s launch, so the five 90 s launches of 0.6.1 can only be read against that launch's row, not against an earlier median.

**A launch that is missing.** Frame timing is not a gate. A launch that was discarded or never ran, whose window had a problem (the
size was not the pinned one, or the window was not active at the end), whose window stopped drawing for a second or more, whose
result is of another dataset or scenario, or that has no usable frame list, is left out and listed with its reason. The report then
says "median of n of 5" (for example "median of 3 of 5"), marks the figure **incomplete**, and with no valid launch says
**NOT MEASURED**. None of this changes a gate, the verdict, whether the run is official, or the exit code. Nothing is
retried because of it beyond what every launch gets: the script tries a slot again (up to three tries) only when the launch has no
result, the result is not ok, the conditions broke around it or the product failed; a launch that ran and was left out afterwards
by the analysis (a window problem, a stall) is not run again, so a run can end with "median of 4 of 5" and stay official.
The 300 s launch is different on purpose: its window problem or stall makes the run unofficial, because it decides a gate.

**Length.** The five launches add about 8 minutes to a run (5 x 90 s of scrolling, with the start-up, the stop and the 3 s pause
of each). The whole pass of iteration 6 took about 21 minutes from start to end, the build and the recorded launches included
(`start_utc` and `end_utc` in its `machine.json`), so a pass with the five launches is expected to take about 29 minutes; that
estimate has not been timed yet.

## The refs dataset (recorded, not gated)

By the maintainer's decision of 2026-12-06 the three speed gates keep running on the unchanged
`synthetic-100k` data. A second dataset, `synthetic-100k-refs`, holds a refs-heavy repository, and the
same measurements are recorded on it without gating: in `summary.json` and `summary.md` the three gates
show the status `RECORDED` with their figures and the reason "recorded, not gated", and the verdict is
`RECORDED, NOT GATED`. Its figures are grouped under the dataset name (`first-rows@synthetic-100k-refs`)
and are compared only with other results on the same dataset.

**What it holds.** The same 100,000 commits and the same head as `synthetic-100k`
(`55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba` since iteration 5, `8542cb6c07617ff2992d57d6dcbdb2ea58f98612`
before: `main` does not move, no commit is added to any branch),
plus, added by `tools/bench/add-refs.py` after the generator has run:

- 500 local branches (the generator's 400 plus 100), most in folders, some two deep
  (`feature/sidebar/gm-23456-graph`), `release/N.M`, and a few without a folder (`main`, `develop`, ...);
- the remote `origin` (URL on `example.invalid`, never contacted) with 500 remote-tracking branches: 400
  are the upstream of the local branch of the same name (`branch.<name>.remote` and `.merge` are set),
  at varied distances (equal, ahead only, behind only, both, some hundreds to thousands of commits apart),
  and 100 have no local branch; a second remote, `forks/team-blue`, holds 6 branches;
- 500 tags, a mix of annotated and lightweight: version-like names (`v1.0.0` up, with `-rc.N`
  pre-releases) and a few others (`baseline`, `nightly-2025-03-01`, ...);
- 5 stashes, one with untracked files saved in it and one whose base commit is on no branch;
- a clean working tree and index.

A run on it reports 100,006 commits, not 100,000: the product shows each of the 5 stashes as a row and
shows the commit that only a stash reaches (the abandoned experiment), while `prepare-dataset.sh` counts
100,000 without looking at the stash. `analyze.py` expects exactly 100,006 on this data set
(`REFS_EXTRA_COMMITS`); the plain data set stays at exactly 100,000.

It is deterministic (fixed dates and choices, synthetic identities on `example.invalid`). The generator
`crates/gitmedussa-testrepo` is not changed: `add-refs.py` replaces the remote and tag refs of the plain
dataset (the local branches already hold every commit) and adds the rest. `add-refs.py` refuses any folder that is not a fresh plain data set (the expected head, the generator's synthetic identity on the root commit, no remote, no foreign tag or ref), before it writes anything; `--expect-head SHA` names another head for small test data sets. `add-refs.py DIR --verify`
checks the counts, the remotes, the stashes and the clean tree; `prepare-dataset.sh` runs it before it
keeps the dataset and whenever it reuses one.

**How to prepare it, and run on it.**

```sh
tools/bench/prepare-dataset.sh --refs-fixtures                         # folder: .../bench/synthetic-100k-refs-55829ba2
tools/bench/bench-mac.sh --label iteration-3-refs --attempt 1 --dataset synthetic-100k-refs
```

On this dataset the run has the same launches as on the plain one, except that the diff run is left
out. Use a label of its own so that the result is not mistaken for a gated attempt.

## Three attempts

If a gate is missed, the iteration is retried. Each attempt is its own results folder
(`--attempt 1`, `2`, `3`; the script refuses any other number) and its summary records the attempt
number, the commit and the figures, so the three attempts can be told apart in the index. A summary
whose machine file holds an attempt outside 1 to 3 is not official. After
three failed attempts the figures become recorded, not gated, and the maintainer decides. Failed
attempts are committed too.

**More than one official run of one label.** An official run made after a pass is not an attempt: attempts count missed gates only. Iteration 6 has three official runs, all passed at attempt 1 (two of them on a build with a left panel cache that was reverted). The results tables of `docs/performance/results.md` show one recorded result per label, named in `PINNED` in `tools/bench/results_tables.py` (for iteration 6, the first run, of 2026-12-15); the other runs stay in the index below and are marked there. See [the outcome of iteration 6](../project/iterations/iteration-6.md). A comparison of two builds that is not a gate run is written up beside the results: [the left panel cache comparison](iteration-6/left-panel-cache-comparison.md).

## Definitions

Every figure says what exactly was timed.

- **`first_frame_ms`**: milliseconds on the monotonic clock from the first statement of `main`
  to the first frame GPUI presented. The product arms a hook once the window's open has drawn its
  first frame (that draw has no `present()`): since the GPUI pin of 2026-12-10 the open is a task of
  its own and the hook is armed from the wiring the open runs right after that draw. Arming also
  makes the window draw once more. In that
  draw `render` asks GPUI to run the hook at the end of the update. GPUI draws and presents inside
  one update, so the hook runs after `Window::present()` returned. On macOS that means the Metal
  command buffer was committed; the frame is not yet on the glass, which is a few milliseconds
  more. The first thing the hook does is read the clocks. Without the extra draw the first presented frame
  would, by GPUI's source, show the draw made inside the open, and the hook would run in a later
  frame (about 40 ms later on the maintainer's Mac, measured); with it, the hook runs in the first presented frame. Users
  who pass no flag do not get the extra draw.
- **`since_launch_ms`**: the same moment on the wall clock minus the launcher's epoch. The
  launcher is a one-line `/usr/bin/python3` that reads the wall clock in whole milliseconds and then
  replaces itself with the product (`execv`), so process start-up and dynamic linking are included.
  The launcher's clock is truncated to the millisecond: expect a bias of up to 1 ms.
- **`main_start_after_launch_ms`**: launch to the first statement of `main` (process start-up).
- **`first_rows_since_launch_ms`**: the same wall-clock moment, taken at the end of the first frame
  that shows commit rows, minus the launcher's epoch. With a repository the first frame is the empty
  "loading" frame, so `since_launch_ms` is not the gate's figure; this field is.
- **`frame_ms`**: a list with the interval in milliseconds between the presented frames of a run
  (the `scroll` scenario: the time between two runs of its per-frame callback, one per frame GPUI
  starts, so a frame that took two display periods shows as about 16.7 ms; the pauses of its
  pattern are in the list too).
  Pooled over a scenario's runs on one dataset, the analysis derives: the count, the median, p95 and
  p99 (nearest rank: the smallest value with at least that share of frames at or below it, so it is a
  real frame), the maximum, and the number and share of frames strictly over 8.33 ms and over
  16.67 ms. The Mac display is 120 Hz, so one frame is 8.33 ms and 16.67 ms is two. Frame timing is
  recorded and compared with the previous result, and never gated. **Caveat:** the marks are the
  literal 8.33 and 16.67, and the writer prints three decimals, so a perfect 120 Hz interval of
  8.333 counts as over 8.33 ms (a test pins this). Read the percentiles and the count over 16.67 ms;
  the choice of the marks is an open question.
- **Warm start**: one discarded launch of the same binary runs first, and one discarded `first-rows`
  launch on the dataset runs before the measured ones, so the file cache holds the product and the
  repository. Cold starts (after a reboot) are not measured. The first launch on the dataset after
  the build is visibly slower (one unofficial hand run: 0.92 s against 0.21 to 0.23 s).
- **Memory, the gate**: the physical footprint from `/usr/bin/footprint -f bytes --noCategories
  <pid>`, taken while the process idles. It is the number the system itself charges to the process
  (dirty, compressed and graphics memory included), which resident size misses. The gate uses
  1 MB = 1,000,000 bytes (not 1,048,576), the stricter reading of "120 MB".
- **Memory, recorded only**: resident size from `ps -o rss=`. It counts shared pages and ignores
  compressed ones, so it reads differently from the footprint; it is not gated.
- **In-process memory** is not recorded: it would need a dependency or unsafe code, and the gate
  uses the external tool.
- **Idle**: after the first frame the product draws nothing and runs one timer. The idle time
  counts from the first presented frame; the sample is taken 25 s after launch. With a repository
  the idle time counts from the moment the first rows have been presented and the load has finished
  (about 0.7 s after launch in unofficial hand runs).
- **Scroll**: the `scroll` scenario starts when the load has finished and drives the list for
  `--seconds` seconds, one step per frame, with a fixed pattern of steady scrolling down and up,
  flings and jumps across the history (`crates/README.md`). The growth samples are taken by the
  script from outside, at 15 s and at 285 s after launch, so both are inside the scroll (in unofficial hand runs
  it runs from about 0.7 s to about 300.7 s; the 15 s sample is valid only while the load ends before it).
- **Window**: a bench run opens the window through a hook of the product's window options
  (`open_main_window_with_options`, used only by bench runs): exactly 1,280 by 800 logical points,
  at a whole-point position, not resizable, and with the frame-rate cap of an inactive window lifted
  (`inactive_frame_interval = None`, GPUI rules A9). Every repository result records `window_width`,
  `window_height` (the viewport GPUI reports), `scale_factor` and `window_active`, and a
  `window_problem` text when the size is not the pinned one or, for `scroll`, the window was not the
  active one at the end. The analysis reports a run with a window problem as a problem of the result
  (not official), names the run, and leaves its frames out of the frame figures. A run whose longest
  frame interval is a second or more (the window stopped drawing in the middle of the run: hidden,
  covered, another app in front; seen in an unofficial hand run as a 16.6 s gap, with the footprint at
  99 MB against 106 to 113 MB while drawing) is a problem of the result as well, though its figures stay.

## Run conditions

`bench-mac.sh` checks them and refuses to start (exit code 10, with a message) unless:

- the Mac is on mains power (`pmset -g batt`);
- the screen is not locked (`ioreg`, the same test as `spikes/measure/measure-mac.sh`): GPUI draws
  nothing while the screen is locked or the window is hidden;
- no `cargo` or `rustc` process is running (checked again after the script's own build).

`--wait` polls until they hold (`--wait-limit MIN`, default 60; exit code 11 when the time is up).
`--force` runs anyway; the run is then recorded as forced and is not official. The conditions are
checked again before and after every launch: a launch during which power, the screen lock or a
build changed is discarded with that reason and tried again.

The script keeps the machine and the display awake with `caffeinate` for its whole run and stops it
on exit or interrupt. It never uses `osascript` or System Events, which raise permission dialogs.
Leave the Mac alone while it runs: do not lock it, and put no other window over the product's.

## How to run

From the repository root, on the Mac, with the work committed (the script records whether the
working tree was clean):

```sh
tools/bench/bench-mac.sh --label iteration-1 --attempt 1        # about 12 minutes after the build (an estimate from the plan, not yet timed)
tools/bench/bench-mac.sh --label iteration-1 --attempt 1 --wait # unattended
tools/bench/bench-mac.sh --quick --label validation --out-root /some/scratch/folder --no-index
```

After the `scroll` and `scroll-frames` launches the script runs one `diff` launch on the diff dataset (see "The diff
measurements"), recorded and not gated, and then, with a dataset, the three speed measurements of the
automatic refresh (3 `ahead-behind`, 2 `idle-cpu` of 50 s and 1 `change-to-view` launch; see "The speed
measurements of the automatic refresh"), recorded and not gated too, and then, from iteration 4, 3 `search`, 3
`idle-tabs` and 10 `first-rows-restored` launches (see "Search, tabs and restored tabs"), recorded and not gated as well, and then,
from iteration 5, 3 `history` launches of 30 s on the dataset's long file (see "File history and blame"), recorded and not gated, an estimated
3 minutes more, and then, from iteration 6, 3 `hide-solo` launches of 40 s on the dataset (see "Hide, solo and show all"), recorded and not
gated, an estimated 3 minutes more.

Options for the dataset: `--dataset NAME` (`synthetic-100k`, the default, or `synthetic-100k-refs`: see
"The refs dataset"), `--dataset-dir DIR` (where it is kept; the diff dataset is `DIR-diff`),
`--no-dataset` (the runs use none, the diff run is left out), and `--prepare-dataset-only` (make the
datasets, then stop: nothing is measured). Without
`--dataset-dir` it lives in `~/Library/Caches/gitmedussa/bench/synthetic-100k`, outside the
repository (`tools/bench/prepare-dataset.sh --print-default-dir`).

`--quick` (2 start-ups, one 8 s idle run sampled at 5 s and, with the dataset, 2 first-rows launches,
one idle run on the dataset, a 20 s scroll sampled at 5 s and 15 s and 2 `scroll-frames` launches of 20 s) tests the
script itself; a quick result is never official. The script uses the `stable-*` Rust toolchain if one is installed (an
older toolchain cannot build GPUI), builds with `--locked`, then runs: one discarded warm-up
launch, 10 warm start-up launches and 3 idle launches; then, when the dataset is there, one
discarded warm-up `first-rows` launch on it, 10 `first-rows` launches (plan name `first-rows`), 3
idle launches on the dataset (plan name `idle-repo`, product scenario `idle`), one 300 s scroll
(plan name `scroll`) and five 90 s scroll launches (plan name `scroll-frames`, see "Frame timing: the median of five 90-second
launches"). A launch that fails or is disturbed (screen locked, no frame in 30 s, a load
that failed) is discarded, recorded with its reason and tried again, up to three times. The plan
names and their counts are in `machine.json` (`plan`), which the analysis checks the valid launches
against. The whole pass runs unattended under `caffeinate`.

**The dataset** is the synthetic 100,000-commit repository (about 40 s to make, about 140 MB, with the long
file below; it was about 11 s and 45 MB before iteration 5), made by
`cargo build --release --locked -p gitmedussa-testrepo` and the generator it builds. The script builds
the generator after the product, before it checks the run conditions the second time, so the
generation does not overlap a measurement. It generates into a fresh folder next to the cache folder
and moves it into place only when the head is `55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba` and
the commit-graph file (`.git/objects/info/commit-graph`) exists, so an interrupted run leaves nothing
half made. A cached dataset with that head and a commit-graph is reused. A folder that is there but
wrong (another head, no commit-graph, not a repository) is never deleted: the script stops and says
what to remove. The cache folder is named by the dataset and the first eight characters of its known head
(`synthetic-100k-55829ba2`, `synthetic-100k-diff-3d20570b`, `synthetic-100k-refs-55829ba2`), so a generator
that changes the history gets a new folder and the dataset is made once more beside the old one. A folder of an
older generator (`synthetic-100k` without a key, or with another key) is not used and not deleted: the script
says that it is there, and it can be removed by hand. The name written to the results stays `synthetic-100k`,
because the gates read it. The machine file records the dataset's name, commit count, head and whether it has a
commit-graph, never its folder.

No user name, host name or home folder is written to any file (a home path would be `~`). At the
end the script searches the results for them and fails with exit code 12 if it finds any.
The search (`tools/bench/privacy-check.sh`, which runs `privacy_check.py`) ignores one string only: the
hardware model identifier that `machine.json` records (`MacBookPro18,3`), so that a host name that is
also the first part of the model identifier does not match it. The same name anywhere else in a file
still counts. The check fails closed: if it cannot run (no Python, a crash, a missing results folder,
no explicit "clean" answer), the script stops with exit code 1 and the results are not to be committed.

Run the analysis tests with `/usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'`.

## Results layout

```
docs/benchmarks/<label>/attempt-<n>-<UTC timestamp>/
    machine.json     the machine and the run conditions (model, chip, memory, macOS, display,
                     load average at start and end, commit, clean tree, rustc, forced, waited,
                     the attempt number, the dataset: name, commits, head, commit-graph)
    launches.jsonl   one line per launch: file, scenario, warm-up, exit code, lock state before and
                     after, why it was discarded (or null), the memory samples
    runs/*.json      the product's own result of each launch (schema below)
    summary.json     medians, ranges, gates, comparison  (analyze.py)
    summary.md       the same, to read                     (analyze.py)
```

A result counts as **official** when it is not quick, not forced, complete (every planned launch
valid) and made with a clean working tree. **Compared with the previous result**: the latest
earlier official result of the same machine (same model identifier, chip and memory), of any label
or attempt except the labels of a comparison of two builds (`COMPARISONS` in
`tools/bench/results_tables.py`, such as [the shaders comparison](shaders-comparison.md)) and of a baseline. **A baseline** is a run of
the previous version made for one round, before that round's own run, under a label of its own that `BASELINES` in the same file maps to
the round's label (`iteration-7-baseline` to `iteration-7`): it is the previous result of that label's runs and of no other. Its folder
must be committed under `docs/benchmarks/` before the round's run starts; without it the summary of the round's run warns that the
baseline is missing and compares with the latest earlier result. Figures are compared by group: a group is a scenario, and `@dataset` when the runs had a
dataset (`startup`, `idle`, `first-rows@synthetic-100k`, `scroll@synthetic-100k`). A figure is
compared only with the same group of the previous result, so a run on a dataset is never compared
with an empty-window run, and results without a dataset (iteration 0) stay comparable with each
other. `summary.json` keeps `figures.startup` and `figures.idle` for the runs without a dataset.

### Result file of the product (`runs/*.json`), schema version 1

| Field | Meaning |
|---|---|
| `schema_version` | 1 |
| `scenario` | `startup`, `idle`, `first-rows`, `scroll`, `diff`, `ahead-behind`, `change-to-view`, `search`, `idle-tabs`, `first-rows-restored`, `history`, `hide-solo` |
| `product_version` | the package version |
| `status` | `ok`; `history-not-shown` and `file-view-failed` (`history` only: the history did not open or has no entries, or the File side showed no text or no complete blame: exit code 6); `nothing-to-hide` and `hide-failed` (`hide-solo` only: no hide removes a row, or a hide, solo or show all did not change the rows shown as it should: exit code 6); `timeout` (no frame within 30 s, no first rows or no end of the load within 45 s, or a scroll that did not end within its seconds plus 30 s; exit code 3); `load-failed` (the load failed, was stopped or found no commits), `no-fixtures` (`diff` only: the repository has no diff fixtures), `tracking-failed` (`ahead-behind` only: the step failed) and `sync-failed` (`change-to-view` only: the helper's marks or clock reading did not come) and `repository-not-open` (the window did not show the repository of the run) and `tab-not-opened` (`idle-tabs` only: a folder given as a tab did not become a new tab): exit code 6. Only `ok` counts. |
| `dataset` | the name given with `--dataset`, `null` for none; `synthetic-100k` for the gates. Never the folder. |
| `commits` | the number of commits the run loaded (the load's own total, checked against the rows); `null` without a repository, and in every non-ok result. The gates require it to equal `dataset.commits` of `machine.json`. |
| `first_frame_ms`, `since_launch_ms`, `main_start_after_launch_ms` | as defined above; `null` without a frame, and the last two `null` without a launcher epoch |
| `refresh_hz` | the display's refresh rate as GPUI reports it, or `null` |
| `idle_seconds` | `idle` only |
| `first_rows_since_launch_ms` | the gate's figure, see the definitions; every repository scenario writes it (`null` without a launcher epoch) |
| `first_rows_ms`, `load_finished_ms` | repository scenarios: the end of the first frame with commit rows, and the moment the load was seen finished, in milliseconds on the process clock from the first statement of `main` |
| `window_width`, `window_height`, `scale_factor` | repository scenarios: the window's viewport in logical pixels and its scale factor |
| `window_active` | repository scenarios: `true` or `false`, whether the window was the active one at the end |
| `window_problem` | repository scenarios: `null`, or a text when the window was not the pinned size, or (`scroll`) was not active at the end; see "Window" in the definitions |
| `scroll_seconds`, `scroll_frames`, `frames_dropped` | `scroll`: the asked seconds, the number of frame intervals stored, and how many did not fit the preallocated log (it holds 240 frames per second) |
| `frame_ms` | an array of numbers (one line): the frame intervals of the run, see the definitions. Arrays hold numbers only; a value that is not finite is written `null`. |
| `diff_reps`, `diff_warmups`, `diff_cycles`, `settle_ms` | `diff`: the repetitions kept, the ones dropped before, the memory cycles, and the rest before each memory reading |
| `fixture_files`, `plain_files` | `diff`: the files listed by the fixture commit (3) and by the ordinary commit used |
| `list_ms`, `counts_ms`, `cached_list_ms`, `cached_counts_ms`, `plain_list_ms`, `plain_counts_ms` | `diff`: arrays: selection to the changed-file list and to the final line counts, of the fixture commit read from Git and from the worker's cache (one a repetition), and of ordinary commits read from Git (ten a repetition) |
| `typical_first_lines_ms`, `near_limit_first_lines_ms`, `forced_toolarge_ms`, `forced_first_lines_ms` | `diff`: arrays, one per repetition, see the diff measurements |
| `typical_rows`, `near_limit_rows`, `forced_rows` | `diff`: the rows of the layout painted |
| `footprint_before_bytes`, `rss_before_bytes`, `git_before` | `diff`: the readings before any diff (`null` when the machine cannot give one) |
| `footprint_open_bytes`, `footprint_closed_bytes`, `rss_open_bytes`, `rss_closed_bytes`, `git_open`, `git_closed` | `diff`: arrays of whole numbers, one per cycle (`null` for a reading that failed) |
| `automatic_refresh_off` | `change-to-view`: true when the open repository was not watched; the run is then not counted |
| `change_reps`, `change_warmups`, `change_settle_ms` | `change-to-view`: the repetitions kept, the ones dropped before, and the rest before each change |
| `change_to_state_ms`, `change_to_view_ms` | `change-to-view`: arrays, one number per kept repetition: from the helper's clock reading, taken just before the file was made, to the state knowing it, and to the end of the frame that draws it |
| `ahead_behind_ms`, `ahead_behind_since_launch_ms` | `ahead-behind`: from the first statement of `main` (and from the launcher's epoch) to the moment the panel had the result of the step |
| `tracking_elapsed_ms`, `tracked_branches`, `tracking_mode` | `ahead-behind`: the step's own time, how many local branches have an upstream (0: nothing to time), and `all` or `checked-out-only` |
| `search_rows`, `search_reps`, `search_warmups` | `search`: the rows the search covered (the loaded commits), and the timed and discarded repetitions of each query |
| `search_common_query`, `search_none_query` | `search`: the two query texts |
| `search_common_ms`, `search_none_ms` | `search`: arrays, one time per timed repetition: from the query being set to the search having caught up with every row |
| `search_common_matches`, `search_none_matches`, `search_common_heap_bytes`, `search_none_heap_bytes`, `search_common_slices`, `search_none_slices` | `search`: the matches found over the whole history, the heap the search held and the slices it ran, of the last repetition |
| `tabs_open`, `tabs_started`, `tabs_loaded_ms` | `idle-tabs`: the tabs open and the tabs started at the end (3 and 3), and the milliseconds from the first extra open to the last load; `idle_seconds` is as for `idle` |
| `tabs_open`, `tabs_started` | `first-rows-restored` too: the tabs of the restored session (3) and how many had started when the first rows were shown (1) |
| `history_file`, `history_entries`, `history_file_lines`, `history_blamed_lines` | `history`: the file the history was opened of (from `--file`, a path inside the repository), the entries of its list, its lines and the lines the blame reached (equal, or the launch does not count) |
| `history_first_entry_ms`, `history_list_complete_ms` | `history`: milliseconds from the request to open the history to the first entry shown and to the list complete and shown |
| `history_text_ms`, `history_first_blame_ms`, `history_blame_complete_ms` | `history`: milliseconds from the request for the File side with the blame on to the text shown, the first blame result shown and the blame complete and shown |
| `history_blame_settle_ms`, `history_idle_started_ms` | `history`: the product's wait before a blame starts (200), and the moment the idle stretch began, in milliseconds from the first statement of `main`; `idle_seconds` is as for `idle` |
| `history_lane_lookup_ms`, `history_lane_lookup_commits`, `history_lane_lookup_found`, `history_lane_lookup_rows` | `history` (from iteration 6): the time of one full lane-colour lookup of the blamed commits after the blame is complete, the distinct commits asked, how many had a lane, and the rows of the graph |
| `hide_branch`, `hide_candidates`, `hide_branch_rows_removed`, `hide_reps`, `hide_warmups` | `hide-solo`: the branch measured (a name in the dataset), the local branches tried to find it, the rows its hide removes, and the timed and discarded repetitions |
| `hide_rows_total`, `hide_rows_after_hide`, `hide_rows_after_solo`, `hide_idle_rows_shown`, `hide_idle_hidden_branches`, `hide_idle_started_ms` | `hide-solo`: the rows shown with nothing hidden, after the hide and after the solo; the rows shown and the branches hidden during the idle stretch; the moment that stretch began, in milliseconds from the first statement of `main` (`idle_seconds` is as for `idle`) |
| `hide_ms`, `solo_ms`, `show_all_after_hide_ms`, `show_all_after_solo_ms` | `hide-solo`: arrays, one number per timed repetition: from just before the call to the end of the next frame presented with the new rows |
| `hide_call_ms`, `solo_call_ms`, `show_all_after_hide_call_ms`, `show_all_after_solo_call_ms` | `hide-solo`: arrays, the same repetitions: the call alone, from just before it to its end |
| `error` | non-ok results only: a fixed message, never the text of a Git error (it can name the folder) |

The schema version stays 1: the fields above were added, and none changed meaning. The `scenario`
of a result, not the name of the plan entry in the script, decides which gate and which figures a
launch belongs to, so a plan entry such as `idle-repo` (the product's `idle` scenario on the dataset)
feeds the idle gate.

### Launch line (`launches.jsonl`)

`file`, `scenario`, `index`, `warmup`, `slot_attempt`, `exit_code`, `wall_s`, `locked_before`,
`locked_after`, `discarded` (reason or `null`) and `mem`: a list of `{t_s, label, footprint_bytes,
rss_bytes}`. A sample labelled `idle` also has `iosurface_bytes` and `iosurface_regions` (the window buffers,
see "The window buffers") when `footprint` gave them.

## Adding a scenario

1. In the product, add a module in `crates/gitmedussa/src/bench/` with a `ScenarioDef` and add it
   to `SCENARIOS` (one line). Say in `repo` whether it takes a repository (`RepoUse::Never`,
   `Optional`, `Required`, `Tabs` for `--tab` folders or `File` for a `--file` path). A scenario on a repository goes through `gateway` in `repo.rs` and ends
   in `finish_ok` (which checks the window and the load before it writes `ok` and fills `commits`);
   one without a repository starts with `when_first_frame_presented` and ends with `run.finish(..)`.
   For frame timing, record the intervals in a `frame_ms` array.
2. In `tools/bench/bench-mac.sh`, add one line to `plan_main` (name, scenario, extra arguments,
   launches, nominal seconds, memory samples such as `growth_start:15,growth_end:285`). A scenario on
   the dataset takes `$DATASET_ARGS` as its extra arguments; the lines of the repository scenarios
   are in `plan_main`, inside the test for a dataset.
3. In `analyze.py`, the gates read: `first_rows` the scenario `first-rows` (field
   `first_rows_since_launch_ms`), `idle_memory` the scenario `idle` and `memory_growth` the scenario
   `scroll` (samples `growth_start` and `growth_end`), each only when the result has
   `"dataset": "synthetic-100k"` and the dataset's commit count. Name the new scenarios accordingly
   and the gates start to apply. Frame figures and the comparison come from any scenario that writes `frame_ms`.
4. Add the planned launch counts to `plan` in `machine.json` (the script's `write_machine`).
5. `REPO_SCENARIOS_READY` in `bench/mod.rs` is the switch that lets the command line accept a
   repository run; it is true.

## Results

Updated by `analyze.py`; do not edit between the markers.

<!-- results-index:start -->
| Result | Label | Attempt | Started (UTC) | Kind | Verdict | Empty window to first frame, median (ms) | Idle footprint, median (MB) |
|---|---|---|---|---|---|---|---|
| [iteration-0/attempt-1-20261203T113806Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md) | iteration-0 | 1 | 2026-12-03T11:38:06Z | official | NOTHING GATED YET | 179.9 | 59.4 |
| [iteration-1/attempt-1-20261204T080852Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md) | iteration-1 | 1 | 2026-12-04T08:08:52Z | official | PASS | 172.2 | 59.6 |
| [iteration-2/attempt-1-20261205T034411Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md) | iteration-2 | 1 | 2026-12-05T03:44:11Z | official | PASS | 194.2 | 60.8 |
| [iteration-2-fixes/attempt-1-20261205T131906Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md) | iteration-2-fixes | 1 | 2026-12-05T13:19:06Z | official | PASS | 184.0 | 62.1 |
| [iteration-2-fixes/attempt-2-20261205T142557Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md) | iteration-2-fixes | 2 | 2026-12-05T14:25:57Z | official | PASS | 171.9 | 62.1 |
| [iteration-3/attempt-1-20261209T131906Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md) | iteration-3 | 1 | 2026-12-09T13:19:06Z | official | PASS | 204.8 | 64.4 |
| [iteration-3-refs/attempt-1-20261209T141117Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md) | iteration-3-refs | 1 | 2026-12-09T14:11:17Z | official | RECORDED, NOT GATED | 186.2 | 65.4 |
| [iteration-3-recorded/attempt-1-20261209T155315Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md) | iteration-3-recorded | 1 | 2026-12-09T15:53:15Z | recorded only | RECORDED MEASUREMENTS ONLY | - | - |
| [iteration-3-recorded-refs/attempt-1-20261209T155606Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.md) | iteration-3-recorded-refs | 1 | 2026-12-09T15:56:06Z | recorded only | RECORDED MEASUREMENTS ONLY | - | - |
| [iteration-4/attempt-1-20261210T212136Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md) | iteration-4 | 1 | 2026-12-10T21:21:36Z | official | PASS | 195.6 | 61.7 |
| [iteration-4-fixes/attempt-1-20261211T085024Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md) | iteration-4-fixes | 1 | 2026-12-11T08:50:24Z | official | PASS | 226.0 | 61.1 |
| [iteration-5/attempt-1-20261212T025544Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md) | iteration-5 | 1 | 2026-12-12T02:55:44Z | official | PASS | 225.0 | 63.8 |
| [iteration-5-fixes/attempt-1-20261213T000406Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md) | iteration-5-fixes | 1 | 2026-12-13T00:04:06Z | official | PASS | 200.4 | 61.3 |
| [iteration-6/attempt-1-20261215T200551Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md) | iteration-6 | 1 | 2026-12-15T20:05:51Z | official | PASS | 208.5 | 61.4 |
| [iteration-6/attempt-1-20261216T052439Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T052439Z/summary.md) | iteration-6 | 1 | 2026-12-16T05:24:39Z | official | PASS | 236.0 | 63.8 |
| [iteration-6/attempt-1-20261216T062240Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261216T062240Z/summary.md) | iteration-6 | 1 | 2026-12-16T06:22:40Z | official | PASS | 226.1 | 63.7 |
| [iteration-6-fixes/attempt-1-20261221T165842Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md) | iteration-6-fixes | 1 | 2026-12-21T16:58:42Z | official | PASS | 160.7 | 61.4 |
| [iteration-6.2-baseline/attempt-1-20261229T225425Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2-baseline/attempt-1-20261229T225425Z/summary.md) | iteration-6.2-baseline | 1 | 2026-12-29T22:54:25Z | official | PASS | 173.2 | 61.9 |
| [iteration-6.2/attempt-1-20261230T052105Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6.2/attempt-1-20261230T052105Z/summary.md) | iteration-6.2 | 1 | 2026-12-30T05:21:05Z | official | PASS | 165.9 | 61.1 |
| [shaders-runtime/attempt-1-20261231T141935Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-runtime/attempt-1-20261231T141935Z/summary.md) | shaders-runtime | 1 | 2026-12-31T14:19:35Z | official | PASS | 162.5 | 60.0 |
| [shaders-aot/attempt-1-20261231T144909Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-aot/attempt-1-20261231T144909Z/summary.md) | shaders-aot | 1 | 2026-12-31T14:49:09Z | official | PASS | 164.7 | 60.0 |
<!-- results-index:end -->
