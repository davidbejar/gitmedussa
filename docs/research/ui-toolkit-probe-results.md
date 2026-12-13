# UI toolkit probe results: GPUI and Slint

Two throwaway probes of the same commit-graph screen, one in GPUI and one in Slint, were built and
measured on a Mac (Apple M1 Pro, 120 Hz display, 100,000-commit test repository). The protocol, the
definitions and the pass marks are in [spikes/measure/README.md](https://github.com/davidbejar/gitmedussa/blob/main/spikes/measure/README.md).
The decision is recorded in [ADR-0022: Use GPUI for the interface](../decisions/adr/0022-use-gpui-for-the-interface.md).

## Outcome

The maintainer chose GPUI on 2026-12-02. Reasons given: GPUI runs well in use; more measuring would
spend effort on edge cases of very large repositories that most people will not notice; and GPUI
draws the commit graph cleanly, while in the Slint probe the branch lines look stepped (seen on
Windows and on the Mac).

GPUI did not pass every mark. Read strictly, the pre-agreed rule said that when both toolkits miss
a mark, work stops and the choice is reconsidered. The maintainer set the two frame-timing marks
aside for GPUI after watching it scroll, judging them stricter than the goal needs. That is a
maintainer decision that overrides the rule. It is not a clean pass.

## Results, run `mac-20261201-2258`

This is the quieter of the two Mac runs. Even so, the load average was about 5 when it started.

| Pass mark | GPUI | Slint, default renderer (femtovg, OpenGL) | Slint, other renderers (skia, femtovg-wgpu) |
|---|---|---|---|
| First rows under 300 ms, warm | Pass: max 235 ms, median 215 ms | Fail: max 529 ms, median 497 ms | Pass, narrowly: max 291 ms (skia), 296 ms (femtovg-wgpu) |
| First rows under 1 s, cold | Not measured | Not measured | Not measured |
| Under 100 MB idle (`footprint`) | Pass: max 93.9 MB | Fail: 167.6 to 209.1 MB, median 167.9 MB | Not measured |
| Under 10% growth in five minutes | Pass: -5.0% (127.6 to 121.2 MB) | Pass: -1.2% (218.5 to 216.0 MB) | Not measured |
| 95% of scroll frames on time (120 Hz) | Fail: 85.96 to 88.83%; 95.32 to 96.78% by render start | Pass: min 98.66% | Pass: min 98.51% (femtovg-wgpu), 98.92% (skia) |
| No frame over 33 ms | Fail: 0, 2, 2, 1, 1 per run | Pass: 0 in all five runs | femtovg-wgpu pass; skia fail (1 frame in one run) |
| Drag onto a row, right-click menu | Not measured | Not measured | Not measured |

Each figure is recomputed from raw per-frame data by `analyze.py`. The raw record is committed in
[spikes/measure/results/mac-20261201-2258](https://github.com/davidbejar/gitmedussa/blob/main/spikes/measure/results/mac-20261201-2258/summary.md).
"On time" uses the time a frame reached the screen. The alternative reading, from the time
rendering started, is the second figure in the GPUI frame row.

## The loaded run

Run `mac-20261201-2139` was made with the machine busy: a virtual machine and other applications
were open. Its numbers are worse for both toolkits. GPUI scored 84.94 to 87.50% of frames on time.
Slint at its default renderer scored 94.26% at the lowest, so it also missed both frame marks there,
and its start-up median was 651 ms. GPUI still passed start-up, idle memory and growth. The run
shows how much load moves the frame figures; it is not used for the table. Its
[summary](https://github.com/davidbejar/gitmedussa/blob/main/spikes/measure/results/mac-20261201-2139/summary.md) is committed too.

## Weaknesses of the measurement

- The control with trivial (empty) rows was meant to give a floor. It did not: for Slint it scored
  far below real content (about 81% against 99%), so it cannot be used.
- GPUI's after-present timestamp is harsher than Slint's, so the frame figures are not strictly
  like for like.
- The machine was not fully idle in either run.
- Idle memory depends on the tool: `footprint` reads higher or lower than resident memory.
- One GPUI five-minute run was discarded and repeated; the repeat is the one tabulated.

## Observation outside the numbers

In the Slint probe the vertical branch lines look stepped: each row's segment sits about a pixel off
from the next. Whether the cause is the probe's drawing code or the toolkit was not investigated.

## Binary sizes

From `spikes/probe-gpui/NOTES.md` and `spikes/probe-slint/NOTES.md` (release builds; Windows from
CI artifacts):

| | macOS arm64 | Windows x64 | Windows ARM64 |
|---|---|---|---|
| GPUI | 15.0 MB | 15.9 MB | 13.9 MB |
| Slint | 19.8 MB | 17.9 MB | 16.1 MB |

## What was not measured

- Cold start (under 1 s after a reboot).
- Anything on Windows: the Windows virtual machine run was not done.
- The hands-on checklist (drag onto a row, right-click menu).
- Idle memory and growth for the two other Slint renderers.

None of these is needed for the decision as the maintainer made it.

## A caution for the roadmap

GPUI ships few ready-made parts. The probe built its own text input, menus, scrollbar and diff view,
and the documentation is mostly source code. See
[spikes/probe-gpui/NOTES.md](https://github.com/davidbejar/gitmedussa/blob/main/spikes/probe-gpui/NOTES.md). Plan for that work.

## Note on the raw files

The two results folders contained the maintainer's home directory path (`/Users/<name>`) in the
build log, summaries and run files. It was replaced with `~` before they were committed.
