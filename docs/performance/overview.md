# Performance overview

What gitMedussa promises about speed and memory, the figures behind the promise, and what the
figures do not cover. It is for anyone who wants to check the claim "fast, low memory" before
believing it, and needs no knowledge of the project.

## The promise

gitMedussa is a desktop Git client. Its first priority, above how it looks, is that it stays fast and
light on large repositories: about 100,000 commits and hundreds of branches.

The aim is that the first rows of a 100,000-commit history appear in under about a third of a
second, that scrolling keeps up with the display's refresh rate, and that the application stays
under about 120 MB while it sits idle. The rest of this part shows where it stood in 0.5.1, the run these tables record (the 0.6.2 figures are in the README, and every run is in [Results](results.md)), and
where it does not reach the aim.

The claim is not left as an adjective. At the end of every iteration, one script measures the
release build against three fixed limits (the gates) on a generated 100,000-commit repository, and the
figures are committed to the repository for anyone to read.

## Terms used on these pages

- **First rows:** the first screenful of commits drawn in the window. The clock runs from the
  moment the program is started.
- **Footprint:** the memory the operating system charges to the program, including compressed and
  graphics memory. It is what macOS's `footprint` tool reports.
- **Warm start:** a start after the program and the repository were read recently, so they are in
  the system's file cache. A start after a reboot is "cold" and is not measured.
- **Gate:** a fixed limit that an iteration must stay under. There are three; see [Gates](gates.md).
- **Drawing buffer (drawable):** a block of graphics memory the window draws a frame into. A macOS
  window holds two or three, and each is about 16.6 MB at the benchmark's window size. See
  [Lessons](lessons.md#two-or-three-window-buffers).
- **p95, p99:** the frame time that 95 % (or 99 %) of frames are at or under. Of 100 frames, p99 is
  the one that is slower than 99 of them.

## The three gates, as of version 0.5.1

All figures: the maintainer's MacBook Pro (Apple M1 Pro, 16 GB, macOS 27.2.1, 120 Hz display, on mains
power), one official run on 2026-12-13, 100,000-commit data set. Source:
[`summary.md` of the 0.5.1 run](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md).

| Gate | Limit | Figure in 0.5.1 | Result |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 217 ms, worst of 10 launches 242 ms | PASS |
| Idle memory, repository open | under 120 MB | median 78.4 MB, worst of 3 runs 79.2 MB | PASS |
| Memory growth over five minutes of scrolling | under 10 % | 0.8 % (107.0 MB to 107.8 MB) | PASS |

Each gate is judged on its worst run, not its median. The limits and why they are what they are
are on [Gates](gates.md).

Three limits on these three figures, said up front:

- **"Warm" means a repeat launch.** The first-rows time is for a start after the application and the
  repository are in the system's file cache. A cold start after a reboot is not measured.
- **78.4 MB is the idle figure of a window that has not been scrolled.** All three idle launches
  were on two drawing buffers. A window can reach a third by chance, and in the project's tests any
  scrolling took it there and it stayed; the third adds about 16.6 MB. The two samples of the growth
  gate, taken while the list scrolls, were 107.0 and 107.8 MB (the summary does not record the
  buffer level of the scroll run). Both are inside the gate's limits, but the second is the
  figure to keep in mind for an application in use. See
  [Lessons](lessons.md#two-or-three-window-buffers).
- **Opening several big repositories costs more.** Three distinct 100,000-commit repositories open
  as tabs idle at 120.5 MB (worst 120.9 MB), which is above the 120 MB idle limit; that limit is
  set for one repository, and this figure is recorded, not gated. It is a deliberate worst case:
  three full-size histories, not three ordinary repositories.

## What the figures cover, in terms of what you do

Every row is a recorded figure of the same 0.5.1 run, measured in the real window with the real
`git` on the same data set. The first row is the first gate; the others are recorded, not gated. "Median"
is the middle of the launches or repetitions named in the last column.

| You do this | You wait or see | Figure (0.5.1, on the maintainer's M1 Pro) | Samples |
|---|---|---|---|
| Open a 100,000-commit repository | The first rows of the graph | median 217 ms from launch, worst 242 ms (gate) | 10 launches |
| Open the application with no repository | An empty window | median 200 ms from the first line of `main`, 207 ms from launch | 10 launches |
| Scroll the history | One frame, at 120 Hz | median 8.3 ms (one refresh), p95 8.5 ms, p99 10.8 ms, longest 47.4 ms; 52 of 35,849 frames over 16.67 ms | one 300 s scroll |
| Leave it open | Memory | 78.4 MB median idle with the repository open; 61.3 MB with an empty window | 3 launches each |
| Leave it open | Processor | 0.00 % of one core over 30 s with the file watcher on (read with `ps`, resolution 10 ms) | 2 launches |
| Search the whole history for a common word | The count to settle | median 161 ms for "the" (28,825 matches); 33 ms for a word that matches nothing | 15 repetitions each |
| Click a commit | Its changed files | median 14.5 ms read from Git; 2.1 ms when the worker has it cached | 5 repetitions |
| Open a diff | The first painted lines | median 31 ms for a 300-line file; 43 ms for a 20,000-line file; 73.5 ms after "Load anyway" on a 200,000-line one | 5 repetitions |
| Open a file's history | The first entry; the whole list | median 52 ms; 388 ms (2,040 commits, across a rename) | 3 launches |
| Open a file's blame | First result; every line blamed | median 323 ms (includes a deliberate 200 ms wait); 1,223 ms (4,985 lines) | 3 launches |
| Change a file on disk | The window showing it | median 316 ms, of which about 200 ms is the watcher's quiet period by design | 5 repetitions |

Where these come from: the gate rows from "Gates" of the summary, the others from its sections "Start-up",
"Idle memory", "Frame timing", "Speed measurements", "Diff measurements", "Search, tabs and restored tabs" and
"File history and blame". The whole table with its min and max is on [Results](results.md).

## What is claimed, and what is not

**Claimed.** On this one Mac, with this generated repository, the 0.5.1 build passed all three gates,
and the figures above were what its official run recorded.

**Not claimed.**

- **One machine, one run per release.** Everything was measured on the maintainer's MacBook Pro. A
  different Mac, a different macOS or a busy machine will give different figures. Each release has
  one official run and no repeat, so a difference between two releases is a hint, not a proof. The
  load average at the start of the 0.5.1 run was 5.92: the machine was not idle.
- **No Windows measurements.** The application is built and tested for Windows x64 and ARM64 in CI,
  but no benchmark of the product has ever run on Windows. A study of what starting `git` costs ran
  on shared CI machines (34 ms on Windows x64 and 46 ms on ARM64, against 9 ms on macOS), and it is
  indicative only. Releases are unsigned.
- **No comparison with other products.** The project makes none. The only comparison here is with
  its own earlier versions.
- **Generated data.** The repository is synthetic: ten files, uniform content, a graph made by a
  generator. A real repository with a large work tree, long lines or unusual history may behave
  differently. See [The test repository](dataset.md).
- **Pass or fail is not a trend.** Staying under a limit says the application is fast enough, not that
  each release is faster than the last. Some 0.5.1 figures are lower than the 0.5.0 ones (first rows
  217 against 251 ms, scroll p99 10.8 against 16.6 ms) and some are higher (three tabs idle 120.5
  against 106.8 MB, "Load anyway" 73.5 against 59.1 ms). One run against one run on a loaded machine
  does not show that the fix round caused either.
- **Frame timing is recorded, not gated.** The summary shows the change from the previous run;
  nothing flags a drop automatically, and it never fails an iteration.

## How to read the rest

- [Gates](gates.md): the three limits exactly, the three-attempt rule, and the record of every gate
  run.
- [Method](method.md): how a run works, step by step, what each figure measures, and how to
  repeat the run on your own Mac.
- [The test repository](dataset.md): how the 100,000-commit repository is made and what it leaves
  out.
- [Results](results.md): every figure of every committed run, from iteration 0 to round 0.6.2, as tables and charts, each
  row linked to its raw summary.
- [Lessons](lessons.md): what the measurements found, including the problems.

The detailed reference for the benchmark, with every result field, is the
[benchmark document](../benchmarks/README.md).
