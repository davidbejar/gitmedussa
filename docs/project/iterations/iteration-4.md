# Iteration 4: search and filter, fuzzy finder, repository tabs

Iteration 4 (search and filter, fuzzy finder, repository tabs; version 0.4.0, 2026-12-11) made it quick to find things and to come back to the same place. This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Find things quickly and come back to the same place.

Iteration 4 is version 0.4.0 (decision of 2026-12-11).

**Demo.** Search commits by message line, author and hash. Open the finder with Cmd/Ctrl+P, and
the command palette with Cmd/Ctrl+Shift+P. Open several repositories in tabs, quit, and find them
again at the next launch.

**Mockup screen.** Finder.

**Decisions of the interview of 2026-12-10.** The maintainer answered in the question dialog and
gave the go for the iteration as explained ("ok, undertood. Go."). The full record is in the
[architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-10-interview-for-iteration-4-gates-tabs-saving-matcher) and the [design decisions](../../decisions/design/index.md).

- Gates: first rows 350 ms and idle memory 120 MB from this iteration on ("Lift to 350 ms", "Lift to
  120 MB now"); growth stays under 10%. The collapsed start's first-rows cost (about 16 ms) is
  accepted: "Frankly 16ms are not something a human notices, not worth bothering". No measurement
  step before the work. The end-of-iteration benchmark gates on the two limits and records,
  without gating: search time on 100,000 commits, memory with three tabs open, and first rows with
  restored tabs.
- Package I (the third window drawing buffer) moves to iteration 5: "Postpone it to iteration 5,
  hopefully by then there's something in the discussion, otherwise we reconsider between options 1,
  2 and 3, or others". The upstream discussion (zed-industries/zed discussion 68093) had no reply
  on 2026-12-10. The idle gate no longer waits for it.
- The panel slide animation is not built: "Number 2 is not needed, to me it looks good as it is,
  and is fast, which is normally a priority in this project."
- Search: typing in "Search commits" keeps the graph whole; matching rows are highlighted and the
  others dimmed, with a match count and next/previous (Enter, Shift+Enter). It looks in the first
  message line, the author and the hash, not the message body. Working choices, not asked:
  substring, case-insensitive; the hash by prefix; results grow while the history loads.
- Finder: open and recent repositories; branches, tags and stashes (Enter jumps to the item in the
  graph); changed files (Enter opens the diff: "Also files, opening the diff"); and commands.
  Commands are what the app can do, plus the mockup's write commands greyed out ("Same, plus writes
  greyed out"); a greyed-out command cannot run. Working choices, not asked: the files are those of
  the selected commit or of the work in progress; greyed-out commands rank below usable ones.
- Keys (Cmd on the Mac, Ctrl on Windows): +P finder with everything; +Shift+P commands only; +F
  caret in "Search commits"; +1..9 and Ctrl+Tab switch tabs.
- Matcher: `nucleo-matcher` alone, without `nucleo` and without rayon. The package measures the
  binary size before and after; more than 300 KB added comes back to the maintainer.
- Tabs: a background tab stays loaded; file watching goes on but the refresh runs when the tab is
  selected again. Opening a folder already open (or a subfolder of it) switches to its tab.
- Saving: open tabs, the active tab, 10 recent repositories, and the view choices, in one small
  line-based text file in the per-user application folder, written and parsed by us, no new
  dependency, never inside a repository. At launch only the active tab loads. A saved tab whose
  folder is gone keeps its tab and shows the message page with Close and Choose folder. Working
  choice, not asked: view choices are saved once for the app.
- A local macOS CI as a script in the repository, not a self-hosted runner. The flaky tests are
  investigated and fixed.
- At most two builds or test runs at once.

**Windows, tried on 2026-12-10.** The maintainer opened gitMedussa's own repository (1,334 commits)
on Windows: the first recorded run of a real repository there. Task Manager showed 34.7 MB (private
working set, not the same measure as the macOS footprint). The general view and the "Show details"
tooltip looked right ("I have not found anything, this screenshot shows the tooltip and the
general view, it looks good to me"). On the Mac the same repository showed 84.7 MB in Activity
Monitor at first and 51.1 MB after a while; not investigated. Still untried: close and quit, glyph
edges at scaling, right-to-left text, emoji, display sleep and wake, and that Stop kills the real
`git.exe`.

**Work packages.** Author and reviewer, model and effort. Merges are done by Haiku, low. Packages 1
to 8 go first, at most two builds at once; then 9, 11 and 12 after 5; then 10 and 13; then 14 and
15.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Decisions and gates | Sonnet, low | Sonnet, low |
| 2 | Local macOS CI script | Sonnet, medium | Sonnet, low |
| 3 | Flaky tests | Sonnet, high | Sonnet, medium |
| 4 | Shared text input | Sonnet, medium | Sonnet, medium |
| 5 | Per-repository unit, one per tab, no behaviour change | Opus, high | Opus, medium |
| 6 | Settings store in the core | Sonnet, high | Sonnet, medium |
| 7 | Commit search in the core | Sonnet, high | Opus, medium |
| 8 | Matcher in the core, `nucleo-matcher` | Sonnet, medium | Sonnet, medium |
| 9 | Tabs | Sonnet, high | Opus, medium |
| 10 | Save and restore | Sonnet, high | Sonnet, medium |
| 11 | Search in the window | Sonnet, high | Sonnet, medium |
| 12 | Overlay and finder | Sonnet, high | Sonnet, medium |
| 13 | Finder sources and commands | Sonnet, high | Sonnet, medium |
| 14 | Benchmark extension, recorded not gated | Sonnet, medium | Sonnet, medium |
| 15 | Close-out | Sonnet, medium | Sonnet, medium |

Package I is not in this iteration (see above). The snake-head idea, first owed here, was built in
the fix round after iteration 3.

**Risks.** Search over 100,000 commits must not hold memory beyond the budget or block drawing.
Memory with several tabs open is recorded, not gated, in this iteration.
*As built (package 14):* the benchmark records, without a gate, the search time on 100,000 commits (two
queries), the idle memory with three tabs open and the first rows with restored tabs, in their own section of
the summary; see [the benchmark README](../../benchmarks/README.md#search-tabs-and-restored-tabs-recorded-not-gated).

## Iteration 4 outcome

Written on 2026-12-11. The iteration is finished. Updated on 2026-12-11 after the merge: the
maintainer merged it into `main` on 2026-12-11 (pull request #25; merged at 04:17 UTC), and it is
version 0.4.0, tagged `v0.4.0` on that commit (`e7dfba7`) without a release. Iteration 5 was
started on 2026-12-11 (see "Iteration 5" below). The work ran on the branch
`iteration/4-search-finder-tabs`; every package was built on its own branch, reviewed by a second subagent and merged into it by a Haiku subagent.
The tip before the close-out was `e5b8c2b`. Commits name the model that made them. The pull request
carries the full table of packages, subagents (model, effort, tokens, duration) and the list of
working choices.

**What was built.** Fourteen packages and one fix, all merged into the iteration branch.

- Package 1: the gates lifted to 350 ms and 120 MB, and the decisions recorded.
- Package 2: a local macOS CI script, `tools/ci-local.sh`, with the same steps as CI.
- Package 3: the flaky tests investigated and fixed (one cause probable, not proven).
- Package 4: one shared single-line text input.
- Package 5: one repository page per open repository, no behaviour change.
- Package 6: the settings store in the core, a per-user text file.
- Package 7: commit search in the core, in bounded slices.
- Package 8: the fuzzy matcher in the core, on `nucleo-matcher` without rayon (148,752 bytes added
  to the binary, under the 300 KB limit).
- Package 9: repository tabs.
- Package 10: tabs, recent repositories and view choices saved and restored.
- Package 11: commit search in the window, matches highlighted and the rest dimmed, with a count.
- Package 12: the overlay layer and the finder.
- Package 13: the finder's sources (repositories, branches, tags, stashes, changed files) and its
  commands (16 that run, 12 greyed out; 17 that run since About in 0.4.1).
- Package 14: the benchmark records the three new figures.
- Fix: reading the settings file on Windows waits a moment for a file another program holds (CI
  found a race with the replacing write).
- Package 15: this close-out.

**Benchmark: official attempt 1 passed all three gates** (the first attempt of three). The run is
on commit `e5b8c2b`, clean working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power),
dataset `synthetic-100k` (100,000 commits), release build. The script waited 0 s for its
conditions (load average 6.71 at the start, 5.34 at the end). Summary:
[iteration-4/attempt-1-20261210T212136Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md).

| Gate | Limit | Iteration 4 | Iteration 3 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms (was 300) | median 211 ms, worst of 10 launches 225 ms: PASS | median 237, worst 244 |
| Idle memory | under 120 MB (was 100) | median 78.5 MB, worst of 3 runs 79.2 MB: PASS | median 80.2, worst 80.5 |
| Memory growth after five minutes of scrolling | under 10% | 0.1 % (103.2 MB to 103.4 MB): PASS | -4.1 % |

Recorded, not gated (decision of 2026-12-10):

- Search over 100,000 commits, from the query to the count settled: median 148 ms for a common word
  ("the", 28,825 matches, 18 slices) and 42 ms for a word that matches nothing (4 slices). The
  figure is paced by frames (one slice of about half a millisecond per frame), so it is the time a
  user waits, not processor time.
- Idle memory with three tabs of 100,000 commits each, all loaded: median 104.2 MB, worst of 3
  runs 120.4 MB. This is the worst case, three full histories.
- First rows with three restored tabs: median 227 ms, worst of 10 launches 232 ms (one tab loads).

The empty window to first frame was 195.6 ms from `main` (median), against 186.2 ms in the last
earlier result of this machine, which is the iteration 3 refs run (+5.0 %); the empty window's idle
footprint was 61.7 MB against 65.4 MB. The scroll frame median stayed at 8.3 ms (p95 8.6 ms, p99
10.8 ms; 0.2 % of 35,824 frames over 16.67 ms). The summary has the diff, speed and frame figures.

**Postponed.** Package I, the investigation of the third window drawing buffer, moved to iteration
5 by the maintainer on 2026-12-10. The upstream discussion had no reply that day. The panel slide
animation was not built, by the maintainer's decision.

**Windows.** Nothing of this iteration has been tried on Windows. CI builds and tests it for x64
and ARM64. Still untried from earlier iterations: close and quit, glyph edges at scaling,
right-to-left text, emoji, display sleep and wake, and that Stop kills the real `git.exe`.

**Open points that matter** (the pull request lists every working choice, none of them asked).

- Nobody has seen the new screens by eye except in the close-out screenshot: the tab bar, the search
  box and count, the dimming, the finder and its icons. The maintainer's demo is the first look.
- The working choices are listed for the maintainer to confirm or change: search matching and
  dimming; tab order, closing and width; the finder's wording, row limits and command list; what is
  saved and when; the three-tabs benchmark worst case.
- The design decisions file says the error page offers "Close and Choose folder"; the product's page
  offers "Retry" and "Open another folder". Neither was changed.
- A settings file that is damaged gives the defaults without a notice (there is no place for one).
- Not explained: the Windows ARM64 `work_tree_diff` fault 0xC0000142 seen in CI before this
  iteration; one failure of `stash_record_port_silence` under heavy load; one hung
  `work_tree_status` test binary; one `hdiutil` failure in the local package step. None was
  reproduced.
- Several `Red:` commits do not compile because the API did not exist yet, and some tests were
  written after the code; the pull request lists them. Code written under the standing exception:
  the pixel painting of the tab bar, the finder and the overlay, `launch` and `wire`, and quit.

