# Measurement protocol: GPUI against Slint

This folder holds the harness that produces the numbers for the UI toolkit decision. It was
written before any official result exists. The protocol, the definitions and the way each pass
mark is read are fixed here, so that nobody can adjust them after seeing a number. Everything in
the summary is recomputed from raw per-frame arrays by `analyze.py`; the probes' own summary
fields are never used.

The harness does not rank the toolkits and does not name a winner. The decision rule (below) is
applied by the maintainer.

## Files

| File | What it is |
|---|---|
| `measure-mac.sh` | The full run on macOS. `--quick` for a short validation, `--cold` for the cold-start run, `--secondary-renderers` for the extra Slint renderers, `--force` to run on battery. |
| `measure-windows.ps1` | The same run plan on Windows (PowerShell 5.1, no Python, no admin rights). `-Quick`, `-Cold`. |
| `analyze.py` | Python 3 standard library only. `python3 analyze.py <results-dir> [<results-dir> ...]` prints and writes `summary.md` and `summary.json`. Tests: `python3 -m unittest` in this folder. |
| `run-mac.sh`, `run-windows.ps1` | Open one probe for the hands-on check in `CHECKLIST.md`. |
| `CHECKLIST.md` | The hands-on check the harness cannot do. |
| `results/` | One folder per run (`mac-<date>-<time>`, `windows-<arch>-<date>-<time>`). Not git-ignored: results are committed as evidence. The two Mac runs of 2026-12-01 (`mac-20261201-2139`, loaded; `mac-20261201-2258`, quieter) are committed as the raw record. |

## Pass marks and the decision rule (verbatim from the old `docs/architecture/decisions.md`, now [ADR-0019](../../docs/decisions/adr/0019-choose-the-ui-toolkit-by-measured-probes.md))

> Probe pass marks (on the Mac, 100,000-commit data): First drawn rows in under 300 ms warm and
> under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of
> scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row
> and the right-click menu work on both systems.

> Probe decision rule: A candidate that misses a pass mark on the Mac drops out. If both pass, the
> maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude
> worked with each toolkit. If both fail, work stops and Tauri or two native front ends are
> reconsidered.

> How the UI toolkit is chosen: By measurement: the same small throwaway probe is built in GPUI and
> in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual
> machine are indicative only.

The marks are for the Mac. `analyze.py` applies the same arithmetic to a Windows results folder
but labels it "indicative only".

## How each pass mark is read (maintainer may override)

The marks do not say which statistic to take. These readings were fixed beforehand and are the
**strictest plain reading**; the alternatives are printed beside every verdict so that a different
reading can be applied without re-measuring.

| Pass mark | Strict reading used for PASS / FAIL | Shown beside it |
|---|---|---|
| First drawn rows under 300 ms, warm | `first_rows_since_launch_ms` of the `startup` scenario: **every one of the 10 warm runs** is under 300 ms (the maximum is under 300). Warm: after one unrecorded-in-statistics warm-up launch of the same binary. | median and range of both start-up figures; the `first_rows_ms` (in-`main`) figure; the warm-up launch |
| First drawn rows under 1 s, cold | NOT MEASURED unless a `--cold` run is supplied (needs a reboot, see below). If supplied: the cold run's `first_rows_since_launch_ms` is under 1000. | |
| Under 100 MB memory, idle | External physical footprint at 25 s into `idle`: **every one of the 3 runs** is under 100,000,000 bytes (the strictest reading of "100 MB"). | median, range, the in-process figure the probe reports, 100 MiB reading |
| Under 10% growth after five minutes of scrolling | `scroll-300s`: (footprint at 285 s - footprint at 15 s) / footprint at 15 s is under 10%. One run per toolkit. | the absolute growth in MB; the same on the in-process peak |
| 95% of scroll frames within one screen refresh | "slots on time %" (below) of the `scroll` scenario (date order, full content): **every one of the 5 valid runs** is at least 95. | median; the same for `scroll-topo`, `scroll-stream`, `diff-scroll`, `select-walk`, `scroll-300s`; the trivial-rows control |
| None over 33 ms | the count of intervals over 33 ms in the `scroll` scenario: **zero in every one of the 5 valid runs**. | the count per run in every scrolling scenario; the trivial-rows control |
| Drag onto a row and the right-click menu work on both systems | NOT MEASURED. Done by hand with `CHECKLIST.md`. | |

"Cold" needs a machine that has just started (see "What is not measured").

## Definitions

### Scenarios

Every scenario runs the real probe with the 100,000-commit snapshot (`probe-100k-date.snap`,
42 lanes at its widest, unless stated) and the 20,099-line diff, in a 1440 x 900 window (the OS
may shrink it to fit the screen; the JSON records the real size). The probe's bench mode, not
the harness, drives the scenario, and writes one JSON result.

| Scenario | What it does |
|---|---|
| `startup` | Open the window, draw the first graph rows, wait 500 ms, exit. Figures: `first_rows_ms` (from the first statement of `main` to the end of the frame in which rows were drawn) and `first_rows_since_launch_ms` (from the moment the launcher started the process, so it includes the operating system loading the program). |
| `scroll` | Draw the first rows, wait 1,000 ms, then scroll the graph list at 6,000 logical px per second for 20 s (wrapping to the top), setting the offset from the wall clock on every frame. |
| `scroll-trivial` | `scroll` with `--trivial-rows`: every graph row is one short fixed text and nothing else (no lanes, chips, avatars, nothing read from the snapshot). This is the noise-floor control. If long frames appear here too, the machine or the toolkit's frame loop is the cause, not the row content. |
| `scroll-topo` | `scroll` on `probe-100k-topo.snap` (157 lanes at its widest). |
| `scroll-stream` | The list starts with no rows. The first 1,000 rows are announced at once, so first rows can be timed. After the 1,000 ms wait, scrolling starts and a background thread announces 1,000 more rows every 10 ms (the first 10 ms after scrolling starts), 99 further batches, until 100,000. The thread delivers row counts to the UI thread; the rows themselves are read from the snapshot when the toolkit asks for them. Both probes do exactly this. |
| `diff-scroll` | Draw the first rows, open the diff (read and parse), wait 1,000 ms, then scroll the diff at 6,000 px per second for 20 s. |
| `select-walk` | Draw the first rows, then at once (no wait) move the selection down one row per frame for 600 frames, keeping the row in view and re-drawing the details panel. 600 frames, 599 intervals. (Slint takes one more selection step than GPUI, at the start, to start its frame chain; the frame count is the same.) |
| `idle` | Draw the first rows, then do nothing for 30 s. Memory is sampled from outside at 25 s. |
| `scroll-300s` | `scroll --seconds 300`. Memory is sampled from outside at 15 s and at 285 s after launch. These samples cost about 0.1 to 0.2 s of another process's time each and can cause a long frame, which is why this run is its own scenario and is never pooled into the `scroll` pass marks. |

### Where a frame is timestamped

`frame_ms` is the raw array of intervals between consecutive frame timestamps, in milliseconds,
for every frame-timed scenario. The two toolkits cannot be timestamped at the same instruction,
so the point is the nearest each allows:

| | GPUI | Slint |
|---|---|---|
| `frame_ms` | `Window::present()` has returned: a `cx.defer` callback registered during `render()` runs when the update that wraps drawing and presenting ends. | The zero-delay `slint::Timer` that follows each frame's `AfterRendering` notification. winit runs timers at the start of its next loop iteration, which is after the redraw handler (render and buffer swap) returned. |
| `render_start_ms` (secondary) | start of one `render()` to the start of the next | `BeforeRendering` to `BeforeRendering` |
| `after_rendering_ms` (secondary, Slint only) | | `AfterRendering` to `AfterRendering`, which is taken **before** the buffer swap. This was the series of the first preliminary numbers. |

Both primary points are "after the toolkit finished handing the frame to the OS". Neither is
the moment the pixels reach the glass, which no application can observe. The slot rule below
absorbs jitter smaller than half a refresh, but the two points are **not equally pessimistic**:
in a validation run on the Mac (battery power, not official data) GPUI's `frame_ms` gave slots on
time 4 to 6 points below its own `render_start_ms` series (88.4 against 92.5, 88.2 against 94.7),
because its post-present timestamp carries the frame-to-frame variation of main-thread work, while
Slint's three series (`frame_ms`, `render_start_ms`, `after_rendering_ms`) agreed within about half
a point. So the primary series are comparable in definition but GPUI's reads lower than its own
secondary series; `analyze.py` prints the render-start series beside every slot figure and in the
Alternatives column of the 95 % mark, so the sensitivity is visible and the maintainer can apply
the other reading.

First rows is stamped at the same two points. For Slint's default renderer (femtovg on OpenGL,
macOS) the first buffer swap is slow: in the same validation run `first_rows_ms` (after the swap)
was 170 to 190 ms later than `first_rows_after_rendering_ms` (before it), e.g. 567 against 394 ms;
with the Skia and femtovg-wgpu renderers the difference was 7 to 13 ms, and for GPUI the paint-to-
presented gap was 8 to 10 ms. The start-up pass mark uses the after-swap figure (nearer to when
the user sees rows); the before-swap figure is printed in the Alternatives column.

### "On time" (one definition, both toolkits, from raw `frame_ms` only)

With the refresh period `T = 1000 / refresh_hz` and one interval `d` from `frame_ms`:

- `slots(d) = floor(d / T + 0.5)` (round half up), the number of refresh slots the interval spans;
- `skipped(d) = max(0, slots(d) - 1)`;
- **slots on time %** = `frames / (frames + skipped)` x 100, where `frames` is the number of
  intervals and `skipped` is the sum over all intervals;
- **intervals over 33 ms** = the count of `d > 33`;
- **p50, p95, p99, max** of the intervals, percentile index `ceil(p * n) - 1` on the sorted values.

`refresh_hz` comes from the probes (the display link on macOS, winit's monitor on Slint). One
value is used for the whole results folder, so both toolkits are scored against the same period:
the most common plausible value (20 to 500 Hz) the probes reported; if none reported one, the
plausible value in `machine.json` (a hosted runner that says "1 Hz" is treated as unknown); if
there is none, each run uses the median of its own intervals and is flagged "refresh rate
unknown: estimated". Never silently 60. A run whose probe reported a different rate than the
folder's is flagged.

### Run validity

A run is discarded and repeated (the script repeats up to two more times; `analyze.py` applies the
rule again independently and reports every discarded run with its reason) when any of these holds:

1. the number of frames is below 80% of `frames_expected` (`seconds x refresh_hz`; for `select-walk`
   the 600 walk frames, so only the next rules can discard it);
2. the probe's `coverage_problem` flag is set: the run hit its deadline (`timed_out`), the window
   was reported minimised, not visible or occluded while measuring (GPUI stops drawing when the
   window is covered or the screen is locked, and Slint reports winit's `Occluded` event);
3. the screen was locked or the display asleep before or after the run (the Mac script checks
   `ioreg` around every run: Slint's OpenGL renderer keeps drawing on a locked screen, so the
   frame count alone would not show it);
4. the probe wrote an `error` result, or no result.

Recorded but not discarded: whether the probe's window was the frontmost application early in the
run (`frontmost_ok`; the Mac script asks `lsappinfo` and the Windows script `GetForegroundWindow`, three seconds after launch),
and the probes' count of frames in which the window was not the active window.

A warm-up launch of each toolkit precedes the `startup` runs and is not part of the statistics.

### Memory

One external tool for both probes on each OS, taken at fixed moments after the launch:

| | Mac | Windows |
|---|---|---|
| Tool | `/usr/bin/footprint` (physical footprint: dirty, swapped and compressed pages the process owns; includes GPU-shared surfaces). Falls back to `ps -o rss=` if `footprint` does not work, and says so in `machine.json` and the summary. `ps` RSS is also recorded alongside. | `Get-Process`: `PrivateMemorySize64` (primary) and `WorkingSet64` |
| `idle` | at 25 s | at 25 s |
| `scroll-300s` | at 15 s and at 285 s | at 15 s and at 285 s |

Memory growth is `(m(285 s) - m(15 s)) / m(15 s)`. The probes' in-process figures
(`rss_bytes_at_end`, `peak_rss_bytes`) are printed but are not used for any mark.

### Start-up

Two figures per `startup` run, both from the probe's JSON: `first_rows_ms` and
`first_rows_since_launch_ms`. The second is `wall clock at first rows - launch epoch`, where the
launch epoch is read by the launcher in the instant before it starts the process (the Mac
launcher is a tiny Python `exec`, so the process id stays the probe's; the Windows script takes it
right before `Process.Start`). The gap between the two figures is the cost of loading the program
before `main` runs.

## What the machine must be like

- Mains power (the Mac script refuses to start on battery without `--force`), display on and
  unlocked, no screen saver, lid open, nothing else running (no builds, no video, no sync client).
  The script holds the display awake with `caffeinate`, but a lock or a screen saver started by
  a policy can still happen: those runs are discarded by rule 3.
- Do not touch the keyboard or mouse and do not put another window over the probe while the script
  runs. The script prints its estimate and waits for Enter.
- Slint needs an OpenGL driver for its default renderer. Where there is none (the hosted CI
  runners, and possibly a virtual machine without a 3D driver) Slint falls back to its software
  renderer, which offers no frame timing, so the probe can only write an error result: the Windows
  script then reports "slint CANNOT RUN here" and measures GPUI alone, which would make the
  Windows comparison one-sided. Check that in the VM before relying on it.
- In the Windows virtual machine: 3D acceleration on, the display kept awake, the folder copied to
  the VM's own `C:` disk (the scripts refuse to run from a network or Parallels shared path).
  Numbers from the virtual machine are indicative only (decision of 2026-11-30).

## Window activation and covered windows

No script uses `osascript`, AppleScript or System Events (they raise permission dialogs). Each
probe brings its own window to the front: GPUI calls `cx.activate(true)` once the window is open,
Slint calls winit's `focus_window()` 50 ms after start. On Windows a process started by the
foreground console is normally allowed to take the foreground; if it is not, the window opens
behind and the run is still valid (DWM keeps rendering a covered window).

Whether the harness would notice a covered window, per toolkit and system:

- GPUI on macOS stops drawing when the window is covered, minimised or the screen is locked: the
  run has too few frames or hits its watchdog (`timed_out`), and is discarded.
- Slint on macOS reports winit's `Occluded` event, which sets `coverage_problem`. Its OpenGL
  renderer keeps drawing on a locked screen, which is why the Mac script also reads the lock state
  (`ioreg`) before and after every run.
- On Windows neither toolkit's frame count changes when the window is covered, and winit does
  not report occlusion there, so a covered window is not detected. The scripts record whether the
  probe was the foreground window three seconds into the run (`frontmost_ok`, a warning only).
  Do not put anything over the window.
- Both macOS probes also record how many measured frames the window was not the active window
  (`frames_window_inactive`, GPUI) or lost the focus (`focus_lost_events_during_run`, Slint);
  these are warnings, not discards.

## Order of runs

The script alternates the toolkits run by run (A B, then B A, then A B, ...) so that drift in
machine state is spread over both. Per toolkit: 1 warm-up + 10 x `startup`, 5 x `scroll`, 3 x
`scroll-trivial`, 3 x `scroll-stream`, 3 x `diff-scroll`, 3 x `select-walk`, 2 x `scroll-topo`,
3 x `idle` (30 s), 1 x `scroll-300s`. About 30 minutes of measuring in total plus the first build
(see the script's estimate). With `--secondary-renderers` the Mac script afterwards runs 10 x
`startup` and 5 x `scroll` for each extra Slint renderer, in a block of its own.

A 3 s pause separates two runs.

## Slint renderers

The primary Slint result is the default renderer, femtovg on OpenGL, the only configuration shown
to build for Windows with the static C runtime. The other renderers can only be selected at run
time if they are compiled in, so the Mac script (with `--secondary-renderers`) builds two extra
binaries from the same source in their own target directories (`target/skia` with `--features
skia`, `target/wgpu` with `--features femtovg-wgpu`) and runs them with `SLINT_BACKEND=winit-skia`
and `SLINT_BACKEND=winit-femtovg-wgpu`. Their results are separate result sets ("slint / skia",
"slint / femtovg-wgpu") and are labelled SECONDARY; a renderer is never mixed into another's set.
The Skia and femtovg-wgpu renderers do not draw while the screen is locked.

## Result files

`results/<mac|windows-ARCH>-<timestamp>/` holds:

- `manifest.jsonl`: one line per launch (including discarded attempts and the warm-up): file,
  toolkit, variant (renderer), scenario, run index, attempt, exit code, launch epoch, lock state
  before and after, frontmost check, memory samples, the discard reason if the script discarded it;
- `runs/...json`: the probe's own result for each launch;
- `machine.json`: model, OS, CPU, memory, display, power, load average at start and end, git
  version, toolkit versions, repository commit (and on Windows: virtual machine, Defender state);
- `summary.md` and `summary.json`, written by `analyze.py`;
- on Windows also `git-cost.json` when Git for Windows was present.

`analyze.py` also works without a manifest (it then reads `scenario`, `trivial_rows` and the
renderer from each JSON), so a hand-collected folder can be summarised.

## What is not measured

- **Cold start** (under 1 s cold). A cold start needs the program and its libraries to be out
  of the operating system's file cache, which only a fresh boot gives without administrator rights.
  To measure it: reboot the machine, log in, wait two minutes without opening anything, then run
  `measure-mac.sh --cold` (or `measure-windows.ps1 -Cold`) as the first thing. It runs one launch
  of each toolkit, no warm-up, no build, writes a results folder, and `analyze.py` reports it as
  "cold". Do it a few times, alternating which toolkit goes first (the script takes `--first gpui|slint`).
- **Drag onto a row and the right-click menu**: by hand, `CHECKLIST.md`.
- Start-up on a machine whose Microsoft Defender has never seen the binary (first launch after a
  download); the Windows script records the Defender state but cannot reset it.
- Anything about a real repository: both probes read a prepared snapshot.
- Whether the picture reaches the glass on time: only the application-side timestamps above exist.
- The `git-cost` numbers are measured separately (`spikes/git-cost`); `measure-windows.ps1` runs it
  when Git for Windows is on the PATH.

## How to run

See the top of each script, or the bundle's `README.txt`. In short, on the Mac:

```sh
spikes/measure/measure-mac.sh              # full run, about 35 to 45 minutes after the first build
spikes/measure/measure-mac.sh --quick --force   # validation only, a few minutes, any power source
python3 spikes/measure/analyze.py spikes/measure/results/mac-<timestamp>
```

On `/usr/bin/python3` (Python 3.9) and on newer Pythons alike: `analyze.py` uses only the
standard library and no syntax newer than 3.9.
