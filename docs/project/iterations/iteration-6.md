# Iteration 6: compare commits, hide and solo, and the keys of the graph

Iteration 6 (the first further feature iteration of milestone 1; version 0.6.0) is for finding and comparing things in a graph of many branches. This page holds its plan and, after it, its outcome report.

*Section names in this text, such as "Iteration 5" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Compare any two commits, show only the branches that matter, move through the graph by keyboard, and see who made a commit by hovering its avatar.

**Demo.** Select two commits in the graph and see one diff from the older to the newer. Hide a branch, or solo it, and see the graph shrink, then bring everything back with "Show all". Hover an avatar and read the author and the co-authors. Move through the graph with J and K and the first and last keys, and through the files of a commit with the arrow keys.

**Go.** Given on 2026-12-15, with the words "go, I will need you to pause at 8pm." The interview was finished and the work packages had been explained. The iteration paused at 20:00 and resumed at 23:03, when the maintainer said "continue". It ran on the branch `iteration/6-selection-hide-solo`, cut from main, with work branches `it6/<name>`, each in its own worktree. The version is 0.6.0, in the workspace `Cargo.toml` only; a release follows only on the maintainer's word. The mockups, drawn before any code, are in [the iteration 6 mockups](../../design/mockup-iteration-6/README.md).

**The split.** On 2026-12-15 the maintainer split the further feature iterations into two ([ADR-0127](../../decisions/adr/0127-number-the-second-further-feature-iteration-0-7-0.md)). Iteration 6, version 0.6.0, holds the graph work and all the building that follows from the design records settled that day, the blame changes included. The second, version 0.7.0, holds: view all files, the diff tab width, copy a selection, zoom, the window's size and position, "Open file" and "Show in Finder", and the "Uncommitted changes" row as the newest end of a multi-selection (pairs and consecutive runs).

**What iteration 6 holds**, with the record of each.

| Feature | Record |
|---|---|
| A diff between two or more selected commits: Cmd/Ctrl-click, Shift-click, one diff from the oldest to the newest by position in the graph | [DES-0137](../../decisions/design/0137-multi-commit-diff-in-milestone-1.md), [DES-0156](../../decisions/design/0156-multi-selection-and-comparison.md) |
| Hide and solo of branches and remotes, with "Show all" | [DES-0138](../../decisions/design/0138-hide-and-solo-branches-in-milestone-1.md), [DES-0154](../../decisions/design/0154-hidden-commit-dialog.md), [ADR-0128](../../decisions/adr/0128-hide-and-solo-with-an-index-of-visible-rows.md) |
| J and K, and the first and last keys | [DES-0139](../../decisions/design/0139-graph-keys-in-milestone-1.md) |
| Avatar hover, co-authors, and the "+1" label chip | [DES-0140](../../decisions/design/0140-author-name-on-avatar-hover-in-milestone-1.md), [DES-0152](../../decisions/design/0152-labels-hover-over-a-plus-chip.md), [DES-0153](../../decisions/design/0153-co-authors-in-tooltip-and-details.md), [ADR-0129](../../decisions/adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md) |
| Arrow keys between the files | [DES-0141](../../decisions/design/0141-arrow-keys-between-files-in-milestone-1.md) |
| The one-column graph's draggable edge and labels column | [DES-0151](../../decisions/design/0151-one-column-graph-edge-and-labels-column.md) |
| A tiny snake for a stash, in both graphs | [DES-0155](../../decisions/design/0155-stash-marker-tiny-snake.md) |
| The graph column grows to 360 for every lane; lanes beyond are clipped and revealed by dragging the edge | [DES-0074](../../decisions/design/0074-open-twelfth-snake-lane.md) |
| Blame bands from the graph lane; gutter default 248 | [DES-0115](../../decisions/design/0115-open-blame-colours-by-commit.md), [DES-0130](../../decisions/design/0130-open-blame-gutter-default-width.md) |
| Divider lines always visible, also in the compact layout; a double click on a graph edge resets the left column only | [DES-0132](../../decisions/design/0132-open-compact-layout-header.md), [DES-0133](../../decisions/design/0133-open-divider-look.md), [DES-0131](../../decisions/design/0131-open-edge-double-click-resets-both.md) |
| Default panels 210 and 330 points | [DES-0148](../../decisions/design/0148-open-default-window-layout.md) |
| A double click on the selected row clears it once | [DES-0078](../../decisions/design/0078-open-double-click-selected-row.md) |

**Decisions of the interview of 2026-12-15.** Recorded in the [design decisions](../../decisions/design/index.md) and the [architecture decisions](../../decisions/index.md) listed above. In short:

- **Multi-selection.** Any selection of two or more shows one diff from the oldest selected commit to the newest, gaps or not, same branch or not; the header names the two ends; no notice and no "consecutive" check. Only commits and stash rows in 0.6.0. An earlier answer of the same day (a combined diff from the parent of the oldest, a notice for gaps) was corrected by the maintainer and is void.
- **Hide and solo.** The hide rule, the places of the controls, "Show all" as a thin row under the filter box while something is hidden, and the dialog on a jump to a hidden commit. Not remembered across launches.
- **Engine.** An index of visible rows over the one table, chosen by the maintainer over the orchestrator's recommendation of reloading ([ADR-0128](../../decisions/adr/0128-hide-and-solo-with-an-index-of-visible-rows.md)). One tracked tooltip drawn by the graph and a separate small reader for co-authors, last 256 results kept ([ADR-0129](../../decisions/adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md)).
- **Mockup choices.** Divider lines at full strength; the existing collapse glyphs kept; icon style B; tooltip style A; the stash as a tiny snake (2c variant D in the one-column graph, 2d panel 6 in the full graph).
- **The open records of 0.5.1** are settled: 0074, 0077, 0078, 0113 to 0116, 0128 to 0136 and 0148. DES-0150 (an AI coding tool beside the terminal) stays open, at the maintainer's word.
- **Benchmark.** Figures are recorded for hide, solo, "Show all" and the memory while branches are hidden; there is no new gate. The three existing gates stay.
- **Staffing.** Opus at high effort writes the index over the table, the multi-selection and the co-author reader, each reviewed by a second Opus. Sonnet writes and reviews the interface packages.

**Readings of the orchestrator, not decisions of the maintainer.** The maintainer's answer "D" for the one-column stash is read as sheet 2c variant D. The turn rule of the mixed stash heads in the full graph (a head looks away from the nearest lane in use; on a tie, even-numbered stashes look left and odd ones right). Tag labels get no Hide or Solo items. The status bar says "N branches hidden". With the left-only reset of a graph edge, the SHA column cannot be reset from an edge. The details of the hidden-commit dialog beyond "keep hidden" and "show all" were still to be confirmed.

**Work packages.** Package 0 is the records: this page, the decision records, the version 0.6.0 and the mockups. The list of the other packages, with the author and the reviewer of each, is part of the explanation the maintainer receives before the go and is added here when the go is given.

**Risks.** The hide and solo engine is the largest rework: about twenty places use the table of rows directly. The tiny snake is soft at 100 % on a Windows screen; the maintainer accepted that and it is judged in the build. The painting of the snake, the divider lines and the tooltips is code the test platform cannot observe (the standing exception of 2026-12-04); the end-of-iteration report lists what used it.

## Iteration 6 outcome

Written on 2026-12-16. The iteration is built and waits for the maintainer's merge; the pull request is not opened by this page. The work ran on the branch `iteration/6-selection-hide-solo`, cut from `main` at `ce21d58`, and was built on small branches `it6/<name>`, each reviewed by a second subagent and merged into the iteration branch by a Haiku subagent. The tip at the benchmark is `0db89f31`. The merge commits below are the first-parent merges of the branch, read from `git log --first-parent ce21d58..0db89f31`. Version 0.6.0 is in the workspace `Cargo.toml`. Nothing is merged into `main`, tagged or released: the maintainer does that, and only on his word. The guide's pictures were **not** taken (see "Not done"). **One flag for the maintainer:** the scroll frame times are worse than in 0.5.1 (see "Frame timing: flagged" below).

**What was built.** The packages, in the order they were merged. "Author / reviewer" is the model of each, from the commits' `Co-Authored-By` lines and the packages' reports.

| Package | What it was | Author / reviewer | Merge |
|---|---|---|---|
| 0 | The decisions of 2026-12-15 recorded, version 0.6.0, the iteration 6 mockups | Opus and Sonnet (records) | `6bba50d` |
| 7 | Default panels 210 and 330, divider lines always visible, blame gutter 248, the edge reset of the left column only, a double click on the selected row clears it once | Sonnet / Sonnet | `242ff4b` |
| 8 | The graph column grows to 360 points for every lane; lanes beyond are clipped; the snake fallback is removed | Sonnet / Sonnet | `1ad91d2` |
| 1 | The index of visible rows over the commit table: the engine of hide and solo | Opus / Opus | `7f53a35` |
| 2 | Core reads: the comparison of two commits, co-authors read from a message, the separate peek reader for hovers | Opus / Opus | `a8870a7` |
| 10 | Blame bands take the colour of the commit's graph lane, grey without a lane. The reviewer fixed one cost defect (the lookup asked again for rows it already had) | Sonnet / Sonnet | `46f899b` |
| 9 | The stash as a tiny snake in both graphs; the one-column graph's draggable edge with its labels column. The reviewer fixed four defects (the commits show the labels' side, the diff's minimum width, the elbow joined to the snake's root, the held line while dragging) | Sonnet / Sonnet | `3ef2a43` |
| 4 | The hide and solo interface: eyes, menus, the hidden row, label chips, the hidden-commit dialog. Seven fixes in review | Sonnet / Sonnet | `ef3de3b` |
| 3 | Selecting several commits and the diff from the oldest to the newest. Five defects fixed in review (selection across a rebuild, a click on a frozen row, a stale anchor, a late answer, the new repository inheriting a selection) | Opus / Opus | `1e08769` |
| 5 | Keys: J and K, first and last row, page keys, and the keys of the three file lists | Sonnet / Sonnet | `0861a87` |
| 6 | Hover tooltips for authors, co-authors and labels, and the Co-authors line of the details panel | Sonnet / Sonnet | `c237da8` |
| 11 (text) | The user guide, the README and the records "As built" for 0.6.0 | Opus (one commit by Sonnet) / Sonnet | `754b1c2` |
| 12 | The benchmark records hide, solo, show all, the memory while branches are hidden and the blame lane lookup | Sonnet / Sonnet | `0db89f3` |

Package 11b, the guide's pictures, is not merged (see below). The counts of defects and fixes in the table are those the packages' authors and reviewers reported to the main agent; they are not counted again from the history. The full test suite passed at every review; it ran 4,623 passed at package 3's review, and the later runs passed in full. The CI of the iteration branch passed on its last merge.

What the user gets:

- **Compare commits.** Cmd/Ctrl-click and Shift-click select several commits; the details panel shows one diff from the oldest selected commit to the newest by position in the graph, with the two ends named ([DES-0137](../../decisions/design/0137-multi-commit-diff-in-milestone-1.md), [DES-0156](../../decisions/design/0156-multi-selection-and-comparison.md)).
- **Hide and solo.** An eye on branches and remotes in the left panel and in the graph's labels, menus with Hide, Solo and "Show all branches", dimmed rows, a "Show all" row under the filter box, "N branches hidden" in the status bar, and a dialog when a jump goes to a hidden commit. Not remembered across launches. Solo hides all the other branches; tags, stashes and HEAD keep their commits shown.
- **Keys.** J and K, first and last row, page keys in the graph; arrow keys through the files of a commit, a stash and the uncommitted changes.
- **Hovers.** A tooltip on an avatar with the author and the co-authors, a "+N" chip for further labels with a tooltip, and a Co-authors line in the details panel.
- **Look and layout.** Default panels 210 and 330 points, divider lines always visible, a graph column that grows to 360 points, a tiny snake for a stash, a one-column graph with a draggable edge and a labels column, blame bands in the colour of the graph lane, a gutter of 248 points.

**Benchmark: official attempt 1 passed all three gates** (the first attempt of three). The run is on commit `0db89f31`, clean working tree, started 2026-12-15 20:05 UTC on the maintainer's Mac (M1 Pro, 16 GB, mains power), dataset `synthetic-100k` (100,000 commits, with the long file), release build; the script waited 0 s; the load average was 3.62 at the start and 3.29 at the end. Summary: [iteration-6/attempt-1-20261215T200551Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6/attempt-1-20261215T200551Z/summary.md).

| Gate | Limit | Iteration 6 | Fix round 0.5.1 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 229 ms, worst of 10 launches 273 ms: PASS | median 217.5, worst 242 |
| Idle memory | under 120 MB | median 79.3 MB, worst of 3 runs 79.4 MB: PASS | median 78.4, worst 79.2 |
| Memory growth after five minutes of scrolling | under 10% | 1.0 % (104.6 MB to 105.7 MB): PASS | 0.8 % (107.0 MB to 107.8 MB) |

Against 0.5.1: the first-rows median is 11.8 ms slower (+5.4 %), the idle memory on the dataset is 0.9 MB higher (+1.2 %). The empty window to first frame is 208.5 ms (0.5.1: 200.4 ms) and the empty window's idle footprint 61.4 MB (61.3 MB).

One earlier run the same night passed the gates too (first rows worst 238 ms, idle memory 79.5 MB, growth -1.7 %). It was **not official**: the main agent had written its log file inside the checkout, so the working tree was not clean. It was discarded and is not committed. It is not counted as an attempt, because no gate was missed. (This is the main agent's account; the discarded run is not in the repository.)

Recorded, not gated (decision of the interview of 2026-12-15), three launches of five repetitions each after one discarded, on the branch `feature/gm-13670-palette`, the one of the 399 local branches that are not checked out whose hide removes the most rows:

| Figure | Median | Min / max |
|---|---|---|
| Hide a branch, call to the frame that shows the new rows | 37.6 ms | 32.9 / 45.9 |
| Solo a branch, to the frame | 39.6 ms | 21.2 / 53.2 |
| Show all after a hide, to the frame | 11.5 ms | 4.5 / 18.6 |
| Show all after a solo, to the frame | 22.4 ms | 7.2 / 33.0 |
| Hide, the call alone | 28.4 ms | 23.8 / 35.4 |
| Solo, the call alone | 31.3 ms | 15.6 / 39.9 |
| Idle memory with a branch soloed (574 branches hidden) | 82.2 MB | 81.9 / 82.3 |
| Lane lookup for the blame bands (one call, 1,538 commits, 100,000 rows) | 9.2 ms | 5.6 / 10.8 |

State plainly: **a hide or a solo call takes about 30 ms in the window, against about 10 ms measured for the engine alone in a test.** At 120 Hz one click costs three to five frames (the frame is 8.3 ms). This is flagged for the maintainer; it is not a gate, and it was not looked into. On this dataset a hide removes 35 rows of 100,000 (0.035 %) and a solo 913 (0.913 %), because most commits are reached by `HEAD` or by a tag, which stay shown: the figures are the cost of working out the rows shown again, not of drawing many fewer rows. The blamed commits of the long file are all on the trunk, so the lane lookup is measured on the easy case; a blame spread over many side branches is not measured.

Other recorded figures, with the figures of iteration 5 where the pattern has them (iteration 5 in brackets): search for a common word settled in a median of 202.2 ms (187.1); three tabs idle used a median of 106.8 MB (106.8), of which one run on the high window-buffer level read 122.9 MB; first rows with restored tabs were 238.7 ms (256.5); the file history on the long file: first entry 49.5 ms (51.0), full list 388.4 ms (382.5), text 51.7 ms (51.7), first blame result 342.7 ms (333.8), complete blame 1,242.6 ms (1,219.1), idle memory with the history open 100.3 MB on the high level (103.3, also on the high level); change on disk to the view 347.2 ms. The scroll frame median stayed at 8.3 ms; p95 and p99 are in "Frame timing: flagged" below.

#### Frame timing: flagged for the maintainer

The process says a clear drop in frame timing from the previous iteration is flagged in the report. **This is that flag.** While scrolling the 100,000-commit history, the frames are slower than in 0.5.1 at the 95th and 99th percentile. It is not a gate and it fails nothing. All figures are from the summaries, one scroll launch each (about 35,000 frames), milliseconds per frame, 120 Hz (one frame is 8.33 ms).

| Scroll frame timing | Iteration 5 (0.5.0) | Fix round 0.5.1 | Iteration 6 (0.6.0) | 0.6.0 against 0.5.1 |
|---|---|---|---|---|
| Frames measured | 34,777 | 35,849 | 35,456 | |
| Median | 8.3 | 8.3 | 8.3 | same |
| p95 | 12.5 | 8.5 | 10.6 | +2.1 (+24.6 %) |
| p99 | 16.6 | 10.8 | 14.6 | +3.8 (+35.0 %) |
| Worst frame | 33.4 | 47.4 | 33.2 | better |
| Frames over 8.33 ms | 53.8 % | 55.8 % | 51.9 % | 3.9 points fewer |
| Frames over 16.67 ms | 0.8 % | 0.1 % | 0.4 % | four times as many |
| First rows of the scroll launch | 280.6 | 210.7 | 248.5 | +37.8 (+17.9 %) |

Read plainly: the median is unchanged and the share of frames over 8.33 ms is lower. But the slow end moved the wrong way: p95 and p99 rose and frames over 16.67 ms (two missed frames at 120 Hz) went from 0.1 % to 0.4 %. 0.6.0 sits between 0.5.0 and 0.5.1: better than iteration 5, worse than the fix round. The scroll launch's first rows (a single launch, not the ten gated ones) were 37.8 ms slower than in 0.5.1, though 32.1 ms faster than in iteration 5.

- It is **one launch** per result. It was not repeated in the official run.
- The discarded, unofficial run the same night (see above) showed the same p95 and p99, 10.6 and 14.6 ms (the main agent's account; that run is not in the repository). Two runs agree, so the drop is probably real and not noise.
- Its cause has **not been looked for.** Nothing was profiled and no change was tried.
- Candidates only, not findings. This iteration added to what the graph does for each frame or row: the per-row check of whether a row is in the multi-selection; the mouse-move and mouse-exit listeners of the tooltip in the graph's measuring canvas (`graph/view/hover.rs`), and the edge-drag listeners (`graph/view/edges.rs`); the right-click handlers on branch label chips; the `ShownRows` adapter between the table and the visible-rows index, used on every row read; the dimming of hidden rows; the blame lane lookup is not on this path (it runs when blame arrives).
- The ten gated first-rows launches moved by +5.4 % only, and the load average at the start of this run (3.6) was lower than at 0.5.1 (5.9) and iteration 5 (5.8), so a busy machine is not an obvious explanation.

Other readings of the summary:

- The idle memory with branches hidden is about 3 MB above the plain idle run (82.2 against 79.3 MB). It was read on the low window-buffer level, as the idle runs were.

**Windows.** Nothing of this iteration was tried on Windows beyond CI. CI (`.github/workflows/ci.yml`) builds, runs the format, clippy and test checks and builds the release for macOS on Apple Silicon, Windows x64 and Windows ARM64; it passed on the iteration branch. It cannot see how anything looks or feels. The Windows-only keys Ctrl+Home and Ctrl+End are only parse-tested.

### Not done

**The guide's pictures (package 11b).** The first attempt was refused by the capture tool's pointer guard, because the pointer rested in the middle of the screen while the maintainer was away; nothing was captured against that guard. On 2026-12-16, on the maintainer's go and with the pointer parked at the bottom-left of the screen, the pictures were taken on the 0.6.0 build: 22 stills, 1 derived crop (`graph-lanes-crop`) and 3 animations (`scroll`, `open-commit-diff` as WebP and GIF, `panels`), 26 pictures in 27 files, of which 3 stills (`compare`, `hide-and-solo`, `one-column-labels`) are new. The 24 placeholders in the README and the guide are replaced. Still not made: the optional `hover-authors` picture (the tooltip with the Author and Co-authors lines), the two spare shots (`about`, which is never published, and `history-diff`), and any picture on Windows. The branch `it6/p11-pictures` is **not merged**.

### Open questions and assumptions for the maintainer

The maintainer answered none of these in the report, except that solo "just hides all the others" (settled during the iteration; DES-0138 and ADR-0128 are corrected); his answers of 2026-12-16 are in "Decided after the report" below, and the Page Up/Down, Home and End question is removed from this list. Each says what was done meanwhile.

*Keys and selection*

- Shift-click replaces the selection with the range from the anchor; Shift+Cmd/Ctrl does not add a range.
- A Cmd/Ctrl- or Shift-click on a row frozen during a refresh does nothing.
- With several commits selected: Copy hash is off, no label chips, and the left panel marks no commit.
- Double-click on the message edge or the compact date edge resets nothing under the left-only rule; a triple click on the selected row ends selected.

*Hide and solo*

- A hide or solo call takes about 30 ms in the window: accept, or look for the difference from the engine's 10 ms? (see the benchmark)
- The scroll frame times are worse than in 0.5.1 (p95 10.6 against 8.5 ms, p99 14.6 against 10.8 ms; see "Frame timing: flagged"): look for the cause before the release, or accept? Meanwhile: nothing was looked at.
- In the finder only "Show all branches" exists (Hide and Solo need a branch to act on).
- Menu icons are muted (the mockup tints Solo green); the label chips sit above the id and parents grid; a partly hidden remote's eye shows open and hides the rest.
- While the hidden-commit dialog is open the finder keys are ignored and About closes it as "Keep hidden".
- A jump to a hidden commit during a frozen rebuild is dropped silently, with no dialog.
- The status bar's commit count includes hidden commits; a branch a hidden remote gets later is shown; commits no ref reaches stay shown.

*The one-column graph and the stash*

- Edge from 44 to 344 points, the diff keeps 316; the strip's existing border is the resting line; labels are at the left of the nodes (the main agent's reading of "expandable to the left"); the stash head there always leans right.
- The stash head's turn rule in the full graph (away from the nearest lane in use; on a tie, even stash numbers left, odd right) is the main agent's reading.
- In the default window a very wide history's graph column is still cut (the 360 points show only in a wider window); a join line to a very far lane paints many clipped quads.
- 1-point lines are not snapped to device pixels at Windows 125 % and 150 %: check in the virtual machine.

*Hovers and co-authors*

- The tooltip names at most 8 co-authors and then "and N more"; the details panel names 30 (the reviewer's choice). The wide layout's author-column avatar has no tooltip; the tooltip does not hide on window blur; an author also named as co-author is listed in both.
- Co-author duplicates: the same name or the same email is one person, so two people sharing a name are merged. Only the email instead?
- A stopped hover read is silent by matching the command text "git cat-file --batch" in the status-bar filter; the uncommitted diff's stopped read then shows its error only in the diff pane. A purpose on the engine event would be cleaner (an engine change).
- A details-panel co-author request made before the repository is open is not retried until the commit is selected again; the peek process lives until the tab closes.

*Blame*

- The lane lookup runs at the start of render (it bends GPUI rule R1; kept to batch the streaming results); the "no lane" grey equals the "Not committed yet" grey; a blame spread over many side branches is not measured.

*Release and method*

- Release builds use `panic = "abort"`, so panic recovery paths are test-only (project-wide).
- Timing-sensitive real-Git tests failed under machine load several times during the iteration and passed alone each time. Stabilise them before or after the release?
- Version mentions left at 0.5.1 for the release step: the README's "current version" and figures, `docs/guide/install.md`, and "Known issues in 0.5.1" in `limits.md`.
- Left for 0.7.0 as decided: view all files, the diff tab width, copy selection, zoom, the window's size and position, Open file and Show in Finder, and the "Uncommitted changes" row as the newest end of a multi-selection.

### Decided after the report

The maintainer answered on 2026-12-16:

- Page Up, Page Down, Home and End in a file list should scroll the open diff: **Yes**. Done on the branch `it6/fix-file-list-page-keys`: the list keeps the keys, and with no diff open they do nothing.
- The hide and solo cost of about 30 ms is accepted.
- The cause of the scroll frame-timing drop is to be looked for before the release.
- The pictures are to be taken before the pull request is merged, on his go. Taken on 2026-12-16 (26 pictures in 27 files, see "Not done").

### Code written under the standing exception

Code the test platform cannot observe (approved 2026-12-04). In each case presence, position and geometry are tested; the look is not.

- The painting of the tiny stash snake (the quarter-arc body and the head) and of the elbow-to-root bridge, as pixels.
- The pixels of the 1-point resting lines, and the one-column edge's hover and held colours.
- The three icon shapes EYE, EYE_CLOSED and SOLO, and the dimming opacities (hidden rows 0.55, hidden chips 0.6).
- The look of the hidden-commit dialog's card.
- The comparison panel's colours and spacing (`compare_view`, `end_line`) and the selection wash colour.
- The tooltip's pixel painting and its placement look.
- The lane band colours of the blame, as pixels.

Also untested: the Windows-only key bindings Ctrl+Home and Ctrl+End run only on Windows (their names are parse-tested); the window blur that hides the tooltip (the test platform reports the window never active); and the focus change in `leave_hidden_file_list` during render.

### Where the method was not kept

Disclosed by the authors and reviewers.

- Package 1: a Red assertion changed in a Green commit; one test written after its code; shallow Reds.
- Package 2: two pieces written in a Green before a test.
- Package 6: two test files written after the Green, checked by mutation in review.
- Package 8: one Red commit for four items.
- Package 9: two Red tests corrected in Green commits.
- Package 12: one Red that failed on errors, not on an assertion; a two-step Green.
- Timing-sensitive real-Git tests that failed under machine load and passed alone: `left_panel_backend_silence`, `stash_record_port_silence`, `load_listing_silence`, `history_uncommitted` (two tests) and `watch_real` (two tests).

### Process notes

The iteration was paused at 20:00 on 2026-12-15 at the maintainer's request and resumed at 23:03, when the maintainer said "continue". The disk filled at 18:42, from the build folders of fifteen worktrees: two packages stopped for minutes and nothing was lost; build folders are now deleted as each package finishes. The first briefs did not say where `cargo` is.
