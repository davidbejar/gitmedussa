# Design decision records

These records explain why gitMedussa looks and behaves as it does: its features, layout, graph, panels, diff, file history and blame, search and finder, tabs, wording, theme and logo, and interaction. They are for designers, engineers and anyone who wants to cite one decision. Each record holds one decision: its status, its date, who decided it, the context, the options the project recorded, the decision in the words used at the time, its consequences, what the application does today, and links. The records are numbered `DES-0001` upward in the order the decisions were made. They replace the single file `docs/design/decisions.md`; the [source map](source-map.md) shows where each part of that file went. The architecture and process decisions are kept the same way, in their own records.

## How to read a record

- **Status.** One of:
    - *Accepted*: decided by the maintainer and in force.
    - *Working choice, not confirmed*: chosen by whoever built it (a package's author, the orchestrator, or a "PROPOSAL" of an interview's record) and in use, but the maintainer has not confirmed it. It can be changed.
    - *Open*: a question only the maintainer can answer. The record states the question and what each answer would change.
    - *Superseded by DES-NNNN*: replaced by a later decision.
    - *Amended by DES-NNNN*: still in force, with a later decision changing part of it.
    - *Amended by an architecture decision of 2026-12-10*: still in force, with part of it changed by a decision kept in the [architecture decisions](../adr/0097-count-ahead-and-behind-in-batches.md). One record has this status: the ahead and behind counts.
- **Id and file name.** A record's id and file name are permanent. They are never renumbered or reused. A decision that changes gets a new record, and the old record's status changes.
- **Decided by.** The maintainer, or the person or agent whose working choice it is, as the original record says.
- **Decision.** The words of the original record, kept exactly, so that sizes, colours, wording and keys are the ones that were decided. Quoted text is the maintainer's own wording or the text of the option he chose.
- **Options considered.** Only what the project recorded. Where the record names no alternatives, the section says so; nothing is invented.
- **As built.** What version 0.5.1 does, with links to the code on GitHub and to the user guide. Long accounts of how something was built are kept whole in the as-built notes listed at the end.
- **Not seen on a screen.** Present where the original record says the look was never checked by eye.

A record's area is its main subject. "Project" marks the few records about the project rather than the product's design, which were taken in the design interviews and recorded with them.

## Every record

| Id | Decision | Date | Status | Area |
|---|---|---|---|---|
| [DES-0001](0001-product-name.md) | The product is named gitMedussa, with a double "s" | 2026-11-30 | Accepted | Features |
| [DES-0002](0002-platforms-windows-and-macos.md) | gitMedussa is built for Windows and macOS; Linux carries no weight | 2026-11-30 | Accepted | Features |
| [DES-0003](0003-licence-gpl-3.md) | gitMedussa is GPL-3.0 and its repository is public | 2026-11-30 | Accepted | Project |
| [DES-0004](0004-performance-target.md) | gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches | 2026-11-30 | Accepted | Features |
| [DES-0005](0005-most-valued-capabilities.md) | The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop | 2026-11-30 | Accepted | Features |
| [DES-0006](0006-base-scope-early-gitkraken.md) | The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements | 2026-11-30 | Accepted | Features |
| [DES-0007](0007-later-era-extras.md) | Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras | 2026-11-30 | Accepted | Features |
| [DES-0008](0008-not-in-the-vision.md) | Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision | 2026-11-30 | Accepted | Features |
| [DES-0009](0009-pure-git-no-accounts.md) | gitMedussa is pure Git, with no accounts or sign-in | 2026-11-30 | Accepted | Features |
| [DES-0010](0010-visual-style-faithful-modernised.md) | The visual style is faithful in spirit to early GitKraken, modernised | 2026-11-30 | Accepted | Theme and logo |
| [DES-0011](0011-dark-theme-only.md) | gitMedussa has a dark theme only | 2026-11-30 | Accepted | Theme and logo |
| [DES-0012](0012-graph-row-early-style.md) | A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on | 2026-11-30 | Accepted | Graph |
| [DES-0013](0013-own-brand-assets.md) | gitMedussa uses only its own brand assets, never GitKraken's | 2026-11-30 | Accepted | Theme and logo |
| [DES-0014](0014-design-review-interactive-mockups.md) | Designs are reviewed as interactive HTML mockups, iterated until approved | 2026-11-30 | Accepted | Theme and logo |
| [DES-0015](0015-main-window-mockup-approved.md) | The main window mockup is approved as the look and feel | 2026-11-30 | Accepted | Layout |
| [DES-0016](0016-logo-concept-d.md) | The logo is concept D, a Medusa whose snakes rise like the branches of a graph | 2026-11-30 | Accepted | Theme and logo |
| [DES-0017](0017-screen-mockups-approved.md) | The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed | 2026-11-30 | Accepted | Layout |
| [DES-0018](0018-edit-commit-message-in-menus.md) | "Edit commit message" stays in the commit and branch menus, as in the original | 2026-11-30 | Accepted | Interaction |
| [DES-0019](0019-commit-order-newest-first.md) | Commits are listed by date, newest first | 2026-12-04 | Accepted | Graph |
| [DES-0020](0020-avatars-initials-in-circle.md) | Avatars are an initial or two in a coloured circle | 2026-12-04 | Accepted | Graph |
| [DES-0021](0021-opening-a-repository.md) | A repository is opened with the system folder picker, from a welcome screen, or by a path on the command line | 2026-12-04 | Accepted | Interaction |
| [DES-0022](0022-iteration-1-window-draws-whole-mockup.md) | Iteration 1 draws the whole Main mockup and disables what does not work yet | 2026-12-04 | Accepted | Layout |
| [DES-0023](0023-write-controls-drawn-disabled.md) | Stage, Discard, hunk and line controls on a commit's diff are drawn disabled | 2026-12-04 | Accepted | Diff |
| [DES-0024](0024-path-and-tree-file-list.md) | The file list has both Path and Tree views, with a switch | 2026-12-04 | Accepted | Panels |
| [DES-0025](0025-binary-files-sizes-and-hashes.md) | A binary file shows its sizes and hashes, and MD5 is computed on a click | 2026-12-04 | Accepted | Diff |
| [DES-0026](0026-large-diffs-load-anyway.md) | A very large diff is not loaded until the user chooses "Load anyway" | 2026-12-04 | Accepted | Diff |
| [DES-0027](0027-commit-details-extras.md) | Commit details let you jump to a parent, copy the hash and see lines added and removed per file | 2026-12-04 | Accepted | Panels |
| [DES-0028](0028-view-choices-remembered-until-quit.md) | Diff and file-list view choices are remembered until the program quits | 2026-12-04 | Superseded by DES-0087 | Diff |
| [DES-0029](0029-commit-graph-hint-copy-only.md) | The commit-graph hint has a copy button only; gitMedussa does not run the command | 2026-12-04 | Accepted | Interaction |
| [DES-0030](0030-opening-another-repository.md) | Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab | 2026-12-04 | Accepted | Interaction |
| [DES-0031](0031-graph-layout-tuning-after-milestone-1.md) | Shorter cut-offs of messages and narrower lanes wait until after milestone 1 | 2026-12-04 | Accepted | Graph |
| [DES-0032](0032-diff-long-lines-scroll.md) | Long lines in the diff scroll sideways instead of wrapping | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0033](0033-diff-fonts-menlo-consolas.md) | The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0034](0034-hunk-header-and-hatch.md) | The hunk header has no function name and the hatch has 7 px stripes at 45 degrees | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0035](0035-no-stage-picked-trash-pill.md) | The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0036](0036-one-column-graph-beside-diff.md) | A one-column graph sits beside an open diff | 2026-12-06 | Accepted | Graph |
| [DES-0037](0037-whole-file-switch-background.md) | The whole-file switch converts large files in the background | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0038](0038-word-marks-inside-strings.md) | Words inside strings and comments get their own word marks | 2026-12-05 | Working choice, not confirmed | Diff |
| [DES-0039](0039-details-panel-layout.md) | The details panel has a fixed header, a scrolling message and a separately scrolling file list | 2026-12-05 | Working choice, not confirmed | Panels |
| [DES-0040](0040-commit-path-tree-switch.md) | The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder | 2026-12-05 | Working choice, not confirmed | Panels |
| [DES-0041](0041-details-panel-additions.md) | The details panel adds a Committer row, the UTC offset, line counts and notes for special changes | 2026-12-05 | Working choice, not confirmed | Panels |
| [DES-0042](0042-diff-state-wording.md) | The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote | 2026-12-05 | Working choice, not confirmed | Wording |
| [DES-0043](0043-click-gives-keys-to-diff.md) | A click in the panel while a diff is shown gives the keyboard to the diff | 2026-12-05 | Working choice, not confirmed | Interaction |
| [DES-0044](0044-opening-on-windows-no-menu-bar.md) | On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar | 2026-12-05 | Working choice, not confirmed | Interaction |
| [DES-0045](0045-left-panel-content.md) | The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick | 2026-12-06 | Accepted | Panels |
| [DES-0046](0046-left-panel-click.md) | One click on a left-panel item jumps the graph to its commit | 2026-12-06 | Accepted | Panels |
| [DES-0047](0047-left-panel-filter.md) | The left-panel filter is a case-insensitive "contains" across all four sections | 2026-12-06 | Accepted | Search and finder |
| [DES-0048](0048-left-panel-order.md) | The left panel lists names alphabetically with folders first, tags highest first and stashes newest first | 2026-12-06 | Accepted | Panels |
| [DES-0049](0049-left-panel-folding.md) | On first open only Local is unfolded, and folds are kept until the program quits | 2026-12-06 | Amended by DES-0087 | Panels |
| [DES-0050](0050-detached-head-row.md) | A detached HEAD is a row "HEAD (detached at &lt;short hash&gt;)" at the top of Local | 2026-12-06 | Accepted | Panels |
| [DES-0051](0051-ahead-behind-counts.md) | Ahead and behind counts are computed in the background for every tracking branch | 2026-12-06 | Amended by an [architecture decision of 2026-12-10](../adr/0097-count-ahead-and-behind-in-batches.md) | Panels |
| [DES-0052](0052-remote-head-not-listed.md) | The remote's own HEAD pointer (origin/HEAD) is not listed | 2026-12-06 | Working choice, not confirmed | Panels |
| [DES-0053](0053-stash-rows-in-graph.md) | Each stash is its own row in the graph, attached to the commit it was made on | 2026-12-06 | Amended by DES-0075 and DES-0112 | Graph |
| [DES-0054](0054-stash-details.md) | Selecting a stash shows its message, date, branch and one list of everything it holds | 2026-12-06 | Accepted | Panels |
| [DES-0055](0055-wip-row-only-with-changes.md) | The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD | 2026-12-06 | Amended by DES-0071 | Graph |
| [DES-0056](0056-wip-node-hollow-ring.md) | The work-in-progress node is a hollow ring in the lane colour | 2026-12-06 | Superseded by DES-0070 | Graph |
| [DES-0057](0057-wip-row-text.md) | The work-in-progress row reads "Uncommitted changes" with counts per kind | 2026-12-06 | Accepted | Wording |
| [DES-0058](0058-in-progress-notice.md) | A merge, rebase, cherry-pick or revert in progress shows a notice before the row text, and conflicted files are not marked | 2026-12-06 | Accepted | Wording |
| [DES-0059](0059-three-lists.md) | The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each | 2026-12-06 | Accepted | Panels |
| [DES-0060](0060-untracked-folders.md) | An untracked folder is one row that opens with a chevron | 2026-12-06 | Accepted | Panels |
| [DES-0061](0061-files-that-need-a-filter.md) | A file that needs a filter program is listed, and its diff says the diff is not available | 2026-12-06 | Accepted | Diff |
| [DES-0062](0062-uncommitted-lists-details.md) | Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch | 2026-12-06 | Working choice, not confirmed | Panels |
| [DES-0063](0063-manual-refresh.md) | Refresh by hand from View > Refresh, Cmd+R, Ctrl+R or F5, or a toolbar button | 2026-12-06 | Accepted | Interaction |
| [DES-0064](0064-status-bar-notes.md) | The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up | 2026-12-06 | Accepted | Wording |
| [DES-0065](0065-git-not-answering.md) | After 30 seconds of silence from a command the user started, gitMedussa asks "Keep waiting or stop?" | 2026-12-06 | Accepted | Interaction |
| [DES-0066](0066-hash-column-fits-seven.md) | The hash column never wraps and its default width fits seven characters of the real font | 2026-12-06 | Accepted | Graph |
| [DES-0067](0067-empty-author-cell.md) | An author with neither name nor email leaves the cell empty | 2026-12-06 | Accepted | Wording |
| [DES-0068](0068-column-divider-cursor-untested.md) | The column dividers' resize cursor has no test, under the standing exception | 2026-12-06 | Accepted | Interaction |
| [DES-0069](0069-closing-milestone-1.md) | Milestone 1 ends with one or more iterations of code review and documentation | 2026-12-06 | Accepted | Project |
| [DES-0070](0070-wip-snake-head-first.md) | The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day) | 2026-12-10 | Superseded by DES-0071 | Graph |
| [DES-0071](0071-wip-snake-head-and-tail.md) | The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour | 2026-12-10 | Accepted | Graph |
| [DES-0072](0072-snake-tail-follows-head-lane.md) | The snake keeps the colour of HEAD's lane, and its tail follows that lane | 2026-12-10 | Accepted | Graph |
| [DES-0073](0073-graph-grows-to-360-for-snake.md) | The graph column grows up to 360 points to show the snake's lane | 2026-12-10 | Amended by DES-0074 | Graph |
| [DES-0074](0074-open-twelfth-snake-lane.md) | Should the graph grow to 372 points so that a twelfth snake lane shows fully? | 2026-12-15 | Accepted | Graph |
| [DES-0075](0075-stash-badge.md) | Stash rows carry a "STASH" badge in front of their message | 2026-12-10 | Accepted | Graph |
| [DES-0076](0076-right-panel-collapsible.md) | The right panel collapses to a thin "Details" strip when nothing is selected | 2026-12-10 | Amended by DES-0122 | Panels |
| [DES-0077](0077-open-layout-when-right-panel-collapses.md) | Should collapsing the right panel switch the graph to its wide layout? | 2026-12-15 | Accepted | Layout |
| [DES-0078](0078-open-double-click-selected-row.md) | Should a double click on the selected row leave it selected? | 2026-12-15 | Accepted | Interaction |
| [DES-0079](0079-search-highlights-not-filters.md) | Searching commits highlights matches and dims the rest; the graph is not filtered | 2026-12-10 | Accepted | Search and finder |
| [DES-0080](0080-search-fields.md) | Commit search looks in the first message line, the author and the hash, not the message body | 2026-12-10 | Accepted | Search and finder |
| [DES-0081](0081-search-working-choices.md) | Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading | 2026-12-10 | Working choice, not confirmed | Search and finder |
| [DES-0082](0082-finder-contents.md) | One finder box offers repositories, branches, tags, stashes, changed files and commands | 2026-12-10 | Accepted | Search and finder |
| [DES-0083](0083-finder-commands.md) | The finder's commands are what the app can do, plus the mockup's write commands greyed out | 2026-12-10 | Accepted | Search and finder |
| [DES-0084](0084-finder-working-choices.md) | The finder's files are those of the selection, and greyed-out commands rank lower | 2026-12-10 | Working choice, not confirmed | Search and finder |
| [DES-0085](0085-keys-finder-search-tabs.md) | Cmd on the Mac and Ctrl on Windows, with P, Shift+P, F and 1 to 9, open the finder, its commands and the search, and switch tabs | 2026-12-10 | Accepted | Interaction |
| [DES-0086](0086-tabs-background-loaded.md) | A background tab stays loaded, and opening an open folder switches to its tab | 2026-12-10 | Accepted | Tabs |
| [DES-0087](0087-saved-between-launches.md) | Open tabs, recent repositories and view choices are saved between launches | 2026-12-10 | Amended by DES-0121 | Tabs |
| [DES-0088](0088-view-choices-saved-once.md) | View choices and column widths are saved once for the app, not per repository | 2026-12-10 | Working choice, not confirmed | Tabs |
| [DES-0089](0089-no-right-panel-slide.md) | The right panel opens and closes in one frame, with no slide animation | 2026-12-10 | Accepted | Panels |
| [DES-0090](0090-finder-sources-package-13.md) | Choosing an item in the finder does what a click in the panels does, and the finder lists at most 5,000 files | 2026-12-11 | Working choice, not confirmed | Search and finder |
| [DES-0091](0091-tabs-working-choices.md) | New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls | 2026-12-11 | Working choice, not confirmed | Tabs |
| [DES-0092](0092-saving-restoring-working-choices.md) | Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced | 2026-12-11 | Working choice, not confirmed | Tabs |
| [DES-0093](0093-about-dialog.md) | The version is shown in an About card with the logo, the name, the version line and a link | 2026-12-11 | Accepted | Features |
| [DES-0094](0094-reaching-about.md) | About is reached from the Mac's application menu and from a finder command on both systems | 2026-12-11 | Accepted | Interaction |
| [DES-0095](0095-search-arrows.md) | Two arrow buttons in the search box go to the previous and next match | 2026-12-11 | Accepted | Search and finder |
| [DES-0096](0096-short-match-count.md) | In a narrow window the match count reads "2/2" instead of "2 of 2" | 2026-12-11 | Accepted | Wording |
| [DES-0097](0097-saved-root-folder.md) | A loaded tab is saved with the repository's root folder, not the folder that was opened | 2026-12-11 | Accepted | Tabs |
| [DES-0098](0098-about-dialog-working-choices.md) | The About card paints the logo as paths, is 320 px wide and blocks the keys behind it | 2026-12-11 | Working choice, not confirmed | Theme and logo |
| [DES-0099](0099-history-ways-in.md) | A file's history is opened from the diff header, a row icon or a three-item right-click menu | 2026-12-11 | Amended by DES-0147 | History and blame |
| [DES-0100](0100-history-start-point.md) | A file's history starts at the commit the user came from and goes back in time, following renames | 2026-12-11 | Accepted | History and blame |
| [DES-0101](0101-show-later-commits.md) | A "Show N later commits" line adds the file's later commits on the checked-out branch | 2026-12-11 | Accepted | History and blame |
| [DES-0102](0102-history-uncommitted-row.md) | The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD | 2026-12-11 | Amended by DES-0126 | History and blame |
| [DES-0103](0103-show-in-graph.md) | "Show in graph" closes the history and selects the commit in the graph | 2026-12-11 | Accepted | History and blame |
| [DES-0104](0104-no-syntax-colours.md) | The file history has no syntax colours | 2026-12-11 | Accepted | History and blame |
| [DES-0105](0105-history-diff-view.md) | The history screen's Diff view is the product's own diff view, with its saved choices | 2026-12-11 | Accepted | History and blame |
| [DES-0106](0106-blame-switches.md) | Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start | 2026-12-11 | Amended by DES-0113 | History and blame |
| [DES-0107](0107-history-first-view.md) | The history screen opens in Diff view; the menu's "File blame" opens File view with blame on | 2026-12-11 | Amended by DES-0124 | History and blame |
| [DES-0108](0108-history-large-files.md) | The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped | 2026-12-11 | Accepted | History and blame |
| [DES-0109](0109-windows-title-bar-dark.md) | On Windows the native title bar is forced dark to match the app | 2026-12-11 | Accepted | Theme and logo |
| [DES-0110](0110-finder-home-tilde.md) | The finder shortens the home folder to "~" in repository paths | 2026-12-11 | Accepted | Search and finder |
| [DES-0111](0111-caret-before-placeholder.md) | The caret of an empty text box is drawn before the placeholder, not over its first letter | 2026-12-11 | Accepted | Interaction |
| [DES-0112](0112-stash-rows-lesser-snake-head.md) | Stash rows carry the lesser snake head "D2", an outline of the uncommitted head | 2026-12-12 | Amended by DES-0155 | Graph |
| [DES-0113](0113-open-blame-strip-place.md) | Should the blame switches' strip stay above the lines, or go in the header? | 2026-12-15 | Accepted | History and blame |
| [DES-0114](0114-open-deleted-and-symlink-notices.md) | What should the File view show for a deleted file and for a symlink? | 2026-12-15 | Accepted | History and blame |
| [DES-0115](0115-open-blame-colours-by-commit.md) | Should blame colours follow the commit id, or the graph lane or the run as in the mockup? | 2026-12-15 | Accepted | History and blame |
| [DES-0116](0116-open-keep-old-gutter.md) | Should a change of a blame switch keep the old gutter until the new run is complete? | 2026-12-15 | Accepted | History and blame |
| [DES-0117](0117-release-0-5-1-version.md) | Fix round 0.5.1 is version 0.5.1, released only on the maintainer's word | 2026-12-12 | Accepted | Project |
| [DES-0118](0118-show-blame-from-diff-side.md) | "Show blame" works from the Diff side and switches to the File side with blame on | 2026-12-12 | Accepted | History and blame |
| [DES-0119](0119-draggable-dividers.md) | The side panels, the history list, the blame gutter and the graph's columns have draggable edges | 2026-12-12 | Accepted | Layout |
| [DES-0120](0120-divider-limits.md) | Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes | 2026-12-12 | Amended by DES-0130, DES-0131 and DES-0148 | Layout |
| [DES-0121](0121-sizes-saved-one-set.md) | Panel sizes and collapsed states are saved, one set for all tabs, across restarts | 2026-12-12 | Accepted | Layout |
| [DES-0122](0122-collapsible-side-panels.md) | Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph | 2026-12-12 | Accepted | Panels |
| [DES-0123](0123-panel-shortcuts.md) | Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel | 2026-12-12 | Accepted | Interaction |
| [DES-0124](0124-blame-from-uncommitted-opens-uncommitted-row.md) | "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on | 2026-12-12 | Accepted | History and blame |
| [DES-0125](0125-pinned-blame-entry.md) | A blame entry stays pinned at the top of the gutter when its first line scrolls off | 2026-12-12 | Accepted | History and blame |
| [DES-0126](0126-uncommitted-row-real-row.md) | The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line | 2026-12-12 | Accepted | History and blame |
| [DES-0127](0127-search-closes-history.md) | Focusing the toolbar's search box while a file history is open closes the history | 2026-12-12 | Accepted | Search and finder |
| [DES-0128](0128-open-manual-details-choice-persists.md) | Should a details panel closed or opened by hand stay so across selection changes and restarts? | 2026-12-15 | Accepted | Panels |
| [DES-0129](0129-open-narrow-graph-d2.md) | Should the one-column graph beside a diff get the D2 stash head too? | 2026-12-15 | Accepted | Graph |
| [DES-0130](0130-open-blame-gutter-default-width.md) | Should the blame gutter's default width (216) grow? | 2026-12-15 | Accepted | History and blame |
| [DES-0131](0131-open-edge-double-click-resets-both.md) | Should a double-click on a graph column edge reset both columns it moves, or only the one on the left? | 2026-12-15 | Accepted | Graph |
| [DES-0132](0132-open-compact-layout-header.md) | Should the compact graph layout get a header or a visible resting mark for its edges? | 2026-12-15 | Accepted | Graph |
| [DES-0133](0133-open-divider-look.md) | Should dividers stay invisible at rest, or show an always-visible line? | 2026-12-15 | Accepted | Layout |
| [DES-0134](0134-open-layout-with-left-panel-collapsed.md) | Should the graph choose its layout from the room it really has when the left panel is collapsed? | 2026-12-15 | Accepted | Layout |
| [DES-0135](0135-open-ctrl-alt-b-on-windows.md) | Where should Ctrl+Alt+B work on Windows? | 2026-12-15 | Accepted | Interaction |
| [DES-0136](0136-open-left-panel-control-place.md) | Should the left panel's collapse control stay in the filter row? | 2026-12-15 | Accepted | Panels |
| [DES-0137](0137-multi-commit-diff-in-milestone-1.md) | A diff between two or more commits selected in the graph is placed in milestone 1 | 2026-12-13 | Accepted | Diff |
| [DES-0138](0138-hide-and-solo-branches-in-milestone-1.md) | Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1 | 2026-12-13 | Amended by DES-0161 and DES-0162 | Graph |
| [DES-0139](0139-graph-keys-in-milestone-1.md) | J and K, and keys to jump to the first and the last commit, are placed in milestone 1 | 2026-12-13 | Accepted | Graph |
| [DES-0140](0140-author-name-on-avatar-hover-in-milestone-1.md) | The author's name shown on hovering an avatar is placed in milestone 1 | 2026-12-13 | Accepted | Graph |
| [DES-0141](0141-arrow-keys-between-files-in-milestone-1.md) | Arrow keys that move between the files of a commit are placed in milestone 1 | 2026-12-13 | Accepted | Interaction |
| [DES-0142](0142-view-all-files-in-milestone-1.md) | "View all files" of a past commit, its whole tree, is placed in milestone 1 | 2026-12-13 | Accepted | Panels |
| [DES-0143](0143-diff-tab-width-in-milestone-1.md) | A configurable tab width in diffs is placed in milestone 1 | 2026-12-13 | Accepted | Diff |
| [DES-0144](0144-copy-selection-from-file-view-in-milestone-1.md) | Copying a selection from the file view is placed in milestone 1 | 2026-12-13 | Accepted | History and blame |
| [DES-0145](0145-interface-zoom-in-milestone-1.md) | Interface zoom is placed in milestone 1 | 2026-12-13 | Accepted | Layout |
| [DES-0146](0146-window-size-and-position-remembered-in-milestone-1.md) | The window's size and position, remembered between launches, are placed in milestone 1 | 2026-12-13 | Accepted | Layout |
| [DES-0147](0147-open-file-and-show-in-finder-in-milestone-1.md) | "Open file" and "Show in Finder" in a file's right-click menu are placed in milestone 1 | 2026-12-13 | Accepted | History and blame |
| [DES-0148](0148-open-default-window-layout.md) | What should change so that the default window does not open in the compact graph layout? | 2026-12-15 | Accepted | Layout |
| [DES-0149](0149-read-only-features-after-milestone-1.md) | Eleven features of early GitKraken are placed after milestone 1, with no milestone chosen | 2026-12-13 | Accepted | Features |
| [DES-0150](0150-open-ai-coding-tool-beside-the-terminal.md) | Open: should gitMedussa one day open an AI coding tool beside the terminal? | 2026-12-13 | Open | Features |
| [DES-0151](0151-one-column-graph-edge-and-labels-column.md) | The one-column graph gets a draggable edge that reveals a labels column | 2026-12-15 | Accepted | Graph |
| [DES-0152](0152-labels-hover-over-a-plus-chip.md) | Hovering the "+1" chip of a label list shows all the labels, in both graphs | 2026-12-15 | Accepted | Graph |
| [DES-0153](0153-co-authors-in-tooltip-and-details.md) | Co-authors are shown in the avatar's tooltip and in the details panel | 2026-12-15 | Accepted | Graph |
| [DES-0154](0154-hidden-commit-dialog.md) | A jump to a hidden commit opens a dialog that gives the reason and asks "keep hidden" or "show all" | 2026-12-15 | Accepted | Graph |
| [DES-0155](0155-stash-marker-tiny-snake.md) | A stash is marked by a tiny snake leaning out of its lane, in both graphs | 2026-12-15 | Accepted | Graph |
| [DES-0156](0156-multi-selection-and-comparison.md) | Selecting several commits: keys, Esc and what the comparison shows | 2026-12-15 | Accepted | Interaction |
| [DES-0157](0157-right-click-menu-on-a-commit-row.md) | A right-click on a commit row opens a menu with Hide and Solo for its branches | 2026-12-21 | Amended by DES-0162 and DES-0163 | Graph |
| [DES-0158](0158-details-panel-commit-with-no-branch.md) | The details panel shows a dimmed eye and viewfinder for a commit with no branch | 2026-12-16 | Accepted | Panels |
| [DES-0159](0159-cut-long-labels-in-the-middle.md) | A long name in the Branch/tag column is cut in the middle | 2026-12-21 | Amended by DES-0165 | Graph |
| [DES-0160](0160-status-bar-count-shown-of-total.md) | While branches are hidden, the status bar counts shown commits of the total | 2026-12-21 | Accepted | Layout |
| [DES-0161](0161-hide-and-solo-also-hide-unreachable-commits.md) | Hide and Solo also hide the commits that nothing shown reaches | 2027-01-01 | Accepted | Graph |
| [DES-0162](0162-hide-and-solo-for-tags.md) | Tags can be hidden and soloed, by the same rule and controls as branches | 2027-01-01 | Accepted | Graph |
| [DES-0163](0163-right-click-selects-the-row.md) | A right-click on a commit row also selects the row | 2027-01-01 | Accepted | Graph |
| [DES-0164](0164-row-menu-long-names-cut-in-the-middle.md) | Long names in the row menu are cut in the middle | 2027-01-01 | Accepted | Graph |
| [DES-0165](0165-tooltip-on-a-cut-label.md) | A cut label has a tooltip with the whole name | 2027-01-01 | Accepted | Graph |
| [DES-0166](0166-solo-icon-tinted-green-in-menus.md) | The Solo icon is tinted green in menus | 2027-01-01 | Accepted | Graph |
| [DES-0167](0167-ask-before-opening-a-file-that-may-run.md) | Ask before "Open file" opens a file that may run | 2027-01-01 | Accepted | History and blame |
| [DES-0168](0168-parked-points-kept-as-built.md) | The parked points of iteration 6 and fix round 0.6.1 that stay as built | 2027-01-01 | Accepted | Graph |

## By area

### Features

- [DES-0001: The product is named gitMedussa, with a double "s"](0001-product-name.md) (Accepted)
- [DES-0002: gitMedussa is built for Windows and macOS; Linux carries no weight](0002-platforms-windows-and-macos.md) (Accepted)
- [DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches](0004-performance-target.md) (Accepted)
- [DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop](0005-most-valued-capabilities.md) (Accepted)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md) (Accepted)
- [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md) (Accepted)
- [DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](0008-not-in-the-vision.md) (Accepted)
- [DES-0009: gitMedussa is pure Git, with no accounts or sign-in](0009-pure-git-no-accounts.md) (Accepted)
- [DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md) (Accepted)
- [DES-0149: Eleven features of early GitKraken are placed after milestone 1, with no milestone chosen](0149-read-only-features-after-milestone-1.md) (Accepted)
- [DES-0150: Open: should gitMedussa one day open an AI coding tool beside the terminal?](0150-open-ai-coding-tool-beside-the-terminal.md) (Open)

### Layout

- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md) (Accepted)
- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md) (Accepted)
- [DES-0022: Iteration 1 draws the whole Main mockup and disables what does not work yet](0022-iteration-1-window-draws-whole-mockup.md) (Accepted)
- [DES-0077: Should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md) (Accepted)
- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md) (Accepted)
- [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md) (Amended by DES-0130, DES-0131 and DES-0148)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md) (Accepted)
- [DES-0133: Should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md) (Accepted)
- [DES-0134: Should the graph choose its layout from the room it really has when the left panel is collapsed?](0134-open-layout-with-left-panel-collapsed.md) (Accepted)
- [DES-0145: Interface zoom is placed in milestone 1](0145-interface-zoom-in-milestone-1.md) (Accepted)
- [DES-0146: The window's size and position, remembered between launches, are placed in milestone 1](0146-window-size-and-position-remembered-in-milestone-1.md) (Accepted)
- [DES-0148: What should change so that the default window does not open in the compact graph layout?](0148-open-default-window-layout.md) (Accepted)
- [DES-0160: While branches are hidden, the status bar counts shown commits of the total](0160-status-bar-count-shown-of-total.md) (Accepted)

### Graph

- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md) (Accepted)
- [DES-0019: Commits are listed by date, newest first](0019-commit-order-newest-first.md) (Accepted)
- [DES-0020: Avatars are an initial or two in a coloured circle](0020-avatars-initials-in-circle.md) (Accepted)
- [DES-0031: Shorter cut-offs of messages and narrower lanes wait until after milestone 1](0031-graph-layout-tuning-after-milestone-1.md) (Accepted)
- [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md) (Accepted)
- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md) (Amended by DES-0075 and DES-0112)
- [DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD](0055-wip-row-only-with-changes.md) (Amended by DES-0071)
- [DES-0056: The work-in-progress node is a hollow ring in the lane colour](0056-wip-node-hollow-ring.md) (Superseded by DES-0070)
- [DES-0066: The hash column never wraps and its default width fits seven characters of the real font](0066-hash-column-fits-seven.md) (Accepted)
- [DES-0070: The uncommitted-changes row is marked by the logo's snake head instead of the ring (first version, replaced the same day)](0070-wip-snake-head-first.md) (Superseded by DES-0071)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md) (Accepted)
- [DES-0072: The snake keeps the colour of HEAD's lane, and its tail follows that lane](0072-snake-tail-follows-head-lane.md) (Accepted)
- [DES-0073: The graph column grows up to 360 points to show the snake's lane](0073-graph-grows-to-360-for-snake.md) (Amended by DES-0074)
- [DES-0074: Should the graph grow to 372 points so that a twelfth snake lane shows fully?](0074-open-twelfth-snake-lane.md) (Accepted)
- [DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md) (Accepted)
- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md) (Amended by DES-0155)
- [DES-0129: Should the one-column graph beside a diff get the D2 stash head too?](0129-open-narrow-graph-d2.md) (Accepted)
- [DES-0131: Should a double-click on a graph column edge reset both columns it moves, or only the one on the left?](0131-open-edge-double-click-resets-both.md) (Accepted)
- [DES-0132: Should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md) (Accepted)
- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md) (Amended by DES-0161 and DES-0162)
- [DES-0139: J and K, and keys to jump to the first and the last commit, are placed in milestone 1](0139-graph-keys-in-milestone-1.md) (Accepted)
- [DES-0140: The author's name shown on hovering an avatar is placed in milestone 1](0140-author-name-on-avatar-hover-in-milestone-1.md) (Accepted)
- [DES-0151: The one-column graph gets a draggable edge that reveals a labels column](0151-one-column-graph-edge-and-labels-column.md) (Accepted)
- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](0152-labels-hover-over-a-plus-chip.md) (Accepted)
- [DES-0153: Co-authors are shown in the avatar's tooltip and in the details panel](0153-co-authors-in-tooltip-and-details.md) (Accepted)
- [DES-0154: A jump to a hidden commit opens a dialog that gives the reason and asks "keep hidden" or "show all"](0154-hidden-commit-dialog.md) (Accepted)
- [DES-0155: A stash is marked by a tiny snake leaning out of its lane, in both graphs](0155-stash-marker-tiny-snake.md) (Accepted)
- [DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches](0157-right-click-menu-on-a-commit-row.md) (Amended by DES-0162 and DES-0163)
- [DES-0159: A long name in the Branch/tag column is cut in the middle](0159-cut-long-labels-in-the-middle.md) (Amended by DES-0165)
- [DES-0161: Hide and Solo also hide the commits that nothing shown reaches](0161-hide-and-solo-also-hide-unreachable-commits.md) (Accepted)
- [DES-0162: Tags can be hidden and soloed, by the same rule and controls as branches](0162-hide-and-solo-for-tags.md) (Accepted)
- [DES-0163: A right-click on a commit row also selects the row](0163-right-click-selects-the-row.md) (Accepted)
- [DES-0164: Long names in the row menu are cut in the middle](0164-row-menu-long-names-cut-in-the-middle.md) (Accepted)
- [DES-0165: A cut label has a tooltip with the whole name](0165-tooltip-on-a-cut-label.md) (Accepted)
- [DES-0166: The Solo icon is tinted green in menus](0166-solo-icon-tinted-green-in-menus.md) (Accepted)
- [DES-0168: The parked points of iteration 6 and fix round 0.6.1 that stay as built](0168-parked-points-kept-as-built.md) (Accepted)

### Panels

- [DES-0024: The file list has both Path and Tree views, with a switch](0024-path-and-tree-file-list.md) (Accepted)
- [DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file](0027-commit-details-extras.md) (Accepted)
- [DES-0039: The details panel has a fixed header, a scrolling message and a separately scrolling file list](0039-details-panel-layout.md) (Working choice, not confirmed)
- [DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder](0040-commit-path-tree-switch.md) (Working choice, not confirmed)
- [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md) (Working choice, not confirmed)
- [DES-0045: The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick](0045-left-panel-content.md) (Accepted)
- [DES-0046: One click on a left-panel item jumps the graph to its commit](0046-left-panel-click.md) (Accepted)
- [DES-0048: The left panel lists names alphabetically with folders first, tags highest first and stashes newest first](0048-left-panel-order.md) (Accepted)
- [DES-0049: On first open only Local is unfolded, and folds are kept until the program quits](0049-left-panel-folding.md) (Amended by DES-0087)
- [DES-0050: A detached HEAD is a row "HEAD (detached at &lt;short hash&gt;)" at the top of Local](0050-detached-head-row.md) (Accepted)
- [DES-0051: Ahead and behind counts are computed in the background for every tracking branch](0051-ahead-behind-counts.md) (Amended by an [architecture decision of 2026-12-10](../adr/0097-count-ahead-and-behind-in-batches.md))
- [DES-0052: The remote's own HEAD pointer (origin/HEAD) is not listed](0052-remote-head-not-listed.md) (Working choice, not confirmed)
- [DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds](0054-stash-details.md) (Accepted)
- [DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md) (Accepted)
- [DES-0060: An untracked folder is one row that opens with a chevron](0060-untracked-folders.md) (Accepted)
- [DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md) (Working choice, not confirmed)
- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md) (Amended by DES-0122)
- [DES-0089: The right panel opens and closes in one frame, with no slide animation](0089-no-right-panel-slide.md) (Accepted)
- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md) (Accepted)
- [DES-0128: Should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md) (Accepted)
- [DES-0136: Should the left panel's collapse control stay in the filter row?](0136-open-left-panel-control-place.md) (Accepted)
- [DES-0142: "View all files" of a past commit, its whole tree, is placed in milestone 1](0142-view-all-files-in-milestone-1.md) (Accepted)
- [DES-0158: The details panel shows a dimmed eye and viewfinder for a commit with no branch](0158-details-panel-commit-with-no-branch.md) (Accepted)

### Diff

- [DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled](0023-write-controls-drawn-disabled.md) (Accepted)
- [DES-0025: A binary file shows its sizes and hashes, and MD5 is computed on a click](0025-binary-files-sizes-and-hashes.md) (Accepted)
- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md) (Accepted)
- [DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md) (Superseded by DES-0087)
- [DES-0032: Long lines in the diff scroll sideways instead of wrapping](0032-diff-long-lines-scroll.md) (Working choice, not confirmed)
- [DES-0033: The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono](0033-diff-fonts-menlo-consolas.md) (Working choice, not confirmed)
- [DES-0034: The hunk header has no function name and the hatch has 7 px stripes at 45 degrees](0034-hunk-header-and-hatch.md) (Working choice, not confirmed)
- [DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill](0035-no-stage-picked-trash-pill.md) (Working choice, not confirmed)
- [DES-0037: The whole-file switch converts large files in the background](0037-whole-file-switch-background.md) (Working choice, not confirmed)
- [DES-0038: Words inside strings and comments get their own word marks](0038-word-marks-inside-strings.md) (Working choice, not confirmed)
- [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md) (Accepted)
- [DES-0137: A diff between two or more commits selected in the graph is placed in milestone 1](0137-multi-commit-diff-in-milestone-1.md) (Accepted)
- [DES-0143: A configurable tab width in diffs is placed in milestone 1](0143-diff-tab-width-in-milestone-1.md) (Accepted)

### History and blame

- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md) (Amended by DES-0147)
- [DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames](0100-history-start-point.md) (Accepted)
- [DES-0101: A "Show N later commits" line adds the file's later commits on the checked-out branch](0101-show-later-commits.md) (Accepted)
- [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](0102-history-uncommitted-row.md) (Amended by DES-0126)
- [DES-0103: "Show in graph" closes the history and selects the commit in the graph](0103-show-in-graph.md) (Accepted)
- [DES-0104: The file history has no syntax colours](0104-no-syntax-colours.md) (Accepted)
- [DES-0105: The history screen's Diff view is the product's own diff view, with its saved choices](0105-history-diff-view.md) (Accepted)
- [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](0106-blame-switches.md) (Amended by DES-0113)
- [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md) (Amended by DES-0124)
- [DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](0108-history-large-files.md) (Accepted)
- [DES-0113: Should the blame switches' strip stay above the lines, or go in the header?](0113-open-blame-strip-place.md) (Accepted)
- [DES-0114: What should the File view show for a deleted file and for a symlink?](0114-open-deleted-and-symlink-notices.md) (Accepted)
- [DES-0115: Should blame colours follow the commit id, or the graph lane or the run as in the mockup?](0115-open-blame-colours-by-commit.md) (Accepted)
- [DES-0116: Should a change of a blame switch keep the old gutter until the new run is complete?](0116-open-keep-old-gutter.md) (Accepted)
- [DES-0118: "Show blame" works from the Diff side and switches to the File side with blame on](0118-show-blame-from-diff-side.md) (Accepted)
- [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md) (Accepted)
- [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](0125-pinned-blame-entry.md) (Accepted)
- [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](0126-uncommitted-row-real-row.md) (Accepted)
- [DES-0130: Should the blame gutter's default width (216) grow?](0130-open-blame-gutter-default-width.md) (Accepted)
- [DES-0144: Copying a selection from the file view is placed in milestone 1](0144-copy-selection-from-file-view-in-milestone-1.md) (Accepted)
- [DES-0147: "Open file" and "Show in Finder" in a file's right-click menu are placed in milestone 1](0147-open-file-and-show-in-finder-in-milestone-1.md) (Accepted)
- [DES-0167: Ask before "Open file" opens a file that may run](0167-ask-before-opening-a-file-that-may-run.md) (Accepted)

### Search and finder

- [DES-0047: The left-panel filter is a case-insensitive "contains" across all four sections](0047-left-panel-filter.md) (Accepted)
- [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md) (Accepted)
- [DES-0080: Commit search looks in the first message line, the author and the hash, not the message body](0080-search-fields.md) (Accepted)
- [DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading](0081-search-working-choices.md) (Working choice, not confirmed)
- [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md) (Accepted)
- [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md) (Accepted)
- [DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower](0084-finder-working-choices.md) (Working choice, not confirmed)
- [DES-0090: Choosing an item in the finder does what a click in the panels does, and the finder lists at most 5,000 files](0090-finder-sources-package-13.md) (Working choice, not confirmed)
- [DES-0095: Two arrow buttons in the search box go to the previous and next match](0095-search-arrows.md) (Accepted)
- [DES-0110: The finder shortens the home folder to "~" in repository paths](0110-finder-home-tilde.md) (Accepted)
- [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](0127-search-closes-history.md) (Accepted)

### Tabs

- [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md) (Accepted)
- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md) (Amended by DES-0121)
- [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md) (Working choice, not confirmed)
- [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](0091-tabs-working-choices.md) (Working choice, not confirmed)
- [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](0092-saving-restoring-working-choices.md) (Working choice, not confirmed)
- [DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](0097-saved-root-folder.md) (Accepted)

### Wording

- [DES-0042: The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote](0042-diff-state-wording.md) (Working choice, not confirmed)
- [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md) (Accepted)
- [DES-0058: A merge, rebase, cherry-pick or revert in progress shows a notice before the row text, and conflicted files are not marked](0058-in-progress-notice.md) (Accepted)
- [DES-0064: The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up](0064-status-bar-notes.md) (Accepted)
- [DES-0067: An author with neither name nor email leaves the cell empty](0067-empty-author-cell.md) (Accepted)
- [DES-0096: In a narrow window the match count reads "2/2" instead of "2 of 2"](0096-short-match-count.md) (Accepted)

### Theme and logo

- [DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md) (Accepted)
- [DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md) (Accepted)
- [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md) (Accepted)
- [DES-0014: Designs are reviewed as interactive HTML mockups, iterated until approved](0014-design-review-interactive-mockups.md) (Accepted)
- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md) (Accepted)
- [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) (Working choice, not confirmed)
- [DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md) (Accepted)

### Interaction

- [DES-0018: "Edit commit message" stays in the commit and branch menus, as in the original](0018-edit-commit-message-in-menus.md) (Accepted)
- [DES-0021: A repository is opened with the system folder picker, from a welcome screen, or by a path on the command line](0021-opening-a-repository.md) (Accepted)
- [DES-0029: The commit-graph hint has a copy button only; gitMedussa does not run the command](0029-commit-graph-hint-copy-only.md) (Accepted)
- [DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md) (Accepted)
- [DES-0043: A click in the panel while a diff is shown gives the keyboard to the diff](0043-click-gives-keys-to-diff.md) (Working choice, not confirmed)
- [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md) (Working choice, not confirmed)
- [DES-0063: Refresh by hand from View > Refresh, Cmd+R, Ctrl+R or F5, or a toolbar button](0063-manual-refresh.md) (Accepted)
- [DES-0065: After 30 seconds of silence from a command the user started, gitMedussa asks "Keep waiting or stop?"](0065-git-not-answering.md) (Accepted)
- [DES-0068: The column dividers' resize cursor has no test, under the standing exception](0068-column-divider-cursor-untested.md) (Accepted)
- [DES-0078: Should a double click on the selected row leave it selected?](0078-open-double-click-selected-row.md) (Accepted)
- [DES-0085: Cmd on the Mac and Ctrl on Windows, with P, Shift+P, F and 1 to 9, open the finder, its commands and the search, and switch tabs](0085-keys-finder-search-tabs.md) (Accepted)
- [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md) (Accepted)
- [DES-0111: The caret of an empty text box is drawn before the placeholder, not over its first letter](0111-caret-before-placeholder.md) (Accepted)
- [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md) (Accepted)
- [DES-0135: Where should Ctrl+Alt+B work on Windows?](0135-open-ctrl-alt-b-on-windows.md) (Accepted)
- [DES-0141: Arrow keys that move between the files of a commit are placed in milestone 1](0141-arrow-keys-between-files-in-milestone-1.md) (Accepted)
- [DES-0156: Selecting several commits: keys, Esc and what the comparison shows](0156-multi-selection-and-comparison.md) (Accepted)
- [DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches](0157-right-click-menu-on-a-commit-row.md) (Amended by DES-0162 and DES-0163)

### Project

- [DES-0003: gitMedussa is GPL-3.0 and its repository is public](0003-licence-gpl-3.md) (Accepted)
- [DES-0069: Milestone 1 ends with one or more iterations of code review and documentation](0069-closing-milestone-1.md) (Accepted)
- [DES-0117: Fix round 0.5.1 is version 0.5.1, released only on the maintainer's word](0117-release-0-5-1-version.md) (Accepted)

## Open, for the maintainer

Nobody but the maintainer decides these. Each record states the question and what each answer would change. On 2026-12-15 the maintainer decided every other question that was open here (see the iteration 6 records); those records keep their question as the title and `open` in the file name, because a file name is permanent.

- [DES-0150: Open: should gitMedussa one day open an AI coding tool beside the terminal?](0150-open-ai-coding-tool-beside-the-terminal.md) (2026-12-13)

Items 10 to 14 of the 0.5.1 open list in the roadmap are engineering questions and are not design records.

## Working choices not confirmed by the maintainer

These are in use. They were made by the person or agent named in each record, and the maintainer has not confirmed them.

- [DES-0032: Long lines in the diff scroll sideways instead of wrapping](0032-diff-long-lines-scroll.md) (2026-12-05)
- [DES-0033: The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono](0033-diff-fonts-menlo-consolas.md) (2026-12-05)
- [DES-0034: The hunk header has no function name and the hatch has 7 px stripes at 45 degrees](0034-hunk-header-and-hatch.md) (2026-12-05)
- [DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill](0035-no-stage-picked-trash-pill.md) (2026-12-05)
- [DES-0037: The whole-file switch converts large files in the background](0037-whole-file-switch-background.md) (2026-12-05)
- [DES-0038: Words inside strings and comments get their own word marks](0038-word-marks-inside-strings.md) (2026-12-05)
- [DES-0039: The details panel has a fixed header, a scrolling message and a separately scrolling file list](0039-details-panel-layout.md) (2026-12-05)
- [DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder](0040-commit-path-tree-switch.md) (2026-12-05)
- [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md) (2026-12-05)
- [DES-0042: The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote](0042-diff-state-wording.md) (2026-12-05)
- [DES-0043: A click in the panel while a diff is shown gives the keyboard to the diff](0043-click-gives-keys-to-diff.md) (2026-12-05)
- [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md) (2026-12-05)
- [DES-0052: The remote's own HEAD pointer (origin/HEAD) is not listed](0052-remote-head-not-listed.md) (2026-12-06)
- [DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md) (2026-12-06)
- [DES-0081: Search is a case-insensitive substring match, the hash matches by prefix, and results grow while loading](0081-search-working-choices.md) (2026-12-10)
- [DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower](0084-finder-working-choices.md) (2026-12-10)
- [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md) (2026-12-10)
- [DES-0090: Choosing an item in the finder does what a click in the panels does, and the finder lists at most 5,000 files](0090-finder-sources-package-13.md) (2026-12-11)
- [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](0091-tabs-working-choices.md) (2026-12-11)
- [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](0092-saving-restoring-working-choices.md) (2026-12-11)
- [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md) (2026-12-11)

## As-built notes

Long notes on how a decision was built. Each is linked from the records it serves.

- [File blame from a changed file, and the search box over the history, as built (fix round 0.5.1, package 8a)](../../design/notes/blame-from-changed-file-and-search-box.md)
- [The right-click menu on a file as built (iteration 5, package 8)](../../design/notes/file-context-menu.md)
- [The file history screen as built (iteration 5, package 5)](../../design/notes/file-history-screen.md)
- [The File view and the blame as built (iteration 5, package 6)](../../design/notes/file-view-and-blame.md)
- [Fix round 0.5.1 (package 6): the graph's column edges, as built](../../design/notes/graph-column-edges.md)
- [Fix round 0.5.1 (package 5): the dividers of the file history screen, as built](../../design/notes/history-dividers.md)
- [The "Uncommitted changes" row as built (iteration 5, package 4)](../../design/notes/history-uncommitted-row.md)
- [Fix round 0.5.1 (allocation trim): the icons and the panel controls, as built](../../design/notes/icon-cache-and-panel-controls.md)
- [The pinned blame entry and the Uncommitted changes row as a real row (fix round 0.5.1, package 8b)](../../design/notes/pinned-blame-entry-and-uncommitted-row.md)
- [As built: the collapsible right panel (2026-12-10)](../../design/notes/right-panel-collapse.md)
- [Fix round 0.5.1 (package 3): the shared divider, as built](../../design/notes/shared-divider.md)
- [Fix round 0.5.1 (package 4): the side panels, as built](../../design/notes/side-panels.md)
- [As built: the snake head and tail of the uncommitted-changes row (2026-12-10)](../../design/notes/snake-head-and-tail.md)
- [As built: the lesser snake head on stash rows, "D2" (fix round 0.5.1)](../../design/notes/stash-head-d2.md)
