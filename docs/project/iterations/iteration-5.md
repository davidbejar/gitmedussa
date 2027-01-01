# Iteration 5: file history and blame

Iteration 5 (file history and blame; version 0.5.0, report of 2026-12-12) answers "when was this introduced, and by whom". This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Answer "when was this introduced, and by whom".

**Demo.** Pick a file and see its history. Open blame and see, for each line, the commit and author
that last changed it, and jump from there to the commit.

**Mockup screen.** History.

**Go.** The maintainer gave the go on 2026-12-11. The iteration runs on the branch
`iteration/5-history-blame`, cut from main at `4e359d3`. Work branches are `it5/<name>`, each in
its own worktree. The version is 0.5.0, in the workspace `Cargo.toml` only; a release follows only on
the maintainer's word. The mockup is [History.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html).

**Decisions of the interview of 2026-12-11.** Recorded in the
[design decisions](../../decisions/design/index.md) and the
[architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-11-interview-for-iteration-5-file-history-and-blame).
In short:

- Ways in: a "History" button in the diff header, an icon on changed-file rows, and a right-click
  menu with "File history", "File blame" and "Copy file path". The finder stays as it is.
- History starts at the commit the user came from and goes back, following renames. A line "Show N
  later commits" adds the later commits of the checked-out branch above. One "Uncommitted changes"
  row at the top when the file differs from HEAD.
- "Show in graph" closes the history and selects the commit in the graph. No syntax colours. The Diff
  view is the product's own, with its options.
- Blame is plain by default, with two switches, "Detect moved lines" and "Detect copied lines", off
  at every start. The history screen always opens in Diff view; "File blame" opens File view with
  blame on. Large and binary files follow the diff view's limit; blame can be stopped.
- The Windows title bar is forced dark by a Windows call. A settings file that cannot be read is kept
  as a backup with a notice. The finder shows `~` for the home folder. The caret of an empty text box
  is drawn before the placeholder.
- Benchmark: history and blame figures are recorded, not gated; the window-buffer memory is
  reported beside the footprint. The three existing gates stay the only gates.
- Not in this iteration: recents counting the open tabs, and the third window buffer.

**Work packages** (author; reviewer). The models, efforts and the merges by Haiku at low effort are
the main agent's plan as explained to the maintainer before the go, not separate decisions.

| Package | Author | Reviewer |
|---|---|---|
| 1. Documents and version | Sonnet, medium | Sonnet, medium |
| 2. File history in the core: two streamed git runs and their parser | Sonnet, high | Opus, high |
| 3. Blame in the core: streamed `git blame --incremental`, the two detection switches, partial results, stop | Sonnet, high | Opus, high |
| 4. The file on disk: data for the "Uncommitted changes" row, kept current by the automatic refresh | Sonnet, high | Sonnet, high |
| 5. History screen: header, commit list, Diff view, right panel, close, "Show in graph" | Sonnet, high | Sonnet, high |
| 6. File view and blame gutter | Sonnet, high | Sonnet, high |
| 7. History button in the diff header and the row icon | Sonnet, medium | Sonnet, medium |
| 8. Right-click file menu | Sonnet, high | Sonnet, high |
| 9. Dark Windows title bar | Sonnet, high | Opus, high |
| 10. Unreadable settings file kept as a backup, with a notice | Sonnet, high | Sonnet, high |
| 11. Finder paths with `~`, caret before the placeholder | Sonnet, medium | Sonnet, medium |
| 12. Benchmark: dataset with a long file, history and blame figures, window-buffer memory | Sonnet, high | Sonnet, high |
| 13. Close-out | Sonnet, medium | Sonnet, medium |

Package I (the third window drawing buffer) was moved here from iteration 4 on 2026-12-10
("Postpone it to iteration 5, hopefully by then there's something in the discussion, otherwise we
reconsider between options 1, 2 and 3, or others"). On 2026-12-11 the maintainer postponed it again:
it is not in this iteration. The upstream discussion (zed-industries/zed, discussion 68093) had no
reply on 2026-12-11. The clause "look at the discussion again when the review iterations are
planned" is from the text of the option the maintainer chose, "Postpone again, not in iteration
5"; the same option adds that the benchmark reports the window-buffer memory beside the footprint.

**Risks.** Blame on a long file with a long history is slow in Git itself; the view must show
partial results while it waits.

## Iteration 5 outcome

Written on 2026-12-12. The iteration is built and waits for the maintainer's merge. The work ran
on the branch `iteration/5-history-blame`, cut from `main` at `4e359d3`; every package was built on
its own branch `it5/<name>`, reviewed by a second subagent and merged into it by a Haiku subagent
at low effort. The tip before this close-out is `85df4864`. The merge commits below are the
first-parent merges of the branch, checked against `git log --first-parent 4e359d3..85df4864`. The
pull request carries the tables of subagents and of working choices. Version 0.5.0 is in the
workspace `Cargo.toml`. It is released only on the maintainer's word, after the merge: nothing is
tagged or published.

**Since then (recorded on 2027-01-01):** pull request 27 was merged into `main` on 2026-12-12 (`50655723`). Tag `v0.5.0` is on that commit, and 0.5.0 was published on 2026-12-12 as a pre-release with a macOS Apple Silicon disk image, Windows x64 and ARM64 installers and `SHA256SUMS`. The report below is as written on 2026-12-12, except where a later date is given.

**What was built.** The merges, in order.

| Package | What it was | Merge |
|---|---|---|
| 1 | Version 0.5.0, the interview decisions recorded, the 0.4.1 records corrected | `6683906` |
| 11 | The finder shows the home folder as `~` in repository paths; the caret of an empty focused text box stands before the placeholder | `296d124` |
| 10 | A settings file that cannot be read is moved aside as a backup and a notice is shown | `ccf6725` |
| 9 | The native Windows title bar is forced dark and coloured to match the app | `36e9604` |
| 12 (A) | The benchmark dataset gains a long file with a rename; the window-buffer memory is recorded beside the footprint | `e8458d2` |
| 3 | Blame in the core: `git blame --incremental` read as it arrives, at a commit or for the file on disk, the two switches, stop | `fc7aad3` |
| 2 | The history of one file in the core: earlier and later commits, renames followed | `e339d78` |
| 5 | The file history screen: list, strip, Diff view, "Show N later commits", "Show in graph" | `fe90cfd` |
| 7 | The "History" button in the diff header and the history icon on changed-file rows | `10617e8` |
| 6 | The File view with the blame gutter and its two switches | `8921c1d` |
| 4 | The "Uncommitted changes" row, following the automatic refresh, with an uncommitted rename shown under its new name | `ebb2df6` |
| steadier tests | Tests that depended on machine speed made steady; a stalled read being replaced is tested on all three systems | `390dc4e` |
| 8 | The right-click menu on a file: "File history", "File blame", "Copy file path" | `dde32d3` |
| 12 (B) | The benchmark records the file history and the blame: five figures, recorded and not gated | `85df486` |

Package 13 is this close-out.

What the user gets:

- **The file history screen.** It takes the place of the graph. The list starts at the commit the
  user came from and goes back in time, following renames. When the file has later commits on the
  checked-out branch, a line "Show N later commits" at the top adds them above. The right side has
  a Diff view (the product's own, with its option bar) and a File view (the file as lines, with a
  blame gutter and two switches, "Detect moved lines" and "Detect copied lines", both off at every
  start). One "Uncommitted changes" row stands at the top when the file differs from the checked-out
  commit; it follows the automatic refresh, and an uncommitted rename shows under its new name.
  "Show in graph" closes the screen and selects the commit in the graph. Escape and the X close it.
- **Three ways in.** The "History" button in the header of the diff view; an icon that appears on a
  changed-file row under the pointer; and a right-click menu on files with "File history", "File
  blame" and "Copy file path". The menu's "File blame" opens the File view with blame on.
- **The Windows title bar** is the system's own, forced dark.
- **The leftovers.** A settings file that cannot be read is kept aside as a backup, with a notice
  (up to five backups are kept; see the [settings file](../../development/settings-file.md#a-file-that-cannot-be-used)). The
  finder shows `~` for the home folder. The caret stands before the placeholder of an empty box.
  Tests that depended on machine speed were made steady.

**Benchmark: official attempt 1 passed all three gates** (the first attempt of three). The run is
on commit `85df4864`, clean working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power),
dataset `synthetic-100k` (100,000 commits, with the long file), release build. The script waited 0 s
for its conditions; the load average was 5.76 at the start and 2.72 at the end. Summary:
[iteration-5/attempt-1-20261212T025544Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md).

| Gate | Limit | Iteration 5 | Fix round (0.4.1) |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 251 ms, worst of 10 launches 263 ms: PASS | median 250, worst 279 |
| Idle memory | under 120 MB | median 80.8 MB, worst of 3 runs 81.4 MB: PASS | median 94.5, worst 94.8 |
| Memory growth after five minutes of scrolling | under 10% | -0.2 % (105.7 MB to 105.5 MB): PASS | 2.5 % |

Recorded, not gated (decision 13 of 2026-12-11), on the dataset's long file `src/graph/layout.rs`
(4,985 lines; 2,040 entries in its history across the rename), three launches each:

| Figure | Median |
|---|---|
| First history entry | 51.0 ms |
| Full history list | 382.5 ms |
| Text of the file | 51.7 ms |
| First blame result | 333.8 ms (includes the product's own wait of 200 ms before a blame starts) |
| Complete blame | 1,219.1 ms (the slowest launch 1,408.8 ms) |
| Idle memory with the history open | 103.3 MB (102.9 to 106.7) |

The 103.3 MB was read on the high window-buffer level: three window drawables, 49.9 MB of IOSurface.
Every other idle run of this result was on the low level (two drawables, 33.3 MB). The figure is
therefore not comparable with the 80.8 MB of the idle gate, which was on the low level. One
drawable is about 16.6 MB (49.9 less 33.3), so, arithmetic only: the history itself costs about 6
MB on top of the 80.8 MB plus one drawable. That is arithmetic on three launches, not a
measurement of the history's own memory. See [the research note](../../research/gpui-third-drawable.md).
The blame is measured after the history list is complete, so git's caches are warm and the blame
runs alone; the menu's "File blame" starts both at once.

Other recorded figures: search for a common word ("the") settled in a median of 187.1 ms (fix
round 151.6 ms); three tabs idle used a median of 106.8 MB; first rows with restored tabs were
256.5 ms (fix round 215.4 ms). The empty window to first frame was 225.0 ms (fix round 226.0 ms).
The scroll frame median stayed at 8.3 ms, p95 12.5 ms (fix round 10.6 ms), p99 16.6 ms.

Read honestly from the comparison table of the summary:

- The single scroll launch's first rows were 280.6 ms against 209.2 ms in 0.4.1. That is one
  launch and not a gate. The ten gated first-rows launches are unchanged (median 250.9 ms against
  250.2 ms). The run was not repeated.
- The scroll frame p95 is 12.5 ms against 10.6 ms. Frame timing is recorded and never gated.
- The machine was loaded while the run went: the load average was 5.76 at the start (it is in the
  run conditions). A possible reason for the load, not established and not checked against this run: a
  leftover test run of the analysis script of a review (a Python job, which the script's wait for
  quiet conditions does not see). No cause is claimed for the slower scroll launch or the higher
  p95.
- The idle memory on the dataset is 80.8 MB against 94.5 MB in 0.4.1. This is consistent with the
  window-buffer level: every idle run of this result was on the low level. The 0.4.1 result did not
  record the level; the fix round outcome above reads its idle runs as the high level, which is an
  inference. So the difference is not shown to come from the program.

**Postponed.** Package I, the third window drawing buffer, by the maintainer's decision 12 of
2026-12-11 ("Postpone again, not in iteration 5"). The benchmark now reports the window-buffer
memory beside the footprint, which it did not before. Recents that count the open tabs: not in
this iteration (decision 11). Both stay in the table of open points at the end of this document.

**Windows.** Nothing of this iteration has been tried on Windows beyond CI, which builds and tests
x64 and ARM64. That includes the dark title bar and the stop of `git` processes on closing.

**Release.** 0.5.0 is released by the maintainer's word after the merge, by pushing the tag (see
"How an iteration runs"). Nothing is tagged.

(So on 2026-12-12. 0.5.0 was released that day, tag `v0.5.0`.)

### Open points for the maintainer

Collected from the as-built sections and the packages' reports. Each pointer holds the full
text. The differences from the mockup are listed in full in the same sections. The main ones are:
in package 5, the strip has no +/- counts, the close button is a character, the footers are 54 px
list items and the header is a row of two halves; in package 6, the system's monospace font
(Menlo, Consolas) in place of the mockup's JetBrains Mono, the hover on a whole block, lines cut at
4,096 bytes with a marker, and the delays of 200 ms and 1 s before a blame starts. **Nothing here was asked of the maintainer**, except where a decision is named: every point
is a working choice of a package author, or a fact found on the way, and each can be changed.

*1. Almost nothing of this iteration was seen on screen.* Every look was checked from code and
tests. The history screen on the File side, with the blame gutter and the two switches, was first seen in
a README screenshot of 2026-12-12 (taken by a subagent, and looked at by it and by a reviewer, not
by the maintainer); the main window was retaken in the same round. Still unseen by anyone: the Diff side of the history, "Show N later commits", "Renamed to
...", the right-click menu, the hover icon, the History button, and everything on Windows. A list to
try by eye:

- The history screen: the list, the strip, the two stacked headers (the strip and the diff view's
  own file header), "Show N later commits", the "Uncommitted changes" row and its strip text, and
  "Renamed to ...". What the reviewer of the screenshot noticed in the History list: the "Uncommitted
  changes" row reads as a bare heading with much padding and no detail.
- The File view: the gutter widths, the band colours, the 1 px line between blocks, the strip with
  the two switches above the text, and the hover. What the reviewer noticed in the screenshot: the
  gutter's ages ("6y ago") read differently from the graph's wording ("5 years ago") for the same
  dates (a rounding difference); and author names are cut in the gutter ("Ines Marqu...").
- The menu: its look, the highlighted row, no icons and no "⌥⌘C" hint against the mockup.
- The row icon covering the line-count badge on hover, and the clock icon, which is drawn in code.
- On Windows: the dark title bar (any white flash at start; the colours), `~\` in the finder,
  Ctrl-click and right-click.

*2. Choices about what the screens do* ([design decisions, package 5](../../design/notes/file-history-screen.md),
[package 6](../../design/notes/file-view-and-blame.md),
[package 4](../../design/notes/history-uncommitted-row.md)):

- **Typing in the toolbar's search box while the history is open** filters the graph underneath,
  which is hidden, so nothing shows the result. Should focusing the search close the history? Open.
- **"File blame" on an uncommitted file** opens with the checked-out commit selected, not the
  "Uncommitted changes" row. The blame shown is the committed file's, and no line says "Not
  committed yet" until the top row is clicked. Decision 2 was followed literally; decision 3
  suggests the file on disk. One small step would select the uncommitted row when the menu was
  opened from an uncommitted file.
- **After a switch change** the gutter is cleared and refilled as results arrive (decision 7 as
  worded). The alternative, to keep the old gutter until the new run is complete, is recorded in
  the package 6 section; it was the first version and the review changed it.
- **"Detect copied lines" implies "Detect moved lines"** (git's own rule): the moved switch shows
  checked and disabled meanwhile.
- **The blame strip sits above the text,** not in the header, because it overlapped the Diff / File
  switch.
- **A deleted file's row** says "File deleted" and shows no text. The alternative is the file as it
  was before.
- **The gutter entry shows only at the first line of a block** (as in the mockup), so a long block
  can fill the screen with no attribution. Pinning it is about 20 lines.
- **Band colour comes from the commit id,** not from the graph's lane colour as in the mockup.
- **Clicking a blame switch moves the keyboard to the text;** a click on a commit row gives it back
  to the list. Reported by the File view's reviewer, not confirmed from the code in the close-out
  review; to try by eye.
- **An uncommitted rename:** the History button, the icon and the menu ask the history under the
  OLD name; the row compares the old file with the file on disk under the new name. Git decides
  what counts as a rename. A file renamed after the start commit has no row.
- **History screen:** all rows are kept in memory (15.8 MB for 100,000 rows); a failed run for later
  commits shows nothing, no line and no error.
- **Silent gaps of the "Uncommitted changes" row:** a file past the panel's 1,000-entry limit; a
  file whose only change a clean filter hides; and a row that says nothing differs (a staged change
  undone on disk; `git rm --cached` with the file left).
- **The MD5 button on the uncommitted row** answers "not available", as in the graph's diff of
  uncommitted files. The row's diff is read again in the background while the File side is shown
  (an accepted small cost).
- **The menu** ([package 8](../../design/notes/file-context-menu.md)):
  there is a one-frame window in which a refresh can make the menu open for the row now at that
  position; a staged copy asks the history of its source; conflicts "added by us", "both added" and
  "deleted by them" have the items on and the other three have them off; there is no keyboard way to
  open it; stash rows have history and blame off; the menu works while a history is open and
  replaces it. A name that is not UTF-8 turns "Copy file path" off; names are copied unquoted;
  Ctrl-click on a Mac opens the menu (read in the framework's source, not tried).

*3. Choices in the core* ([architecture decisions, package 2](../../architecture/notes/file-history-runs.md),
[package 3](../../architecture/notes/blame-core.md)):

- **History:** a merge is a row only when it changed the file against its first parent; renames are
  followed forwards for later commits at one extra `git` run per move (cap 32; renames on side
  branches are not followed); copies are rows; names with a colon are refused on Windows. Merge rows are the maintainer's to
  drop (the package 2 section says how). `core.precomposeUnicode` was verified by one manual try;
  `--no-follow` since 2.31 is read from the source only.
- **Blame:** `.mailmap` is applied to names (git does it and it cannot be switched off); during a
  merge the work-tree blame credits the merged branch; `--no-ignore-revs-file` is always passed. A file new on the merged branch is reported as not in
  HEAD; a file converted by a filter or a working-tree encoding is refused.
- **Not verified on git 2.31.0,** the oldest Git the product supports ([minimum Git
  version](../../decisions/adr/0089-require-git-2-31-0.md)): everything of the history
  and the blame was run on git 2.54 only. The documents say which options are read from the Git
  source at v2.31.0 and which only assumed.

*4. The leftovers* ([settings file](../../development/settings-file.md#a-file-that-cannot-be-used),
[title bar](../../decisions/adr/0111-force-the-native-windows-title-bar-dark.md)):

- **Settings backup:** at most five backups are kept; a second running instance saves nothing.
- **Finder:** `~\` on Windows. **Caret:** a 3 px inset in an empty box.
- **Windows title bar:** the colours are a working choice (the tab strip's colour and the primary
  text colour; the caption and text colours replace the user's "Show accent colour on title bars"
  setting and may remove the difference between an active and an inactive window; on Windows 10
  before build 18985 the colour calls fail quietly and the bar may stay light). A white flash at start is possible, because GPUI shows the window before the call
  runs; a follow-up would be to show the window only after the first frame. On a Mac in light mode
  the native bar does not match. Nothing of it was seen on Windows.

*5. Found on the way, older than iteration 5* (reported by the packages' authors; not in the
decisions documents, so not checked again by the close-out except where noted):

- The stall timer of a git reader starts when the process is created. On a slow Windows machine a
  held-down arrow key can keep killing fresh readers until the key is released (commit details and
  the diff share the design).
- A load whose branch list takes over 250 ms to arrive shows no stashes until the next refresh
  (the 250 ms wait is documented in `crates/README.md`).
- Six wall-clock bounds remain in core unit tests (`details/compute_tests.rs:158`,
  `diff/words.rs:609`, `file_log/pump.rs:179`, `diff/aligned.rs:478`, `diff/pairing.rs:572`,
  `diff/inline.rs:378`) and one in `gitmedussa-core/tests/file_log.rs:786-792`. The close-out
  checked that these lines hold such bounds at this tip.

*6. The benchmark* ([benchmark document](../../benchmarks/README.md#file-history-and-blame-recorded-not-gated)):

- The scroll start may be worth watching in the next official run: its first rows were 280.6 ms
  against 209.2 ms in 0.4.1 and its frame p95 12.5 ms against 10.6 ms, in a run made on a loaded
  machine and not repeated (see above).
- There is no warm-up launch for the history scenario, so the first of its three launches may be
  the coldest.
- The first blame figure includes the product's 200 ms settle.
- The memory with the history open is on the high window-buffer level (see above).
- The dataset's head changed against iteration 4 (the long file was added) with the graph
  unchanged. The dataset's pack could be repacked from 127 to 51 MiB; that was reported by the
  package's author and is not done or recorded elsewhere.
- The synthetic blame is easier than a real file measured earlier on another repository (13,462
  lines, 2,815 commits, 3.1 s plain, 13.7 s with copy detection; see the
  [architecture decisions](../../decisions/adr/0109-stream-blame-with-git-blame-incremental.md)).
  The synthetic file is 4,985 lines and its blame took 1.2 s. The ratio is not quoted here because
  the documents do not hold the comparison.

*7. Method.*

- **Test-first was not followed in places.** Taken from the packages' reports as passed on to the
  close-out; the decisions documents do not list them, so the pull request's tables are the place
  to check: the history screen's first view commit; the stop paths of packages 4 and 6, written
  before their tests; several tests that passed at once as characterization tests; intermediate
  commits of package 4 that fail the lint check.
- **Code written under the standing exception** (approved 2026-12-04): the pixel painting of the
  history list, the strip, the File view body, the menu and the row icon; and the installation of
  the Windows title bar.

*8. Not verified.* Anything on Windows beyond CI (CI builds and tests x64 and ARM64). The history
and the blame on git 2.31.0 (see 3). Most of it by eye (see 1: only the File side with blame was seen, in a screenshot).

*9. Housekeeping left to the maintainer* (found by the main agent, not in the repository): old
iteration 4 worktrees and their build output (about 55 GB) under `.worktrees/`; old dataset cache
folders; about 70 temporary folders left by an older test fixture on 7 December in the system
temporary folder; the untracked `docs/.Rhistory`.

