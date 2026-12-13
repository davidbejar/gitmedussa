# Source map: where the former design decisions file went

This page maps every heading and every dated entry of the former file `docs/design/decisions.md` to the record or note that now holds it. It is for anyone who followed an old link or wants to check that nothing was lost. Line numbers are those of the file at commit `b7081267`, the last version before the records. The file's own introduction, the short texts that opened its sections and its closing pointers are quoted after the table, so that every line of the old file has a home.

| Line | Heading or entry | Date | Now in |
|---|---|---|---|
| 1 | Heading: Design decisions | | This source map and the [index](index.md); the introduction is quoted below |
| 9 | Heading: Product | | The rows below |
| 13 | Name | 2026-11-30 | [DES-0001: The product is named gitMedussa, with a double "s"](0001-product-name.md) |
| 14 | Platforms | 2026-11-30 | [DES-0002: gitMedussa is built for Windows and macOS; Linux carries no weight](0002-platforms-windows-and-macos.md) |
| 15 | Licence | 2026-11-30 | [DES-0003: gitMedussa is GPL-3.0 and its repository is public](0003-licence-gpl-3.md) |
| 16 | Performance target | 2026-11-30 | [DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches](0004-performance-target.md) |
| 17 | Most valued capabilities | 2026-11-30 | [DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop](0005-most-valued-capabilities.md) |
| 19 | Heading: Feature vision | | The rows below |
| 25 | Base scope | 2026-11-30 | [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md) |
| 26 | Later-era extras included | 2026-11-30 | [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md) |
| 27 | Not in the vision | 2026-11-30 | [DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](0008-not-in-the-vision.md) |
| 28 | Integrations | 2026-11-30 | [DES-0009: gitMedussa is pure Git, with no accounts or sign-in](0009-pure-git-no-accounts.md) |
| 30 | Heading: Look and feel | | The rows below |
| 34 | Visual style | 2026-11-30 | [DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md) |
| 35 | Themes | 2026-11-30 | [DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md) |
| 36 | Graph row | 2026-11-30 | [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md) |
| 37 | Brand assets | 2026-11-30 | [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md) |
| 38 | Design review format | 2026-11-30 | [DES-0014: Designs are reviewed as interactive HTML mockups, iterated until approved](0014-design-review-interactive-mockups.md) |
| 39 | Main window | 2026-11-30 | [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md) |
| 40 | Logo | 2026-11-30 | [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md) |
| 41 | Screens and interactions | 2026-11-30 | [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md) |
| 42 | Commit menu | 2026-11-30 | [DES-0018: "Edit commit message" stays in the commit and branch menus, as in the original](0018-edit-commit-message-in-menus.md) |
| 46 | Sub-heading: Logo | | [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md) (the maintainer's brief, verbatim, in its Context) |
| 56 | Heading: Iteration 1: opening a repository | | The rows below |
| 63 | Commit order | 2026-12-04 | [DES-0019: Commits are listed by date, newest first](0019-commit-order-newest-first.md) |
| 64 | Avatars | 2026-12-04 | [DES-0020: Avatars are an initial or two in a coloured circle](0020-avatars-initials-in-circle.md) |
| 65 | Opening a repository | 2026-12-04 | [DES-0021: A repository is opened with the system folder picker, from a welcome screen, or by a path on the command line](0021-opening-a-repository.md) |
| 66 | Iteration 1 window | 2026-12-04 | [DES-0022: Iteration 1 draws the whole Main mockup and disables what does not work yet](0022-iteration-1-window-draws-whole-mockup.md) |
| 68 | Heading: Iteration 2: commit details and the diff views | | The rows below |
| 75 | Write controls on a commit's diff | 2026-12-04 | [DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled](0023-write-controls-drawn-disabled.md) |
| 76 | File list | 2026-12-04 | [DES-0024: The file list has both Path and Tree views, with a switch](0024-path-and-tree-file-list.md) |
| 77 | Binary files and images | 2026-12-04 | [DES-0025: A binary file shows its sizes and hashes, and MD5 is computed on a click](0025-binary-files-sizes-and-hashes.md) |
| 78 | Very large diffs | 2026-12-04 | [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md) |
| 79 | Commit details extras | 2026-12-04 | [DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file](0027-commit-details-extras.md) |
| 80 | View choices | 2026-12-04 | [DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md) |
| 81 | Copy button on the commit-graph hint | 2026-12-04 | [DES-0029: The commit-graph hint has a copy button only; gitMedussa does not run the command](0029-commit-graph-hint-copy-only.md) |
| 82 | Opening another repository | 2026-12-04 | [DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md) |
| 83 | Graph layout tuning | 2026-12-04 | [DES-0031: Shorter cut-offs of messages and narrower lanes wait until after milestone 1](0031-graph-layout-tuning-after-milestone-1.md) |
| 85 | Sub-heading: Built in iteration 2: proposals the maintainer confirms | | The rows below; each is a record with the status "Working choice, not confirmed". The old table's columns were "Topic", "Choice taken" and "Date" |
| 91 | Long lines in the diff | 2026-12-05 | [DES-0032: Long lines in the diff scroll sideways instead of wrapping](0032-diff-long-lines-scroll.md) |
| 92 | Diff fonts | 2026-12-05 | [DES-0033: The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono](0033-diff-fonts-menlo-consolas.md) |
| 93 | Hunk header and hatch | 2026-12-05 | [DES-0034: The hunk header has no function name and the hatch has 7 px stripes at 45 degrees](0034-hunk-header-and-hatch.md) |
| 94 | Disabled controls | 2026-12-05 | [DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill](0035-no-stage-picked-trash-pill.md) |
| 95 | One-column graph beside the diff | 2026-12-05 | [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md) |
| 96 | Whole-file switch | 2026-12-05 | [DES-0037: The whole-file switch converts large files in the background](0037-whole-file-switch-background.md) |
| 97 | Word marks | 2026-12-05 | [DES-0038: Words inside strings and comments get their own word marks](0038-word-marks-inside-strings.md) |
| 98 | Details panel layout | 2026-12-05 | [DES-0039: The details panel has a fixed header, a scrolling message and a separately scrolling file list](0039-details-panel-layout.md) |
| 99 | Path/Tree switch | 2026-12-05 | [DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder](0040-commit-path-tree-switch.md) |
| 100 | Added to the details panel | 2026-12-05 | [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md) |
| 101 | Words of the diff states | 2026-12-05 | [DES-0042: The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote](0042-diff-state-wording.md) |
| 102 | Keys | 2026-12-05 | [DES-0043: A click in the panel while a diff is shown gives the keyboard to the diff](0043-click-gives-keys-to-diff.md) |
| 103 | Opening on Windows | 2026-12-05 | [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md) |
| 105 | Heading: Iteration 3: left panel, uncommitted changes, automatic refresh | | The rows below |
| 113 | Left panel content | 2026-12-06 | [DES-0045: The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick](0045-left-panel-content.md) |
| 114 | Click | 2026-12-06 | [DES-0046: One click on a left-panel item jumps the graph to its commit](0046-left-panel-click.md) |
| 115 | Filter | 2026-12-06 | [DES-0047: The left-panel filter is a case-insensitive "contains" across all four sections](0047-left-panel-filter.md) |
| 116 | Order | 2026-12-06 | [DES-0048: The left panel lists names alphabetically with folders first, tags highest first and stashes newest first](0048-left-panel-order.md) |
| 117 | Folding | 2026-12-06 | [DES-0049: On first open only Local is unfolded, and folds are kept until the program quits](0049-left-panel-folding.md) |
| 118 | Detached HEAD | 2026-12-06 | [DES-0050: A detached HEAD is a row "HEAD (detached at &lt;short hash&gt;)" at the top of Local](0050-detached-head-row.md) |
| 119 | Ahead and behind | 2026-12-06 | [DES-0051: Ahead and behind counts are computed in the background for every tracking branch](0051-ahead-behind-counts.md) |
| 120 | Remote `HEAD` pointer | 2026-12-06 | [DES-0052: The remote's own HEAD pointer (origin/HEAD) is not listed](0052-remote-head-not-listed.md) |
| 121 | Stash rows | 2026-12-06 | [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md) |
| 122 | Stash details | 2026-12-06 | [DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds](0054-stash-details.md) |
| 123 | Work-in-progress row | 2026-12-06 | [DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD](0055-wip-row-only-with-changes.md) |
| 124 | Work-in-progress node | 2026-12-06 | [DES-0056: The work-in-progress node is a hollow ring in the lane colour](0056-wip-node-hollow-ring.md) |
| 125 | Work-in-progress node, snake head (first version) | 2026-12-10 | [DES-0070: The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day)](0070-wip-snake-head-first.md) |
| 126 | Work-in-progress node, snake head and tail (rework) | 2026-12-10 | [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md), [DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane](0072-snake-tail-follows-head-lane.md), [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md), [DES-0074: Open: should the graph grow to 372 points so that a twelfth snake lane shows fully?](0074-open-twelfth-snake-lane.md); the whole row in the [snake head and tail note](../../design/notes/snake-head-and-tail.md) |
| 127 | Stash rows, a lesser snake head (fix round 0.5.1) | 2026-12-12 | [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md), [DES-0129: Open: should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md); the whole row in the [stash head note](../../design/notes/stash-head-d2.md) |
| 128 | Stash badge | 2026-12-10 | [DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md) |
| 129 | Right panel, collapsible | 2026-12-10 | [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md), [DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md), [DES-0078: Open: should a double click on the selected row leave it selected?](0078-open-double-click-selected-row.md); the whole row in the [right panel note](../../design/notes/right-panel-collapse.md) |
| 130 | Work-in-progress row text | 2026-12-06 | [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md) |
| 131 | In-progress notice | 2026-12-06 | [DES-0058: A merge, rebase, cherry-pick or revert in progress shows a notice before the row text, and conflicted files are not marked](0058-in-progress-notice.md) |
| 132 | The three lists | 2026-12-06 | [DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md) |
| 133 | Untracked folders | 2026-12-06 | [DES-0060: An untracked folder is one row that opens with a chevron](0060-untracked-folders.md) |
| 134 | Files that need a filter | 2026-12-06 | [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md) |
| 135 | Details of the lists | 2026-12-06 | [DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md) |
| 136 | To verify | 2026-12-06 | [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md) (the two points to verify) |
| 137 | Manual Refresh | 2026-12-06 | [DES-0063: Refresh by hand from View > Refresh, Cmd+R, Ctrl+R or F5, or a toolbar button](0063-manual-refresh.md) |
| 138 | Status bar notes | 2026-12-06 | [DES-0064: The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up](0064-status-bar-notes.md) |
| 139 | Git not answering | 2026-12-06 | [DES-0065: After 30 seconds of silence from a command the user started, gitMedussa asks "Keep waiting or stop?"](0065-git-not-answering.md) |
| 140 | Hash column | 2026-12-06 | [DES-0066: The hash column never wraps and its default width fits seven characters of the real font](0066-hash-column-fits-seven.md) |
| 141 | Empty author | 2026-12-06 | [DES-0067: An author with neither name nor email leaves the cell empty](0067-empty-author-cell.md) |
| 142 | Column divider cursor | 2026-12-06 | [DES-0068: The column dividers' resize cursor has no test, under the standing exception](0068-column-divider-cursor-untested.md) |
| 144 | Heading: Iteration 4: search, finder, command palette, tabs | | The rows below |
| 150 | Search in the graph | 2026-12-10 | [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md) |
| 151 | What search looks in | 2026-12-10 | [DES-0080: Commit search looks in the first message line, the author and the hash, not the message body](0080-search-fields.md) |
| 152 | Search working choices (not asked, not decisions) | 2026-12-10 | [DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading](0081-search-working-choices.md) |
| 153 | Finder contents | 2026-12-10 | [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md) |
| 154 | Commands | 2026-12-10 | [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md) |
| 155 | Finder working choices (not asked, not decisions) | 2026-12-10 | [DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower](0084-finder-working-choices.md) |
| 156 | Finder source working choices, package 13 (not asked, not decisions) | 2026-12-11 | [DES-0090: Choosing an item in the finder does what a click in the panels does, and the finder lists at most 5,000 files](0090-finder-sources-package-13.md) |
| 157 | Keys | 2026-12-10 | [DES-0085: Cmd on the Mac and Ctrl on Windows, with P, Shift+P, F and 1 to 9, open the finder, its commands and the search, and switch tabs](0085-keys-finder-search-tabs.md) |
| 158 | Tabs | 2026-12-10 | [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md) |
| 159 | Saved between launches | 2026-12-10 | [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md) |
| 160 | Saving working choice (not asked, not a decision) | 2026-12-10 | [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md) |
| 161 | Tabs working choices (not asked, not decisions) | 2026-12-11 | [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](0091-tabs-working-choices.md) |
| 162 | Saving and restoring working choices (not asked, not decisions) | 2026-12-11 | [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](0092-saving-restoring-working-choices.md) |
| 163 | Right panel slide animation | 2026-12-10 | [DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md) |
| 165 | Heading: Fix round after iteration 4 (0.4.1): About, search arrows, saved root | | The rows below |
| 171 | About dialog | 2026-12-11 | [DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md) |
| 172 | Reaching About | 2026-12-11 | [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md) |
| 173 | Reaching About, reason | 2026-12-11 | [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md) |
| 174 | Search arrows | 2026-12-11 | [DES-0095: Two arrow buttons in the search box go to the previous and next match](0095-search-arrows.md) |
| 175 | Short count | 2026-12-11 | [DES-0096: In a narrow window the match count reads "2/2" instead of "2 of 2"](0096-short-match-count.md) |
| 176 | Saved root | 2026-12-11 | [DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](0097-saved-root-folder.md) |
| 178 | Sub-heading: About dialog: working choices (not asked, not decisions) | | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 184 | Logo | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 185 | Link | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 186 | Card | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 187 | Behind the card | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 188 | Command and key | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 189 | Menu | 2026-12-11 | [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) |
| 191 | Heading: Iteration 5: file history and blame | | The rows below |
| 204 | Ways in | 2026-12-11 | [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md) |
| 205 | Where a file's history starts | 2026-12-11 | [DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames](0100-history-start-point.md) |
| 206 | "Show N later commits" | 2026-12-11 | [DES-0101: A "Show N later commits" line adds the file's later commits on the checked-out branch](0101-show-later-commits.md) |
| 207 | "Uncommitted changes" row | 2026-12-11 | [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](0102-history-uncommitted-row.md) |
| 208 | "Show in graph" | 2026-12-11 | [DES-0103: "Show in graph" closes the history and selects the commit in the graph](0103-show-in-graph.md) |
| 209 | Syntax colours | 2026-12-11 | [DES-0104: The file history has no syntax colours](0104-no-syntax-colours.md) |
| 210 | Diff view of the history screen | 2026-12-11 | [DES-0105: The history screen's Diff view is the product's own diff view, with its saved choices](0105-history-diff-view.md) |
| 211 | Blame switches | 2026-12-11 | [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md) |
| 212 | Which view opens first | 2026-12-11 | [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md) |
| 213 | Large files | 2026-12-11 | [DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](0108-history-large-files.md) |
| 214 | Windows title bar | 2026-12-11 | [DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md) |
| 215 | Finder paths | 2026-12-11 | [DES-0110: The finder shortens the home folder to "~" in repository paths](0110-finder-home-tilde.md) |
| 216 | Text box caret | 2026-12-11 | [DES-0111: The caret of an empty text box is drawn before the placeholder, not over its first letter](0111-caret-before-placeholder.md) |
| 223 | Sub-heading: The file history screen as built (iteration 5, package 5) | | [File history screen note](../../design/notes/file-history-screen.md); its open question is the Context of [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](0127-search-closes-history.md) |
| 296 | Sub-heading: The File view and the blame as built (iteration 5, package 6) | | [File view and blame note](../../design/notes/file-view-and-blame.md); its open points are [DES-0113: Open: should the blame switches' strip stay above the lines, or go in the header?](0113-open-blame-strip-place.md), [DES-0114: Open: what should the File view show for a deleted file and for a symlink?](0114-open-deleted-and-symlink-notices.md), [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md) (settled), [DES-0115: Open: should blame colours follow the commit id, or the graph lane or the run as in the mockup?](0115-open-blame-colours-by-commit.md), [DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?](0116-open-keep-old-gutter.md) |
| 401 | Sub-heading: The "Uncommitted changes" row as built (iteration 5, package 4) | | [History uncommitted row note](../../design/notes/history-uncommitted-row.md); the record is [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](0102-history-uncommitted-row.md) |
| 448 | Sub-heading: The right-click menu on a file as built (iteration 5, package 8) | | [File menu note](../../design/notes/file-context-menu.md); the records are [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md) and [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md) |
| 524 | Sub-heading: File blame from a changed file, and the search box over the history, as built (fix round 0.5.1, package 8a) | | [Note on "File blame" from a changed file and the search box](../../design/notes/blame-from-changed-file-and-search-box.md); the records are [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md) and [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](0127-search-closes-history.md) |
| 558 | Heading: Fix round 0.5.1: decisions of 2026-12-12 | | The rows below |
| 564 | Version | 2026-12-12 | [DES-0117: Fix round 0.5.1 is version 0.5.1, released only on the maintainer's word](0117-release-0-5-1-version.md) |
| 565 | Show blame | 2026-12-12 | [DES-0118: "Show blame" works from the Diff side and switches to the File side with blame on](0118-show-blame-from-diff-side.md) |
| 566 | Dividers | 2026-12-12 | [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md) |
| 567 | Limits | 2026-12-12 | [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md) |
| 568 | Saved state | 2026-12-12 | [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md) |
| 569 | Collapsing | 2026-12-12 | [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md) |
| 570 | Shortcuts | 2026-12-12 | [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md) |
| 571 | Stash rows | 2026-12-12 | [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md) |
| 572 | Open points taken | 2026-12-12 | (a) [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md), (b) [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md), (c) [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](0126-uncommitted-row-real-row.md), (d) [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](0127-search-closes-history.md) |
| 574 | Sub-heading: The pinned blame entry and the Uncommitted changes row as a real row (fix round 0.5.1, package 8b) | | [Pinned entry and uncommitted row note](../../design/notes/pinned-blame-entry-and-uncommitted-row.md); the records are [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md) and [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](0126-uncommitted-row-real-row.md) |
| 615 | Heading: Fix round 0.5.1 (package 3): the shared divider, as built | | [Shared divider note](../../design/notes/shared-divider.md); the records are [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md), [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md), [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md) |
| 668 | Heading: Fix round 0.5.1 (package 6): the graph's column edges, as built | | [Graph column edges note](../../design/notes/graph-column-edges.md); its open point is [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md), its reading is [DES-0131: Open: should a double-click on a graph column edge reset both columns it moves, or only the one on the left?](0131-open-edge-double-click-resets-both.md) |
| 737 | Heading: Fix round 0.5.1 (package 4): the side panels, as built | | [Side panels note](../../design/notes/side-panels.md); the records are [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md) and [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md), its open question is [DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md) |
| 824 | Heading: Fix round 0.5.1 (package 5): the dividers of the file history screen, as built | | [History dividers note](../../design/notes/history-dividers.md); the records are [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md) and [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md) |
| 858 | Heading: Fix round 0.5.1 (allocation trim): the icons and the panel controls, as built | | [Icon cache note](../../design/notes/icon-cache-and-panel-controls.md) (not a maintainer decision) |
| 916 | Heading: After iteration 5: code review and documentation | | The row below |
| 920 | Closing milestone 1 | 2026-12-06 | [DES-0069: Milestone 1 ends with one or more iterations of code review and documentation](0069-closing-milestone-1.md) |
| 922 | Heading: Open | | The pointers are quoted below |

## The old file's own words around its tables

These texts introduced the old file and its sections. They are kept here, verbatim, with a note on what each now means.

**The file's introduction** (lines 3 to 7). It now describes these records as a whole; see the [index](index.md).

> Decisions taken by the maintainer during the design round interviews. This file is the source for
> every design and build brief. A decision changes only when the maintainer says so, and the change
> is recorded here.
>
> Background research: [early GitKraken features and design](../../research/early-gitkraken-features-and-design.md).

**Feature vision** (line 21):

> The roadmap will split this into iterations; this is the whole intended surface.

**Look and feel** (line 44), after its table:

> The mockup sources are in [docs/design/mockup](../../design/mockup/README.md).

**Iteration 1** (lines 58 and 59) and **Iteration 2** (lines 70 and 71), the same sentences each time:

> Decided in the interview before iteration 1. The roadmap puts these parts into iterations in
> [docs/roadmap.md](../../roadmap.md).

> Decided in the interview before iteration 2. The roadmap puts these parts into iterations in
> [docs/roadmap.md](../../roadmap.md).

**Built in iteration 2: proposals the maintainer confirms** (line 87). Each of these is a record with the status "Working choice, not confirmed":

> Choices the authors made where the mockup is silent or the build differed. All are in use.

**Iteration 3** (lines 107 to 109). Records of rows marked PROPOSAL have the status "Working choice, not confirmed":

> Decided in the interview of 2026-12-06. Full text and work packages are in
> [docs/roadmap.md](../../roadmap.md). Items marked PROPOSAL are the working choice until the maintainer
> confirms them.

**Iteration 4** (line 146):

> Decided on 2026-12-10 in the question dialog. Text in quotes is the maintainer's own wording.

**Fix round after iteration 4 (0.4.1)** (line 167):

> Decided by the maintainer on 2026-12-11.

**About dialog: working choices** (line 180), now the context of [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md):

> Taken by the author of package 2 of the 0.4.1 round; the maintainer has not decided them.

**Iteration 5** (lines 193 to 200). "The section ... below" is now the [file history screen note](../../design/notes/file-history-screen.md); the other parts are the notes on the [File view and blame](../../design/notes/file-view-and-blame.md), the ["Uncommitted changes" row](../../design/notes/history-uncommitted-row.md) and the [menu](../../design/notes/file-context-menu.md):

> Decided on 2026-12-11 in the question dialog. The approved mockup is
> [History.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html), built as drawn except where a row below says otherwise.
> Only the sentence and the chosen option in the "Where a file's history starts" row are the
> maintainer's own words; other quoted text is the names of buttons, rows and menu items. This table
> is what was decided. The history screen (package 5) is built against it; what was built, and where
> it differs from the mockup, is in the section "The file history screen as built" below. The other
> parts (the entries, the menu, the "Uncommitted changes" row, the File view with blame) are other
> packages of the iteration and are described when they are built.

After the iteration 5 table (lines 218 to 221):

> The settings file that cannot be read, and the two leftovers that are not in this iteration
> (recents counting the open tabs, and the third window buffer), are in the
> [architecture decisions](../../architecture/decisions.md)
> and the [roadmap](../../project/iterations/iteration-5.md).

**Fix round 0.5.1: decisions of 2026-12-12** (line 560):

> Decided by the maintainer in a question dialog on 2026-12-12. Each row is a decision.

**Open** (lines 922 to 926), the old file's closing pointers:

> - Language, frameworks and architecture: see
>   [docs/architecture/decisions.md](../../architecture/decisions.md).
> - The roadmap is written: [docs/roadmap.md](../../roadmap.md).
