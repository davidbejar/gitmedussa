# Iteration 2: commit details and the diff views

Iteration 2 (commit details and the diff views, 2026-12-05, before versions) made a selected commit show what it changed. This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Select a commit and see exactly what it changed.

**Demo.** Click a commit: author, date, message, parents and the changed files appear. Open a file
and switch between unified, split and inline views, with word-level changes highlighted.

**Mockup screens.** Main (right panel) and Diff.

**Work packages.** As planned on 2026-12-04. Each package is written by one subagent and reviewed
by a second, independent subagent, which also merges it into the iteration branch.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Record the decisions | Haiku, low | Sonnet, low |
| 2 | Open `git` process: a long-lived `git cat-file --batch` per repository, and a safe command builder for diff-related runs | Sonnet, high | Opus, high |
| 3 | Changed files of a commit: status, renames, lines added and removed per file; first parent for merges; root commit | Sonnet, medium | Sonnet, medium |
| 4 | Diff engine (core): line diff with `imara-diff`, hunks with context, ignore whitespace, binary detection, size limit, streamed MD5 | Sonnet, high | Sonnet, medium |
| 5 | Word-level changes | Sonnet, high | Sonnet, medium |
| 6 | Copy button, used on the commit-graph hint and on the commit hash | Sonnet, low | Sonnet, medium |
| 7 | Commit details panel | Sonnet, high | Sonnet, medium |
| 8 | Diff view: unified, split, inline | Sonnet, high | Sonnet, medium |
| 9 | Very large diffs | Opus, medium | Opus, medium |
| 10 | Open and close a repository | Sonnet, medium | Sonnet, medium |
| 11 | Windows program icon | Sonnet, low | Sonnet, medium |
| 12 | Diff benchmark (recorded, not gated) | Sonnet, medium | Sonnet, medium |
| 13 | Close-out: benchmark, roadmap outcome, pull request | Sonnet, low | Sonnet, medium |

**Decisions for this iteration (2026-12-04).**

- Also in this iteration: the Windows program icon (with a smoke-test check) and opening another
  repository in the same window.
- Opening another repository: File > Open Repository menu, Cmd+O / Ctrl+O, the "+" beside the tab,
  and "Close repository", which returns to the welcome screen. Tabs stay in iteration 4.
- Graph layout tuning (messages cut short, lanes wider than needed) is not in iteration 2: it comes
  after milestone 1.
- Commit-graph hint: a copy button only. gitMedussa does not run the command; milestone 1 stays
  read-only.
- Stage, Discard, hunk and line controls on a commit's diff are drawn disabled.
- "Ignore whitespace" is in iteration 2.
- A merge commit is compared with its first parent.
- The file list has both Path and Tree views, with the switch.
- Binary files and images: a message with the old and new size and the Git hash of each side; MD5
  is computed on a click ("Compute MD5"). No image preview yet.
- Very large diffs are not loaded until the user chooses "Load anyway".
- Panel extras: click a parent to jump to it; copy the hash; lines added and removed per file.
  Keyboard up/down in the file list was not chosen.
- View choices (diff mode, word diff, ignore whitespace, Path/Tree) are remembered until the program
  quits. Remembering across restarts comes in a later iteration.
- The diff benchmark is measured and recorded only, not gated.

**Assumptions, proposals the maintainer can change.**

- Large diff limit: 20,000 lines or 5 MB. *As built:* 5 MiB (5,242,880 bytes), and "Load anyway"
  is refused above 500,000 lines in total and above 1 GiB a side (see the outcome below).
- The changed-file list uses one short `git` run per selected commit (about 9 ms on the macOS CI
  runner, about 16 ms on the loaded Mac, 34 to 46 ms on Windows, per `spikes/git-cost/README.md`),
  because the long-lived form has no end-of-reply mark. File
  contents go through the long-lived process. The diff benchmark measures this. *As built:* two
  concurrent `git diff-tree` runs per commit, one for the list and one for the counts, not one.
- Escape or a close button closes the diff.
- New dependencies: `imara-diff`, an MD5 crate, and a build-time Windows resource crate. *As
  built:* `gix-imara-diff` 0.3.4 instead of `imara-diff` (0.2.0 takes quadratic time on repeated
  lines), `md-5` 0.10.6, `embed-resource` 3 and `bstr`.
- Left for iteration 3 (uncommitted changes): the check that the work tree is the opened folder or
  an ancestor of it, and replacing the undocumented `GIT_IMPLICIT_WORK_TREE` with `--bare`.

**Risks.** Large diffs are the likeliest cause of a memory-growth gate miss.

## Iteration 2 outcome

Dated 2026-12-05. Packages 1 to 12 are built, reviewed and merged into
`iteration/2-commit-details-diff`. Package 13 (the close-out: the official benchmark, this
outcome and the decisions documents) is merged too, with the official benchmark attempt. Only a
last round of documentation corrections follows it. Several packages were built in more than one
step, and some were resumed after review findings.

**Official benchmark, attempt 1**
([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md)). Commit `9a89533`, clean
working tree, on the maintainer's Mac (M1 Pro, 16 GB, 120 Hz display, on mains power), dataset
`synthetic-100k` (100,000 commits). Result: **PASS**, all three gates, in one valid pass with no
discarded run. The script waited 771 s for its conditions (the Mac's screen was locked at first;
that try wrote no attempt).

| Gate | Limit | Figure | Result |
|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 223 ms, worst of 10 launches 229 ms | PASS |
| Idle memory | under 100 MB | median 75.8 MB, worst of 3 runs 76.0 MB | PASS |
| Memory growth after five minutes of scrolling | under 10% | -0.3 % (106.0 MB at 15 s, 105.7 MB at 285 s) | PASS |

Frame timing, recorded only, against iteration 1: 35,411 frames in the 300 s scroll (iteration 1:
34,044), median 8.3 ms (8.3), p95 9.7 ms (13.7), p99 15.8 ms (18.5), maximum 42.9 ms (129.4);
53.9 % of frames over 8.33 ms (55.2 %) and 0.7 % over 16.67 ms (1.9 %).

Compared with iteration 1 (medians, same machine):

| Figure | Iteration 1 | Iteration 2 | Change |
|---|---|---|---|
| Empty window to first frame, from `main` | 172.2 ms | 194.2 ms | +22.0 ms (+12.8 % slower) |
| Empty window to first frame, from launch | 180.4 ms | 201.0 ms | +20.6 ms (+11.4 % slower) |
| First rows on the repository, from launch | 213.0 ms | 223.4 ms | +10.4 ms (+4.9 % slower) |
| First rows on the repository, scroll run, from launch | 215.7 ms | 234.7 ms | +18.9 ms (+8.8 % slower) |
| Idle footprint of the empty window | 59.6 MB | 60.8 MB | +1.2 MB (+2.0 %) |
| Idle footprint on the repository | 74.4 MB | 75.8 MB | +1.3 MB (+1.8 %) |
| Scroll frame p95 | 13.7 ms | 9.7 ms | -29.4 % |
| Scroll frame p99 | 18.5 ms | 15.8 ms | -14.9 % |

Start-up and first rows are slower than in iteration 1, by 4.9 to 12.8 %. All stay inside the
gates. The cause is not investigated. The load average was 24.38 at the start of the run and 4.62
at the end. That is high at the start, and the script checks power, the screen lock and running
builds, not the load, so the run met its documented conditions; the figures above may still be
affected by it. Iteration 1 started at 12.66. The official attempt is not re-run. Choices for the
maintainer: accept it, an unofficial re-check on a quiet machine, or investigate in iteration 3.

**Diff measurements (recorded, not gated).** From the diff dataset `synthetic-100k-diff` (the
100,000-commit history with two commits of large files on top): 5 timed repetitions after one
discarded, and 5 open and close cycles. Times are polled every millisecond, so each is the end of
its work plus about a millisecond.

| Figure | Median | Max |
|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 16.0 ms | 17.2 ms |
| Selection to the final line counts, fixture commit, read from Git | 84.4 ms | 85.5 ms |
| Same two, from the worker's cache | 2.1 ms | 2.8 ms |
| Selection to the changed-file list, ordinary commit, read from Git (50 runs) | 17.5 ms | 27.9 ms |
| File click to first painted rows, typical file (about 300 lines) | 32.3 ms | 35.9 ms |
| File click to first painted rows, file at the limit (20,000 lines) | 44.2 ms | 52.4 ms |
| Forced file: click to the "too large" panel | 24.3 ms | 28.0 ms |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 69.7 ms | 104.7 ms |

Rows painted: typical 54, at the limit 1,800, forced 36,000. Footprint per cycle (`footprint`):
before any diff 95.4 MB; open 125.7, 122.1, 129.6, 129.3, 129.1 MB; closed 97.5, 122.2, 115.4,
122.8, 114.0 MB. `git` child processes of the product: 1 before any diff, 3 with a diff open (the
file reader adds two), 1 after closing, in every cycle.

- The footprint before any diff in the diff run was taken 2 s after a warm-up that selects about 13
  commits. It is not the idle gate figure and cannot be compared with it.
- The closed footprint stays above the "before" level (+19.5 % over before; the last closed
  reading is +16.9 % over the first), because the macOS allocator keeps freed buffers. The live
  heap, measured with a counting allocator in tests, returns to its baseline. This is an open
  point for the maintainer (presizing buffers in the core), not a gate.

Results folder: `docs/benchmarks/iteration-2/`.

What was built, by package:

1. Decisions recorded.
2. A long-lived `git cat-file --batch` reader (`ObjectReader`) and the safe diff command builder.
   Opus reviewed it in three rounds. They found and fixed a submodule bypass of the safe options,
   the builder not being the only door to `git diff`, and unsafe variants of other subcommands.
3. The changed files of a commit, with status, renames and line counts.
4. The diff engine: line diff, hunks, ignore whitespace, binary check, size limit and streamed MD5.
5. Word-level changes, and with them the inline layout, the aligned split layout and the whole file
   with its headers, all in the core.
6. The copy button, on the commit-graph hint and on the commit hash.
7. The commit details panel and the per-repository details worker. The worker has its own
   commit-object parser, because the commit store keeps no message body.
8. The diff view, in two steps. Step one: unified and split, the states, the header switches. Step
   two: inline, word marks, whole file, sticky hunk headers, the hatch, and escapes for
   bidirectional text.
9. Very large diffs, split in two with Opus: the loading path in the core (its own slot, a second
   reader, a compute thread, limits) and its wiring into the window.
10. Open and close a repository (menu, Cmd+O / Ctrl+O, the tab "+" and "×"), with a test
    follow-up and a fix for a flaky test.
11. The Windows program icon, embedded in the executable and checked by the smoke test.
12. The diff benchmark, recorded and not gated.

Added during the iteration, not in the plan the maintainer was given, each reviewed:

- Allocation-counting tests count per thread, after a flaky failure on Windows.
- A measurement of diff time on very large files. It found that the histogram algorithm of the
  library takes 22 s for 1,000,000 lines a side with evenly spaced changes. The cost is in the
  library, not in our code. It led to the Myers switch in package 9.
- Test fixtures that end by themselves, and a CI check that none is left. Thirteen orphaned fake
  `git` processes had piled up on the Mac.
- A fix to the benchmark script: a failed diff dataset no longer aborts the gate runs.

**How the plan changed.**

- Package 9 was split in two (core, then window) and written by Opus.
- Package 8 was built in two steps, and the diff library was changed (see the assumptions).
- Package 13 was planned at Sonnet, low. The documentation job that wrote this outcome ran at
  Sonnet, medium, a deviation from the explained plan.
- The briefs had two errors by the main agent: the timing in the brief for package 1 was wrong,
  and the brief for package 8 asked for horizontal scrolling where the mockup wraps lines.

**Assumptions taken.** Each is a proposal the maintainer confirms or changes. The decisions
documents ([architecture](../../decisions/adr/source-map.md#proposal-in-use-iteration-2-diff-and-details-choices), [design](../../decisions/design/index.md)) carry the
same list.

- Diff library: `gix-imara-diff` 0.3.4, gitoxide's maintained copy of `imara-diff`, because
  `imara-diff` 0.2.0 is quadratic on repeated lines. Also `md-5` 0.10.6, `embed-resource` 3 at
  build time for the Windows icon, and `bstr`.
- Large-diff limit: 20,000 lines or 5 MiB (not 5 MB); the interface prints it as "5.0 MB
  (5,242,880 bytes)". "Ignore whitespace" ignores space, tab, CR
  and LF, as Git's `-w` does for these.
- Above 100,000 lines (old plus new) the engine uses Myers instead of histogram
  (`HISTOGRAM_MAX_LINES`). For 1,000,000 lines a side with evenly spaced changes this took the
  time from 22.5 s to 91 ms. Myers is itself slow on one input: both sides drawn from 16
  repeated lines took 1.17 s at 250,000 lines a side and 9.2 s at 1,000,000. So "Load anyway" is
  refused above 500,000 lines in total (`MAX_FORCED_LINES`) and above 1 GiB a side. A running diff
  cannot be interrupted, because the library has no hook for it. It runs on its own thread, one
  running and one waiting, and stale results are dropped. Alternative: fork the library to add a
  cancel check. Not done without approval.
- Changed-file list: two concurrent `git diff-tree` runs per commit (the list and the counts), not
  one. On a 3-file commit the list took 12.7 ms and the counts 13.5 ms, against 12.7 ms for a
  single run. With 20,000 files the list took about 31 ms against about 800 ms. Windows was not
  measured.
- While a diff is open there are two more `git cat-file` processes (about 11.5 MiB). They close
  when the diff closes, and the first file after that pays about 65 ms to restart them.
  Alternative: keep them alive until the next commit is selected.
- A newer request cancels a `git` read only when the read has been stuck for 100 ms
  (`STALLED_READ_AFTER`). Large reads and MD5 streams are cancelled at once. The 100 ms is not
  measured on Windows or on large repositories.
- Selecting another commit, the work-tree row or nothing closes the open diff. A click in the
  panel while a diff is shown gives the keys to the diff, so that Escape works.
- Differences from the mockup in the diff view. Horizontal scrolling instead of line wrapping (the
  main agent's brief error, kept on the reviewer's advice: the maintainer decides). Menlo and
  Consolas instead of JetBrains Mono. No function name after `@@`, and the hunk header always
  prints `,1`. The hatch has 7 px stripes at 45 degrees, not 5 px at 135. A glyph instead of the
  SVG status marker. No "Stage picked", no trash icon and no pill on the hunk header. The
  one-column graph beside the diff is not built: authors and reviewer recommend a package of its
  own. The whole-file switch converts in the background for large files, and the reviewer
  recommends making it synchronous (about 1 ms even at 1,000,000 lines).
- Word-level marks: the tokeniser marks words inside strings and comments (the mockup treats each
  as one token). Lines are paired by similarity above 40% within a window of 16. Blocks over 64
  lines, and lines over 4,096 bytes or 1,024 tokens, get no marks.
- Commit details panel: a fixed header, a scrolling message block and a separately scrolling,
  virtualised file list (the mockup scrolls one column). The mockup's commit panel has no
  Path/Tree switch (only staging has one), so the Tree view follows the staging tree, flat, one
  row per folder with its full path. Folder rows are 28 px (mockup 26). Added beyond the mockup: a
  Committer row when it differs from the author, the author's UTC offset in the long date,
  per-file line counts, and notes for symlink, submodule, mode and type changes. "Stash" never
  shows, because stash refs are not loaded. The copy button gives no "Copied" feedback.
- State wording is the authors' own, because the mockup draws only the text diff: too large (with
  and without "Load anyway"), unchanged (same content, whitespace only, mode changed, renamed),
  missing (shallow or partial clone), failed (a red box, possibly louder than wanted) and MD5
  failures. The strings are in `crates/gitmedussa/src/diff/messages.rs`.
- Windows has no native menu bar in the pinned GPUI, so Ctrl+O and the tab "+" open a repository
  and the tab "×" closes it. A Quit menu and Cmd+Q were added on macOS. Opening the folder that is
  already open reloads it.
- Memory on macOS: after a large diff closes, the heap is freed (live heap 5.1, 43.6 and 5.1 MB
  over five cycles, measured with a counting allocator in tests), but the process footprint stays
  above its starting level. A review with the real worker on a 200,000-line file measured the
  footprint at 27.1 MB before any diff, and about 15, 22 and then 26.5 MB above that after
  successive open-and-close cycles, then flat. The official benchmark (a different run, with the
  100,000-commit repository open) reads 95.4 MB before any diff and 97.5, 122.2, 115.4, 122.8
  and 114.0 MB closed. They are different measurements. Both show the macOS allocator keeping
  freed buffers that grew by reallocation. Open question: presize the buffers in the core.

**Test-first: uses of the approved exception** (code the test platform cannot observe):

- `crates/gitmedussa/build.rs` (the Windows resource step).
- The diff view's paint and prepaint closures in `crates/gitmedussa/src/diff/body.rs` (rows,
  word-mark quads, hatch, sticky strip) and the scrollbar paint in
  `crates/gitmedussa/src/diff/scroll.rs`.
- The demo entry (`GITMEDUSSA_DIFF_DEMO`) and the launch calls in `crates/gitmedussa/src/lib.rs`
  and `main.rs`.
- The native macOS menu bar and the Quit handler (`crates/gitmedussa/src/main_window.rs`).
- In the commit details panel, `crates/gitmedussa/src/shell/commit_details/glyph.rs`:
  `paint_arrow`, `folder_icon` and the box of `status_glyph`.

**Test-first slips.** These are not approved exceptions. The maintainer decides whether they
stand.

- Package 10: code before tests. The tests were then verified by mutation, and gaps were closed in
  a follow-up.
- Packages 2 and 4: some pieces were written together with their tests.
- Package 7 (commit details panel): seven tests passed against the stubs when they were written,
  and several tests were written after the code (the real-repository end-to-end test, the
  `Derived` and parent-ids tests in `text.rs`, and two width tests). One assertion was weakened
  after the code: in the long-message test, "top block at most half the panel" became "at most the
  panel minus 150 px". The tooltip view and the committer text format have no test, although the
  approved exception does not cover them.
- Package 8, step two: the implementation commit came before the view tests.
- Package 9, core: six pieces were written without a failing test first. They were later covered
  by tests checked by mutation, or removed. The suite was red for several commits after the Myers
  switch.
- Package 9, wiring: one fix without its own failing-test commit, some plumbing inside Red
  commits, and five tests that passed at their Red commit.
- Package 12: `bench-mac.sh`, the READMEs and a compile-time assertion have no Red/Green pair.
- Three small test gaps remain in the core worker (see the open points).

From package 9 on, authors committed failing tests first (`Red:` commits) and reviewers checked
the order from the history.

**What nobody has seen by eye.** Screen capture is not permitted for agents, and there is no real
Windows machine. Tests read back quads and layout, not pixels. So these have not been looked at:
the diff view in every layout and state, word marks under horizontal scroll and with tabs, the
hatch, the sticky hunk header, the commit details panel, and the Windows icon in Explorer, in the
taskbar, in the title bar and in Properties. The demo checklist in the pull request covers them.

**Process notes.**

- One author ran mockup JavaScript through `osascript -l JavaScript`. That broke a rule, and the
  cause was a brief that omitted the rule. The rule is now in every brief.
- Two merge commits carry no model trailer (`d80ef2c`, `6099e3a`). They were not rewritten.
- Two reviewers merged without first merging the iteration branch into the work branch. There
  were no conflicts, and CI was green afterwards on `b40348e` and `50f7f22`.
- GitHub's API rate limit was hit by polling agents, and macOS CI jobs were often cancelled while
  queued.
- The first benchmark try waited on a locked screen and wrote no attempt.
- The load average was 24.38 at the start of the official run (the script does not check load).

