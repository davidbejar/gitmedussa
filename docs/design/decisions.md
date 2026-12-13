# Design decisions (moved)

This page used to hold every design decision of gitMedussa in one long file. On 2026-12-13 the decisions moved to numbered records, one per decision: see the [design decision records](../decisions/design/index.md). The [source map](../decisions/design/source-map.md) shows where every heading and entry of this file went. Long notes on how decisions were built are now separate pages under `docs/design/notes/`, listed in the [index](../decisions/design/index.md#as-built-notes).

The headings below are the old file's headings, kept so that old links still land somewhere useful. Each says where its content is now.

## Product

The name, platforms, licence, performance target and most valued capabilities: [DES-0001: The product is named gitMedussa, with a double "s"](../decisions/design/0001-product-name.md) to [DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop](../decisions/design/0005-most-valued-capabilities.md).

## Feature vision

[DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](../decisions/design/0006-base-scope-early-gitkraken.md), [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](../decisions/design/0007-later-era-extras.md), [DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](../decisions/design/0008-not-in-the-vision.md), [DES-0009: gitMedussa is pure Git, with no accounts or sign-in](../decisions/design/0009-pure-git-no-accounts.md).

## Look and feel

[DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](../decisions/design/0010-visual-style-faithful-modernised.md) to [DES-0018: "Edit commit message" stays in the commit and branch menus, as in the original](../decisions/design/0018-edit-commit-message-in-menus.md).

### Logo

The maintainer's logo brief is in [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](../decisions/design/0016-logo-concept-d.md).

## Iteration 1: opening a repository

[DES-0019: Commits are listed by date, newest first](../decisions/design/0019-commit-order-newest-first.md) to [DES-0022: Iteration 1 draws the whole Main mockup and disables what does not work yet](../decisions/design/0022-iteration-1-window-draws-whole-mockup.md).

## Iteration 2: commit details and the diff views

[DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled](../decisions/design/0023-write-controls-drawn-disabled.md) to [DES-0031: Shorter cut-offs of messages and narrower lanes wait until after milestone 1](../decisions/design/0031-graph-layout-tuning-after-milestone-1.md).

### Built in iteration 2: proposals the maintainer confirms

[DES-0032: Long lines in the diff scroll sideways instead of wrapping](../decisions/design/0032-diff-long-lines-scroll.md) to [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](../decisions/design/0044-opening-on-windows-no-menu-bar.md).

## Iteration 3: left panel, uncommitted changes, automatic refresh

[DES-0045: The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick](../decisions/design/0045-left-panel-content.md) to [DES-0068: The column dividers' resize cursor has no test, under the standing exception](../decisions/design/0068-column-divider-cursor-untested.md), and the snake head, stash and right panel decisions of 2026-12-10 and 2026-12-12 that were added to this table: [DES-0070: The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day)](../decisions/design/0070-wip-snake-head-first.md), [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](../decisions/design/0071-wip-snake-head-and-tail.md), [DES-0075: Stash rows carry a "STASH" badge in front of their message](../decisions/design/0075-stash-badge.md), [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](../decisions/design/0076-right-panel-collapsible.md), [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](../decisions/design/0112-stash-rows-lesser-snake-head.md). See the [index](../decisions/design/index.md) for the full list.

## Iteration 4: search, finder, command palette, tabs

[DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](../decisions/design/0079-search-highlights-not-filters.md) to [DES-0089: The right panel opens and closes in one frame, with no slide animation](../decisions/design/0089-no-right-panel-slide.md), and the working choices of 2026-12-11: [DES-0090: Choosing an item in the finder does what a click in the panels does, and the finder lists at most 5,000 files](../decisions/design/0090-finder-sources-package-13.md), [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](../decisions/design/0091-tabs-working-choices.md), [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](../decisions/design/0092-saving-restoring-working-choices.md).

## Fix round after iteration 4 (0.4.1): About, search arrows, saved root

[DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](../decisions/design/0093-about-dialog.md) to [DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](../decisions/design/0097-saved-root-folder.md).

### About dialog: working choices (not asked, not decisions)

[DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](../decisions/design/0098-about-dialog-working-choices.md).

## Iteration 5: file history and blame

[DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](../decisions/design/0099-history-ways-in.md) to [DES-0111: The caret of an empty text box is drawn before the placeholder, not over its first letter](../decisions/design/0111-caret-before-placeholder.md).

### The file history screen as built (iteration 5, package 5)

Moved whole to the [file history screen note](notes/file-history-screen.md). Its open question was settled by [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](../decisions/design/0127-search-closes-history.md).

### The File view and the blame as built (iteration 5, package 6)

Moved whole to the [File view and blame note](notes/file-view-and-blame.md). Its open points are [DES-0113: Open: should the blame switches' strip stay above the lines, or go in the header?](../decisions/design/0113-open-blame-strip-place.md), [DES-0114: Open: what should the File view show for a deleted file and for a symlink?](../decisions/design/0114-open-deleted-and-symlink-notices.md), [DES-0115: Open: should blame colours follow the commit id, or the graph lane or the run as in the mockup?](../decisions/design/0115-open-blame-colours-by-commit.md) and [DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?](../decisions/design/0116-open-keep-old-gutter.md); the pinned entry was settled by [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](../decisions/design/0125-pinned-blame-entry.md).

### The "Uncommitted changes" row as built (iteration 5, package 4)

Moved whole to the [history uncommitted row note](notes/history-uncommitted-row.md). The decision is [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](../decisions/design/0102-history-uncommitted-row.md).

### The right-click menu on a file as built (iteration 5, package 8)

Moved whole to the [file menu note](notes/file-context-menu.md). The decisions are [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](../decisions/design/0099-history-ways-in.md) and [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](../decisions/design/0107-history-first-view.md).

### File blame from a changed file, and the search box over the history, as built (fix round 0.5.1, package 8a)

Moved whole to the [note on "File blame" from a changed file and the search box](notes/blame-from-changed-file-and-search-box.md). The decisions are [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](../decisions/design/0124-blame-from-uncommitted-opens-uncommitted-row.md) and [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](../decisions/design/0127-search-closes-history.md).

## Fix round 0.5.1: decisions of 2026-12-12

[DES-0117: Fix round 0.5.1 is version 0.5.1, released only on the maintainer's word](../decisions/design/0117-release-0-5-1-version.md) to [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](../decisions/design/0127-search-closes-history.md), with the stash head in [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](../decisions/design/0112-stash-rows-lesser-snake-head.md).

### The pinned blame entry and the Uncommitted changes row as a real row (fix round 0.5.1, package 8b)

Moved whole to the [pinned entry and uncommitted row note](notes/pinned-blame-entry-and-uncommitted-row.md). The decisions are [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](../decisions/design/0125-pinned-blame-entry.md) and [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](../decisions/design/0126-uncommitted-row-real-row.md).

## Fix round 0.5.1 (package 3): the shared divider, as built

Moved whole to the [shared divider note](notes/shared-divider.md). The decisions are [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](../decisions/design/0119-draggable-dividers.md), [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](../decisions/design/0120-divider-limits.md) and [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](../decisions/design/0121-sizes-saved-one-set.md).

## Fix round 0.5.1 (package 6): the graph's column edges, as built

Moved whole to the [graph column edges note](notes/graph-column-edges.md). Its open points are [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](../decisions/design/0132-open-compact-layout-header.md) and [DES-0131: Open: should a double-click on a graph column edge reset both columns it moves, or only the one on the left?](../decisions/design/0131-open-edge-double-click-resets-both.md).

## Fix round 0.5.1 (package 4): the side panels, as built

Moved whole to the [side panels note](notes/side-panels.md). The decisions are [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](../decisions/design/0122-collapsible-side-panels.md) and [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](../decisions/design/0123-panel-shortcuts.md); its open question is [DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](../decisions/design/0128-open-manual-details-choice-persists.md).

## Fix round 0.5.1 (package 5): the dividers of the file history screen, as built

Moved whole to the [history dividers note](notes/history-dividers.md).

## Fix round 0.5.1 (allocation trim): the icons and the panel controls, as built

Moved whole to the [icon cache note](notes/icon-cache-and-panel-controls.md). It was not a maintainer decision.

## After iteration 5: code review and documentation

[DES-0069: Milestone 1 ends with one or more iterations of code review and documentation](../decisions/design/0069-closing-milestone-1.md).

## Open

The open design questions are listed in the [index](../decisions/design/index.md#open-for-the-maintainer). The architecture decisions are in [docs/architecture/decisions.md](../architecture/decisions.md); the roadmap is [docs/roadmap.md](../roadmap.md).
