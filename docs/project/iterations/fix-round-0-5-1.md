# Fix round 0.5.1

The fix round of iteration 5 (version 0.5.1, report of 2026-12-13) fixed and completed the file history, blame and graph work as the maintainer tried it. This page holds its plan and its outcome report, whole, including the section "Where the method was not kept".

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Fix and complete the file history, blame and graph work of iteration 5 as the maintainer
tried it: dividers that can be dragged, collapsible side panels, the snake head of a stash, and four
open points of iteration 5.

**Decisions of 2026-12-12.** The maintainer decided these in a question dialog. The full record is
in the [design decisions](../../decisions/design/index.md).

- Version: this round is 0.5.1. The version lives in the workspace `Cargo.toml` only. Nothing is
  released until the maintainer says so.
- Show blame: from the Diff side of the file history, one click on the box or the label switches to
  the File side with blame on.
- Dividers: the edge of the right details panel is draggable, as the left panel's already is. In the
  file history, the edge between the commit list and the Diff or File view is draggable. In the File
  view, the edge between the blame gutter and the code is draggable. In the graph there are three
  edges: after the branch labels, after the lanes, and the date column.
- Limits: each divider has a minimum and a maximum. A double-click puts it back to its default. In a
  narrow window the panels shrink to fit, and the saved widths are not overwritten.
- Saving: sizes and collapsed states are saved in the settings file, one set for all tabs, and kept
  across restarts.
- Collapsing: a collapsed side panel leaves a thin vertical strip with its name. The right panel's
  strip says "Details" as today. The left panel becomes collapsible too, and its strip says
  "Branches". The strip's arrow is replaced by our own drawing of a window with a side bar.
- Shortcuts: Cmd+B (Ctrl+B on Windows) toggles the left panel. Cmd+Alt+B (Ctrl+Alt+B) toggles the
  right panel. Both are also commands in the finder.
- Stash rows: a stash gets a smaller snake head, called "D2". It is the uncommitted head's shape in
  outline, with a dashed jaw, a forked tongue and two eyes. The uncommitted row keeps its filled head.
- Open points of iteration 5, taken: (a) "File blame" from an uncommitted file opens the history with
  the "Uncommitted changes" row selected, the File side, and blame on. (b) When a block's first line
  scrolls off the top of the blame gutter, the block's author, age and hash stay shown at the top.
  (c) The "Uncommitted changes" row looks like a real row, with a marker and a detail line. (d)
  Focusing the toolbar's search box while a file history is open closes the history.

**Branch and outcome.** The round runs on `iteration/5-fixes`, cut from main at `5065572`, the merge
of pull request 27 on 2026-12-12. Each package works on its own branch `it5f/<name>`. Its outcome is
in "Fix round 0.5.1 outcome" below.

## Fix round 0.5.1 outcome

Written on 2026-12-13. The round is built and waits for the maintainer's merge. It ran on the branch
`iteration/5-fixes`, cut from `main` at `5065572`; every package was built on its own branch
`it5f/<name>`, reviewed by a second subagent and merged into it. The tip before this close-out is
`07859676`. The merge commits below are the first-parent merges of the branch, checked against
`git log --first-parent origin/main..origin/iteration/5-fixes`. Version 0.5.1 is in the workspace
`Cargo.toml` (checked at this tip). It is released only on the maintainer's word, after the merge:
nothing is tagged or published. **Nothing of this round was seen on a screen**: everything was
checked from code and headless tests, and the checklist at the end of this outcome says what to look
at.

**Since then (recorded on 2027-01-01):** pull request 28 was merged into `main` on 2026-12-13 (`45fa4897`). Tag `v0.5.1` is on that commit, and 0.5.1 was published on 2026-12-13 as a pre-release with a macOS Apple Silicon disk image, Windows x64 and ARM64 installers and `SHA256SUMS`. The report below is as written on 2026-12-13, except where a later date is given.

**What was built.** The merges, in order. The "as built" notes are in the
[design decisions](../../decisions/design/index.md) and the [architecture decisions](../../architecture/notes/index.md).

| Package | What it was | Merge |
|---|---|---|
| 2 | "Show blame" works from the Diff side of the file history: one click on the box or on the label switches to the File side with blame on | `e1a65c07` |
| 1 | Version 0.5.1 and the decisions of the round recorded | `67ef1552` |
| 8b | The blame entry stays pinned at the top of the gutter when a block's first line scrolls off; the "Uncommitted changes" row of the history list is a real row (a "WIP" marker and a detail line) | `d94f6abd` |
| 7 | Stash rows of the graph get the lesser snake head "D2": outline, solid crown, dashed jaw, forked tongue, two eyes | `28fe8b20` |
| 8a | "File blame" on an edited file opens on the "Uncommitted changes" row; focusing the toolbar's search box closes an open file history | `d1d08dce` |
| 3 | The shared divider (`shell/divider/`): limits, double-click reset, sizes saved at the end of a drag, shrinking to fit without overwriting; the left panel's edge uses it | `43bf659e` |
| follow-ups | Follow-ups from the reviews: tests of "Show blame", the pinned blame entry takes the mouse, a smoother stash head outline | `7bd3deee` |
| 5 | The history list's edge and the blame gutter's edge are draggable, with limits, reset and saved sizes | `77778bb2` |
| 4 | The right panel's edge on the shared divider; the left panel collapsible to a "Branches" strip; our own side-bar glyph; Cmd/Ctrl+B and Cmd+Alt+B / Ctrl+Alt+B, finder commands and View menu items | `c1a84306` |
| 6 | The graph's column edges show a line under the pointer, reset on a double-click and are saved when a drag ends | `721b0bf4` |
| allocation trim | Icon shapes are built once and reused, and a redraw of the window allocates less than in 0.5.0 | `07859676` |

Package 9 is this close-out (the benchmark result and these documents).

**What the user gets, in short.**

- Dividers can be found and moved. The 6 point strip is invisible at rest; under the pointer a 2
  point line shows in the accent colour at 60 %, and while dragged it is the accent colour at full
  opacity. This is a working choice of the orchestrator, not a decision of the maintainer. Each
  divider has a minimum and a maximum; a double-click puts it back to its default; the size is
  saved when a drag ends, not while it moves; a window too narrow for the saved sizes shows the
  panels narrower and keeps the saved sizes.
- The edges: the left panel's (as before, now on the shared divider), the right panel's, the
  history list's, the blame gutter's, and the graph's column edges (five in the wide layout, three
  in the compact one, which already existed in 0.5.0 but could not be found).
- The left panel collapses to a 28 point "Branches" strip, as the right one does to "Details", with
  our own side-bar glyph. Keys: Cmd+B / Ctrl+B for the left panel, Cmd+Alt+B / Ctrl+Alt+B for the
  right one; both are finder commands and View menu items. The left panel's collapsed state is saved.
- Stash rows have the D2 head. "File blame" on an uncommitted file opens on the "Uncommitted
  changes" row. The blame entry stays pinned at the top of the gutter. The "Uncommitted changes" row
  of the history list is a real row. The toolbar's search box closes an open file history.
- Allocations of one full-window redraw (500 commits, measured by tests in `tests/graph_alloc.rs`,
  wide layout / compact layout): 0.5.0 2641 / 1965; now 2459 / 1784 with the left panel open and
  2230 / 1555 with it collapsed.

**Benchmark: official attempt 1 passed all three gates.** The run is on commit `078596762d`,
working tree clean, on the maintainer's Mac, dataset `synthetic-100k`. Summary:
[iteration-5-fixes/attempt-1-20261213T000406Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md).

| Gate | Limit | Fix round 0.5.1 | Iteration 5 (0.5.0) |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 217 ms, worst of 10 launches 242 ms: PASS | median 251, worst 263 |
| Idle memory | under 120 MB | median 78.4 MB, worst of 3 runs 79.2 MB: PASS | median 80.8, worst 81.4 |
| Memory growth after five minutes of scrolling | under 10% | 0.8 % (107.0 MB to 107.8 MB): PASS | -0.2 % |

The figures of the first and second columns are those of the two summaries; the gate rows are
"Gates" in each. From the table "Compared with the previous result" (previous: iteration 5, attempt
1): first rows (median of the ten gated launches) 250.9 ms to 217.5 ms (-13.3 %); the empty window
to first frame 225.0 ms to 200.4 ms (-10.9 %); idle footprint with the repository 80.8 MB to 78.4 MB
(-3.0 %); empty window idle footprint 63.8 MB to 61.3 MB (-3.9 %); the scroll launch's first rows
280.6 ms to 210.7 ms (-24.9 %); the scroll frame median 8.3 ms and 8.3 ms, p95 12.5 ms to 8.5 ms,
p99 16.6 ms to 10.8 ms. Of 35,849 scroll frames 52 (0.1 %) were over 16.67 ms.

Other recorded figures (not gated): search for a common word ("the") settled in a median of 161.2 ms
(0.5.0: 187.1 ms); first rows with restored tabs 229.9 ms (0.5.0: 256.5 ms); the history list
complete after a median of 388.2 ms (0.5.0: 382.5 ms), the first blame result after 322.9 ms and the
complete blame after 1,223.4 ms (0.5.0: 333.8 and 1,219.1); the file's text after 51.6 ms; change on
disk to the view 316.0 ms; idle processor use with the watcher on 0.00 % of one core.

**Conditions of the run, said plainly.** The load average at the start was 5.92 (5.26 and 3.72 over
the longer spans; at the end 2.82), which is higher than on a quiet machine. Three small leftover
waiting scripts of earlier subagents were alive during the run; they wake every 3 to 10 seconds to
look for a process. That is the orchestrator's observation (seen in the process list just before the
run, gone when checked after it), not recorded in the result files. The script's conditions held
(it waited 0 s) and the run is official. No cause is claimed for any figure. The run was not
repeated. The comparison is one run against one run, both taken under load (load average at the
start 5.76 in 0.5.0, 5.92 now); the faster figures are not shown to be improvements made by this
round.

**Window-buffer level (recorded, not gated).** The three-tab idle footprint is 120.5 MB (median of
three, 120.2 to 120.9) against 106.8 MB in 0.5.0, and the footprint with the history open is 100.5
MB (median; 100.3 to 103.7) against 103.3 MB. The IOSurface columns of the two summaries show:

| Run group | 0.5.0 footprint | 0.5.0 IOSurface, drawables | Now footprint | Now IOSurface, drawables |
|---|---|---|---|---|
| idle, empty window | 63.8 MB | 33.3 MB, 2 (low) | 61.3 MB | 33.3 MB, 2 (low) |
| idle with the repository | 80.8 MB | 33.3 MB, 2 (low) | 78.4 MB | 33.3 MB, 2 (low) |
| idle with three tabs | 106.8 MB | 33.3 MB, 2 (low) | 120.5 MB | 49.9 MB, 3 (high) |
| history open | 103.3 MB | 49.9 MB, 3 (high) | 100.5 MB | 49.9 MB, 3 (high) |

(Footprints are the medians of the group; the IOSurface and drawables are the same in the three runs
of each group in both summaries.) So in this run the three-tab runs, which were on the low level in
0.5.0, were on the high level: all three runs read 49.9 MB and three drawables. The footprint rose
by 13.7 MB (106.8 to 120.5) while the IOSurface rose by 16.6 MB (33.3 to 49.9), one drawable. The
part of the footprint that is not IOSurface was 73.5 MB in 0.5.0 and is 70.6 MB now (120.5 less 49.9
for the median run); the history runs the same way: 53.4 MB (103.3 less 49.9) in 0.5.0 and 50.6 MB
(100.5 less 49.9) now. That is arithmetic on three launches, not a measurement of what the program
uses; it shows that the rise of the three-tab figure is the window buffer level, not more memory
held by the program. The empty-window and with-repository groups were on the low level in both results, and the history runs were on the high level in both. The figures are
recorded, not gated, and the memory gate reads the idle run, which was on the low level. See [the
research note](../../research/gpui-third-drawable.md).

**Windows.** Nothing of this round has been tried on Windows beyond CI. (The maintainer saw the
dark Windows title bar of 0.5.0 on 2026-12-12 and said it looks good.) That includes the stash head
at 100 %, the dividers, the strips, the glyph and Ctrl+Alt+B with an AltGr keyboard.

**Release.** 0.5.1 is released by the maintainer's word after the merge, by pushing the tag (see
"How an iteration runs"). Nothing is tagged.

(So on 2026-12-13. 0.5.1 was released that day, tag `v0.5.1`.)

### Open points for the maintainer (fix round 0.5.1)

**All of these are open. Nobody but the maintainer decides them.** Each was found or chosen during
the round; the round took the conservative choice named in each, and each can be changed.

1. *Should a details panel closed by hand stay closed, and one opened by hand stay open, across
   selection changes and restarts?* Today (rule of 2026-12-10) the manual choice ends at the next
   selection change, so the right panel's collapse is not saved, although decision 5 says collapsed
   states are saved. Yes: the right panel's collapse is saved and kept, and the automatic rule (open
   on a selection, close when nothing is selected) is given up or limited. No: the rule stays and
   the right panel's state is never saved.
2. *Should the one-column graph shown while a diff is open (`graph/view/narrow.rs`) get the D2 stash
   head too?* It keeps the old dashed stash marker. Yes: its marker is a smaller, separate drawing
   and would need its own D2 form. No: the two graphs differ for stashes.
3. *Should the blame gutter's default width (216) grow?* It still cuts author names. A wider default
   changes the saved-size default and the room left for the code in a narrow window.
4. *A double-click on a graph column edge resets both columns that edge moves (so resetting the
   labels edge also returns the lanes to automatic). Keep, or reset only the column on the left?*
   Keep: one action puts every column that edge moves back. Left only: a reset touches one column,
   and the SHA column, which has no edge of its own on its right, could not be reset by an edge.
5. *The compact graph layout has no column header, so its edges are found only by the hover line.*
   Should it get a header or a visible resting mark? Today it has neither.
6. *The divider look is a working choice of the orchestrator:* nothing at rest, a 2 px accent line
   at 60 % under the pointer, full accent while dragged. The alternative is an always-visible line.
   It would change every edge and cost a quad per divider at rest.
7. *With the left panel collapsed the graph stays in the compact layout however wide the centre is,*
   because the layout is chosen as if both panels were open. Should it choose from the room it
   really has? That would switch layout when a panel is collapsed.
8. *On Windows, Ctrl+Alt+B is bound only outside text boxes (AltGr), and it still works while a
   right-click menu is open* (source: the package 4 re-review, a reading of the key contexts, not a
   test). Keep both, or bind it in text boxes too (AltGr+B types a character on
   some keyboards, for example Czech and Slovak), or make it do nothing while a menu is open.
9. *The left panel's control sits at the right end of the filter row and takes 36 px from the filter
   box (134 px left at the panel's minimum width).* Keep, or move it to a row of its own (which costs
   a row of height).
10. *The icon cache holds up to 256 shapes (about 590 KB at worst, 50 to 150 KB in a normal session)
    and nothing frees it when scrolling stops; a frame with more than about 130 icons rebuilds some
    each frame.* Keep, or free it after idle (a timer, against the rule of nothing running at rest),
    or raise the bound.
11. *The stacked letters of the collapsed strips are one element per letter.* About 30 allocations
    per redraw (an estimate, not measured) could be saved by a change that alters what the tests
    read. Do it or not.
12. *A flaky test:* `pause_remembers_a_real_change_for_resume` in
    `gitmedussa-core/tests/watch_real.rs` failed once in a reviewer's full run under load and passed
    alone (25 of 25). Not investigated further.
13. *A stand-in `git --version` test process was once left running for 17 minutes after a test run
    (parent gone).* Not reproduced. A cheap safeguard would be to make the pass-through stand-in
    exit when its parent changes (`examples/history-stand-in-git.rs`). Not done.
14. *The restart test of the history dividers checks the restored sizes through the settings, not by
    drawing the history screen in the second window.* Should it draw the screen? A stronger test
    that costs more to write.

### Where the method was not kept

Plain facts, as reported by the round's packages and the orchestrator:

- The allocation bounds in `tests/graph_alloc.rs` were set from measurement after the code, not as
  a failing test first. (The cache and the icon equality test were written test first; the tests of
  the cache's generations were added after review.)
- Commit `7c40a6fb` is labelled `Test:` and carries a small production change (the boxed click
  listeners are trimmed).
- The finder key-hint test was fixed after a Windows CI failure, not before it (the repository's
  fix is `eebf00a4`: the test reads the keymap so that the Windows context rule is tried on any
  host). The Windows CI then found a real defect: the right-panel key did nothing on the welcome
  screen. It was fixed test first (`2c3c3179` Red, `d077b35a` Green).
- The orchestrator told the maintainer at the start of the round that only the left panel's edge
  was draggable. That was wrong: 0.5.0 already had a draggable right edge and draggable graph column
  edges, hard to find.

### Code written under the standing exception

The exception of 2026-12-04 (code the test platform cannot observe: pixel painting). Taken from the
"as built" notes of this round; where a note does not use the words "standing exception" it says
the look was not seen or not observable, and that is what is listed. Geometry that feeds the
painting (sizes, positions, colours, which quad is painted) was tested.

- The stash head's painting (outline, crown, dashed jaw, tongue, eyes): "Painting is not observable
  on the test platform" ([DES-0112](../../decisions/design/0112-stash-rows-lesser-snake-head.md) and its [as-built note](../../design/notes/stash-head-d2.md)).
- The divider line (hover and held) of the shared divider and the side panels' strips: not seen by
  eye (package 4 note; its look is tested headless only).
- The graph's column edges' line (package 6 note: "Not observable on the test platform (the
  standing exception): how the line looks on a screen").
- The side-bar glyph and the strips' stacked letters (package 4 note: not seen by eye).
- The pinned blame entry's look, its 1 px line under it (package 8b note: "not seen on a screen").
- The "Uncommitted changes" row's WIP marker (package 8b note; its look was not seen).
- `paint_path` of the cached path in `shell/left_panel/icons.rs` (allocation trim note, which names
  it as painted under the standing exception).

### Visual checklist for the maintainer

Nothing in this round was seen on a screen. To look at:

- The stash head at the Mac's 2x and on Windows at 100 % (and 125 %): the outline is crisp, three
  separate dashes show in the jaw, the tongue is not cut by the row above, the lane line leaves the
  chin without a gap.
- The divider line on every edge: the left panel, the right panel, the history list, the blame
  gutter, and the graph's columns in the wide and in the compact layout. It is centred on the edge,
  follows it while dragging and is visible against the rows.
- A double-click on each edge puts it back to its default.
- The side-bar glyph (left panel: bar near the left; right panel: bar near the right) and the two
  strips with their stacked letters ("Branches", "Details").
- The left control in the filter row, and how much of the filter box is left at the minimum width.
- The pinned blame entry over a long block, and how it slides out at the next block.
- The WIP marker of the "Uncommitted changes" row in the history list.
- "Show blame" from the Diff side of a file history.
- The shortcuts on both systems, including Ctrl+Alt+B with an AltGr keyboard on Windows.
- Sizes and the collapsed left panel kept across a restart.
- The icons look as before (they are now cached).

**Not verified.** Anything on Windows beyond CI; everything above by eye; "File blame" on an
uncommitted file and the search box closing the history were tested headless only.

