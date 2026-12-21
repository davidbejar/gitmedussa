# Fix round 0.6.1

The fix round of iteration 6 (version 0.6.1, report of 2026-12-21) is **built and benchmarked, and waits for the maintainer's merge**. It is not released. This page holds its scope as the maintainer decided it, what each item became, and its outcome report.

*Section names in this text, such as "Iteration 6", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Fix the faults the maintainer found when trying 0.6.0 by hand on 2026-12-16, close the open questions of [Iteration 6](iteration-6.md) that he decided on 2026-12-21, and make the benchmark's scroll figures steadier.

**Decisions of 2026-12-16 and 2026-12-21.** The maintainer decided these in conversation and in the question dialog. The full record is in [ADR-0130](../../decisions/adr/0130-fix-round-0-6-1-and-its-scope.md) and the records it links. After each item: what it became (the "as built" notes are in the records named).

- Version: this round is 0.6.1 (decided 2026-12-16). Nothing is released until the maintainer says so. **Built:** the workspace version is 0.6.1.
- **A right-click menu on a commit row** with Hide and Solo for the branches at that commit (2026-12-16: "ok, put this then into 0.6.1 fixes round"; [DES-0157](../../decisions/design/0157-right-click-menu-on-a-commit-row.md)). With several branches on the commit: a flat list, one `Hide <branch>` and one `Solo <branch>` line per branch, for up to four branches; with five or more, one line per branch that opens a submenu with Hide and Solo. Then "Show all". On a row with no branch the menu opens with the same shape: Hide and Solo greyed out, the line "This commit has no branch", and "Show all" active only when something is hidden. **Built** (package P1, [DES-0157](../../decisions/design/0157-right-click-menu-on-a-commit-row.md) "As built"), as decided: flat up to four branches, a submenu per branch from five, on every commit row of the three graph layouts.
- **Details panel, commit with no branch:** a dimmed eye and viewfinder stay where the label chips normally are, with the tooltip "This commit has no branch" ([DES-0158](../../decisions/design/0158-details-panel-commit-with-no-branch.md)). **Built** (P2). The "Co-authors" label below was fixed in the same package.
- **Two faults new in 0.6.0, fixed in 0.6.1:** the column line drawn through the summary ("1 unstaged") of the "Uncommitted changes" row in the wide layout, and the faint closed-eye icon on a hidden branch's row in the branches panel. **Both fixed:** the column lines leave a gap in front of the summary of that row (P3); the closed eye takes the text colour and the hidden row's selection and hover are full strength (P4).
- **Cut labels in the Branch/tag column:** a long name is cut in the middle, so that the start and the ending both stay readable, for example "origin/…hide-solo" ([DES-0159](../../decisions/design/0159-cut-long-labels-in-the-middle.md)). **Built** (P3), by an estimate of the width, not a measurement of the text.
- **The "Co-authors" label** that wraps into "Co-" and "authors" in the details panel: **fixed** (P2: the label column is 76 points wide).
- **Stash snake heads over the dashed line** of the "Uncommitted changes" row in the one-column graph: fixed. Whether this fault is older than 0.6.0 is not settled. **Fixed** (P3).
- **Two older faults:** the ahead and behind counts clipped at the branches panel's right edge, and the fuzzy finder listing stashes under "BRANCHES". **Both fixed** (P4): the counts no longer clip, and the finder has its own group "STASHES" right after BRANCHES.
- **Status bar commit count** while branches are hidden: "shown of total", for example "1,240 of 100,000 commits"; with nothing hidden it stays as today ([DES-0160](../../decisions/design/0160-status-bar-count-shown-of-total.md)). **Built** (P5), worded "X of N commits loaded".
- **Benchmark method:** a run keeps the 300-second scroll launch, which still decides the growth gate, and adds five scroll launches of 90 seconds, whose median gives the frame-timing figures ([ADR-0131](../../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)). The maintainer chose this shape on 2026-12-21 from three offered; frame timing stays a flagged figure, not a gate. **Built** (P6) and used in the benchmark of this round; the text of [how an iteration runs](../iteration-process.md) describes it.
- **Screenshot rig and guide pictures:** the rig's `narrow-edge` command, which fails on a real window, is fixed as part of retaking the pictures. **The cause**, found on 2026-12-21 (the decision said "its events are sent at once", which was not the cause): the press landed on a stale frame, because a real window hit-tests a pointer event against the last frame it drew, and it draws only at the next tick of the display. **Fixed** in the example (P7a). The `screenshot_scenes` test failure in release builds gets a short, bounded look and stays recorded if the cause is not found quickly. **Found:** GPUI records test selectors only in debug builds, so the 13 window tests are now ignored in release builds and run in the debug profile, as CI does. The guide pictures are retaken after the interface changes (package P7b; see the outcome); the maintainer gave permission for this retake on 2026-12-21 (the application window only, with the start of the status-bar path redacted).
- **Idle memory** (+2.5 MB on 2026-12-16 against 2026-12-15): not investigated unless it is seen again.
- **The other open questions** of the outcome of iteration 6 move to the interview of iteration 7 (version 0.7.0). None is answered here.

## Fix round 0.6.1 outcome

Written on 2026-12-21. The round is built and benchmarked and waits for the maintainer's merge; the pull request that ends the round is for the maintainer to merge. **Nothing is merged into `main`, tagged or released**: the maintainer does that, and only on his word. The work ran on the branch `iteration/6.1-fixes`, cut from `main` after the merge of pull requests 36 and 37, and was built on small branches `it61/<name>`, each reviewed by a second subagent that did not write it and merged into the iteration branch. The tip before this close-out is `a4c79f4f`. Version 0.6.1 is in the workspace `Cargo.toml`. The scope was recorded before the round in pull requests 36 and 37 (merged by the maintainer on 2026-12-21).

### What was built

"Writer; reviewer" is the model and effort of each, from the packages' reports.

| Package | What it became | Writer; reviewer |
|---|---|---|
| P1 | The right-click menu on a commit row, with submenus in the overlay menu ([DES-0157](../../decisions/design/0157-right-click-menu-on-a-commit-row.md)) | Opus, high; Opus, high |
| P2 | The details panel: dimmed eye and viewfinder for a commit with no branch, the "Co-authors" label on one line ([DES-0158](../../decisions/design/0158-details-panel-commit-with-no-branch.md)) | Sonnet, medium; Sonnet, medium |
| P3 | The graph faults: the column lines and the "Uncommitted changes" row, the stash heads in the one-column graph, labels cut in the middle ([DES-0159](../../decisions/design/0159-cut-long-labels-in-the-middle.md)) | Sonnet, high; Sonnet, high |
| P4 | The left panel and the finder: the faint closed eye, the clipped ahead and behind counts, the stashes group of the finder | Sonnet, medium; Sonnet, medium (documents only corrected) |
| P5 | The status bar count, shown of total ([DES-0160](../../decisions/design/0160-status-bar-count-shown-of-total.md)) | Sonnet, medium; Sonnet, medium |
| P6 | The benchmark's five 90-second scroll launches ([ADR-0131](../../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)) | Sonnet, high; Sonnet, high |
| P7a | The screenshot rig: `narrow-edge` on a real window, the release-build tests ([ADR-0130](../../decisions/adr/0130-fix-round-0-6-1-and-its-scope.md) "As built") | Sonnet, high; Sonnet, medium |
| P7b | The guide's text for the round and the screenshot rig's four new shots; the pictures were taken afterwards (P7c, see below) | Sonnet, high; Sonnet, medium |
| P8a | Version 0.6.1 and the current-version mentions | Sonnet, low; Haiku, medium |
| P8b | These records and the benchmark results | Sonnet, medium; Sonnet (independent review of this package) |

**The guide's pictures (P7b, then P7c): taken on 2026-12-21, after the maintainer parked the pointer.** The text and the rig were built and reviewed first (the right-click menu on a commit, the cut labels, the status bar count, the keys; the four new shots `row-menu`, `row-menu-submenu`, `row-menu-no-branch` and `details-no-branch`). An earlier attempt the same day made no picture, because the capture tool's pointer guard refused while the pointer rested over the window ("the pointer stayed over the window (or came back) for 30 seconds"). With the pointer parked at the screen's corner the guard let every picture through. The run made the 26 stills and the derived `graph-lanes-crop`: 20 were retaken (19 captured and the derived crop), 4 are new, and 3 (`blame-gutter`, `tab-bar`, `welcome`) came out identical to the pictures already committed. Every picture was opened and looked at before it was committed, and in each the start of the status-bar path is covered. No picture was left out. The four figures in `docs/guide/hide-and-solo.md` now show. The same run also made the three animations; they are not committed (the old ones stay), because their frames were not looked at one by one. One shot needed a fix of its setup: the first capture of `context-menu` failed, because the dimmed eye and viewfinder row of a commit with no branch moved the file list down; `RIGHT_CLICK_OFFSET` went from 577 to 611 points, and the picture was taken again. The offsets of the row menu (`MENU_FIRST_LINE`, `MENU_LINE_H`) were right: in `row-menu-submenu` the second line is the one under the pointer and its small menu is open. The pictures of the menu of five branches come from a temporary copy of the demo repository, so its status bar path is longer and its covering box is wider.

What the reviews found and fixed: in P1 four defects (the row under the pointer was worked out with the nominal row height, which is wrong at fractional display scales; the first fix mixed two frames; a menu left open over a refresh could, with Solo of a deleted branch, hide every branch, and the 0.6.0 label menu had the same flaw, so both are fixed; a right press on a row without a menu no longer gave the graph the keyboard); in P2 the label column grew from 72 to 76 points, with a test of the values' alignment; in P3 the gap in the lines used the nominal row height, and bold chips got their own width estimate, measured on the real Mac font; in P5 the count scanned the stashes twice for each load step and now does it in one pass; in P6 a count under the wrong key made a run unofficial, and the quick-mode wording and the help range were corrected.

### What the user gets, in short

- A right-click on a commit row opens a menu with Hide and Solo for its branches and "Show all". A commit with no branch shows a dimmed eye and viewfinder in the details panel.
- No column line through the "Uncommitted changes" row's summary; the closed eye of a hidden branch is easy to see; no clipped ahead and behind counts; stashes have their own group in the finder; the stash heads no longer cross the dashed line in the one-column graph; "Co-authors" stays on one line.
- Long branch and tag names are cut in the middle in the Branch/tag column.
- While branches are hidden, the status bar says "X of N commits loaded".
- Allocations of one redraw (`graph_alloc`, in tests): the caps for the wide layout (2,464), the compact layout (1,789) and both with the left panel collapsed (2,235 and 1,560) are unchanged. New caps: the "Uncommitted changes" row half in view 2,582 (5 more), a scrolled-back redraw with cut labels 3,706 (absolute cap 3,712), the one-column graph 1,496 (5 more: one more allocation per frame than before, for the row menu's listener).

### Benchmark: official attempt 1 passed all three gates

The run is on commit `a4c79f4f1f`, working tree clean, on the maintainer's Mac (MacBook Pro, M1 Pro), dataset `synthetic-100k`, started 2026-12-21 at 16:58 UTC. Summary: [iteration-6-fixes/attempt-1-20261221T165842Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-6-fixes/attempt-1-20261221T165842Z/summary.md).

| Gate | Limit | Fix round 0.6.1 | Iteration 6 (0.6.0), the recorded result of 2026-12-15 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 197 ms, worst of 10 launches 220 ms: PASS | median 229, worst 273 |
| Idle memory | under 120 MB | median 79.8 MB, worst of 3 runs 80.1 MB: PASS | median 79.3, worst 79.4 |
| Memory growth after five minutes of scrolling | under 10% | -4.9 % (111.6 MB to 106.2 MB): PASS | 1.0 % (104.6 MB to 105.7 MB) |

**Which earlier run the summary compares with.** The table "Compared with the previous result" in the summary compares with `iteration-6/attempt-1-20261216T062240Z`, the latest earlier official result of this machine. That is the third 0.6.0 run, made on a build with the left panel cache that was reverted afterwards (see [Iteration 6](iteration-6.md#the-left-panel-cache)); it is **not** the recorded 0.6.0 result, which is the first run of 2026-12-15 (`PINNED` in `tools/bench/results_tables.py`). The figures in this section that name "0.6.0" are read from the recorded result of 2026-12-15, and the figures of the summary's own comparison table are named as such.

Against the recorded 0.6.0: first rows (median of the ten gated launches) 229.2 ms to 196.6 ms; the empty window to first frame 208.5 ms to 160.7 ms; the scroll launch's first rows 248.5 ms to 199.5 ms. Against the third 0.6.0 run (the summary's table): first rows 254.6 ms to 196.6 ms (-22.8 %), the empty window 226.1 ms to 160.7 ms, idle with the repository 81.6 MB to 79.8 MB. Gate 3's start sample is higher than before (111.6 MB against 104.6 MB at 15 s) and its end sample is the same (106.2 MB against 105.7 MB): the growth is negative because the footprint fell during the scroll, not because the program uses less at the end. The run's start-up figures are lower than the earlier runs; no cause is claimed. The load average at the start was 9.89 (11.36 over five minutes, 15.28 over fifteen; 2.44 at the end), high because the release build had just finished, and the script waited 0 s for the conditions. The 0.6.0 run started at 3.62. The figures of this run were therefore taken after a heavier start than the figure it is compared with.

**Frame timing (recorded, flagged, never gated).** New in this round: the five 90-second launches, shown as the median of the launches with the lowest and highest. Median of 5 of 5: p95 10.1 ms (9.9 to 10.3), p99 15.5 ms (14.9 to 15.7), 0.6 % of frames over 16.67 ms (0.5 to 0.7), longest frame 26.7 ms (24.8 to 104.3). The 300-second launch, whose figures compare like for like with the earlier results: p95 9.4 ms and p99 14.7 ms, against 10.6 and 14.6 for the recorded 0.6.0 (and 8.5 and 10.8 for 0.5.1). Of 35,495 frames 168 (0.5 %) were over 16.67 ms, against 126 (0.4 %) in 0.6.0 and 52 (0.1 %) in 0.5.1. **So the gap to 0.5.1 that iteration 6 flagged is still there: p99 14.7 ms against 10.8 ms.** The median of five launches has no like-for-like baseline: 0.6.0's figures come from one launch (and the 90-second launches of the comparison in iteration 6 ran under another load), so no statement of better or worse can be made from the first median of five. The figures of the 90-second launches (p95 10.1) are not comparable with those of the 300-second launch (9.4) either.

**Other figures, recorded, not gated, against the recorded 0.6.0.** Hide a branch (call to the frame that shows the new rows) median 37.8 ms (37.6); solo 39.5 ms (39.6); show all after a hide 12.1 ms (11.5); after a solo 17.3 ms (22.4). The idle memory while a branch is soloed 82.5 MB (82.2). History open 100.6 MB (100.3). Search for "the" 199.0 ms (202.2). Three tabs idle 107.0 MB (106.8; one run of 0.6.0 was at 122.9 MB on the higher window-buffer level, and none of this run was). First rows with restored tabs 200.1 ms (238.7). Change on disk to the view 335.0 ms (347.2). Also against the recorded 0.6.0, and better or equal: the first history entry 46.2 ms (49.5), the full history list 375.3 ms (388.4), the first blame result 309.1 ms (342.7), the complete blame 1,207.6 ms (1,242.6), the lane-colour lookup 8.8 ms (9.2), the idle processor use with the watcher on 0.00 % of a core (0.02 %); the search for "the" took 20 slices (24); the idle memory with the history open is +0.3 MB (100.6 against 100.3). Each is one run against one run, and no cause is claimed. Nothing is marked NOT MEASURED except the ahead and behind counts, which do not apply to the data set (as before).

**What got worse than 0.6.0, said plainly** (none is a gate, and the differences are small; one run against one run): idle memory with the repository +0.5 MB (79.3 to 79.8; worst +0.7); idle with a branch soloed +0.3 MB; the p99 of the 300-second scroll +0.1 ms and the share of frames over 16.67 ms 0.4 % to 0.5 %, the worst frame 33.2 ms to 37.6 ms; the call to hide a branch alone 28.4 ms to 31.0 ms (the call to the frame is the same); the search for a word that matches nothing 36.7 ms to 41.6 ms (5 slices against 3); the first diff of a session opens at a footprint of 137.9 MB against 121.4 MB (the later cycles are 141.0 to 144.0 MB, against 124.6 and then 141.2 MB in 0.6.0, so the last cycle is 144.0 against 141.2 MB; the 0.5.1 run read 136.0 MB for the first and 144.9 MB for the last), and the footprint after closing against before is +75.9 % against +71.8 %. The cycle figures of the diff vary between runs; no cause is established. The comparison with the summary's own previous run has no figure that is worse by more than 1 MB or 1 ms except where noted above.

**The idle memory of 2026-12-16.** The maintainer decided not to investigate the +2.5 MB unless it is seen again. In this run the idle median with the repository is 79.8 MB and the empty window 61.4 MB, which is at the level of the recorded 0.6.0 (79.3 and 61.4 MB), not at the 81.6 to 81.9 MB of 2026-12-16. It is not seen in this run. This is one run.

**How long the run took.** From 16:58:42 to 17:29:15 UTC: 30 minutes 33 seconds. The whole pass of iteration 6 took 20 minutes 49 seconds, so the five launches and the rest added about 9 minutes 44 seconds; the estimate was 29 to 31 minutes in all ([ADR-0131](../../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)).

### Code written under the standing test-first exception

Only code the test platform cannot observe (approved 2026-12-04: pixel painting). Presence, position, geometry and text were tested; the look was not.

- P1: the note line's text style, the submenu arrow's look, the spacer that aligns the items without an arrow, and the shared look of the panel (`fn panel()` in `overlay/menu_view.rs`).
- P2: the 0.4 opacity of the two dimmed icons.
- P3: the `paint_quad` calls in the `edges_layer` paint closure, and the `paint_tiny` path, which is unchanged.
- P4: the colour and opacity of the closed eye and of the dimmed row content in `left_panel/draw.rs`.

### Where the method was not kept

Plain facts, from the packages' reports and the orchestrator.

- Test-first lapses admitted: P2's three no-branch tests were not run red before the code (the reviewer argued from the selectors that they would fail); the regression tests that reviewers added for behaviour that already held (P5) could not fail first.
- A writer of P2 made its first edits in the main checkout by mistake; they were reverted and the checkout was checked clean.
- A reviewer ran `pkill -f pgrep` by mistake; no harm was found.
- P2's formatting commit was never pushed; the reviewer formatted the code.
- Pull request 36 was merged four seconds before a reviewed correction was pushed; the correction became pull request 37.
- The main agent's first estimate of the benchmark's added time ignored that the official scroll is one launch of 300 seconds; the shape was then settled with the maintainer in the question dialog ([ADR-0131](../../decisions/adr/0131-benchmark-with-several-scroll-launches-and-the-median.md)).
- Several reviewers ran the full test suite before the last merges landed; the full suite on the final head runs in the pull request's checks, not before.

### Seen on the real window

Written on 2026-12-21 from the pictures of the retake, the first time anyone saw this round's interface on a real screen (a Mac, 2x, the demo repository). The faults are stated as seen; no cause is guessed and nothing is decided. The maintainer decides what is a fault and what is done about it.

**Seen, to look at:**

- `details`, `search`, `diff-split`, `diff-unified`, `diff-inline`, `details-no-branch`, `context-menu`: in the details panel of a commit with no branch, the dimmed eye and viewfinder are small and faint, with a gap above and below, and no chip or text near them. They are visible, but they read as two stray icons. *New in 0.6.1* (the row is this round's; the 0.6.0 pictures had no such row).
- `panels-collapsed`, `left-panel`: the selected merge commit's message is grey, dimmer than the other rows' messages. *Already so in 0.6.0* (the old `panels-collapsed` and `left-panel` show it the same).
- `graph-lanes`: with the history scrolled to its top, the first row is a stash and the "Uncommitted changes" row is not in view, while `overview` shows it at the top. Whether the row should be there is not known. *Already so in 0.6.0* (the old `graph-lanes` also starts with a stash and has no such row).
- `uncommitted`, `stash-row`, `compare`, `search`, `finder` and the other pictures with the graph in its narrow layout: the "Uncommitted changes" row shows no snake head, because the lane of its head lies outside the narrow graph column. The guide's alt text of `uncommitted` said the row was marked with a snake head; it now says what the picture shows. *Already so in 0.6.0* (the old `uncommitted` shows no snake head either; the old alt text was untrue).
- `details` and `row-menu-submenu`: a long branch name in a chip of the details panel is cut at its end ("origin/feature/battery-calibration-offs…"), while the same kind of name in the row menu and in the Branch/tag column is cut in the middle. *The cut in the details panel is not shown by any 0.6.0 picture* (none had a long name there); the middle cut in the graph's Branch/tag column is new in 0.6.1 (the 0.6.0 pictures cut at the end).
- `overview`, `graph-lanes`, `uncommitted` and others: the chip of the checked-out branch is solid bright green with dark bold text, much louder than every other chip. *Already so in 0.6.0* (the old `graph-lanes` and `uncommitted` show it).
- `panels-collapsed`: the avatar of a commit in the last lane crosses the line at the graph column's right edge. *Already so in 0.6.0* (the old `panels-collapsed` shows it).
- `overview-callouts`: the circle numbered 5 sits on the right strip and reaches to a few pixels from the window's edge. *Probably already so in 0.6.0*: the callout positions in the rig did not change in this round (the old picture was not compared point by point).
- `row-menu-submenu`: the small menu opens with its top a little above the top of its line and covers part of the details panel's text, as an overlay does. *New in 0.6.1* (the menu is this round's). The picture is from the copy of the demo repository, so the left panel reads LOCAL 21 and has a `hotfix` folder.

- `command-palette`, `finder`: the left (branches) panel is as bright as when no box is open, while the toolbar, the graph and the details panel are dimmed behind the box. Not compared with the 0.6.0 pictures; added by the reviewer of the pictures.
- `stash-row`: the one file of the stash shows no plus and minus counts, while the file lists of commits do. Not compared with the 0.6.0 picture; added by the reviewer of the pictures.

**Seen, and looks right:**

- Long labels in the Branch/tag column: cut once in the middle ("origin/…-gauge-overflow", "feature/…ar-forecast", "origin/…/solar-forecast", "fix/…adge-timezone"); no label with two ellipses in any picture. The checked-out branch's chip is bold and fits.
- The "Uncommitted changes" row in the wide layout (`overview`, `hide-and-solo`): the Author, Date and SHA column lines stop at the row and start again under it, with no stub or pixel line, looked at in a zoomed crop.
- The one-column graph (`one-column-labels`): the three stash heads sit right of the dashed tail of the Uncommitted lane, touching its edge and not crossing it, each with its arrow; the chips of the labels column fit.
- The hidden branches (`hide-and-solo`): a hidden branch's row is dimmed with a closed eye at its right end, easy to see; the line "2 branches hidden" with "Show all" stands under the filter box; the status bar reads "579 of 588 commits loaded" and, after it, a closed eye and "2 branches hidden".
- The ahead and behind counts in the branches panel end clear of the scrollbar, in every picture. (In the 0.6.0 pictures `left-panel` and `details` cut them at the scrollbar, so this is a fix.)
- The row menu (`row-menu`): Hide and Solo with the branch name for two branches, lines between, and "Show all" greyed out; the width fits the longest name; the icons are small and aligned. A name over 40 characters is cut in the middle ("origin/…-calibration-offsets-per-station"). `row-menu-no-branch`: Hide and Solo greyed out, the note "This commit has no branch" without an icon, "Show all" greyed out. `row-menu-submenu`: one line for each of five branches with an arrow at its right end, the second line lit and its small menu with Hide and Solo beside it.
- The details panel: the labels (Commit, Parent, Author, Date) are right-aligned and the values start at one column; the merge commit shows "Parents" with two hashes. No picture shows a commit with co-authors, so the "Co-authors" label is not seen.
- The finder (`finder`): the query "mesh", a BRANCHES group with a local and a remote branch and a STASHES group with one stash, and no repository row. The welcome screen's branches panel shows the four groups, STASHES among them.

### Not done

- The idle memory of 2026-12-16 was not investigated (decided).
- Nothing of this round was tried on Windows beyond CI; the Windows fonts were not measured.
- The other open questions of iteration 6's outcome were not touched; they go to the interview of iteration 7.

### Assumptions and open questions for the maintainer

**All of these are open. Nobody but the maintainer decides them.** Each was taken by a package as the conservative choice, with the recommendation where one is given.

1. *Status bar wording.* Built as "X of N commits loaded" with plain numbers; the dialog's example was "1,240 of 100,000 commits".
2. *"N of N commits loaded"* shows when a hidden branch removes no row. Recommendation: keep.
3. *The finder's group title "STASHES"* and its place right after BRANCHES.
4. *The hidden row:* the selection background and the hover wash are at full strength now; every left-panel row keeps 8 more points at its right end; the closed eye's colour is the text colour.
5. *The details panel:* the 0.4 dimming and the icons' place at the start of the row were unseen until the pictures (seen on 2026-12-21, see "Seen on the real window"); the label column is 76 points; Windows fonts are unmeasured.
6. *The "Uncommitted changes" row* has a gap in the three column lines right of the graph, instead of cutting the row's cell; at an exact half device pixel of scroll a line piece can be one device pixel off.
7. *Labels:* the "/" rule (the start is kept through the first "/" when at least 6 ending characters remain); bold chips are about 12 % wider; a name of many wide capitals can still show two ellipses; the cut is by character, not by grapheme; Segoe UI on Windows is unmeasured; a single cut label has no tooltip to read it whole.
8. *The row menu:* a right-click on a tag label opens the row menu (recommendation: keep); no menu on frozen rows (keep); a stale line does nothing, silently (keep; consider closing the menu on a refresh later); a right-click does not change the selection; names are cut at 40 characters; branches are in the order of the refs; the hover delay is 200 ms; Up and Down close a pointer-opened submenu; Esc closes the submenu first; one level of submenu; one more allocation per frame in the one-column graph (accept).
9. *Found, not fixed (outside the scope):* the 0.6.0 avatar tooltip's `zone_at` still divides by the nominal row height, so at 125 % or 175 % display scale it drifts by a row far down a long list. Recommendation: a later round.
10. *The benchmark:* a stalled 90-second launch is not retried, so a run can read "median of 4 of 5" and stay official; the five launches run right after the 300-second one, so the later recorded measurements start about 8 minutes later and warmer than in 0.6.0 (whether to move the five launches to the end).
11. *The rig:* the 13 window tests of `screenshot_scenes` are ignored in release builds, because GPUI records test selectors only in debug.
12. *Carried, undecided:* the idle memory of 2026-12-16 (see above); the other open questions of iteration 6's outcome go to the interview of iteration 7.
13. *The full suite on the final head* runs in the pull request's checks (see "Where the method was not kept").
14. *The five-branch demo commit* of the row menu's submenu picture uses invented branch names, visible only in the menu; the picture is taken in a temporary copy of the demo repository, and the cached demo repository is not changed.
