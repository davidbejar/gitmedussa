# Iteration 3 fix round outcome

The fix round after iteration 3 (version 0.3.1 in retrospect; report of 2026-12-10) fixed and completed iteration 3 after the maintainer tried it. This page holds its outcome report, whole; the round had no separate plan section in the old roadmap.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


Written on 2026-12-10. Iteration 3 was merged into `main` by the maintainer on 2026-12-10 (pull
request #23). The same day the maintainer said "go for the fix round", which covered the ten
packages as explained and nothing beyond them. The round ran on the branch `iteration/3-fixes`,
cut from `main` at `4c20e8d`; every package was built on its own branch `it3f/<name>`, reviewed by
a second subagent and merged into it. The tip of this part of the record is `c92ea84`. The merge
commits below are the first-parent merges of `iteration/3-fixes`, checked against
`git log --first-parent origin/main..origin/iteration/3-fixes`. The model that made each merge is in
its `Co-Authored-By` line. The numbers P1 to P11 are the main agent's working numbers of the round,
not the maintainer's.

**What was built.** Test counts are those the main agent recorded for the merge result; where the
table has a dash, no count was recorded for that merge.

| Package | What it was | Merge | Tests |
|---|---|---|---|
| P4 | The status bar shows one note at a time. The order is: incomplete history, Git not answering, refresh failed or repository gone, then "Refreshing…" or the "automatic refresh is off" note | `96f4187` | - |
| P2 | `core.ignoreCase` is read in the run that already reads the conversion settings; the product parses a safe subset of the boolean values itself, and any other value falls back to the old single-key run | `9645fc6` | - |
| P7 | A status bar note for a selected stash with no place in the graph | `8dd2a72` | - |
| P3 | The watcher asks for the ignored folders again when a listed folder, or a folder above one, is created or renamed (the two gaps of 2026-12-09) | `422d58c` | - |
| P8 | "Refreshing…" in the status bar while the catch-up after a lost watch runs | `c0b7a4c` | - |
| | The note for the unplaced stash reads "This stash is not in the rows loaded." | `4be9e8b` | - |
| P11 | The README rewritten as a teaser with screenshots, the roadmap and the status at the bottom | `37b120a` | - |
| | The snake head, first version, on the uncommitted-changes row in both graphs | `a94717d` | - |
| | The README promises that gitMedussa is free forever | `f7a0203` | - |
| P6b | Ahead and behind counted in batches, four Git processes at most, cached by the two tips, retried on the next refresh | `85db39c` | 2,634 |
| | Stash rows carry a "STASH" badge in front of their message | `0b789b3` | 2,641 |
| P1 | The GPUI pin moves to `0b8d056` and the main window opens asynchronously | `036acab` | 2,644 |
| | The snake rework (banded tapering tail, shield head) and a free lane for it up to 360 points | `1df4ded` | 2,679 |
| | The rule that published screenshots redact the start of the status bar path | `1e0e0d8` | - |
| | The GPUI third-drawable write-up, `docs/research/gpui-third-drawable.md` | `027346f` | - |
| | The collapsible right panel | `c92ea84` | 2,733 |

P5 (the batch size study) and P6 (the ahead and behind measurement) built nothing. Their figures
are below. P9 is this document work.

Authors and reviewers, from the main agent's notes (model, effort): P2, P3, P6b, P1 and the panel
were written by Opus at high effort; P2, P3, P6b and P1 were reviewed by Opus at high effort, the
panel by Sonnet at high effort. The snake head and its rework, the STASH badge, the README and the
documents were written by Sonnet (high effort for the snake, medium for the badge, the mock-ups and
the write-up); the screenshot rule by Haiku at low effort. The notes do not give the author model of
P4, P7 and P8, nor the reviewer model of all of them. The pull request, when it is opened, carries
the subagent table.

The decisions of the maintainer that shaped these packages are in the next parts, each quoted. What
the packages record of themselves is in the architecture and design decision files; this part does
not repeat it.

**P5, the batch size study (no change).** The refresh's comparison loads history in batches of 4,096
commits after the first (package H cut them to 512 in iteration 3 for refreshes; the first load and
a rebuild keep 4,096). The maintainer's answer of 2026-12-09 was "Measure first, in the fix round".
Measured on 2026-12-10 on the maintainer's Mac, which he had freed ("Mac is free now"), with
batches of 4,096, 1,024, 512 and 256 commits, dataset `synthetic-100k`:

| Batch | First rows, median | Idle | Peak, median of 12 interleaved runs |
|---|---|---|---|
| 4,096 (as built) | 221 ms | 77.5, 94.6 and 77.3 MB (three runs) | 86.1 MB (range 68.8 to 102.7) |
| 1,024 | 213 ms | about 95 MB | 103.2 MB |
| 512 | 214 ms | about 95 to 97 MB | 104.7 MB |
| 256 | not recorded | not recorded | 104.4 MB |

Smaller batches did not lower the memory: they sat at the high level of the baseline's two idle
levels, and their first-rows medians (213 and 214 ms against 221 ms) differ by less than 10 ms. One
full pass per size was made; a second pass was blocked because the screen was locked. A rebuild was
not exercised (it uses the same loader). The baseline's idle level was bimodal (about 77 and about
95 MB) and was unexplained at that time; the benchmark of the pin move below explains it (one extra
window drawable). The maintainer's answer to "no change" was "No change, investigate now", which led
to that investigation. The code was not changed. Raw files were kept outside the repository.

**P6, the ahead and behind measurement (nothing changed).** Before P6b, on the refs data set
(`synthetic-100k-refs`: 400 branches with an upstream), Git 2.54, a loaded machine (load average 19
to 38), 15 runs of the full count (`for-each-ref` with `%(upstream:track)` over `refs/heads`):

- Median 1,306 ms (min 1,189, max 1,995); without a commit-graph file 1,512 ms.
- About 4 ms per branch that differs from its upstream (290 of 400 differ).
- One run for 40 branches 166 to 196 ms; batches of 25: first batch 119 ms, all counted 1,702 ms;
  batches of 50: 232 and 1,428 ms; four parallel runs over the 290: 350 ms (840 ms at load 38 for
  all 400).
- A `rev-list` per branch about 8 s. `%(ahead-behind)` was not usable: 17.9 s at k=100, and it
  needs Git 2.41 while the minimum is 2.31.

Three options were put to the maintainer; he chose "Batches, parallel, cache" (below). Package
P6b's own figures, on the same data set: the old full count median 1,137 ms
(the two sources differ because the machine's load differed; both are recorded); with batches, the
listing 13 to 22 ms, the first batch 128 to 154 ms, all counts 421 to 463 ms; a refresh where
nothing moved 14 ms; 13 Git processes on the first open at 400 branches and 1 on an idle refresh.

**The GPUI pin move: the benchmark before and after.** The build before is `0b789b3` (pin
`7ac54b3`), the build after is `036acab` (pin `0b8d056`). They were run interleaved (ABBA), release
builds, `synthetic-100k`, window of 2560 x 1600 pixels. Raw files were kept outside the repository.

| Figure | Before (`0b789b3`) | After (`036acab`) |
|---|---|---|
| First rows, warm start, 50 launches each: median (min to max) | 225.5 ms (196.7 to 275.3) | 231.0 ms (209.1 to 264.7) |
| Idle at 25 s, 15 launches each: median (min to max) | 78.9 MB (78.4 to 95.4) | 78.5 MB (77.9 to 95.2) |
| Idle launches at the high level | 1 (95.4 MB) | 2 (94.9 and 95.2 MB) |
| Growth over a 300 s scroll, two runs | -3.29 % and -2.24 % | +2.25 % and +4.33 % |

- First rows: the mean difference is +4.1 ms (95 % interval -1.7 to +9.8, p = 0.19), no change
  beyond noise. No launch was over 300 ms.
- Idle peaks were 85.2 to 86.8 MB at the low level and 102.3 to 102.7 MB at the high level. The low
  level after the move is 0.46 MB lower.
- Scroll runs: start 107.1 and 103.8 MB, end 103.5 and 101.5 MB before; start 105.0 and 103.2 MB,
  end 107.3 and 107.7 MB after; peaks 114.6 and 114.7 MB before, 114.0 and 114.3 MB after; frame
  p95 about 9 ms, p99 about 11 ms, 57 to 71 frames over 16.67 ms of about 35,800.
- All three gates passed on both builds (worst values 275.3 ms, 95.4 MB, +4.33 %). The margin of
  the idle gate at the high level is about 4.6 MB.
- This is a comparison of the two builds named above, not an official gate attempt.
- Caveats. The run conditions were not met: 94 of the 130 launches started above the planned
  load limit of 3 (highest 8.0). Data from a smoke accident was excluded. Two first-rows launches
  on the before build (107.0 and 113.2 MB) and one on the after build (112.8 MB) had a peak that
  is unexplained. The idle count of the high level is 1 and 2 in the summary; an earlier count by
  the investigation was 2 of 15 on each pin. The summary's figures are used here. Any shift
  between the builds may come from other upstream changes in the 110 commits of the move (the
  glyph atlas rewrite, #67659, bears on idle memory), not from the product.

**What the two idle levels are.** They differ by one extra window drawable, an IOSurface of
16,646,144 bytes: low runs hold two, high runs hold three. A launch reaches three by chance at
start-up, and any scroll puts the window at three, where it stays. The detail, the options, what
is unknown and the text for the GPUI project are in
[docs/research/gpui-third-drawable.md](../../research/gpui-third-drawable.md). The maintainer decided on
2026-12-10:

- The buffers: "1 and 4, in the sense that we go with 1 but we also report to upstream and see if
  we get an answer before iteration 4 tackles this." Option 1 is to measure two drawing buffers
  properly in iteration 4; option 4 is to prepare the evidence so he can raise it with the GPUI
  project. Nobody has posted it.
- The idle memory gate: "Decide with the buffer question in iteration 4".

Both were owed to iteration 4. Update 2026-12-10: package I moved to iteration 5 and the gate was
lifted (see
"Iteration 4" below).

**The close-out gate run: all three gates passed, first attempt.** The build is `c92ea84`, the
tip of all the code of the round (the later merge `7982e33` changed documents only). It was
measured on 2026-12-10 on the maintainer's Mac, with the same driver as the pin comparison above
(it copies the official launch of `bench-mac.sh`), dataset `synthetic-100k` (100,000 commits),
release build, a window of 2560 x 1600 pixels (1280 x 800 points at scale 2). It was the first
attempt and was not repeated. One earlier start of the run was stopped before any counted launch
because the screen was locked; it is not an attempt. The raw files are in the round's scratch
folder, outside the repository. The figures below were recomputed from them; the main agent's
notes agree with the raw files on every figure. The load average at the start of a launch was 2.25
to 3.00; the driver waited 0 s, 15 s and 105 s for its conditions before the three blocks.

| Gate | Limit | Figure | Verdict |
|---|---|---|---|
| First rows drawn, warm start, from launch | under 300 ms | median 246.9 ms over 30 launches, range 207.4 to 294.7, none over 300 | PASS |
| Idle memory at 25 s | under 100 MB | median 78.4 MB over 9 launches, range 77.9 to 97.7 | PASS |
| Memory growth after five minutes of scrolling | under 10 % | +0.17 % (103.8 MB at 15 s, 104.0 MB at 285 s) | PASS |

Every single value, in launch order (three blocks of ten for the first rows, three of three for
idle), in ms and in MB (decimal, as in the gates):

| Block | First rows, ms | Idle at 25 s, MB |
|---|---|---|
| 1 | 236.2, 241.0, 248.2, 220.0, 264.4, 224.0, 293.8, 240.5, 249.7, 239.8 | 97.7, 78.7, 94.9 |
| 2 | 237.9, 251.9, 264.4, 230.8, 254.8, 274.2, 268.0, 240.1, 235.9, 244.7 | 77.9, 78.4, 78.4 |
| 3 | 257.0, 274.9, 265.8, 272.6, 294.7, 237.1, 263.5, 207.4, 245.6, 215.0 | 95.1, 78.2, 78.3 |

- Six idle launches are at the low level (77.9 to 78.7 MB). Three are at the high level (94.9,
  95.1 and 97.7 MB): the extra window drawable of the third-drawable note.
- The scroll run: 35,808 frames, none dropped, a peak footprint of 114.8 MB.
- Against the build before the snake rework and the collapsible panel (`036acab`; median 231.0 ms,
  range 209.1 to 264.7 over 50 launches), the first-rows median is 15.9 ms higher (+6.9 %), and
  the slowest launches (293.8 and 294.7 ms) are close to the gate. The measuring subagent judged
  this probably beyond run-to-run noise. A likely explanation, not a measured one: the right
  panel now starts collapsed, so at this window the centre is 1012 points instead of 660 and more
  message text is shaped per row on the first frame. Nothing was measured to confirm it.
- The idle high level reached 97.7 MB once, 2.3 MB under the gate.

**Other decisions of the maintainer in the round**, quoted from the question dialog of
2026-12-10 unless a message is named.

- The note order in the status bar: "The order stands (Recommended)": incomplete history, Git
  silence, refresh failed or repository gone, "Refreshing…" or the off note, then the stash note.
- The "Refreshing…" note, two details: "Both stand (Recommended)". When the watch comes back
  during the catch-up the note stays until the refresh ends; a retry while the watch is lost shows
  the off note. What the maintainer chose for the off note itself: "Two notes in turn
  (Recommended)": while the catch-up runs "Refreshing…", when it ends and the watch is still lost
  "Automatic refresh is off" until the watch is back, then no note.
- The stash note wording: "This stash is not in the rows loaded." It replaced the author's proposal
  "This stash has no place in the graph.".
- The two ignored-folder points of P3, (a) a deletion alone does not read the list again, and (b)
  a folder moved into a newly ignored place is not added until the next read: "Both stand
  (Recommended)". The PROPOSAL marks are removed in the
  [architecture decisions](../../decisions/adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md).
- The ahead and behind count: "Batches, parallel, cache"; the count limit "3 second safety net
  (Recommended)" (it replaces the 500 ms rule); the fallback "Retry on the next refresh
  (Recommended)". The details are in the architecture decisions.
- The GPUI pin: "Do it now, larger package". It replaced the answer of 2026-12-09, "1, but we dont
  need to rerun the benchmarks".
- Screenshots: "Yes, capture now (Recommended)", under a temporary exception, in the maintainer's
  words: "why your rules forbid you to take screenshots when I ask you explicitly to do so for a
  very specific task and application? this is not greenlight for everything is just a temporary
  and constrained exception". Scope as stated back: the gitMedussa window only, synthetic data
  only, for README images in this round.
- The README (his message): "The readme.md of the project needs also a fix, put it in this
  iteration. The Readme should start with information about the project for someone that doesn't
  have the context, what it is intended to do, what it features, why is special, what sets it
  appart, then can eventually add roadmap, and what currently is leading, which is some kind of
  status update should be at the bottom. Basically readme.md in a public repo should serve as a
  teaser first, if someone comes to the project needs to be excited about it. Ideally it would
  even include some screenshots, or mock ups. Probably write it as a marketing persona, not as an
  engineer, leaving the engineer created content in deep links". Pictures: "A as hero, B and C
  below (Recommended)".
- The README logo tile: "Like 1 and there's no light theme for the app. We could revisit if we
  ever put light theme in the app". Option 1 was to keep the dark tile.
- The README claims: "Add \"free forever\"". On the wording he said: "As I said I want a marketing
  specialist to write the Readme as a sales pitch. I reckon probably both are fine, one as a
  highlight and another one as an elaborated PR to promote the tool. The fact is that I am not a
  marketing specialist myself, so I'd recommend you spin 3 marketing agents, they come with wording
  proposals and they reach an agreement? Would that be possible?". Three Sonnet agents (medium
  effort) wrote proposals, read each other's, and met in two rounds and a vote. Their agreement
  (a working result of the agents, which the maintainer was shown) is the short line "It is free
  forever, with no paid tier, it is open source, and it needs no account." (2 of 3 votes) and the
  paragraph "Free forever, and open." (3 of 3) now in the README.
- Mac time: "Free now, start when ready" (the Mac stays unlocked and awake, and runs start when
  their package is ready, without asking again in this round).
- The snake head and the right panel decisions are recorded in the parts above ("An idea of the
  maintainer" to "A collapsible right panel") and in the design decisions.
- Screenshots in published documents: the maintainer said the status line shows the path, which is
  good, except in the README screenshots; he asked for the start of the path to be hidden, with a
  black or blurred box, so that only the part from the repository's folder onwards is visible, and
  for this to become a rule. In the words of this record: the start of the path in the status bar
  is redacted in every published screenshot. The rule is in `CLAUDE.md`. (His message gave an
  example path with a home folder; it is not repeated here.)
- Branch housekeeping, done on 2026-12-10 with the maintainer's agreement. His words: "Do as
  recommended with those branches. I agree." What was recommended: tag the two probe branches as
  `archive/...`, delete those two branches, and delete the branches already merged into `main`. The
  tags are `archive/it3-drawables` and `archive/it3-mem-investigation`; 65 merged remote branches
  were deleted.

**Test-first: uses of the approved exception in this round.** Code written without a test because
GPUI's test platform cannot observe it, collected from the packages' own records:

- The snake head: `paint_snake` (the head, tongue and eyes), and in the rework the trivial paint
  calls of the tail (`graph/tail.rs`).
- The collapsible panel: the `CHEVRON_LEFT` icon path and the strip's letter glyphs and arrows.
- The GPUI pin move: the window-opening wiring in `lib.rs`, the launch and the wiring of the first
  window (the entry code).
- The other packages of the round claim no use. The merge commits carry no report, so this was
  checked against the packages' decision records and the main agent's notes only. The STASH badge
  claims none; its text is not asserted because the test platform cannot read text.

**Process slips of the round**, from the main agent's notes. The panel package: a known-red test
(`418503a`), and later tests written after the code. Package P6b: the halt fix has no test, and a
Red expectation was corrected in the Green commit. A quote fault was caught in review: the design
record had put the main agent's own words ("too small, the tongue a sprout and the head a balloon
on a hairline") among the maintainer's; only "I think it doesn't look too much alike" is his. It
was corrected before the merge. The main agent told the maintainer wrongly that the snake's head
narrowed to the tail's width; it was corrected to him.

**Open points for the maintainer** (working choices of authors, not decisions; each is also in the
decision files):

- Snake: 360 points show eleven lanes, not twelve (twelve need 372). In the compact layout the
  labels column shrinks to 40 points first when the graph grows. The tongue colour and the look of
  the head, the seam at 125 % and 150 % scaling, and the size, are to be judged in the running app.
- Panel: with the panel collapsed, the layout stays compact between about 1002 and 1353 points of
  window width although the wide one would fit. A double click on the selected row collapses the
  panel and opens it again, with one extra read of the details. Escape with a panel opened by hand
  and nothing selected does nothing. The strip shows on the welcome page and the error page. A
  refresh that removes the selected commit selects `HEAD`'s commit, so the panel stays open. A
  slide animation was left to iteration 4 ("1. We may put slide in iteration 4 if I observe it
  being too ugly"); settled on 2026-12-10: not built.
- The wiring of the start-up work to the window handle (`when_opened`, a defer in the build
  closure) is the author's working choice.
- Batches of ahead and behind: 25 branches per batch, at most 64 names and 8 KiB per run, a cache
  of 4,096 pairs, 40 rows before the first layout (all working choices).
- The idle memory gate and the third drawable: were owed to iteration 4 (above); settled on
  2026-12-10: the gate is lifted to 120 MB and package I moved to iteration 5. The idle margin at
  the
  high level is 2.3 MB (97.7 MB against 100 MB in the close-out gate run), tied to the
  third-drawable question.
- The first-rows cost of the collapsed start: about 16 ms at the median (246.9 against 231.0 ms),
  with the worst launches (293.8 and 294.7 ms) near the 300 ms gate. To be measured and decided in
  iteration 4; the options are the maintainer's. Settled on 2026-12-10: accepted, not investigated
  ("Frankly 16ms are not something a human notices, not worth bothering"), and the gate is 350 ms.

**Leftovers and open points carried forward.**

- Windows hand tests, none done by 2026-12-09 (a first try on 2026-12-10 is noted under "Iteration
  4"): close and quit (#67847), glyph edges at scaling (#67659),
  right-to-left text, emoji, the taffy layout, tooltips on scroll, the macOS menu items (#67831),
  display sleep and wake, the strip and its stacked label, and the snake head.
- Git 2.31.0, the minimum: the reviewer of P6b could not run it, and no run on Git 2.31.0 is
  recorded in this round.
- `parse_autocrlf` reads values more loosely than Git does (found in P2, not fixed).
- A Windows within-tree move of a listed ignored folder (`target` to `old/target`) is expected to
  arrive as removed and added; unverified.
- Flaky tests: `watch_real` (flaked 2 of 4 full runs in the pin move; the base failed 3 of 10 under
  load), and a new one, `refs_later_than_the_wait_after_the_listing_hide_nothing` in
  `load_stash_reftable`. Investigated in iteration 4 (package 3); see the list above (one cause probable, not proven).
- In `crates/gitmedussa-core/src/store/batch.rs`, the guard on the report order in `work()`
  (`number > *last`) is untested (a refactor can remove it unseen), and `parse_batch` runs while
  the lock is held.
- The memory kept after a large diff stays a known issue (decided 2026-12-09); Windows behaviour
  is unknown.
- The threat model stays a PROPOSAL until the end-of-milestone security pass.
- A local macOS CI: planned for iteration 4 (package 2).
- Only a real Windows machine shows that Stop kills the real `git.exe`.

