# Iteration 2 fix round outcome

The fix round after iteration 2 (2026-12-05, before versions) fixed what the maintainer found when trying iteration 2 by hand. This page holds its outcome report, whole; the round had no separate plan page in the old roadmap.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


Dated 2026-12-05. After iteration 2 was merged into `main`, the maintainer tried the application by
hand and reported findings. The fix round ran on the branch `iteration/2-fixes`, cut from `main`
at `463d10f`. Seven packages were written, independently reviewed and merged into it. The close-out
(the threshold wording, the official benchmark and this outcome) went in on `it2/fixes-closeout`,
and a second benchmark attempt with corrections on `it2/fixes-closeout-2`. The
pull request carries the subagent table with each author's and reviewer's model and effort. Every
commit of the round names Claude Sonnet 5.5 as its model. The finding numbers are the maintainer's
list; 7 was not a code fault and has no row.

| Finding | What changed | Review faults found |
|---|---|---|
| 1. A subfolder of a repository showed its own name in the tab, toolbar and status bar | They show the top of the working tree, from the loader's existing data (no extra Git run). For a few milliseconds after opening, the subfolder name still shows before it switches. A linked worktree shows its own folder. | none recorded |
| 2. Only the Graph / Commit message divider could be dragged, and only in the header | Every divider drags along its full height: five in the wide layout, three in the compact one. Widths last for the session. | none recorded |
| 3. Copy buttons gave no feedback | The button reads "✓ Copied" for 1.5 s, only for the text actually copied. | A stale "Copied" fault, fixed before merge |
| 4. "Stage all" was cut off in the right panel; Stage/Discard, the hunk buttons and the per-line pick box showed on diffs of past commits | "Stage all" fits. The others are hidden for committed diffs. The application cannot open an uncommitted diff yet, so that side is tested at view level only. | A missing test for the pick box, added before merge |
| 5. The commit-graph hint showed on a 28-commit repository | It shows only when the commit-graph file is missing and at least 10,000 commits have loaded. | none recorded |
| 6. A commit with a "?" avatar and no author name | Not a parsing fault: that commit has an empty author name and an empty email (a deploy tool with no Git identity), so "?" stays for it. A commit with an email but no name now shows the email's local part and takes its initials from it. | none recorded |
| 8. The macOS smoke test looked for "first frame drawn"; the application prints "first frame presented" | The script and the packaging document match the application, and the CI smoke test reports the frame. | none recorded |

The threshold of 10,000 commits for the hint is the maintainer's decision of 2026-12-05. The cost
of a missing commit-graph, first rows, medians of 5, generated repositories, 50 branches:

| Commits | With the file | Without it |
|---|---|---|
| 1,000 | 49 ms | 47 ms |
| 10,000 | 48 ms | 86 ms |
| 100,000 | 92 ms | 567 ms |

Total load time is nearly equal at every size. The figures were measured during package 5 by its
author, with the `load-timing` example on generated repositories (release build, 50 branches,
medians of 5). The raw data was not kept, so they cannot be re-checked from the repository.

**Checks before the benchmark.** On `iteration/2-fixes` at `dcf285f`, the workflows "CI" (run
47523283292) and "Package" (run 47523283241) succeeded on macOS arm64, Windows x64 and Windows
ARM64.

**Official benchmark, two attempts.** Both are official, on the maintainer's Mac (M1 Pro, 16 GB,
mains power), dataset `synthetic-100k` (100,000 commits), release build, clean working tree. Both
passed all three gates. Attempt 2 was not a retry after a miss. It was run after review to settle
the anomalies of attempt 1, and the product code and the script were not changed between them.

- Attempt 1
  ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md)): commit
  `d95d751`. The script waited 0 s for its conditions. Its launches sum to about 20.0 minutes
  (1,200 s, of which 664 s are the two discarded scroll launches).
- Attempt 2
  ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md)): commit
  `fb5d2a3`, the merge of attempt 1's close-out; only documents differ from `d95d751`. The script
  waited 1,649 s: the screen was locked until it was unlocked. Nothing was discarded. Its launches
  sum to about 8.9 minutes (535 s).

| Gate | Limit | Attempt 1 | Attempt 2 | Iteration 2 |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 229 ms, worst of 10 launches 266 ms | median 208 ms, worst 220 ms | median 223 ms, worst 229 ms |
| Idle memory | under 100 MB | median 76.9 MB, worst of 3 runs 93.5 MB | median 77.1 MB, worst 93.8 MB | median 75.8 MB, worst 76.0 MB |
| Memory growth after five minutes of scrolling | under 10% | +5.0 % (101.8 MB at 15 s, 106.9 MB at 285 s) | -2.9 % (105.9 MB at 15 s, 102.8 MB at 285 s) | -0.3 % |

Other figures, attempt 1, attempt 2 and iteration 2 (medians, same machine):

| Figure | Attempt 1 | Attempt 2 | Iteration 2 |
|---|---|---|---|
| Empty window to first frame, from `main` | 184.0 ms | 171.9 ms | 194.2 ms |
| Empty window to first frame, from launch | 191.1 ms | 178.6 ms | 201.0 ms |
| First rows on the repository, scroll run, from launch | 244.9 ms | 216.2 ms | 234.7 ms |
| Idle footprint of the empty window | 62.1 MB | 62.1 MB | 60.8 MB |
| Frames in the 300 s scroll | 35,935 | 35,767 | 35,411 |
| Scroll frame p95 / p99 / maximum | 8.4 / 8.8 / 25.9 ms | 8.8 / 11.5 / 34.4 ms | 9.7 / 15.8 / 42.9 ms |
| Frames over 16.67 ms | 0.1 % | 0.4 % | 0.7 % |

The load average at the start was 10.12 in attempt 1 and 25.65 in attempt 2 (3.69 and 5.27 at the
end). The diff measurements are in each summary. The footprint before any diff was 98.5 MB in
attempt 1 (95.4 MB in iteration 2).

**What attempt 1's record shows.**

- `window_active` is false in the three `idle-repo` runs and in `first-rows-07`, and true in every
  other run that records it. In iterations 1 and 2 it was true throughout. So the application's
  window was not the active one in those launches: something else on the Mac was in front or had
  the focus. In attempt 2 it is true in all 16 runs that record it.
- Two scroll launches were discarded: the application's own watchdog ended them (status `timeout`,
  exit code 3, "the scroll did not end within 330 s of its start (is the window visible?)"). The
  process was alive and its footprint flat (98.4 to 98.1 MB and 94.6 to 94.2 MB), about 8 MB below
  the valid run's end figure. The scroll driver advances on `window.on_next_frame`, which fires
  only while the platform delivers frames, so a covered window ends exactly this way. The timeout
  files hold no frame count, so a stall is not proven. No earlier official attempt had a
  discarded scroll launch. The third launch was valid and drew 35,935 frames, none dropped.
- The slow launches came in bursts: start-ups 2 and 3 at 362 and 304 ms (the others 167 to 200
  ms), first rows 4 to 6 at 264 to 266 ms (the others 202 to 236 ms). Normal runs came before and
  after each burst, which is the pattern of load from outside.
- Growth of +5.0 % comes from a low start sample (101.8 MB, against 106.0 and 105.6 MB in
  iterations 2 and 1). The end figure (106.9 MB) is in line with earlier rounds (105.7 and 104.7
  MB). With two samples only, this cannot be proven either way.
- A review of the round's code found no way for it to stop the frame chain.

**What the two attempts together support.** With the window active throughout and nothing
discarded, attempt 2 shows the first-rows figures (worst 220 ms), the growth (-2.9 %) and the
start-up figures at or better than iteration 2. That supports reading attempt 1's slow first-rows
bursts, its growth and its discarded scroll launches as the effect of the window not being active
and of load from outside, not of the round's code. It does not prove it: the cause of the lost
focus was not identified, and no stall was measured. One thing is not explained. One of three
idle runs on the repository read 93.5 MB in attempt 1 (the first) and 93.8 MB in attempt 2 (the
second), the others 76.8 to 77.1 MB. In attempt 2 the window was active, so lost focus does not
explain it. Iteration 2's idle runs were 75.8 to 76.0 MB. The worst idle figure has about 6 MB of
room left under the gate. The start-up slowdown of iteration 2 (4.9 to 12.8 % over iteration 1)
was not investigated in this round. Attempt 2's start-up figures are below iteration 2's, but the
two runs were made under different load.

Results folder: `docs/benchmarks/iteration-2-fixes/`.

**Test-first: uses of the approved exception.** No code in this round used the four approved
categories. One piece of code was left untested that is not one of them: the resize cursor on the
divider strips (one `.cursor_col_resize()` call in `crates/gitmedussa/src/graph/view.rs`). The
pinned GPUI's `TestPlatform::cursor_style()` is `pub(crate)`, so tests cannot read it. The
maintainer is asked to accept this, or to name a way to test it.

**Parked questions and assumptions**, each with the choice taken:

- Both name and email empty: the details panel shows an empty name. A placeholder such as
  "(unknown)" is the maintainer's call.
- The tick is the "✓" character in the interface font (the diff view's checkbox already uses it).
  It was not seen rendered on Windows. If it shows as an empty box there, draw it as a shape like
  `shell/commit_details/glyph.rs`.
- Column dividers: after a drag of one of the graph column's own two dividers, the graph column
  stops widening with the number of lanes for the rest of the session. The hover tint is a 6 px
  band over the full height. Grabbing up to 3 px off the line makes the divider jump by that much.
  Drag, cursor and tint are verified on GPUI's test platform only, not on a real screen.
- Re-opening the same repository through Open resets the hint: it reappears only after 10,000 rows,
  and a dismissal is forgotten.
- The status bar shows the path as Git reports it, so a repository opened through a symbolic link
  shows the real path.
- "Main folder" was taken to mean the top of the working tree.
- Still open from before: `hdiutil create` prints a deprecation warning for the options
  `packaging/macos/build-dmg.sh` uses, and the start-up slowdown of iteration 2.

**Process slips.**

- One author pushed a commit with a failing test (fixed in its next commit) and force-pushed its own
  work branch after a rebase.
- One author wrote a fix before its tests, then committed the failing tests first.
- Two authors polled CI more often than once every five minutes.
- Two reviewers handed back before CI finished and had to be resumed.
- Several `Red:` commits fail by not compiling (the new API did not exist yet) rather than on an
  assertion.
- Several final merge commits were not re-tested as merge results by their reviewers. The iteration
  branch's own CI covers its tip.
- CI runners were backed up that day: runs took 20 to 60 minutes.

