# Benchmarks

Speed outranks everything else in this project, so every iteration is measured against fixed gates.
At the end of an iteration the main agent runs one script on the maintainer's Mac and the figures
are committed here. There are no timing checks in CI.

The tooling is in [`tools/bench/`](../../tools/bench/): `bench-mac.sh` (the one script),
`analyze.py` (the arithmetic, the gates, the summaries) and `test_analyze.py` (its tests). The
product measures itself: the released binary has the bench modes described in
[`crates/README.md`](../../crates/README.md), and the script runs that binary.

## The gates

The data is the synthetic 100,000-commit repository, on the maintainer's Mac
([roadmap](../roadmap.md#speed-gates-and-the-benchmark)).

| Gate | Limit | How it is decided |
|---|---|---|
| First rows drawn, warm start | under 300 ms | Every one of the 10 warm launches is under 300 ms, measured from the launcher's clock to the end of the first frame with rows. |
| Idle memory | under 100 MB | Every one of the 3 idle launches is under 100,000,000 bytes of physical footprint, sampled 25 s after launch. |
| Memory growth after five minutes of scrolling | under 10% | (footprint at the end - footprint at the start) / footprint at the start. |

A gate is never passed on part of its runs: with fewer valid runs than planned it stays "NOT
MEASURABLE YET" (a run already over the limit still fails it).

Frame timing is recorded and reported. A clear drop from the previous iteration is flagged, but it
does not fail an iteration.

**What is measurable today.** The product is an empty window. So the three gates are reported as
"NOT MEASURABLE YET", with the reason, and are never reported as passed. What is measured and
recorded is the **empty window to first frame** (not the gate's "first rows") and the idle memory
of the empty window. These figures are the baseline that later iterations are compared with.

A gate becomes measurable when a result carries `"dataset": "synthetic-100k"` and the scenario
that the gate reads (see "Adding a scenario").

## Three attempts

If a gate is missed, the iteration is retried. Each attempt is its own results folder
(`--attempt 1`, `2`, `3`) and its summary records what was tried (the commit, the figures). After
three failed attempts the figures become recorded, not gated, and the maintainer decides. Failed
attempts are committed too.

## Definitions

Every figure says what exactly was timed.

- **`first_frame_ms`**: milliseconds on the monotonic clock from the first statement of `main`
  to the first frame GPUI presented. The product arms a hook after `open_window` returned (the draw
  inside `open_window` has no `present()`), which also makes the window draw once more. In that
  draw `render` asks GPUI to run the hook at the end of the update. GPUI draws and presents inside
  one update, so the hook runs after `Window::present()` returned. On macOS that means the Metal
  command buffer was committed; the frame is not yet on the glass, which is a few milliseconds
  more. The first thing the hook does is read the clocks. Without the extra draw the first presented frame
  would, by GPUI's source, show the draw made inside `open_window`, and the hook would run in a later
  frame (about 40 ms later on the maintainer's Mac, measured); with it, the hook runs in the first presented frame. Users
  who pass no flag do not get the extra draw.
- **`since_launch_ms`**: the same moment on the wall clock minus the launcher's epoch. The
  launcher is a one-line `/usr/bin/python3` that reads the wall clock in whole milliseconds and then
  replaces itself with the product (`execv`), so process start-up and dynamic linking are included.
  The launcher's clock is truncated to the millisecond: expect a bias of up to 1 ms.
- **`main_start_after_launch_ms`**: launch to the first statement of `main` (process start-up).
- **Warm start**: one discarded launch of the same binary runs first, so the file cache is warm.
  Cold starts (after a reboot) are not measured.
- **Memory, the gate**: the physical footprint from `/usr/bin/footprint -f bytes --noCategories
  <pid>`, taken while the process idles. It is the number the system itself charges to the process
  (dirty, compressed and graphics memory included), which resident size misses. The gate uses
  1 MB = 1,000,000 bytes, the strictest reading of "100 MB".
- **Memory, recorded only**: resident size from `ps -o rss=`. It counts shared pages and ignores
  compressed ones, so it reads differently from the footprint; it is not gated.
- **In-process memory** is not recorded: it would need a dependency or unsafe code, and the gate
  uses the external tool.
- **Idle**: after the first frame the product draws nothing and runs one timer. The idle time
  counts from the first presented frame; the sample is taken 25 s after launch.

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
tools/bench/bench-mac.sh --label iteration-0 --attempt 1        # about 4 minutes after the build
tools/bench/bench-mac.sh --label iteration-0 --attempt 1 --wait # unattended
tools/bench/bench-mac.sh --quick --label validation --out-root /some/scratch/folder --no-index
```

`--quick` (2 start-ups, one 8 s idle run sampled at 5 s) tests the script itself; a quick result is
never official. The script uses the `stable-*` Rust toolchain if one is installed (an older
toolchain cannot build GPUI), builds with `--locked`, then runs: one discarded warm-up launch, 10
warm start-up launches and 3 idle launches. A launch that fails or is disturbed (screen locked,
no frame in 30 s) is discarded, recorded with its reason and tried again, up to three times.

No user name, host name or home folder is written to any file (a home path would be `~`). At the
end the script searches the results for them and fails with exit code 12 if it finds any.

Run the analysis tests with `/usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'`.

## Results layout

```
docs/benchmarks/<label>/attempt-<n>-<UTC timestamp>/
    machine.json     the machine and the run conditions (model, chip, memory, macOS, display,
                     load average at start and end, commit, clean tree, rustc, forced, waited)
    launches.jsonl   one line per launch: file, scenario, warm-up, exit code, lock state before and
                     after, why it was discarded (or null), the memory samples
    runs/*.json      the product's own result of each launch (schema below)
    summary.json     medians, ranges, gates, comparison  (analyze.py)
    summary.md       the same, to read                     (analyze.py)
```

A result counts as **official** when it is not quick, not forced, complete (every planned launch
valid) and made with a clean working tree. **Compared with the previous result**: the latest
earlier official result of the same machine (same model identifier, chip and memory), of any label
or attempt.

### Result file of the product (`runs/*.json`), schema version 1

| Field | Meaning |
|---|---|
| `schema_version` | 1 |
| `scenario` | `startup`, `idle`, ... |
| `product_version` | the package version |
| `status` | `ok`, or `timeout` (no frame within 30 s; the product exits with code 3) |
| `dataset` | the data the scenario ran on, `null` for none; `synthetic-100k` for the gates |
| `first_frame_ms`, `since_launch_ms`, `main_start_after_launch_ms` | as defined above; `null` without a frame, and the last two `null` without a launcher epoch |
| `refresh_hz` | the display's refresh rate as GPUI reports it, or `null` |
| `idle_seconds` | `idle` only |
| `error` | `timeout` only |

### Launch line (`launches.jsonl`)

`file`, `scenario`, `index`, `warmup`, `slot_attempt`, `exit_code`, `wall_s`, `locked_before`,
`locked_after`, `discarded` (reason or `null`) and `mem`: a list of `{t_s, label, footprint_bytes,
rss_bytes}`.

## Adding a scenario

1. In the product, add a module in `crates/gitmedussa/src/bench/` with a `ScenarioDef` and add it
   to `SCENARIOS` (one line). It starts with `when_first_frame_presented` and ends with
   `run.finish(..)`. For frame timing, record per-frame intervals in the scenario's own fields.
2. In `tools/bench/bench-mac.sh`, add one line to `plan_main` (name, scenario, extra arguments,
   launches, nominal seconds, memory samples such as `growth_start:15,growth_end:285`).
3. In `analyze.py`, the gates read: `first_rows` the scenario `first-rows` (field
   `since_launch_ms`), `idle_memory` the scenario `idle` and `memory_growth` the scenario `scroll`
   (samples `growth_start` and `growth_end`), each only when the result has
   `"dataset": "synthetic-100k"`. Name the new scenarios accordingly and the gates start to
   apply. Add frame-timing figures to `summarise` and to the comparison.
4. Add the planned launch counts to `plan` in `machine.json` (the script's `write_machine`).

## Results

Updated by `analyze.py`; do not edit between the markers.

<!-- results-index:start -->
| Result | Label | Attempt | Started (UTC) | Kind | Verdict | Empty window to first frame, median (ms) | Idle footprint, median (MB) |
|---|---|---|---|---|---|---|---|
| [iteration-0/attempt-1-20261203T113806Z](iteration-0/attempt-1-20261203T113806Z/summary.md) | iteration-0 | 1 | 2026-12-03T11:38:06Z | official | NOTHING GATED YET | 179.9 | 59.4 |
<!-- results-index:end -->
