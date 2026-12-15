# Iteration 6: compare commits, hide and solo, and the keys of the graph

Iteration 6 (the first further feature iteration of milestone 1; version 0.6.0) is for finding and comparing things in a graph of many branches. This page holds its plan. Its outcome report is left for the end of the iteration.

*Section names in this text, such as "Iteration 5" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*

**Goal.** Compare any two commits, show only the branches that matter, move through the graph by keyboard, and see who made a commit by hovering its avatar.

**Demo.** Select two commits in the graph and see one diff from the older to the newer. Hide a branch, or solo it, and see the graph shrink, then bring everything back with "Show all". Hover an avatar and read the author and the co-authors. Move through the graph with J and K and the first and last keys, and through the files of a commit with the arrow keys.

**Go.** Not given when this page was written (2026-12-15). The interview is finished and the work packages have been explained; the iteration starts only on the maintainer's explicit go. It will run on the branch `iteration/6-<name>`, cut from main, with work branches `it6/<name>`, each in its own worktree. The version is 0.6.0, in the workspace `Cargo.toml` only; a release follows only on the maintainer's word. The mockups, drawn before any code, are in [the iteration 6 mockups](../../design/mockup-iteration-6/README.md).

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
