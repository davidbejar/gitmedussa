# GPUI on macOS: the third window drawable

Status: evidence for the GPUI project, prepared 2026-12-10. The maintainer raised the question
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
