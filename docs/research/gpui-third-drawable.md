# GPUI on macOS: the third window drawable

Status: evidence for the GPUI project, prepared 2026-12-10, with a probe of the new GPUI and a second
text to post added on 2026-12-30 (at the end). The maintainer raised the question
with the GPUI project on 2026-12-10 as a discussion in the category "Zed GPUI":
https://github.com/zed-industries/zed/discussions/68093. The text he posted is his own version of
part 1, written in the first person and with the related upstream work added; part 1 below is the
version prepared here.

Decision of the maintainer, 2026-12-10, verbatim: "1 and 4, in the sense that we go with 1 but we
also report to upstream and see if we get an answer before iteration 4 tackles this." Option 1 is
to measure two drawing buffers properly in iteration 4 (on 2026-12-10 the maintainer moved this to
iteration 5: "Postpone it to iteration 5, hopefully by then there's something in the discussion,
otherwise we reconsider between options 1, 2 and 3, or others"). Option 4 is to prepare this
evidence so
the question can be raised with the GPUI project.

## Part 1: text ready to post

Title: Window memory on macOS: a third drawable is held after any scrolling. Can it be limited?

Hello, and thank you for GPUI.

We build a desktop application on GPUI and watch its memory closely. We found a step of about
16.6 MB in the idle footprint that depends on how many drawables the window holds.

What we observed (macOS, Apple Silicon, window of 2560 x 1600 pixels at scale 2.0):

- The app sits at one of two idle levels, about 78.5 MB and about 95 MB.
- The gap is one extra IOSurface of 16,646,144 bytes. That is 2560 x 1600 x 4 = 16,384,000 bytes
  plus 262,144.
- Low runs hold two window drawables (33.3 MB of IOSurface). High runs hold three (49.9 MB).
- `crates/gpui_apple/src/metal_renderer.rs` line 195 calls `layer.setMaximumDrawableCount(3)`.
  So three is the allowed maximum, and a window reaches it under load.
- Some starts reach three by chance, with no input. Any scrolling takes the window to three.
- In our tests it never went back down on its own, with the limit unchanged: not after 30 s
  idle, not with another window covering it, not after minimise and restore, not after hide
  and unhide.
- In a probe, after 36.8 s at three drawables, we set the layer's maximum to 2 and asked for
  three redraws. The window was at 33.3 MB of IOSurface at the next sample, 2.1 s later (49.9 to
  33.3 MB). The drop happened in one run only.

How to reproduce in general terms: open a GPUI window on a large retina display, wait 25 s and
read the app's physical footprint and IOSurface total (for example with `footprint`). Repeat
launches. Then scroll a list for a while and read them again.

Numbers (two GPUI pins, Zed commits `7ac54b3` and `0b8d056a5f11bb26f25ab3370523102612b20d84`,
same levels on both):

- Idle at 25 s: 77.9 to 79.4 MB (low) or 94.9 to 95.4 MB (high). High in 1 of 15 launches on
  `7ac54b3` and 2 of 15 on `0b8d056`.
- First-rows launches: peak footprint about 85 to 86 MB (low) or about 102 MB (high). High in
  15 of 50 on `7ac54b3` and 8 of 50 on `0b8d056`.
- After scrolling: IOSurface 49.9 MB, footprint 101 to 108 MB, on every scroll run.
- Light scroll, 2 runs of 40 s each. Frames over 16.67 ms: 6 and 9 with maximum 2, against 18 and
  17 with maximum 3. p95 was 9.5 ms against 8.8 to 9.2 ms. p99 was 11.3 ms against 12.2 to
  13.4 ms.

Questions:

1. Would a way to limit a window to two drawables be acceptable? For example an option on the
   window or renderer.
2. Or would trimming the third drawable when the window is idle be acceptable?
3. Is three required for a reason we do not see? For example latency, ProMotion, or a display
   that needs it.

Caveats. Machine load was above our planned limit in many launches. The cost of two drawables
was measured on the old pin only, and only with light scrolling. We have not tested heavy
frames, 60 Hz or external displays, window resize, screen lock or display sleep. We have not
tested a normal launch outside our benchmark mode. Hardware is Apple Silicon, macOS 27.2.1
(26B131). The test that the third drawable is never released was run on the old pin only.

Thank you for your time. We can share the scripts and raw numbers.

## Part 2: supporting detail

### Where it is in the source

At commit `0b8d056a5f11bb26f25ab3370523102612b20d84`, and also at `7ac54b3`:

- `crates/gpui_apple/src/metal_renderer.rs` line 195: `layer.setMaximumDrawableCount(3);`.
  Line 194 sets the layer opaque for direct-to-display presentation.
- Lines 474 to 503 of the same file: a frame takes `layer.nextDrawable()` (line 474), encodes the
  frame, then presents with `command_buffer.presentDrawable(...)` (line 502) followed by
  `command_buffer.commit()` (line 503). Line 500 has a `drawable.present()` path next to it.
- Nothing makes the count configurable. The value 3 is a literal. A search of the `gpui*` crates
  for `maximumDrawableCount` and `drawable_count` finds only that line.

### Method

- Machine: Apple Silicon Mac, macOS 27.2.1 (26B131), window 2560 x 1600 pixels, scale 2.0.
- Two builds of the app, one per GPUI pin. Launches in a benchmark mode that loads a synthetic
  repository of 100,000 commits.
- Per launch: physical footprint from `footprint`, IOSurface total and region count, peak
  footprint, load average before the launch, and a check that the screen was unlocked.
- Scroll runs: 5 minute scroll with frame timing (about 35,800 frames each), and short 40 s A/B
  runs with `DRAWABLES_MAX` set in a local probe patch (not in the product). The probe sets the
  layer maximum to 2 or 3.

### Tables

First rows, 50 launches per pin (peak footprint, MB):

| GPUI pin | Low (about 85 to 86) | High (about 102 to 113) |
| --- | --- | --- |
| `7ac54b3` | 35 | 15 |
| `0b8d056` | 42 | 8 |

Idle at 25 s, 15 launches per pin:

| GPUI pin | Low runs | High runs |
| --- | --- | --- |
| `7ac54b3` | 14, 78.4 to 79.4 MB | 1, 95.4 MB |
| `0b8d056` | 13, 77.9 to 78.8 MB | 2, 94.9 and 95.2 MB |

Our earlier count was 2 of 15 on each pin. The summary file shows 1 and 2, and the table uses the
summary.

Scroll, A/B of the layer maximum (2 runs of 40 s each, mid-run IOSurface):

| Maximum | IOSurface | Footprint | Frames over 16.67 ms | p95 ms | p99 ms |
| --- | --- | --- | --- | --- | --- |
| 2 | 33,292,288 | 87.0 to 87.2 MB | 6 and 9 | 9.51, 9.46 | 11.34, 11.23 |
| 3 | 49,938,432 | 105.8 to 105.9 MB | 18 and 17 | 8.79, 9.22 | 12.19, 13.35 |

Frame counts per run were about 4,750 to 4,780. The median was 8.33 to 8.34 ms in all runs.
A median of 8.3 ms suggests a 120 Hz display. Two runs per setting is a small sample.

Release probe: in one run the IOSurface total stayed at 49,938,432 bytes from the first second
until about 38 s. The probe's own log shows: at 36.8 s the maximum was set to 2 (the layer
reported 2) and three redraws were requested; the frame counter went from 34 to 36; at 38.9 s
the surface was 33.3 MB and the footprint 79.1 MB (95.7 MB before). The outside sampler first
saw 33,292,288 bytes at 39.25 s on its own clock, which started a little before the app's.
So the drop follows the limit change within about 2 s. The log does not show which frame
released it. The footprint fell from about 96 MB to about 79 MB.
A second probe started at 33,292,288 and went to 49,938,432 and more
during activity.

### Options and costs

1. Leave it. Cost: 16.6 MB, one fifth of our idle footprint. It also makes any memory gate that
   reads the idle level noisy, because the level depends on chance.
2. Maximum 2 always. Saves 16.6 MB in every state. Risk: more waiting for a drawable under heavy
   frames, and 120 Hz or 60 Hz effects we have not measured. Light tests showed no harm. It needs
   a GPUI change or a local fork, and a fork costs us a maintenance burden.
3. Trim when idle. Keeps three under load, then sets the maximum to 2 and draws a few frames
   after a quiet period, then restores 3 on input. Saves the memory when idle. It adds
   complexity and a possible stutter on the first frame after idle. Not measured.
4. Make our own gate deterministic. We keep GPUI as it is and change our benchmark: warm the
   window with a fixed scroll first, so every run starts at three, and report the high level as
   the baseline. Costs nothing upstream, but it does not save the memory.

5. Shrink the layer to 1 x 1 while the window is idle, so that the drawables are released
   (the technique of `zed-industries/zed#67482`, below). This is a third way to release the
   drawable when idle. We have not measured it.

Iteration 5 (moved from iteration 4 on 2026-12-10) will measure option 2 properly (heavy frames, 60
Hz, resize, lock and sleep) while
the question is open upstream.

### Related upstream work

Facts found by a search of the Zed repository on 2026-12-10. They are cited by number only.

- No issue or discussion on this topic exists.
- Pull request `zed-industries/zed#67482`, "gpui_macos: Free the spare drawable while the display
  link is paused" (2026-11-25), reported the same spare drawable: about 12 MB at a window of
  1100 x 700 at 2x, and an idle footprint of about 60 to 48 MB in the author's app. It shrinks the
  layer to 1 x 1 while idle. It was closed unreviewed on 2026-12-05 because the contributor
  agreement was not signed.
- Pull request `zed-industries/zed#67486`, "gpui_macos: Replace CAMetalDisplayLink with
  CADisplayLink" (merged 2026-11-27), describes the delay when all three drawables are in use.
- Pull request `zed-industries/zed#44382` (closed, not merged) holds a remark of a team member
  that frames often finish before the next refresh.
- The Discussions category for such a topic is "Zed GPUI".

### What is still unknown

- Whether three drawables are needed for correctness or latency in cases we did not test.
- The cost of two drawables on the new pin, under heavy frames, and at 60 Hz or on an external
  display.
- Behaviour on resize, screen lock and display sleep.
- Whether the third drawable is ever released on the new pin, and whether a normal launch (not
  the benchmark mode) behaves the same.
- Why some launches reach three with no input. Machine load above our limit may play a part.
- Whether the Windows renderer has a similar step. We did not look.
- Upstream: a web search found no issue or discussion on `maximumDrawableCount` or window
  drawable memory. The closest item is a Zed change that set the layer opaque and the maximum
  to 3 (a commit mirrored at git.secluded.site, patch `098adf3`), and the Zed blog post
  "Optimizing the Metal pipeline to maintain 120 FPS in GPUI". Neither discusses memory. Search
  the issue tracker by hand before posting.

## Addition of 2026-12-11: an A/B of the iteration 4 build and the fix round build

Prepared by a subagent (Sonnet, high effort) for the main agent, on the maintainer's Mac, with the
machine load recorded. The official fix round run showed an idle footprint of 94.5 MB against
78.5 MB in iteration 4, and first rows at 250 ms against 211 ms. To see whether the program had
changed, the build of `e7dfba7` (iteration 4) and the build of `d81b4c9` (fix round) were run
alternately on the same machine on the same day: 14 idle runs each and 6 first-rows launches each.

- No difference between the builds. The idle footprint is bimodal on both: about 74 MB or about
  90 to 94 MB. The level is decided by 5 s after launch and stays flat to 40 s. Each build was on
  the high level in 6 of 14 runs.
- `footprint` by category puts the whole difference in IOSurface: 32 MB in 9 regions on a low run,
  48 MB in 10 regions on a high run. That is one extra window drawable of about 16.6 MB (2560 x
  1600 x 4 bytes at the 1280 x 800 window, scale 2.0).
- Machine load did not change the rate: with 10 busy processes, 3 of 6 runs were high.
- First rows, alternating and unloaded: `e7dfba7` median 226 ms (208 to 237), `d81b4c9` median
  215 ms (194 to 234). Under deliberate load both went to 475 to 650 ms.
- Read as: the official run's three high idle runs were three draws of the high state (an
  inference: chance, a few percent to under 10 %), and its slower first rows were the machine's
  load (an inference; the load average at its start was 9.73, against 6.71 in iteration 4).
- Not established: what decides whether a run reaches the third drawable; why today's two levels
  (74 and 90 MB) are about 4 MB under the levels of the official runs (78.5 and 94.5 MB).
- The raw files of this check are not in the repository.

## State on 2026-12-29

Facts checked on 2026-12-29. No new measurements were made.

- GPUI was extracted from the zed repository into zed-industries/gpui on 2026-12-09 (zed pull
  request 68052). The crates were split and renamed; the Metal renderer is now
  `crates/gpui_renderer_metal`.
- `setMaximumDrawableCount(3)` is still a literal, now in
  `crates/gpui_renderer_metal/src/metal_renderer.rs`.
- The released GPUI 0.3.0 (tag and crates.io, 2026-12-09) predates gpui pull request 728 (merged
  2026-12-17, "gpui_platform_macos: Acquire Metal drawables off the main thread") and about 430
  later commits.
- The maintainer's discussion (zed-industries/zed, discussion 68093) had no reply. It was posted in
  the zed repository one day after the extraction.
- gpui issue 13 (the same topic, two drawables) was closed on 2026-12-10 as "not planned in the
  short term".

Decision of the maintainer, 2026-12-29: "Yes, measure only". Round 0.6.2 runs a probe after it moves
the GPUI pin and records the results in this note, with no patch and no upstream post
([ADR-0132](../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md)). The question
stays open.

## Measured on 2026-12-30

In the benchmark of round 0.6.2 with the new GPUI pin (`8033604e` of zed-industries/gpui), product commit `4fcd30bf`, every idle reading with a repository loaded held three drawables (49.9 MB of IOSurface): the idle repository, three tabs, a branch soloed, and the file history, three of three runs each. The empty window held two (33.3 MB). In the baseline on the old pin the day before, the idle repository, three tabs and soloed runs held two, and two of the three file history runs held three. The cause is not yet established; a probe follows. Figures: [Round 0.6.2](../project/iterations/round-0-6-2.md).

## Probe of 2026-12-30: the third drawable on the new GPUI pin

The probe the maintainer asked for ("Yes, measure only",
[ADR-0132](../decisions/adr/0132-round-0-6-2-moves-gpui-and-the-dependencies.md)). No patch to
GPUI, no change to the product, and nothing was posted anywhere. GPUI is `zed-industries/gpui` at
`8033604e6b36262fd4548998ff5d0091d824ff37`; the product is commit `4fcd30bf`, a release build.

Reviewed on 2026-12-30 by a second subagent, which recomputed the tables from the raw files, checked
every code citation against that commit, repeated part of the bare-layer test and rewrote the text
for GPUI at the end.

Instruction of the maintainer, 2026-12-30, verbatim: "lets continue, we need to relook at the extra
window buffer, open again a discussion in the right forum in github". Later the same day: "i assume
all is good so you post upstream". This replaces "no upstream post" of 2026-12-29. Whether to keep
the third drawable or limit it in the product is not decided by it.

In short: with a repository loaded, the window usually ends at three drawables, and no window was
seen to go back to two. No redraw loop of ours was found. In the code, GPUI's "discard" only drops
its reference to a drawable and nothing shrinks the layer; in every measurement, of the application
and of a bare layer, a third surface once there stayed.

### Method

- Apple M1 Pro MacBook Pro, macOS 27.2.1 (26B131), on AC power, scale 2.0, 120 Hz, screen not
  locked in any sample. The machine was shared and in use: other applications' windows lay over
  ours in some samples, and the one-minute load average was between about 1.5 and 18.
- `/usr/bin/footprint -f bytes`, the IOSurface row read with the benchmark's own parser
  (`tools/bench/bench_helpers.py`), and the total footprint. One drawable of the pinned window is
  16,646,144 bytes; the number of drawables is the IOSurface total divided by that.
- Launches as the benchmark tools make them: `--bench` scenarios with a fresh settings folder and
  the synthetic 100,000-commit dataset; also normal launches without `--bench` (the folder on the
  command line), ended by the script that started them. One application at a time, except for the
  covering test.
- A separate throwaway program: one `CAMetalLayer` of 2560 x 1600 pixels with
  `maximumDrawableCount` 3, no GPUI. It presents a number of frames at a fixed pace, then stays idle
  while it is read. Its source is at the end of this note.
- The raw files of the probe (the readings of every launch and the scripts) are not in the
  repository. They were in a temporary folder of the session, so the tables here are what remains.

### Measurements

Footprint in MB (1 MB = 1,000,000 bytes). "Drawables" is 2 (IOSurface 33.3 MB) or 3 (49.9 MB).

**Idle, no input, several readings** (`--bench idle --seconds 125`, read at 0.3, 0.6, 1, 1.5, 2,
2.5, 3, 4, 5, 15, 30, 60 and 120 s after launch):

| Launch | Window | Drawables at 5 s | at 120 s | Third first seen | Footprint at 30 s | Disturbance |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | empty | 2 | 2 | never | 60.9 | covered by another application's window at 60 s |
| 2 | empty | 2 | 3 | at 15 s | 78.8 | covered by another application's window at 15 s, partly after |
| 3 | empty | 2 | 2 | never | 61.0 | none seen at a reading, but see below |
| 4 | empty | 2 | 2 | never | 61.5 | covered by another application's window at 15, 60 and 120 s |
| 5 | empty | 2 | 2 | never | 61.4 | none seen |
| 1 | repository | 3 | 3 | 0.6 s | 95.7 | partly overlapped from 1 s, not active at the end, first rows at 500 ms |
| 2 | repository | 2 | 2 | never | 77.7 | none seen at a reading, but see below |
| 3 | repository | 2 | 2 | never | 78.0 | none seen at a reading, but see below |
| 4 | repository | 3 | 3 | 1.0 s (2 at 0.6 s) | 95.0 | partly overlapped from 2 to 5 s |
| 5 | repository | 3 | 3 | 0.6 s (2 at 0.3 s) | 94.2 | load average up to 18 |

Where the third came with a repository, it came during the load or just after it (there at 0.6 or
1.0 s; the loads ended between 0.69 and 1.31 s). No launch went from three back to two. Empty
launch 2 went to three when another application's window covered it; launches 1 and 4 were covered
too and stayed at two, so covering does not by itself explain it.

**Other windows during the probe.** Another agent opened windows of the application on the same
screen at about 07:02 to 07:12, 07:15 to 07:19, 07:40:52 to 07:40:56 and 07:42:15 to 07:42:18 local
time. Set against the launch times:

| Launches | Time | Overlap |
| --- | --- | --- |
| Table above: empty 1, repository 1, empty 2, repository 2 | 07:02:35 to 07:11:13 | whole launch |
| Table above: empty 3 | 07:11:16 to 07:13:23 | the first part |
| Table above: repository 3 | 07:13:26 to 07:15:34 | about the last half minute |
| Table above: empty 4, repository 4 | 07:15:37 to 07:19:55 | nearly all |
| "After activity": second `scroll`, `history` and `hide-solo` | 07:40:11 to 07:43:40 | a few seconds at the start or end of each |
| All others | from 07:19:58 | none |

What this can and cannot tell. The probe looked at the other windows only at the moment of each
reading, so "none seen" does not mean that none was there between readings. A window that is covered,
uncovered or activated can draw extra frames, so a disturbed launch may have reached three for that
reason. A window covered while it loads may also draw less, so for the second repository launch, which
stayed at two, the disturbance cannot be ruled out as the reason. The third repository launch was
undisturbed for its first minute and a half and held two in that time. Without the disturbed launches, 22 launches with a repository were
first read at 2 s or later, and all 22 held three. The main result does not rest on the disturbed
launches.

**Idle, one reading at 25 s**, as the benchmark reads it (`--seconds 30`):

| Window | Launches | Drawables | Footprint |
| --- | --- | --- | --- |
| repository | 10 | 3 in all 10 | 93.9 to 94.8 |
| empty | 4 | 2 in all 4 | 61.0 to 61.7 |

With a repository, every launch first read at 2 s or later held three: 25 of 25 (these 10, the 3
normal launches, the 9 of "After activity" and the 3 of "Covered", below). Of the five first read
at 0.3 s, three did. Reading a process during its load may delay it; whether that is why two
stayed at two is not established.

**Normal launch**, not the benchmark mode (read at 2, 5, 15, 30, 60 and 120 s; the window is a
little larger than the pinned one, so a drawable is 16.8 MB):

| Window | Launches | Drawables, first to last reading | Footprint at 30 s |
| --- | --- | --- | --- |
| repository | 3 | 3 in all | 95.8 to 96.6 |
| empty | 3 | 2 in all | 62.8 to 63.0 |

**After activity** (repository, three launches each):

| Scenario | What happens | Readings | Drawables | Footprint |
| --- | --- | --- | --- | --- |
| `scroll` | scrolling throughout | 5, 15, 30 s | 3 in all | 105.7 to 114.4 |
| `history` | history and blame load, idle from about 2.3 s | 5 to 70 s | 3 in all | 98.1 to 98.7 at 70 s |
| `hide-solo` | hundreds of hides, idle from about 6.6 s | 5 to 70 s | 3 in all | 96.3 to 97.1 at 70 s |

**Covered by another window.** At 30 s a second, empty instance of the application was started for
30 s; its window has the same place and size, and the window list showed it covering the first
completely (occlusion is inferred from that). Readings at 25 s (before), 35, 45 and 58 s
(covered), 75 and 95 s (after). Repository: three launches, 3 in every reading. Empty: three
launches, 2 in every reading. Covering released nothing.

**The bare layer, long runs** (three runs of each, the same result every time; read 1, 10 and 30 s
after the last frame):

| Frames | Pace | A drawable taken ahead | Surfaces |
| --- | --- | --- | --- |
| 2 | 200 ms | no | 2 |
| 60 | 100 ms | no | 2 |
| 120 | 8 ms | no | 3, still 3 after 30 s |
| 120 | 8 ms | yes, the last one then released without being presented | 3, still 3 after 30 s |
| 120 | 8 ms | yes, the last one kept | 3 |

**The bare layer, short runs** (frames 8 ms apart, five runs of each, read 1 s after the last
frame; "ahead" takes the next drawable as soon as one is presented):

| Frames | No drawable taken ahead: runs with 3 surfaces | One taken ahead: runs with 3 surfaces |
| --- | --- | --- |
| 2 | 0 of 5 | 0 of 5 |
| 3 | 2 of 5 | 5 of 5 |
| 4 | 1 of 5 | 5 of 5 |
| 5 | 3 of 5 | 5 of 5 |
| 10 | 4 of 5 | 5 of 5 |
| 20 | 5 of 5 | 5 of 5 |

The reviewer rebuilt the program and repeated two rows the same day, five runs each. With 3 frames:
3 of 5 without a drawable taken ahead, 5 of 5 with one. With 10 frames: 5 of 5 and 5 of 5. Both
series together, for 3 frames: 5 of 10 without, 10 of 10 with.

So the test separates the two cases only for a few frames in a row. From about 10 frames 8 ms apart
the layer reaches three either way.

### What the code does (a reading of GPUI; nothing in this part is measured)

All paths are in `zed-industries/gpui` at `8033604e6b36262fd4548998ff5d0091d824ff37`.

**Which path runs.** On macOS 14 and later a window gets a view display link
(`crates/gpui_platform_macos/src/window.rs` lines 1175 to 1201), and only such a window uses the
drawable worker: `draw()` calls `DrawableRequest::for_draw` when that link exists and takes the
drawable synchronously otherwise (lines 2361 to 2380). The product requires macOS 27, so it is
always the first case.

**Where a drawable is taken from the layer.** Four cases in production code:

- The end of a display-link tick, when GPUI asked for another frame during it:
  `display_link_frame` calls `prefetch` (`window.rs` lines 3960 to 3964). `prefetch` queues
  `nextDrawable` on the worker thread if no request is outstanding
  (`crates/gpui_platform_macos/src/drawable_request.rs` lines 111 to 120 and 289 to 292; the call
  itself is line 91). So there is at most one drawable ahead.
- A draw that finds no request (the first frame after a quiet spell) queues one itself, waits up
  to 2 ms and otherwise defers the frame to the next tick (`drawable_request.rs` lines 13, 193 to
  205 and 211 to 218; `window.rs` lines 2364 to 2372).
- A frame presented with AppKit's transaction (a window becoming key again, and `displayLayer:`:
  `window.rs` lines 3763 and 3895) calls `nextDrawable` on the main thread
  (`crates/gpui_renderer_metal/src/metal_renderer.rs` line 507). If the worker is already inside
  `nextDrawable`, the frame waits for that drawable and uses it (`drawable_request.rs` lines 206 to
  210), if its size fits.
- A draw whose request was made for another size drops the request and also calls `nextDrawable` on
  the main thread (`drawable_request.rs` lines 189 to 192 and 220 to 240).

**Where it is handed back.** `discard` has these callers:

- The end of a tick in which GPUI asked for no other frame (`window.rs` lines 3965 to 3967).
- `stop_display_link` (lines 954 to 955), which runs when the window is occluded, before a
  synchronous draw, and when starting the link on a window that is not visible (lines 931, 3548,
  3764 and 3896).
- The window being dropped (line 1518).

The test calls are below line 314 of `drawable_request.rs` and are not counted here.

**What `discard` does.** If the request is queued or complete, the mailbox goes back to idle and
the value in it is dropped, which releases the retained `CAMetalDrawable` if there is one
(`drawable_request.rs` lines 168 to 177). If the worker is inside `nextDrawable`, the request is
only marked, and the drawable is dropped when the call returns (lines 147 and 104 to 107). It does
not change the layer. In these crates the maximum drawable count is set once, to 3
(`metal_renderer.rs` line 199), and on macOS the drawable size is set only in `update_drawable_size` (line
450). Nothing shrinks the layer, lowers the count or asks the pool to free a surface. The comment
at `window.rs` lines 3957 to 3959 ("so a window that went idle doesn't hold one of the layer's
three") speaks of holding a drawable; we read it as a place in the layer's pool. It does not mention
memory.

**The frame loop in the core.** GPUI asks for another frame while the window is dirty, has
next-frame callbacks, has a scene not yet presented or has a running scene animation
(`crates/gpui/src/window.rs` lines 2121 to 2149). For a short time after input at a high rate it
also presents on every tick (lines 1972 and 2077 to 2080). The link pauses after a tick that
neither presented nor was woken (`crates/gpui_platform_apple/src/display_link.rs` lines 196 to
198 and 274 to 280). So an idle window gets no ticks, and the tick that pauses the link has discarded
any request left. Read this way, an idle window holds no drawable through GPUI: what stays is the
memory of the layer's surfaces.

**Why this can end at three surfaces (an inference, not a reading).** In a run of consecutive
frames, the prefetch is issued just after a frame was presented. At that moment one surface is
likely on the screen and one queued behind it, so the request is answered with a third, which the
layer then allocates. Before the pin move GPUI took a drawable only when the next frame was drawn
(zed `0b8d056a`, `crates/gpui_apple/src/metal_renderer.rs` line 474), and the application then held
two or three by chance.

The bare layer fits this, but weakly. At 3 to 5 frames, taking a drawable ahead gave three surfaces
every time and not taking one gave two or three; from about 10 frames there was hardly a difference.
The program is paced by a timer and calls `nextDrawable` on its main thread, so it is not GPUI. How
many frames the application draws while it opens, and how close together, was not counted. The
prefetch is therefore a possible cause of the change between the pins, not a shown one.

### Is it GPUI, or something our code does?

No redraw loop of ours was found, and the surfaces are GPUI's and Core Animation's to keep. That does
not show that a change in GPUI alone made the difference: between the two benchmarked builds
(`d60fe50f` and `4fcd30bf`) the product's other dependencies moved too, and its own code was adapted
to the new GPUI.

- In the product's sources outside `bench/`, the only `request_animation_frame` calls are bounded:
  while a search has not caught up with the loaded rows (`crates/gitmedussa/src/shell/search_box.rs`
  line 92), while the diff's width scan is not finished (`diff/body.rs` line 747) and once when the
  widest line seen grows (line 1438). There is no `on_next_frame` or animation there, the caret does
  not blink (`shell/text_input/mod.rs` lines 9 and 10), and the timers are one-shot waits.
- The benchmark reads 0.00 % processor use when idle with the watcher on.
- A normal launch, without any of the benchmark's frame hooks, held three with a repository in
  three of three launches.

What our program probably contributes (an inference; the frames were not counted) is that it draws
several frames in a row when it opens, as it shows rows while the history is still loading. So the
answer is not "any window that has drawn more than
a few frames": the frames have to follow each other closely (the bare layer stayed at two over 60
frames 100 ms apart). The two launches with a repository that stayed at two were among those read
from 0.3 s, and may be an effect of the reading.

### Would two be enough?

Not settled; it cannot be measured without a change. GPUI at this pin has no environment variable
or public option for the count (a search of the macOS platform, Apple and Metal renderer crates and
of `gpui`'s window found none); the 3 is a literal.

Reading the code, with `setMaximumDrawableCount(2)`:

- A request made just after a frame was presented would often find no free surface. `nextDrawable`
  would then wait on the worker thread, not on the main thread, and a draw would find nothing ready
  and defer to the next tick (`drawable_request.rs` lines 216 to 218). The likely cost is late or
  skipped frames under load, not a blocked main thread.
- The paths that still wait on the main thread (lines 206 to 210 of the same file, and
  `metal_renderer.rs` line 507: resize, window activation) could wait longer. The module's own
  comment says `nextDrawable` can block for a second.
- The frame timing of 2026-12-10 with two drawables was measured before the prefetch existed. It
  does not carry over.

From the code, the product could reach the layer without patching GPUI: `gpui::Window` gives a raw
window handle (`crates/gpui/src/window.rs` line 8560), which on macOS is the view
(`crates/gpui_platform_macos/src/window.rs` lines 2785 to 2792), and the view's layer is the
renderer's (lines 205 and 3841 to 3845). Setting the count there would be new product code using
unsafe Objective-C. It was not tried.

### What remains unknown

- Frame timing and input latency with two drawables on this pin.
- Whether lowering the maximum frees a surface already allocated, on this pin (one run of the old
  probe saw it).
- Which change between the two builds causes it. No build with only the prefetch changed was made.
- How many frames the application draws while it opens, on either pin.
- Why two of the five launches read from 0.3 s stayed at two, and whether reading them caused it.
- Why one of the empty windows went to three.
- Scrolling and then idle: not measured. The benchmark's scroll run ends when the scroll ends, and
  driving the scroll of a normal launch would have meant scripting the interface.
- Minimise, hide, screen lock, display sleep, resize, full screen, 60 Hz and external displays: not
  measured. Losing focus was not measured apart from covering.
- Windows: not looked at.

### Open questions for the maintainer

1. Keep the third drawable and accept about 94 MB idle with a repository, or try to limit it: the
   options of "Options and costs" above, now also setting the count from the product's side.
   Answered on 2026-12-30 for round 0.6.2, "1. is fine.": kept as it is for this round. Not a
   decision never to limit it; **limiting it later stays open.**
2. Post to GPUI? Answered on 2026-12-30: yes (quoted at the start of this section).
3. GPUI's AI policy, found during the review, after that answer. `CONTRIBUTING.md` of
   zed-industries/gpui says "Agents may not hold the conversation" and "Don't rely on LLMs to write
   entire replies to maintainers. The readers are humans, and we'd like to hear from you, not from a
   model", and asks that AI-generated context is disclosed. The text below was written by an agent,
   and says so. Whether to post it as it is or to put it in the maintainer's own words first, and
   that the maintainer answers any reply in person, is for the maintainer. **On who posts it,
   answered on 2026-12-30** through the question dialog: "I post it myself".

### Upstream on 2026-12-30, before posting

Checked by read-only queries.

- `main` of zed-industries/gpui is one commit past the pin (`d5a7fa7a`, web input text). It touches
  none of the files cited here.
- The Zed discussion 68093 is open and has no replies. No discussion in zed-industries/gpui is about
  the number of drawables or their memory, and no open issue or pull request was found on it.
- gpui issue 13 is closed. A contributor's comment there says that macOS creates drawables only as
  they are needed, and that "an app that isn't under load only needs 2"; the closing comment is
  "Closing as not planned in the short term".
- Related but on stalls, not memory: pull request 728 (merged, the prefetch), pull request 586 (open,
  turns off the layer's `displaySyncEnabled`), issue 682 (open, tracks macOS frame scheduling).

So the post is neither outdated nor a repeat within this repository.

### Text to post in zed-industries/gpui Discussions (reviewed; not posted yet)

- **Title:** macOS: idle window usually keeps three drawables after loading content
- **Category:** Ideas (`DIC_kwDOHiJ8Ys4DMMfV`). `CONTRIBUTING.md` sends feature questions to
  Discussions, and comparable questions about cost and new options are there. The others are
  Announcements, General, Polls, Q&A and Show and tell.

Body:

````markdown
My app's idle window now usually stays at three drawables after it loads content. On an older GPUI revision it usually stayed at two. At 2560 x 1600 pixels, each drawable takes 16.6 MB.

This follows [zed discussion 68093](https://github.com/zed-industries/zed/discussions/68093) and #13, with new figures.

The machine is an Apple M1 Pro with macOS 27.2.1, at 120 Hz and scale 2.0. The table shows the drawables and the median memory footprint 25 s after launch, over three launches each.

| Idle window | zed `0b8d056` | gpui `8033604` |
| --- | --- | --- |
| Empty | 2, 61.9 MB | 2, 61.1 MB |
| Content loaded | 2, 79.1 MB | 3, 93.9 MB |

The count varies between launches. On the old revision, 2 of 15 and 12 of 28 earlier idle launches were at the higher memory level. On the new one, all 25 launches first read at 2 s or later held three, but 2 of 5 read from 0.3 s stayed at two. No window that held three went back to two in up to two minutes idle.

In the code at `8033604`:

- `display_link_frame` (`crates/gpui_platform_macos/src/window.rs`) prefetches a drawable if another frame is wanted, and otherwise calls `discard`.
- `discard` (`crates/gpui_platform_macos/src/drawable_request.rs`) releases the drawable. I found nothing that then shrinks the layer's pool.

The prefetch from #728 may be the cause, but I haven't tested this revision without it. My app's code and other dependencies also changed between the two builds. A plain `CAMetalLayer` test fits, weakly: after 3 frames 8 ms apart, taking a drawable ahead gave three surfaces in all 10 runs, against 5 of 10 without. After 20 frames, both always gave three.

1. Is it intended that the third drawable's memory stays allocated while a window is idle?
2. Would an option for the maximum drawable count, now fixed at 3, be welcome?

An AI assistant ran these measurements and drafted this text for me.
````

What the figures in the text rest on: the table is the median of three launches each, from the
benchmarks of 2026-12-29 (zed `0b8d056`) and 2026-12-30 (gpui `8033604`). "2 of 15" and "12 of 28" on
the old revision are the runs of 2026-12-10 and 2026-12-11 above; those counts are of the footprint
level, and the surfaces were not counted in every one of those launches. "All 25" and "2 of 5" are the probe.
"All 10" and "5 of 10" are the two bare-layer series for 3 frames.

### Source of the bare-layer program

Kept here because it is nowhere else in the repository. Built with `swiftc -O layerprobe.swift`;
the IOSurface row was read from outside with `/usr/bin/footprint -f bytes`. The runs without a
drawable taken ahead are `oneatatime`, those with one `ahead`, and "the last one kept" is
`aheadkeep`; for example `layerprobe ahead 3 8 4`.

```swift
// Throwaway: how a bare CAMetalLayer (maximumDrawableCount 3) allocates and keeps its surfaces.
// layerprobe MODE FRAMES PAUSE_MS IDLE_S
//   oneatatime: nextDrawable, present, pause.
//   ahead:      nextDrawable, present, nextDrawable again at once (held over the pause).
//               At the end the held drawable is released, unpresented.
//   aheadkeep:  as ahead, but the last held drawable is never released.
import AppKit
import Metal
import QuartzCore

let a = CommandLine.arguments
let mode = a[1], frames = Int(a[2])!, pause = Double(a[3])! / 1000, idle = Double(a[4])!
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 1280, height: 800), styleMask: [.titled], backing: .buffered, defer: false)
let device = MTLCreateSystemDefaultDevice()!
let layer = CAMetalLayer()
layer.device = device
layer.pixelFormat = .bgra8Unorm
layer.isOpaque = true
layer.maximumDrawableCount = 3
let view = NSView(frame: NSRect(x: 0, y: 0, width: 1280, height: 800))
view.layer = layer
view.wantsLayer = true
window.contentView = view
layer.contentsScale = window.backingScaleFactor
layer.drawableSize = CGSize(width: 2560, height: 1600)
window.orderFrontRegardless()
let queue = device.makeCommandQueue()!
func spin(_ s: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: s)) }
func present(_ d: CAMetalDrawable, _ i: Int) {
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = d.texture
    pass.colorAttachments[0].loadAction = .clear
    pass.colorAttachments[0].storeAction = .store
    pass.colorAttachments[0].clearColor = MTLClearColor(red: Double(i % 2) * 0.2, green: 0.1, blue: 0.1, alpha: 1)
    let buffer = queue.makeCommandBuffer()!
    buffer.makeRenderCommandEncoder(descriptor: pass)!.endEncoding()
    buffer.present(d)
    buffer.commit()
}
spin(0.5)
var held: CAMetalDrawable? = nil
for i in 0..<frames {
    autoreleasepool {
        let d = held ?? layer.nextDrawable()!
        held = nil
        present(d, i)
        if mode != "oneatatime" { held = layer.nextDrawable() }
    }
    spin(pause)
}
if mode == "ahead" { autoreleasepool { held = nil } }
print("done held=\(held != nil) scale=\(window.backingScaleFactor)")
fflush(stdout)
spin(idle)
```
