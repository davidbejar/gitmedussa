# Iteration 3: left panel, uncommitted changes, automatic refresh

Iteration 3 (left panel, uncommitted changes, automatic refresh; version 0.3.0 in retrospect; report of 2026-12-09) made the view follow the repository on disk. This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Navigate by branches, tags and stashes, see the uncommitted state, and keep the view
current without reloading it.

**Demo.** Click a branch, tag or stash in the left panel and the graph jumps to it. Edit a file in
another program and watch the work-in-progress row and its diff change, with no reload. On a clean
repository there is no work-in-progress row.

**Mockup screen.** Main (left panel and work-in-progress row).

The content below was settled in the interview of 2026-12-06. The iteration started on the
maintainer's explicit go and is built; its outcome is at the end of this section, with the result
of its official benchmark (all three gates passed). Everything is DECIDED 2026-12-06 by the
maintainer unless it is marked PROPOSAL.

**Left panel.**

- The whole left panel of the Main mockup: four sections (Local, Remote, Stashes, Tags) with real
  counts, sections that fold, a group row per remote, branch folders (names with `/`), the filter
  box, and a tick on the checked-out branch.
- One click on an item scrolls the graph to its commit, selects it and shows its details. A click
  on a folder or a remote group folds or opens it. A double-click does nothing until checkout
  exists (milestone 2).
- Filter: case-insensitive "contains" on the full name, across all four sections. Folders holding
  a match open by themselves, a section with no match says "No matches", and the counts keep
  showing totals.
- Order: branches and folders by name, folders before branches; tags by version number, highest
  first; stashes newest first. The checked-out branch keeps its alphabetical place.
- Folding: on first open, Local is open with its folders open, and Remote, Stashes and Tags are
  folded. What the user folds is remembered until the program quits, not saved to disk.
- A detached HEAD is a row "HEAD (detached at <short hash>)" with the tick, at the top of Local,
  not counted in the Local count.
- Ahead and behind counts for every local branch that tracks a remote, computed in the background
  after the panel is drawn. If this takes more than 500 ms for 500 branches on the 100,000-commit
  data, only the checked-out branch gets counts, and the report says so. Replaced on 2026-12-10
  (the maintainer's answers "Batches, parallel, cache", "3 second safety net" and "Retry on the
  next refresh"): the counts are made in batches, the checked-out branch first, then the rows in
  view, then the rest, with up to four Git processes at once, and are cached by the two commit
  ids, so a refresh counts again only what moved. A 3 s safety net covers the whole count; past
  it only the checked-out branch is counted on, and the next refresh tries again. The full
  record is in the [architecture decisions](../../decisions/adr/0097-count-ahead-and-behind-in-batches.md).
- PROPOSAL: the remote's own `HEAD` pointer (`origin/HEAD`) is not listed.

**Stashes.**

- Each stash is its own row in the graph, attached to the commit it was made on, as the mockup
  draws it (a dashed square). The stash's internal helper commits are never drawn.
  Fix round after iteration 3: each stash row also carries a "STASH" badge in front of its message,
  like the "WIP" badge, so a stash is not taken for uncommitted work.
- Selecting a stash shows its message, date and branch, and one file list with everything the
  stash holds, the untracked files it saved included. Each file opens its diff against the commit
  the stash was made on.

**Uncommitted changes (read-only).**

- The work-in-progress row is drawn only when the repository has uncommitted changes. It is joined
  to `HEAD` by a dashed line. Its node was built as a hollow ring (a solid outlined circle with an
  empty centre, in the lane colour); since the fix round of 2026-12-10 it is a snake head, see
  "An idea of the maintainer (2026-12-09)" in "Iteration 3 outcome".
- Row text: "Uncommitted changes" followed by counts per kind (staged, unstaged, untracked), a zero
  count left out. The author, date and hash cells stay empty. During a merge, rebase, cherry-pick
  or revert, a notice such as "Merge in progress" stands in front.
- Right panel: three lists, Staged, Unstaged and Untracked. Ignored files are never shown. Each
  list shows at most 1,000 files, then "and N more".
- An untracked folder is one row. It opens and closes with a chevron like the folder rows of the
  Tree view, and its files are listed only when it is opened.
- Merge, rebase, cherry-pick or revert in progress: the notice only. Conflicted files are listed
  like any other changed file.
- Programs named by the repository's configuration (clean filters, Git LFS for example) are never
  run. A file that needs one is still listed when Git can tell without the filter, and its diff
  area says the diff is not available because the file uses a filter. This is sensitive code: Opus
  writes it, tests first, and a second Opus reviews it.
- PROPOSAL: conflicted files appear in the Unstaged list. The counts on the row are exact even when
  a list is cut at 1,000, and an untracked folder counts as one. The 1,000 limit also applies
  inside an opened untracked folder. The three lists get the same Path/Tree switch as the commit
  file list.
- TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a
  repository's filters for some files; how older stashes are listed safely, since the safe command
  builder refuses `stash` and `reflog` today.

**Automatic refresh.**

- Both the `.git` folder and the working files are watched. Events from ignored folders are
  discarded without running Git. A burst of events is grouped into one refresh.
- When the refresh runs: on macOS while any part of the window is visible (macOS reports a fully
  covered window); on Windows only while gitMedussa is the active window (Windows reports
  minimised and hidden windows, not covered ones). In both cases one refresh happens when the
  window comes back.
- A refresh keeps the selected commit selected and in place on screen. If the selected commit no
  longer exists, the selection moves to `HEAD` and the details panel says the commit is gone. An
  open diff stays open if its file still exists.
- Manual Refresh: a View > Refresh menu item, Cmd+R on macOS and Ctrl+R and F5 on Windows, and a
  button in the toolbar.
- A folder that cannot be watched: a lasting note in the status bar, "Automatic refresh is off for
  this repository. Use Refresh." The manual Refresh still works, and the window still refreshes
  once each time it becomes active. When a watch is lost, the one catch-up refresh shows the note
  "Refreshing…" while it runs (decided 2026-12-10); when it ends and the watch is still lost,
  the off note shows until the watch is back.
- Watcher library: a first package measures the Rust `notify` crate against calling macOS and
  Windows directly, for memory and threads, on the benchmark repository against the 100 MB
  idle-memory gate. The subagent picks and reports. PROPOSAL for the pick rule: lower idle memory
  wins; within 1 MB, the option with fewer dependencies.
- Tests: the logic (filtering events, grouping a burst, incremental update) is test-first with
  injected events. A few end-to-end tests use real files on macOS arm64, Windows x64 and Windows
  ARM64, with generous timeouts. No new test exception.

**A Git command that does not answer.**

- A command the user started: after 30 seconds without output a notice asks "Git is not answering.
  Keep waiting or stop?", and nothing is stopped without the user's click. PROPOSAL: loading a large
  history is not cut off while rows keep arriving (it follows from counting seconds without
  output).
- A command started by the automatic refresh: stopped by itself after 45 seconds without output,
  with a note in the status bar. PROPOSAL: it is not retried by itself until the next change on
  disk or a manual Refresh.

**Speed.**

- The three existing gates (first rows, idle memory, growth) stay and run on the unchanged
  `synthetic-100k` data, now with the watcher running and the left panel filled.
- New measurements are recorded and do not gate in this iteration: the time from a change on disk
  to the view showing it, idle processor use with the watcher on, and the time for the ahead and
  behind counts.
- A second data set with 500 branches, 500 tags and a few stashes is added. The same measurements
  on it are recorded without gating.

**Small items and carry-overs.**

- Hash column: the cell never wraps, and its default width is set from the real font so that seven
  characters fit, with a test. (Found by the maintainer on 2026-12-06: at the default width the
  seventh character wrapped onto a second line.)
- An author with neither name nor email: the cell is left empty, with no placeholder.
- The resize cursor on the column dividers stays untested, under the standing exception for what
  the test platform cannot observe.
- Carried in from the iteration 2 open points: the Git time-out (above), the memory that stays
  high after a large diff is closed, and the one-column graph beside an open diff. The other open
  points stay open; in particular the diff view keeps scrolling sideways for now.
- The row of the open points about working-tree diffs, clean filters and the missing `stash` and
  `reflog` builders stays in this iteration, now with the behaviour decided above.

**Work packages.** Explained to the maintainer on 2026-12-06; the iteration started on the
maintainer's go. This is the plan; the packages added during the iteration, and the models actually
used, are in the outcome table below.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Write the decisions into the design and architecture decision files | Sonnet, low | Haiku, medium |
| 2 | Safe Git reads: status, working-tree diff without filters, stash listing | Opus, high | Opus, high |
| 3 | Watcher comparison, measured against the 100 MB memory gate | Sonnet, high | Sonnet, medium |
| 4 | Core data for the panel: branches, remotes, tags, stashes, detached HEAD, ahead and behind | Sonnet, high | Sonnet, high |
| 5 | Left panel view: sections, folders, filter, tick, counts, click to jump | Sonnet, high | Sonnet, high |
| 6 | Hash wrap fix | Sonnet, low | Haiku, medium |
| 7 | Uncommitted changes: status model, the row, three lists, expanding folders, the notice | Sonnet, high | Sonnet, high |
| 8 | Stash rows in the graph and stash details | Sonnet, high | Sonnet, high |
| 9 | One-column graph beside the diff | Sonnet, high | Sonnet, medium |
| 10 | Watcher and incremental refresh, visibility rules, keeping the user's place | Opus, high | Opus, high |
| 11 | Manual Refresh (menu, shortcut, toolbar) and the "cannot watch" notice | Sonnet, medium | Sonnet, medium |
| 12 | Git time-out: the question, the automatic stop | Sonnet, high | Opus, high |
| 13 | Memory after a large diff | Sonnet, high | Sonnet, medium |
| 14 | Benchmark: second data set and the new measurements | Sonnet, medium | Sonnet, medium |
| 15 | Real-file watcher tests on the three platforms | Sonnet, high | Sonnet, medium |
| 16 | Close-out: installers, benchmark run, roadmap outcome, pull request | Sonnet, medium | Sonnet, medium |

Packages 6, 7, 8 and 9 all change the graph view files and run one after another. Package 10 waits
for packages 2, 3 and 7. This is about three times the five packages first planned. Packages 9 and
13 are independent and could move to a later iteration, which the maintainer has not yet decided
(PROPOSAL: they stay).

**Risks.** Watching a repository is different on macOS and on Windows, and a burst of events (a
checkout, a rebase run elsewhere) must not cause a storm of reloads. Idle memory is the tightest
gate: one idle run in three read about 93.5 to 93.8 MB against 100 MB in the iteration 2 fix round,
and the watcher adds to it.

**Fixes packages (decided 2026-12-08, explained, go given 2026-12-08, built).** After packages 8,
10b, 10c and 15, the maintainer decided that iteration 3 gains fixes packages before its
close-out. They come from the decisions of 2026-12-08 in the
[architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3), items 1, 2, 6, 8, 11, 13, 16, 17, 18, 20 and
26, and from the second interview round of the same day. The table in the outcome below says which
package built which item. In short: package G (test debts), D (refresh rules), E (the error page),
B (the watcher class for ignore-rule files), H (smaller batches for a refresh's comparison load),
11 (manual Refresh and the "off" note), F (stashes in reftable repositories and the stash line rule)
and C (the ignored folders connected to the watcher). The memory kept after a large diff was not
built: it is a known issue (decided 2026-12-09).

## Iteration 3 outcome

Written on 2026-12-09 and completed the same day with the benchmark results. The work ran on the
branch `iteration/3-left-panel-wip-refresh`; every package was built on its own branch, reviewed by
a second subagent and merged into it. The tip when the first part was written was `0ac2923`; the
benchmark results were merged as `11a1420`. Commits name the
model that made them. The pull request carries the same table. In the table, "Author" and
"Reviewer" are model and effort. The merge commits are the first-parent merges of the iteration
branch, checked against `git log --first-parent --merges`.

**Benchmark: official attempt 1 passed all three gates.** The run is on commit `6f10aa7`, clean
working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power), dataset `synthetic-100k`
(100,000 commits), release build. The script waited 0 s for its conditions (load average 5.05 at
the start, 2.77 at the end), so the conditions were met. Summary:
[iteration-3/attempt-1-20261209T131906Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md).

| Gate | Limit | Figure | Verdict |
|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 237 ms, worst of 10 launches 244 ms | PASS |
| Idle memory | under 100 MB | median 80.2 MB, worst of 3 runs 80.5 MB (the three samples: 79.8, 80.2 and 80.5 MB) | PASS |
| Memory growth after five minutes of scrolling | under 10% | -4.1 % (107.3 MB at the start, 102.9 MB at the end) | PASS |

The gate run is on `6f10aa7`. Since then the iteration branch has gained only benchmark tooling,
result files and documents; for 14b, two bench scenarios in the product (`bench/ahead.rs` and
`bench/change.rs`) and a small left-panel state (`TrackingOutcome`, with a `cx.notify()` on a
failed tracking step). The gates were not re-run on the later tip.

Other figures of this run (medians, same machine):

| Figure | Iteration 3 | Iteration 2 fixes, attempt 2 |
|---|---|---|
| Empty window to first frame, from `main` | 204.8 ms | 171.9 ms |
| Empty window to first frame, from launch | 211.1 ms | 178.6 ms |
| Idle footprint of the empty window | 64.4 MB | 62.1 MB |
| First rows on the repository, first-rows launches, from launch | 236.5 ms | 207.7 ms |
| First rows on the repository, scroll run, from launch | 229.2 ms | 216.2 ms |
| Frames in the 300 s scroll | 35,659 | 35,767 |
| Scroll frame p95 / p99 / maximum | 10.0 / 13.3 / 33.3 ms | 8.8 / 11.5 / 34.4 ms |
| Frames over 16.67 ms | 0.3 % (100) | 0.4 % (127) |

The diff measurements, recorded and never gated (five repetitions): selection to the changed-file
list of the fixture commit, read from Git, 14.6 ms; to the final line counts 75.0 ms; from the
worker's cache 2.1 ms for both; a file click to the first painted rows 30.1 ms for a typical file
and 41.0 ms for a file at the limit of 20,000 lines; a forced file (200,000 lines a side) 57.8 ms
from "Load anyway" to the first painted rows. The footprint before any diff was 100.4 MB; with the
diff open it ran from 137.7 down to 130.7 MB over five cycles, and after closing it stayed within
0.1 MB of the open figure (130.6 MB at the last cycle); the summary notes that this macOS allocator
does not give freed, grown buffers back. In iteration 2 fixes attempt 2 the figures were 98.5 MB
before any diff and 136.8 to 149.3 MB open. These are the summary's figures; see it for the rest.

**Compared with iteration 2 fixes, attempt 2** (the previous official result of this machine; the
summary has the full table). What got slower: the first rows by about 29 ms (median 207.7 to 236.5
ms, +28.8 ms, +13.9 %) and the empty-window start-up by about 33 ms (171.9 to 204.8 ms from
`main`, +19.1 %), so both by roughly 30 ms; the scroll frame p95 from 8.8 to 10.0 ms (+14.0 %) and
p99 from 11.5 to 13.3 ms (+15.5 %). Idle footprint on the repository rose from 77.1 to 80.2 MB (+4.1
%) and the empty window's from 62.1 to 64.4 MB (+3.7 %). The scroll frame median stayed at 8.3 ms.
The causes were not measured and none is claimed here. The gates have room: first rows are 56 ms
under the limit.

**The known risk named before the run did not show in this run.** The memory investigation
measured idle memory of 98.3 and 102.9 MB after refreshes, against the 100 MB gate. In this run the
three idle samples read 79.8 to 80.5 MB. That is a fact about this run, taken 25 s after launch on
an idle window. The investigation's finding stands: the figures after refreshes are its
measurements, and this run did not repeat them.

**The refs data set run, recorded and not gated.** The data set `synthetic-100k-refs` has branches,
tags and stashes. The gates apply to `synthetic-100k` only (the maintainer's decision of
2026-12-06), so this run is recorded, not gated. It was run on `44e0bc2`, a results-only commit on
top of `6f10aa7` (only the benchmark results of the first run were added), with a clean tree, after
the script waited 101 s for its conditions (load average 9.99 at the start, 4.52 at the end).
Summary:
[iteration-3-refs/attempt-1-20261209T141117Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md).
Figures: first rows median 235 ms, worst of 10 launches 245 ms; idle memory median 84.8 MB, worst
of 3 runs 85.0 MB; growth after the five-minute scroll -1.8 % (111.9 MB to 109.9 MB); empty window
to first frame 186.2 ms from `main`; scroll frame p95 9.7 ms, p99 12.6 ms, maximum 129.3 ms over
35,708 frames; 81 frames were over 16.67 ms and the longest frame was 129.3 ms. The run has no diff
measurements: the diff scenario needs the diff data set.

**What happened around the run.** Facts, for the record.

- Both runs ended with the script's exit code 12. Its personal-data check matched the machine's
  short host name inside the hardware model identifier (the "MacBookPro18,3" style string), which
  every earlier result also holds. No personal data was in the files.
- The maintainer decided on 2026-12-09, in the question dialog: "Keep run, fix check after". The
  check was then fixed: it ignores a name only inside the exact recorded model identifier, and it
  now stops the script whenever it cannot prove the files clean.
- The refs summary first read "NOTHING GATED YET". The analysis expected 100,000 commits and the
  refs data set has 100,006 (five stash rows and one commit that only a stash reaches). The
  analysis was corrected and the refs summary was regenerated from unchanged raw files. The refs
  summary's run-conditions line still says "100000 commits" for the data set, while the runs
  record 100,006; it is left as generated. Both fixes were merged as `11a1420`.

**Package 14b, the recorded measurements (not gated).** The measuring code was built and reviewed
on `it3/bench-14b`. It measures the time from a change on disk to the view showing it, idle
processor use with the watcher on, and the time for the ahead and behind counts. Two recorded-only
runs were made with
`tools/bench/bench-mac.sh --recorded-only` (it runs the build, the run conditions and the three
recorded speed measurements, and no gate launches). They are not gate attempts and have no gate
verdict. The plain data set was run on `de32a32` and the refs data set on `b9e0e7e`, a results-only
commit on top of it; both trees were clean. A separate Sonnet, medium agent made the runs.
Summaries:
[iteration-3-recorded/attempt-1-20261209T155315Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md)
and
[iteration-3-recorded-refs/attempt-1-20261209T155606Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.md).

| Figure | `synthetic-100k` | `synthetic-100k-refs` |
|---|---|---|
| Change on disk to the view showing it: median, min, max (5 repetitions after 1 discarded) | 313.2, 255.8, 314.2 ms | 314.2, 296.7, 328.4 ms |
| Change on disk to the state, before the frame: median, min, max | 307.1, 252.7, 309.9 ms | 307.4, 288.0, 320.7 ms |
| Idle processor use with the watcher on (2 runs): percent of one core, median, max | 0.02 %, 0.03 % | 0.02 %, 0.03 % |
| Ahead and behind counts: the step's own time, median, min, max (3 launches) | not applicable | 539.7, 538.7, 543.7 ms |

- The watcher's quiet period of 200 ms is inside the change-to-view figure (a change is passed on
  only after nothing has changed for 200 ms).
- Idle processor use is below the 10 ms resolution of the `ps` reading (0.00 to 0.01 processor
  seconds over about 30 s), so read it as "close to zero", not as a precise value.
- Ahead and behind, plain data set: not applicable, because no local branch has an upstream.
- Ahead and behind, refs data set: 400 local branches have an upstream. In all three launches the
  step ran in mode "checked-out-only": the 500 ms budget was reached, the full count was cut, and
  the product fell back to counting the checked-out branch only. The 539.7 ms (median; min 538.7,
  max 543.7) is the step's own time in that mode; the full count's own time was not measured. From
  the first statement of `main` to the counts it took 815.1 ms (median; min 810.8, max 872.8).

**Decisions of the maintainer on 2026-12-09, after the first part of this outcome.** Each is
recorded with the words given. The same list is in the
[architecture decisions](../../decisions/adr/0094-close-iteration-3-and-plan-a-fix-round.md).

- The timing of the benchmark and of 14b: "We do this later tonight", then "go, run the benchmarks
  now".
- The idle memory gate risk: "I am currently ok with this, let's see if this becomes a problem
  later."
- Package I (the third window drawing buffer investigation): "Iteration 4." It needs its own
  explanation and go there. Update 2026-12-10: moved to iteration 5 (see "Iteration 4" below).
- The four commits that hold a stray file Windows cannot check out: "Merge as usual". A known
  oddity of the history; nothing is rewritten.
- Follow-ups from the open questions: "A fix round after iteration 3". It needs its own
  explanation and go, together with the findings from trying the product by hand on Windows.
- Question rounds on the open questions: "After the benchmark tonight". They were held the same
  night; the answers are below.
- Trying on a real Windows machine: "will try after we merge iteration 3, we may add a bug fixing
  round before iteration 4."
- The exit code 12 of the benchmark script: "Keep run, fix check after".
- A local macOS CI (see "Checks" below), in the maintainer's words: "could we setup a local ci to
  run the mac CI? if so we can put it in the code, build it and test it for iteration 4, so we only
  rely on github for windows, and then for now we assume mac ci working since windows does work. my
  assumption is that mac resources are expensive and in high demand hence github  rations their
  availability". It is owed to iteration 4 and needs that iteration's own explanation and go
  (Update 2026-12-10:
  to be built in iteration 4, package 2, as a script in the repository). The
  "for now" merges on green Windows CI plus local macOS checks were a working choice of the main
  agent.

**What was built.**

| # | Package | Author | Reviewer | Merge |
|---|---|---|---|---|
| 1 | Iteration 3 decisions in the design and architecture decision files | Sonnet, low | Haiku, medium | `d00d629` |
| 2 | Safe reads of status, working-tree diffs without filters, stash listing | Opus, high | Opus, high | `9a97eae` |
| 2b | Every Git run is a typed run built from a fixed template (added) | Opus, high | Opus, high | `e717fcc` |
| 3 | Watcher comparison; native operating-system calls picked | Sonnet, high | Sonnet, medium | `360a58d` |
| 4 | Core data for the left panel | Sonnet, high | Sonnet, high | `8a5c198` |
| 5 | The left panel | Sonnet, high | Sonnet, high | `30e8dc2` |
| 5b | Left panel follow-ups from review (added) | Sonnet, high | Sonnet, medium | `1a1cf77` |
| 6 | The hash cell never wraps | Sonnet, low | Haiku, medium | `bcd3a30` |
| 7 | The uncommitted changes row and its view | Sonnet, high | Sonnet, high | `78ab7aa` |
| 7b | Exact placement of the row's ring, and a fallback on wide histories (added) | Sonnet, high | Sonnet, high | `3c59f0f` |
| 8 | Stash rows in the graph and stash details | Sonnet, high | Sonnet, high, and an Opus, high engine reviewer | `cb2419c` |
| 9 | The one-column graph beside an open diff | Sonnet, high | Sonnet, medium | `0ff057b` |
| 10a | The native file watcher (package 10, first part) | Opus, high | Opus, high | `e84048a` |
| 10b | Automatic refresh, from a change on disk to the updated view (package 10, second part) | Opus, high | Opus, high | `6f63c02` |
| 10c | The folders Git ignores as a whole, for the watcher (package 10, third part) | Opus, high | Opus, high | `bf89512` |
| 12 | A Git command that does not answer | Sonnet, high | Opus, high | `ecb0968` |
| 13 | A measurement tool for memory after a large diff (a tool only, no fix) | Sonnet, high | Sonnet, medium | `a005627` |
| 14a | A second data set with branches, tags and stashes | Sonnet, medium | Sonnet, medium | `7306d35` |
| 14b | The recorded measurements: the measuring code (`--recorded-only`), reviewed on `it3/bench-14b`, and its two recorded runs (see "Package 14b" above) | Sonnet, medium (the runs by a separate Sonnet, medium agent) | Sonnet, medium (three review stages) | `8a24442` |
| 15 | Real-file watcher tests on the three platforms | Sonnet, high | Sonnet, medium | `d7e6d70` |
| | The maintainer's decisions of 2026-12-08, and their corrections | Sonnet, low | Haiku, medium | `7bdbbe1`, `7e68eaa` |
| G | Test debts | Sonnet, medium | Sonnet, medium | `94e51de` |
| D | Refresh rules | Sonnet, high | Sonnet, high | `ae859ff` |
| E | The error page with a way to the rows loaded | Sonnet, high | Sonnet, high | `879a8c8` |
| B | The watcher hears ignore-rule files and a listed folder's own path | Opus, high | Opus, high | `aaed940` |
| H | Smaller batches for a refresh's comparison load | Sonnet, high | Sonnet, high | `7986de3` |
| 11 | The manual Refresh control and the note for a repository that is not watched | Sonnet, high | Sonnet, high | `eaf07c1` |
| F | Stashes in reftable repositories, and the stash record read by Git's line rule | Opus, high | Opus, high | `8c6991c` |
| C | The watcher is told the ignored folders, read at the changes that can move them | Opus, high | Opus, high | `0ac2923` |
| | Memory investigation (an investigation, not merged) | Opus, high | none | none |
| I | Investigation of the third drawing buffer (builds nothing; incomplete, not merged) | Opus, high | none | none |
| 16a | Close-out, part 1: documents and this outcome, on `it3/close-out` | Sonnet, medium | Sonnet, medium | `6f10aa7` |
| 16b | The official benchmark results (the run, then the refs data set run) and the two fixes to the benchmark script's checks: the personal-data check, and the refs commit count | Sonnet, medium | Sonnet, medium | `11a1420` |
| 16c | Close-out, part 2: this update of the documents (the benchmark results, the 14b figures, the answers of 2026-12-09) | Sonnet, medium | Sonnet, medium (two rounds) | this merge |
| 16 | The pull request that ends the iteration | to come | to come | to come |

The first original table above lists the plan. What differs from it: packages 2b, 5b, 7b and the
fixes packages were added, package 10 was built in three parts, package 14 was split into 14a (done)
and 14b (built after the plan, with recorded-only runs), package 13 built a measurement tool
only, and package 11 merged after G, D, E, B and H and before F and C. Packages 9 and 13 stayed in
the iteration, as proposed.

What the packages built, in short:

- **Safe reads (2, 2b).** Status, working-tree diffs and the stash listing read without running
  any program that a repository's configuration names. Every Git run is now one of a finite list
  of typed runs; the builder is private to the engine.
- **Watcher comparison (3).** Native calls were picked over the `notify` crate: 1.7 MB and 1
  thread against 2.2 MB and 3 threads. Windows was not measured.
- **Left panel (4, 5, 5b).** Sections with counts, folders, the filter, the tick, jumping to a
  commit, ahead and behind counts.
- **Hash cell (6).** The cell never wraps.
- **Uncommitted changes (7, 7b).** The row, its ring and link, three lists, folders that open.
- **Stashes (8).** Stash rows in the graph, and stash details.
- **One-column graph (9).** Beside an open diff.
- **Automatic refresh (10a, 10b, 10c, 15).** The native watcher, the ignored folders, and the
  refresh from a change on disk to the updated view, with real-file tests on the three platforms.
- **A Git command that does not answer (12).** The question to the user and the automatic stop.
- **Memory after a large diff (13).** A measurement tool; the decision on what to do is in the
  [decisions of 2026-12-09](../../decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md).
- **Second data set (14a).** A repository with branches, tags and stashes.

**The fixes packages, and which built which item.** After packages 8, 10b, 10c and 15, the
maintainer decided on 2026-12-08 that iteration 3 gains fixes packages before its close-out. They
were explained and the maintainer gave the go on 2026-12-08. They are built. The item numbers are
those of the decisions of 2026-12-08 in the [architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3).

| Item | Built by |
|---|---|
| Memory step after the first refresh that reads history (item 1) | Package H (reduce at the source, no zone, decided 2026-12-09). The memory investigation measured that a separate zone returned nothing |
| Memory kept after a large diff (item 2) | Not built. Known issue, decided 2026-12-09 |
| No catch-up refresh for an unwatched repository within 1.5 minutes (item 6) | Package D |
| Ahead/behind counts of an automatic refresh run with the Refresh origin (item 8) | Package D |
| One retry, after 3 minutes, of a refresh Git stopped | Package D |
| Windows: a renamed or moved repository folder ("the repository is gone") (item 18) | Package D |
| Reftable repositories show no stashes (item 11) | Package F |
| An unusual stash record (item 13) | Package F: Git's own line rule is followed exactly |
| Ignored folders through a watcher class for ignore-rule files (item 16) | Package B (the watcher), package C (the wiring) |
| An ignored folder replaced by a file of the same name (item 17) | Package B |
| The guard for `core.ignoreCase=false` on a case-insensitive volume (item 20) | Package B |
| The error page with "Show the rows loaded" beside "Retry" (item 26) | Package E. "Retry" stays (decided 2026-12-09) |
| Manual Refresh (menu, Cmd+R on macOS, Ctrl+R and F5 on Windows, toolbar) and the "off" note | Package 11 |
| Test-only package: no background maintenance in test repositories, a deterministic budget test, the ignored-folders mutants, a hard failure on Windows machine-wide set-up, one more order check | Package G |

Item 1 also named the one-time memory step; package H cut the comparison load's batches after the
first from 4,096 to 512 commits. Its figures are in the decisions file.

**Decisions of 2026-12-09.** Recorded in the [architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-09-iteration-3-close-out):
the memory after a large diff stays a known issue (Windows not measured; an assumed behaviour is
written there as an assumption); "Reduce at source, no zone"; the third drawing buffer is "moved
out of iteration 3"; "Keep Retry"; "Prepare now, bench later"; 14b "Later today, with the
benchmark". The maintainer also approved stopping three test processes left over from 2026-12-07
(stash listing runs blocked on a pipe, from an early version of a test). They were stopped, and the
test now cleans up after itself (package F's `Unblock` guard).

**Package I (not done, owed).** The investigation of the third drawing buffer builds nothing. Its
first try ran on a locked screen and measured nothing, so it is incomplete. The maintainer decided
on 2026-12-09: "Move it out of iteration 3", and later the same day: "Iteration 4." It is owed to
iteration 4, where it needs its own explanation and go. Update 2026-12-10: moved on to iteration 5
("Postpone
it to iteration 5").

**Checks.** CI on the iteration branch is green at `0ac2923` (workflows CI and Package, on macOS
arm64, Windows x64 and Windows ARM64). The official benchmark passed (above); the two
recorded-only runs of 14b are done (above).

From about 15:10 UTC on 2026-12-09 GitHub gave the macOS arm64 jobs no runner. Each was cancelled
after 15 minutes in the queue with no step run. This is why the CI and Package runs on `11a1420`,
`de32a32` and `24260d3` show a cancelled or failed macOS job. Windows x64 and Windows ARM64 were
green. The maintainer said, word for word: "could we setup a local ci to run the mac CI? if so we
can put it in the code, build it and test it for iteration 4, so we only rely on github for windows,
and then for now we assume mac ci working since windows does work. my assumption is that mac
resources are expensive and in high demand hence github  rations their availability". What followed
was a working choice of the main agent for "for now": merges went in on green Windows CI plus the
full local checks on macOS on the merge result (fmt, clippy, 2,538 Rust tests passed with 17
ignored, 259 Python tests, the orphans check). A local macOS CI is owed to iteration 4 and needs
that iteration's explanation and go; whether it is a script in the repository or a self-hosted
runner is not decided. Update 2026-12-10: a script in the repository, package 2 of iteration 4.

Corrected on 2026-12-10, against the CI runs on GitHub and `git`. This part first said that the
merge of 14b (`8a24442`) and the merge of the document update (`17c7a39`) went in without a macOS
CI result. What the records show:

- The second parent of `17c7a39` is `835b066`, and its tree is identical to the tree of `17c7a39`
  (both `5355e88`). The CI run 48355991244 on `835b066` was green on all four jobs, macOS arm64
  included, and the Package run 48355991207 on `835b066` was green. So a macOS result exists for
  the exact content of `17c7a39`.
- The two CI runs on `17c7a39` itself (48356631628 and 48356651275) had Windows x64, Windows ARM64
  and the benchmark tools green and the macOS job cancelled in the queue. Both Package runs on
  `17c7a39` (48356631841 and 48356651089) were green on all platforms.
- The CI runs on the 14b merge `8a24442` that were read had the macOS job cancelled. This part did
  not check whether the macOS jobs ran green on other commits of 14b's branch.

The maintainer merged the pull request that carried these commits.

**Test-first: uses of the approved exception.** Code written without a test because GPUI's test
platform cannot observe it:

- Package 5: the icon path painting; the filter input's line painting, caret and selection; the
  look in the draw code; caret placement by the mouse.
- Package 7: the dashed link and the ring pixels; the ring, link and count colours.
- Package 9: the strip painting (dashed borders, halo, hover, colours).
- The resize cursor on the column dividers (`cursor_col_resize`; accepted by the maintainer).
- The fixes packages G, D, E, B, H, 11, F and C claim no use. The merge commits carry no report,
  so this was not checked against the reports.

**Process slips.** Listed plainly. The maintainer decides whether they stand.

- Tests not first:
  - Package 5: the wiring was written green before its tests; two commits had no Red.
  - Package 4: one function was implemented in its Red commit.
  - Package 2: several tests came with or after the code; one commit had clippy failing; one push
    left the workspace red.
  - Package 7: the panel part.
  - Package 2b: the fix round.
  - Package 10a: two commits were not clippy-clean; a drop rewrite had no Red.
  - Package 12: five tests were in green commits; two commits do not compile workspace-wide.
  - Package 8: the first fix round raised the cost before the first row, and was sent back.
  - Package B: the pinning and hostile tests of the new run were never seen failing at Red.
  - Package D: a probe commit; several tests without Red.
  - Package E: 14 of 16 Red tests failed by a helper panic, not an assertion.
  - Package G: test-only, no Red.
  - Package 11: the Red was not whole.
  - Package H: one test was green at Red.
  - Package F: many failure-path tests came after the code; the review pins were checked by
    mutation instead of by Red.
  - Package C: the unit tests arrived with the code; two tests were never run red; two state flags
    arrived without a failing test first; a stray file was committed (below). In its last round, the
    author's claim that a new test fails under two named code changes was not accurate: the reviewer
    found that other tests catch them. Coverage is unchanged.
- Main agent: a CI watch script bug delayed two merges by minutes; a wrong statement to the
  maintainer that the subcommand allow-list "closes the whole class"; a wrong statement that
  bisect was in the roadmap list; two reviewers merged in the main checkout at once and one test
  run was disturbed (no harm; the pushed result was tested); working choices were recorded as
  decisions in a decisions file (caught by review, twice, in package F).
- Reviewers: they were forced to hand back before CI finished several times; one reviewer used a
  process kill by pattern that was not limited to its own folder (no damage seen).
- Stale test binaries after merges misled three subagents.
- A usage limit cut subagents mid-task twice. Earlier subagents could not be resumed after a
  restart, so fresh authors and reviewers took over with full briefs.
- The first try of package I ran on a locked screen and measured nothing.
- The project rule "CI green on three platforms before a merge" was not met on the merge commits
  themselves for the CI workflow's macOS job, on the 14b merge (`8a24442`) and on the document
  update (`17c7a39`), because GitHub gave no macOS runner (see "Checks"; the content of `17c7a39`
  had a green macOS CI run on its second parent `835b066`). It was decided as "for now" (a working
  choice of the main agent): green Windows CI and the full local checks on macOS.
- The benchmark fix branch's history was rewritten and force-pushed once, on the main agent's
  instruction, before merge, to remove the machine's short host name from test examples and from
  one commit message. It was an unmerged work branch, and the results commits were untouched.
- In the benchmark fix branch one mutant-level gap is accepted: no test drives `bench-mac.sh`
  itself, so the line that passes on the check's exit code is checked by reading and by hand.
- Package 14b: the Red commits are not clean. Two follow-up "Fix" commits were needed, and the
  Rust Reds were built on compiling stubs.
- The benchmark script's personal-data check stopped both runs with exit code 12 (see "What
  happened around the run"). The check was too narrow in what it knew, and it was fixed after the
  runs.

**History that cannot be changed.** Four commits of package C's branch contain a stray file, left
at the repository root by a failed text edit. Its name holds quote, bar and backslash characters,
which Windows cannot check out. The commits are `14c18ed`, `142f0d7`, `e3cebbb` and `5e3a257` (a
merge). Commit `ef647f1` removes the file. The final tree is clean and CI is green. The maintainer
decided on 2026-12-09: "Merge as usual". Those four commits will be in `main`'s history; it is a
known oddity and nothing is rewritten.

**Flaky test candidates (investigated in iteration 4, package 3).**

- `panel_tracking`: `a_step_stopped_while_the_count_runs...` timed one real count and used that
  time as the clock of a second run. Cause confirmed by reading the test (the race is the
  machine's speed between two runs; not reproduced on demand). Fixed: it uses a fake `git`
  that sleeps until killed, stops it when the fake says its count has started, requires the
  join within 10 s and checks that the count process is gone.
- `watch_real::the_products_own_status_read_writes_nothing_the_watcher_reports` saw
  `WORK_FILES|RESCAN`. The watcher sends a rescan when the system drops events (seen in the
  burst tests) or delivers the creation of the repository folder late, which a busy machine
  does. The product was right; the test asked for a silence the system cannot promise. The
  cause is PROBABLE, NOT PROVEN (found by reasoning and by reading the stream's events; the
  failure was not reproduced on demand). Changed: the test checks the files of the git dir
  directly, treats a round with a rescan as inconclusive and reads again, asserts no `INDEX`
  signal in a conclusive round, and the watcher must report the control's index rewrite. The
  same fragility may remain in other `watch_real` tests that assert no rescan; none has been
  seen to fail. A file made and removed in the git dir within the read, under a name the
  watcher does not drop, is a rescan and cannot be told from a dropped event.
- `load_stash_reftable::refs_later_than_the_wait_after_the_listing_hide_nothing` assumed the
  load starts its stash wait within two seconds of the listing's end. Cause confirmed: forcing a
  stall of 2.5 s between the end of the listing and the start of the wait made the old test
  fail. Fixed: the refs run waits for a release the test gives when the first rows arrive;
  with the same forced stall the new test passes.
- `watch/tests.rs`: `a_panicking_sink_loses_the_watch_without_crossing_the_boundary` is not
  flaky; the panic message is printed because the panic is on a dispatch thread, which the test
  harness does not capture. Nothing to do.
- Windows ARM64 CI: 13 `work_tree_diff` tests failed once with Git exit code 0xC0000142 (a runner
  fault; the rerun passed). Not investigated; the cause is unexplained.

**Known issues, nothing built.**

- `rust-objcopy` warns about stripping in release builds (the local toolchain lacks
  `libLLVM.dylib`).
- `MainView::set_scope` does not notify.
- Memory kept after a large diff is closed: about 48 MB on macOS (decided 2026-12-09).
- The watcher comparison document's FSEvents path budget of about 21 repositories is inferred from
  the `notify` source, and the claim that the fd-0 fault also hits native calls is an assumption.

**Owed after this iteration.**

- Package I: moved to iteration 4 ("Iteration 4."), where it needs its own explanation and go.
  Update 2026-12-10: moved on to iteration 5.
- A local macOS CI, for iteration 4 (it needs that iteration's explanation and go; a script in the
  repository or a self-hosted runner, not decided). Update 2026-12-10: a script in the repository,
  package 2
  of iteration 4.
- The fix round after iteration 3 ("A fix round after iteration 3"). It was explained and run on
  2026-12-10; see "Iteration 3 fix round outcome" below. The findings from trying the product by
  hand on Windows are not part of it.
- Building anything from the memory investigation (a drawable limit, an arena) needs its own
  explanation and go.
- Windows: nothing in this iteration was measured or tried by hand on a real Windows machine. The
  maintainer: "will try after we merge iteration 3, we may add a bug fixing round before
  iteration 4."

**Answers of the question rounds of 2026-12-09.** The old list of open questions held 20 entries
(19 bullets and the question about the stray-file history). Of these, 17 became the 18 rows of the
table below (three bundled bullets split into two rows each, and three stash bullets share row 17).
One entry was not asked (the stash record origin and entry parents; other details not asked sit
inside entries that were, and are listed below). Two were left open (the threat model; Stop
killing the real `git.exe`). Rows 13 and 16 are new questions. That is 20 rows: 18 from the old
list and 2 new. The maintainer answered them in the question dialog the same night. Each answer is
quoted. What an answer means is the main agent's reading. The same answers, in the same words, are
in the [architecture decisions](../../decisions/adr/0096-answer-iteration-3s-open-questions.md).

| # | Question | The maintainer's answer | What it means |
|---|---|---|---|
| 1 | The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies") and the native watcher | "Rule and pick stand" | The rule is no longer a PROPOSAL. Windows stays unmeasured |
| 2 | Move the GPUI pin past the upstream display-sleep fix | Asked "In the fix round" with a benchmark before and after; answer: "1, but we dont need to rerun the benchmarks" | In the fix round, with the full tests (the option's text said "with the full tests and a benchmark run before and after"), without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before and after.) |
| 3 | The extra `git config` run for `ignoreCase` | "Fold into existing run" | The value is read in the run that already reads the conversion settings, in the fix round. The `ignoreCase` cache was not built, because it cannot be exact |
| 4 | An index change costs 5 Git processes instead of 2 | "Accept, look at 14b figures" | Accepted. The option's text said: "Accept it for now. The new change-to-view and idle processor measurements will show whether it matters; reduce it only if they do." The 14b change-to-view runs create a new untracked file, so they do not exercise an index change; the 5-process cost itself is not measured by them |
| 5 | Ignored-folder gaps | "Fix 1 and 2 in the fix round" | In the fix round: a rename of a folder that holds a `.gitignore`, and a change on a listed folder's own path (which closes the Windows gap). An excludes file inside the work tree stays a known limit |
| 6 | A stopped or failed read of the ignored folders in an automatic refresh (one retry after 3 minutes, then wait; a failed read empties the list; after a refresh that Git stopped, a manual one or the retry itself, a stale folder list reads nothing until a change on disk, a lost watch or a manual Refresh) | "It stands" | No change |
| 7 | "The repository is gone" needs both an invalid watcher and a missing path (on Windows x64 a repository folder cannot be renamed while a Git child holds it) | "It stands" | No change |
| 8 | Manual Refresh: button placement (the toolbar button has no place in the mockup), Cmd+R and F5 in the filter box, the glyph | "Accept, check glyph on Windows" | Accepted. The chosen option's text said: "if it renders badly, the fix round replaces it with a drawn icon" |
| 9 | The error page disappears when a background refresh succeeds | "Yes, it vanishes" | No change |
| 10 | The labels "Show the rows loaded" and "History is incomplete.", and two notes at once | "Keep labels, one note at a time" | In the fix round the status bar shows only the more important note, incomplete history first |
| 11 | Smaller batches for the first load and a rebuild | "Measure first, in the fix round" | A measurement first, in the fix round |
| 12 | Git's fallback file for an unreadable stash log | "No, keep as it is" | A known, rare difference from `git stash list` |
| 13 | Ahead and behind falling back at 400 tracking branches (new, from the refs run) | "Look at it in the fix round" | In the fix round. A note: the question as put to the maintainer said "the full count took about 540 ms", which was imprecise. The 539.7 ms is the step's own time in checked-out-only mode: the 500 ms budget was reached, the full count was cut, and the product fell back to the checked-out branch. The full count's own time was not measured |
| 14 | Two silence questions in a row in a hanging reftable repository | "Accept it" | No change |
| 15 | A stash whose place in the graph is not known | "A note in the status bar" | In the fix round |
| 16 | The snake-head idea (new) | "Iteration 4" | Owed to iteration 4; built in the fix round after iteration 3 instead (see below) |
| 17 | Five stash reading details: a stopped stash read shows the refresh as stopped; a failed read shows no stashes; an unknown storage format means the files format; in a reftable repository the 250 ms wait starts after the listing ends; a Git too old for a reftable repository shows Git's own text | "All five stand" | No change |
| 18 | A catch-up always re-reads the status, and the folder list is handed to the watcher only when it changed | "Both stand" | No change |
| 19 | The "automatic refresh is off" note during the catch-up after a lost watch | `3, "Refreshing" or something like that and refresh is off until the watch is back` | The wording changes in the fix round (something like "Refreshing" while the catch-up runs). Automatic refresh stays off, and the off note shows, until the watch is back. The exact wording and behaviour are confirmed when the fix round is explained; no final wording is set |
| 20 | The stray-file history | "Merge as usual" (answered earlier, see above) | A known oddity of the history, nothing rewritten |

**Candidates for the fix round after iteration 3.** They came from the answers above and, later,
from the maintainer's hand test on Windows. The round was explained and run on 2026-12-10; what it
built is in "Iteration 3 fix round outcome" below. The hand test on Windows has not happened.

- Move the GPUI pin past the display-sleep fix, with the full tests and no extra benchmark run (2).
  (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before
  and after.)
- Read the `ignoreCase` value in the run that already reads the conversion settings (3).
- Close the two ignored-folder gaps: a renamed folder that holds a `.gitignore`, and a change on a
  listed folder's own path (5).
- If the refresh glyph renders badly on Windows, replace it with a drawn icon (8).
- One status-bar note at a time, incomplete history first (10).
- Measure smaller batches for the first load and a rebuild before changing them (11).
- Ahead and behind at 400 tracking branches, where the count falls back to the checked-out branch
  (13).
- A note in the status bar for a stash whose place in the graph is not known (15).
- The wording of the note during the catch-up after a lost watch, something like "Refreshing" (19).
- The findings from trying the product by hand on Windows.

**Still open and not asked.**

- The threat model section stays a PROPOSAL until the end-of-milestone security pass.
- Only a real Windows machine shows that Stop kills the real `git.exe`. This needs the
  maintainer's hand test on Windows.

Not asked in the question rounds. These stay working choices of the authors and the main agent
(the behaviour as built), not decisions of the maintainer:

- Stashes (package F): the stash record at rest uses the Refresh origin; stash entries are kept
  whatever their parents; a CR at the end of a stash message is stripped.
- Stashes (package F): the tests hard-fail without reftable support unless
  `GITMEDUSSA_TEST_NO_REFTABLE=1`. Oversize, links and FIFO handling are unchanged.
- Package B: a subtree rescan on a listed folder costs a status read.

Earlier in the iteration, items of 2026-12-08 were accepted and stay accepted: the one-column graph
follows the selection and does not follow a renamed file; the left panel deviations from the
mockup; the uncommitted row's link details; the 250 ms stash wait and what shows when it is
missed; frozen rows during a rebuild; stash details capped at 1,000 files; filtered (LFS) files;
the ahead/behind default.

**An idea of the maintainer (2026-12-09), built in the fix round after iteration 3.** The
maintainer said: "The dotted hollow circle that we use to indicate WIP not committed, we could use
instead snake heads with the tongue out like in the logo of gitMedussa. It would align with the
logo and I think would be a nice design touch." Asked where it belongs, the maintainer first
answered "Iteration 4"; on 2026-12-10 the maintainer moved it into the fix round and decided, in
the words of the chosen options:

- Which rows: "The WIP row only". The uncommitted-changes row gets the snake head. Stashes keep
  their dashed circles, so the two kinds stay easy to tell apart.
- Colour: "The lane's colour". Same colour as the lane it sits on, like every other node, so the
  graph's colour coding stays intact. The tongue could take the logo's accent colour.
- Placement: "Head up, body is the line". The head faces up with the tongue out above it, and the
  dashed line down to the commit reads as the snake's body. About the size of a commit node.
  (Changed by the rework below: the line became a tapering banded tail.)
- Approval: "Merge, I look myself". No screenshot; it merges after review and the maintainer
  judges it when running the app.

First version built (replaced the same day, see below): a snake head with a green tongue on a
dashed line, in the full graph and in the one-column graph beside a diff.

**Rework of the snake head (2026-12-10).** The maintainer saw the first version on screen: "I think
it doesn't look too much alike" to the logo. As built, that version had a small head, a green tongue
that read as a sprout and a head on a hairline that read as a balloon. Two sheets of variants
followed. The decisions, in the words of the chosen options: tongue colour "The lane's colour, as in
the logo (Recommended)"; head shape "As in J"; tail "Banded, tapering (Recommended)" (thick at the
head, about 7 points, thin at the commit, about 2 points, in solid segments with small gaps);
priority "Balanced (Recommended)". Built: a shield-shaped head 12 points wide and 12 high with a
short forked tongue in the lane colour and the logo's eyes, and the link to the commit drawn as the
snake's tail, banded and tapering, in the lane colour, from the head down to the commit's circle, in
the full graph and in the one-column graph. The shape, the numbers and the working choices of the
build (taper length, short and bent tails, band shape) are in "Work-in-progress node, snake head and
tail (rework)" in [DES-0071](../../decisions/design/0071-wip-snake-head-and-tail.md) and its [as-built note](../../design/notes/snake-head-and-tail.md). The approved mockup still shows the old circle. Not
judged without eyes: how it looks on macOS and on Windows, at the scalings of each, and whether it
reads as a snake at a glance; that is the maintainer's look in the running app.

**Placement of the tail (2026-12-10).** The maintainer saw a real capture and said: "The design
looks good but the mock has an error, the snake comes from a branch that has a yellowish color, so
the snake should follow that color, in the mock it is blue." The changes hang from the checked-out
commit, so the colour (that commit's lane, blue for `main`) was right and the path was wrong: in a
wide history the graph column stopped growing at 240 points, the snake's lane did not fit and the
tail was drawn down the yellow branch's lane, behind its circle (the old dashed link did the same).
Decision, 2026-12-10: "Fix the path, keep the colour (Recommended)". Width decision, 2026-12-10:
"Grow, up to 360 points (Recommended)": the automatic graph column grows just enough to show the
snake's lane, to at most 360 points (eleven lanes fully visible; twelve would need 372, open for
the maintainer); beyond that, or when the user dragged the column narrower, the tail is drawn on
the last visible lane, a documented limit. A dragged width still wins, and the message column
keeps its minimum; the room comes from the message column first in the wide layout and from the
labels first in the compact one (details in [DES-0073](../../decisions/design/0073-graph-grows-to-360-for-snake.md)).

**A collapsible right panel (2026-12-10), built in the fix round after iteration 3.** The
maintainer asked: "Can we make the right panel collapsable with auto-collapse if no node is
selected? In the case I saw that would allow the extra width to be visible and perhaps even more
text of the commit messages." The decisions, in the words of the chosen options:

- When: "In this fix round".
- Collapsed shape: "A thin strip at the right edge".
- Strip content: "An arrow and a vertical label". Label: "\"Details\" (Recommended)".
- Manual toggle: "Yes, until the selection changes (Recommended)" (option text: clicking the strip
  opens the panel even with nothing selected, and a small arrow in the open panel's header closes
  it even with a commit selected; the manual choice holds until the next change of selection,
  then the automatic rule applies again).
- Motion: "1. We may put slide in iteration 4 if I observe it being too ugly" (option 1 was:
  instantly, in one frame). Settled on 2026-12-10: not built ("Number 2 is not needed, to me it
  looks good as it is, and is fast, which is normally a priority in this project.").
- Clearing a selection: "Escape, and a click on the selected row (Recommended)" (option text:
  Escape first closes an open diff; pressed again, or with no diff open, it clears the selection
  and the panel collapses; clicking the already selected row also clears it).
- Freed width: "To the commit message column (Recommended)" (the graph column keeps its own rule).
- Models: "Opus high, reviewed by Sonnet high".

Built: the panel is open while a commit, a stash or the uncommitted-changes row is selected, and
collapsed to the strip while nothing is; the app starts collapsed; the panel opens again at the
width it had. The strip says "Show details" when the pointer rests on it. Collapsed, none of the
panel's content is built or laid out; opening it again reads nothing that is already loaded. The
working choices of the build (strip width, stacked letters, the header arrow, the layout rule, the
edge cases of Escape and clicks) are listed in "Right panel, collapsible" in
[DES-0076](../../decisions/design/0076-right-panel-collapsible.md) and its [as-built note](../../design/notes/right-panel-collapse.md); they are not decisions of the maintainer. Not judged without eyes: how
the strip, the stacked label and the arrow look on macOS and on Windows.

